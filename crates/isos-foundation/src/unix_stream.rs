//! Bounded exchanges over Unix stream sockets.

use std::{
  io::{self, Read, Write},
  net::Shutdown,
  os::unix::net::UnixStream,
  path::Path,
  time::{Duration, Instant},
};

pub(crate) fn remaining(deadline: Instant) -> io::Result<Duration> {
  deadline
    .checked_duration_since(Instant::now())
    .filter(|value| !value.is_zero())
    .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "Unix stream deadline expired"))
}

pub(crate) fn write_until(
  stream: &mut UnixStream,
  mut bytes: &[u8],
  deadline: Instant,
) -> io::Result<()> {
  while !bytes.is_empty() {
    stream.set_write_timeout(Some(remaining(deadline)?))?;
    match stream.write(bytes) {
      Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
      Ok(count) => bytes = &bytes[count..],
      Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
      Err(error) => return Err(error),
    }
  }
  Ok(())
}

pub(crate) fn read_until(
  stream: &mut UnixStream,
  bytes: &mut [u8],
  deadline: Instant,
) -> io::Result<usize> {
  loop {
    stream.set_read_timeout(Some(remaining(deadline)?))?;
    match stream.read(bytes) {
      Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
      result => return result,
    }
  }
}

/// Send a request, close the write half, and read one bounded reply through peer EOF.
/// Connect, writes, and reads share one monotonic deadline. A failed exchange sends no retry.
pub fn exchange_to_eof(
  path: &Path,
  request: &[u8],
  reply_limit: usize,
  timeout: Duration,
) -> io::Result<Vec<u8>> {
  let deadline = Instant::now()
    .checked_add(timeout)
    .ok_or(io::ErrorKind::InvalidInput)?;
  let mut stream = crate::bridge::connect_bounded(path, remaining(deadline)?)?;
  write_until(&mut stream, request, deadline)?;
  stream.shutdown(Shutdown::Write)?;

  let mut reply = Vec::new();
  let mut chunk = [0; 8192];
  loop {
    let available = (reply_limit - reply.len())
      .saturating_add(1)
      .min(chunk.len());
    let count = read_until(&mut stream, &mut chunk[..available], deadline)?;
    if count == 0 {
      return Ok(reply);
    }
    if count > reply_limit - reply.len() {
      return Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "Unix reply exceeds its byte limit",
      ));
    }
    reply.extend_from_slice(&chunk[..count]);
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::{os::unix::net::UnixListener, thread};

  #[test]
  fn waits_for_eof_and_enforces_the_reply_bound() {
    for (limit, expected) in [
      (5, Ok(b"hello".to_vec())),
      (4, Err(io::ErrorKind::InvalidData)),
    ] {
      let dir = tempfile::tempdir().unwrap();
      let path = dir.path().join("worker.sock");
      let listener = UnixListener::bind(&path).unwrap();
      let server = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        socket.read_to_end(&mut request).unwrap();
        assert_eq!(request, b"request");
        socket.write_all(b"hello").unwrap();
      });
      let reply = exchange_to_eof(&path, b"request", limit, Duration::from_secs(2));
      assert_eq!(reply.map_err(|error| error.kind()), expected);
      server.join().unwrap();
    }
  }

  #[test]
  fn partial_reply_progress_cannot_reset_deadline() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("worker.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let server = thread::spawn(move || {
      let (mut socket, _) = listener.accept().unwrap();
      let mut request = Vec::new();
      socket.read_to_end(&mut request).unwrap();
      for _ in 0..10 {
        if socket.write_all(b"x").is_err() {
          return;
        }
        thread::sleep(Duration::from_millis(25));
      }
    });
    let error = exchange_to_eof(&path, b"request", 32, Duration::from_millis(110)).unwrap_err();
    assert!(matches!(
      error.kind(),
      io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    ));
    server.join().unwrap();
  }
}
