//! Bounded nonblocking HTTP intake keeps partial clients outside the owner actor.
use std::{
  io::{self, Read, Write},
  os::unix::net::{UnixListener, UnixStream},
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
  },
  thread::{self, JoinHandle},
  time::{Duration, Instant},
};

const MAX_CLIENTS: usize = 16;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(2);
const READ_SLICE: usize = 64 * 1024;

type Request = (UnixStream, Vec<u8>);

fn write_status(mut stream: UnixStream, value: &serde_json::Value) -> io::Result<()> {
  let body = value.to_string();
  write!(
    stream,
    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
    body.len()
  )
}

/// Reception continues while the owner executes a complete request. Its timeout therefore
/// measures the peer's transmission, never time spent behind a running lifecycle operation.
pub(super) struct Incoming {
  requests: mpsc::Receiver<io::Result<Request>>,
  stop: Arc<AtomicBool>,
  worker: Option<JoinHandle<()>>,
}
impl Incoming {
  pub(super) fn start(
    listener: UnixListener,
    inventory: super::process_inventory::Inventory,
  ) -> io::Result<Self> {
    Self::start_with_timeout(listener, REQUEST_TIMEOUT, inventory)
  }
  fn start_with_timeout(
    listener: UnixListener,
    timeout: Duration,
    inventory: super::process_inventory::Inventory,
  ) -> io::Result<Self> {
    listener.set_nonblocking(true)?;
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = Arc::clone(&stop);
    let (ready, requests) = mpsc::sync_channel(MAX_CLIENTS);
    let worker = thread::Builder::new()
      .name("eos-owner-http".into())
      .spawn(move || {
        let mut intake = Intake {
          clients: Vec::new(),
          timeout,
        };
        while !stopping.load(Ordering::Acquire) {
          match listener.accept() {
            Ok((stream, _)) => intake.accept(stream),
            Err(error)
              if matches!(
                error.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
              ) => {}
            Err(error) => {
              let _ = ready.try_send(Err(error));
              break;
            }
          }
          if let Some((stream, bytes)) = intake.next() {
            if bytes.starts_with(b"GET /v1/setup-identity HTTP/1.1\r\n") {
              let body = serde_json::json!({"core":"eos","version":env!("CARGO_PKG_VERSION")});
              let _ = write_status(stream, &body);
              continue;
            }
            let processes = bytes.starts_with(b"GET /v1/processes HTTP/1.1\r\n");
            let health = bytes.starts_with(b"GET /v1/health HTTP/1.1\r\n");
            if processes || health {
              let mut status = inventory.snapshot();
              if processes || status["launching"] == true || status["setup_ready"] == false {
                if health {
                  status["state"] = serde_json::json!("starting");
                  status["run_id"] = serde_json::Value::Null;
                  status["revision"] = serde_json::Value::Null;
                  status["setup_schema_version"] = serde_json::json!(3);
                }
                let _ = write_status(stream, &status);
                continue;
              }
            }
            match ready.try_send(Ok((stream, bytes))) {
              Ok(()) | Err(mpsc::TrySendError::Full(_)) => {}
              Err(mpsc::TrySendError::Disconnected(_)) => break,
            }
          }
          thread::sleep(Duration::from_millis(1));
        }
      })?;
    Ok(Self {
      requests,
      stop,
      worker: Some(worker),
    })
  }
  pub(super) fn next(&self) -> io::Result<Option<Request>> {
    match self.requests.try_recv() {
      Ok(request) => request.map(Some),
      Err(mpsc::TryRecvError::Empty) => Ok(None),
      Err(mpsc::TryRecvError::Disconnected) => Err(io::Error::new(
        io::ErrorKind::BrokenPipe,
        "owner HTTP intake stopped",
      )),
    }
  }
}
impl Drop for Incoming {
  fn drop(&mut self) {
    self.stop.store(true, Ordering::Release);
    if let Some(worker) = self.worker.take() {
      let _ = worker.join();
    }
  }
}
struct Intake {
  clients: Vec<Pending>,
  timeout: Duration,
}
#[cfg(test)]
impl Default for Intake {
  fn default() -> Self {
    Self {
      clients: Vec::new(),
      timeout: REQUEST_TIMEOUT,
    }
  }
}
struct Pending {
  stream: UnixStream,
  bytes: Vec<u8>,
  expected: Option<usize>,
  deadline: Instant,
}
impl Intake {
  pub(super) fn accept(&mut self, stream: UnixStream) {
    // Refuse excess clients without allocating body buffers or blocking the actor.
    if self.clients.len() >= MAX_CLIENTS || stream.set_nonblocking(true).is_err() {
      return;
    }
    self.clients.push(Pending {
      stream,
      bytes: Vec::new(),
      expected: None,
      deadline: Instant::now() + self.timeout,
    });
  }

  pub(super) fn next(&mut self) -> Option<(UnixStream, Vec<u8>)> {
    let mut index = 0;
    while index < self.clients.len() {
      match self.clients[index].advance() {
        Ok(true) => {
          let pending = self.clients.remove(index);
          return Some((pending.stream, pending.bytes));
        }
        Ok(false) => index += 1,
        Err((status, error)) => {
          let mut pending = self.clients.remove(index);
          // This small best-effort error must not let a stalled reader block Stop.
          let body = serde_json::json!({"error":error}).to_string();
          let response = format!("HTTP/1.1 {status} Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
          let _ = pending.stream.write(response.as_bytes());
        }
      }
    }
    None
  }
}
impl Pending {
  fn advance(&mut self) -> Result<bool, (u16, &'static str)> {
    if Instant::now() >= self.deadline {
      return Err((408, "request_timeout"));
    }
    let mut chunk = [0; READ_SLICE];
    match self.stream.read(&mut chunk) {
      Ok(0) => return Err((400, "truncated_request")),
      Ok(count) => self.bytes.extend_from_slice(&chunk[..count]),
      Err(error)
        if matches!(
          error.kind(),
          io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
        ) =>
      {
        return Ok(false)
      }
      Err(_) => return Err((400, "request_read_failed")),
    }
    if self.expected.is_none() {
      let Some(end) = self.bytes.windows(4).position(|part| part == b"\r\n\r\n") else {
        return if self.bytes.len() > super::MAX_HEADER {
          Err((431, "headers_too_large"))
        } else {
          Ok(false)
        };
      };
      let header_end = end + 4;
      if header_end > super::MAX_HEADER {
        return Err((431, "headers_too_large"));
      }
      let head = std::str::from_utf8(&self.bytes[..end]).map_err(|_| (400, "invalid_http"))?;
      let mut lines = head.split("\r\n");
      let mut first = lines.next().unwrap_or("").split_whitespace();
      let method = first.next().unwrap_or("");
      if first.next().is_none() || first.next() != Some("HTTP/1.1") || first.next().is_some() {
        return Err((400, "invalid_http"));
      }
      let mut length = None;
      for line in lines {
        let (name, value) = line.split_once(':').ok_or((400, "invalid_header"))?;
        if name.eq_ignore_ascii_case("transfer-encoding") {
          return Err((400, "transfer_encoding_unsupported"));
        }
        if name.eq_ignore_ascii_case("content-length") {
          if length.is_some() {
            return Err((400, "duplicate_length"));
          }
          length = Some(
            value
              .trim()
              .parse::<usize>()
              .map_err(|_| (400, "invalid_length"))?,
          );
        }
      }
      if method == "POST" && length.is_none() {
        return Err((411, "length_required"));
      }
      let length = length.unwrap_or(0);
      if length > super::MAX_REQUEST {
        return Err((413, "request_too_large"));
      }
      self.expected = Some(header_end + length);
    }
    let expected = self.expected.expect("parsed headers");
    if self.bytes.len() > expected {
      return Err((400, "invalid_length"));
    }
    Ok(self.bytes.len() == expected)
  }
}

/// Bound the whole response, including a peer that drains only small fragments.
pub(super) fn write_reply(
  stream: &mut UnixStream,
  parts: &[&[u8]],
  timeout: Duration,
) -> io::Result<()> {
  let deadline = Instant::now() + timeout;
  for mut bytes in parts.iter().copied() {
    while !bytes.is_empty() {
      let remaining = deadline
        .checked_duration_since(Instant::now())
        .filter(|duration| !duration.is_zero())
        .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "owner reply deadline expired"))?;
      stream.set_write_timeout(Some(remaining))?;
      match stream.write(bytes) {
        Ok(0) => {
          return Err(io::Error::new(
            io::ErrorKind::WriteZero,
            "owner reply closed",
          ))
        }
        Ok(count) => bytes = &bytes[count..],
        Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
        Err(error) => return Err(error),
      }
    }
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn reception_continues_while_actor_is_busy_and_stop_closes_partial_clients() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("intake.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let inventory = super::super::process_inventory::Inventory::default();
    inventory.setup_ready();
    let incoming =
      Incoming::start_with_timeout(listener, Duration::from_millis(100), inventory).unwrap();
    let mut slow = UnixStream::connect(&socket).unwrap();
    slow.write_all(b"POST /").unwrap();
    let mut ready = UnixStream::connect(&socket).unwrap();
    let request = b"GET /v1/health HTTP/1.1\r\n\r\n";
    ready.write_all(request).unwrap();
    // The actor is occupied longer than reception's deadline. The intake must finish
    // and queue this request independently, rather than charging dispatch wait to it.
    thread::sleep(Duration::from_millis(250));
    let (_, bytes) = incoming
      .next()
      .unwrap()
      .expect("complete request stays queued");
    assert_eq!(bytes, request);
    assert!(incoming.next().unwrap().is_none());
    let mut partial = UnixStream::connect(&socket).unwrap();
    partial.write_all(b"P").unwrap();
    let started = Instant::now();
    drop(incoming);
    assert!(started.elapsed() < Duration::from_millis(100));
    partial
      .set_read_timeout(Some(Duration::from_millis(100)))
      .unwrap();
    let result = partial.read(&mut [0; 1]);
    assert!(
      matches!(result, Ok(0))
        || result.is_err_and(|error| error.kind() != io::ErrorKind::WouldBlock
          && error.kind() != io::ErrorKind::TimedOut)
    );
  }

  #[test]
  fn launch_health_is_available_without_dispatching_to_the_actor() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("owner.sock");
    let inventory = super::super::process_inventory::Inventory::default();
    let _incoming =
      Incoming::start(UnixListener::bind(&socket).unwrap(), inventory.clone()).unwrap();
    let health = || {
      let response = island_foundation::http::request(
        &socket,
        "GET",
        "/v1/health",
        b"",
        8192,
        Duration::from_secs(1),
      )
      .unwrap();
      assert_eq!(response.status, 200);
      serde_json::from_slice::<serde_json::Value>(&response.body).unwrap()
    };
    assert_eq!(health()["processes"][0]["state"], "starting");
    inventory.setup_ready();
    inventory.begin();
    inventory.queue("eos-runtime");
    inventory.queue("dispatcher:arm");
    inventory.mark("eos-runtime", "starting", None);
    let identity = island_foundation::http::request(
      &socket,
      "GET",
      "/v1/setup-identity",
      b"",
      4096,
      Duration::from_secs(1),
    )
    .unwrap();
    assert_eq!(identity.status, 200);
    let identity: serde_json::Value = serde_json::from_slice(&identity.body).unwrap();
    assert_eq!(identity["version"], env!("CARGO_PKG_VERSION"));
    let snapshot = health();
    assert_eq!(snapshot["state"], "starting");
    assert_eq!(snapshot["current_process"], "eos-runtime");
    assert_eq!(snapshot["processes"][2]["state"], "queued");
  }

  #[test]
  fn blocked_reply_has_one_deadline() {
    let (mut server, _client) = UnixStream::pair().unwrap();
    let started = Instant::now();
    assert!(write_reply(
      &mut server,
      &[&vec![0; 4 * 1024 * 1024]],
      Duration::from_millis(40)
    )
    .is_err());
    assert!(started.elapsed() < Duration::from_millis(150));
  }

  #[test]
  fn partial_client_does_not_block_ready_health_or_stop() {
    let mut intake = Intake::default();
    let (mut slow, accepted) = UnixStream::pair().unwrap();
    slow
      .write_all(b"POST /v1/input HTTP/1.1\r\nContent-Length: 999\r\n\r\n{")
      .unwrap();
    intake.accept(accepted);
    assert!(intake.next().is_none());
    for request in [
      b"GET /v1/health HTTP/1.1\r\n\r\n".as_slice(),
      b"POST /v1/stop HTTP/1.1\r\nContent-Length: 2\r\n\r\n{}".as_slice(),
    ] {
      let (mut client, accepted) = UnixStream::pair().unwrap();
      client.write_all(request).unwrap();
      intake.accept(accepted);
      let (_, bytes) = intake
        .next()
        .expect("complete request bypasses partial input");
      assert_eq!(bytes, request);
    }
    assert_eq!(intake.clients.len(), 1);
    intake.clients[0].deadline = Instant::now();
    assert!(intake.next().is_none());
    assert!(intake.clients.is_empty());
  }

  #[test]
  fn fragmented_body_completes_once_and_invalid_framing_rejects() {
    let mut intake = Intake::default();
    let (mut client, accepted) = UnixStream::pair().unwrap();
    intake.accept(accepted);
    client
      .write_all(b"POST /v1/input HTTP/1.1\r\nContent-Length: 2\r\n\r\n{")
      .unwrap();
    assert!(intake.next().is_none());
    client.write_all(b"}").unwrap();
    assert!(intake.next().is_some());
    assert!(intake.next().is_none());
    for request in [
      b"POST / HTTP/1.1\r\nContent-Length: bad\r\nContent-Length: 0\r\n\r\n".as_slice(),
      b"POST / HTTP/1.1\r\nContent-Length: 0\r\nTransfer-Encoding: chunked\r\n\r\n".as_slice(),
    ] {
      let (mut client, accepted) = UnixStream::pair().unwrap();
      client.write_all(request).unwrap();
      intake.accept(accepted);
      assert!(intake.next().is_none());
      assert!(intake.clients.is_empty());
    }
  }
}
