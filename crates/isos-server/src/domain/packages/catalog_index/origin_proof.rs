//! Exact retrieval of a jointly signed proof. Local approval still owns the handoff.

use super::{Paths, bounded, refresh, source};
use crate::domain::packages::{
  lineage,
  origin_transfer::{Envelope, MAX_ENVELOPE_BYTES},
};
use anyhow::{Result, ensure};
use reqwest::{Url, blocking::Client};
use serde::Deserialize;
use std::io::Read;

#[derive(Deserialize)]
struct Response {
  success: bool,
  data: Envelope,
}

fn proof_url(base: &Url, uuid: &str, sequence: u64) -> Result<Url> {
  lineage::validate_uuid(uuid)?;
  ensure!(sequence > 0, "origin transfer sequence must be positive");
  Ok(base.join(&format!(
    "/api/packages/v2/origin-transfers/{uuid}/{sequence}"
  ))?)
}

fn read_proof(input: impl Read, uuid: &str, sequence: u64) -> Result<Envelope> {
  let bytes = bounded(input, MAX_ENVELOPE_BYTES + 4096)?;
  let response: Response = serde_json::from_slice(&bytes)?;
  ensure!(
    response.success,
    "Package Center did not return an origin transfer proof"
  );
  let proof = response.data.verify()?;
  ensure!(
    proof.uuid == uuid && proof.sequence == sequence,
    "Package Center origin proof does not match the requested UUID and sequence"
  );
  Ok(response.data)
}

fn fetch(client: &Client, url: Url, uuid: &str, sequence: u64) -> Result<Envelope> {
  let response = client.get(url).send()?;
  ensure!(
    response.status().is_success(),
    "Package Center returned HTTP {} for origin transfer proof",
    response.status()
  );
  read_proof(response, uuid, sequence)
}

pub(in crate::domain::packages) fn fetch_origin_proof(
  paths: &Paths,
  source_id: &str,
  uuid: &str,
  sequence: u64,
) -> Result<Envelope> {
  let selected = source(paths, source_id)?;
  let (client, base) = refresh::https_client(&selected)?;
  fetch(&client, proof_url(&base, uuid, sequence)?, uuid, sequence)
}

/// Export a verified proof envelope for manual inspection or offline approval.
pub(crate) fn export_origin_proof(
  paths: &Paths,
  source: &str,
  uuid: &str,
  sequence: u64,
) -> Result<serde_json::Value> {
  Ok(serde_json::to_value(fetch_origin_proof(
    paths, source, uuid, sequence,
  )?)?)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::domain::packages::origin_transfer::tests::{UUID, fixture, sign};
  use serde_json::json;
  use std::{
    io::{BufRead, BufReader, ErrorKind, Write},
    net::TcpListener,
    thread,
    time::{Duration, Instant},
  };

  #[test]
  fn origin_proof_fetches_the_exact_envelope_and_checks_the_requested_sequence() {
    let (statement, from, to) = fixture();
    let envelope = sign(&serde_json::to_vec(&statement).unwrap(), &from, &to);
    let sha256 = envelope.verify().unwrap().sha256;
    let reported = serde_json::to_vec(&json!({"success": true, "data": envelope})).unwrap();
    assert!(read_proof(reported.as_slice(), UUID, 2).is_err());
    assert!(proof_url(&Url::parse("https://center.invalid/").unwrap(), UUID, 0).is_err());

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = Url::parse(&format!("http://{}/unused", listener.local_addr().unwrap())).unwrap();
    listener.set_nonblocking(true).unwrap();
    let server = thread::spawn(move || {
      let deadline = Instant::now() + Duration::from_secs(5);
      let mut connection = loop {
        match listener.accept() {
          Ok((connection, _)) => break connection,
          Err(error) if error.kind() == ErrorKind::WouldBlock && Instant::now() < deadline => {
            thread::sleep(Duration::from_millis(10));
          }
          result => panic!("expected proof request: {result:?}"),
        }
      };
      connection
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
      let mut request = String::new();
      BufReader::new(&mut connection)
        .read_line(&mut request)
        .unwrap();
      assert_eq!(
        request,
        format!("GET /api/packages/v2/origin-transfers/{UUID}/1 HTTP/1.1\r\n")
      );
      write!(connection, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", reported.len()).unwrap();
      connection.write_all(&reported).unwrap();
    });
    let client = Client::builder()
      .no_proxy()
      .timeout(Duration::from_secs(5))
      .build()
      .unwrap();
    let fetched = fetch(&client, proof_url(&base, UUID, 1).unwrap(), UUID, 1).unwrap();
    server.join().unwrap();
    assert_eq!(fetched.verify().unwrap().sha256, sha256);
  }
}
