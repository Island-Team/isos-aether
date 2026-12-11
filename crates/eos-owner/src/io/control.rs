//! Bounded, process-local client for the EOS v2 control socket.

use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::Value;

pub const MAX_CONTROL_BYTES: usize = 64 * 1024;
pub const MAX_CONTROL_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

pub fn request(socket: impl AsRef<Path>, body: &Value) -> Result<Value, String> {
  request_with_response_limit(socket, body, MAX_CONTROL_RESPONSE_BYTES)
}

/// A caller may impose a smaller response frame limit for narrow public reads.
pub fn request_with_response_limit(
  socket: impl AsRef<Path>,
  body: &Value,
  response_limit: usize,
) -> Result<Value, String> {
  exchange(
    socket.as_ref(),
    body,
    response_limit,
    Duration::from_secs(2),
  )
}

fn exchange(
  socket: &Path,
  body: &Value,
  response_limit: usize,
  timeout: Duration,
) -> Result<Value, String> {
  let deadline = Instant::now() + timeout;
  let mut encoded = serde_json::to_vec(body).map_err(|error| error.to_string())?;
  if encoded.len() >= MAX_CONTROL_BYTES || encoded.contains(&b'\n') {
    return Err("control request exceeds bounds".into());
  }
  encoded.push(b'\n');
  let mut stream = island_foundation::bridge::connect_bounded(socket, remaining(deadline)?)
    .map_err(|error| error.to_string())?;
  let mut written = 0;
  while written < encoded.len() {
    stream
      .set_write_timeout(Some(remaining(deadline)?))
      .map_err(|error| error.to_string())?;
    match stream.write(&encoded[written..]) {
      Ok(0) => return Err("EOS closed before request completed".into()),
      Ok(count) => written += count,
      Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
      Err(error) => return Err(error.to_string()),
    }
  }
  let mut output = Vec::new();
  let mut chunk = [0u8; 4096];
  loop {
    stream
      .set_read_timeout(Some(remaining(deadline)?))
      .map_err(|error| error.to_string())?;
    let capacity = chunk.len().min(
      response_limit
        .saturating_sub(output.len())
        .saturating_add(1),
    );
    let read = match stream.read(&mut chunk[..capacity]) {
      Ok(count) => count,
      Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
      Err(error) => return Err(error.to_string()),
    };
    if read == 0 {
      return Err("EOS closed without a complete response".into());
    }
    let previous_len = output.len();
    output.extend_from_slice(&chunk[..read]);
    if output.len() > response_limit {
      return Err("control response exceeds bounds".into());
    }
    if let Some(offset) = chunk[..read].iter().position(|byte| *byte == b'\n') {
      let end = previous_len + offset;
      if end + 1 != output.len() {
        return Err("control response has extra data".into());
      }
      return serde_json::from_slice(&output[..end]).map_err(|error| error.to_string());
    }
  }
}

fn remaining(deadline: Instant) -> Result<Duration, String> {
  deadline
    .checked_duration_since(Instant::now())
    .filter(|remaining| !remaining.is_zero())
    .ok_or_else(|| "control exchange deadline expired".into())
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::os::fd::AsRawFd;
  use std::os::unix::net::UnixListener;

  #[test]
  fn full_backlog_rejects_without_blocking() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("control.sock");
    let listener = UnixListener::bind(&path).unwrap();
    assert_eq!(unsafe { libc::listen(listener.as_raw_fd(), 1) }, 0);
    let _clients: Vec<_> = (0..2)
      .map(|_| {
        island_foundation::bridge::connect_bounded(&path, Duration::from_millis(40)).unwrap()
      })
      .collect();
    let started = Instant::now();
    assert!(exchange(
      &path,
      &serde_json::json!({"op":"time"}),
      1024,
      Duration::from_millis(40)
    )
    .is_err());
    assert!(started.elapsed() < Duration::from_millis(500));
  }

  #[test]
  fn fragmented_reply_has_one_exchange_deadline() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("control.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let peer = std::thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      let mut request = [0; 14];
      stream.read_exact(&mut request).unwrap();
      assert_eq!(&request, b"{\"op\":\"time\"}\n");
      for byte in b"{\"ok\":true}\n" {
        if stream.write_all(&[*byte]).is_err() {
          break;
        }
        std::thread::sleep(Duration::from_millis(20));
      }
    });
    let started = Instant::now();
    assert!(exchange(
      &path,
      &serde_json::json!({"op":"time"}),
      1024,
      Duration::from_millis(50)
    )
    .is_err());
    assert!(started.elapsed() < Duration::from_millis(200));
    peer.join().unwrap();
  }
}
