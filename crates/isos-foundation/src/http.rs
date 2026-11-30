//! Bounded one-request Unix HTTP exchanges. Owners retain route and reply admission.

use std::{
  io::{self, Read, Write},
  os::unix::net::UnixStream,
  path::Path,
  time::{Duration, Instant},
};

pub const MAX_HEADER_BYTES: usize = 8192;

#[derive(Debug)]
pub struct Response {
  pub status: u16,
  pub body: Vec<u8>,
}

fn invalid(message: &str) -> io::Error {
  io::Error::new(io::ErrorKind::InvalidData, message)
}

fn remaining(deadline: Instant) -> io::Result<Duration> {
  deadline
    .checked_duration_since(Instant::now())
    .filter(|value| !value.is_zero())
    .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "owner HTTP deadline expired"))
}

fn write_until(stream: &mut UnixStream, mut bytes: &[u8], deadline: Instant) -> io::Result<()> {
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

fn read_until(stream: &mut UnixStream, bytes: &mut [u8], deadline: Instant) -> io::Result<usize> {
  loop {
    stream.set_read_timeout(Some(remaining(deadline)?))?;
    match stream.read(bytes) {
      Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
      Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
      result => return result,
    }
  }
}

fn response_head(header: &[u8], limit: usize) -> io::Result<(u16, usize)> {
  let header = std::str::from_utf8(header).map_err(|_| invalid("invalid HTTP header"))?;
  let mut lines = header.split("\r\n");
  let mut status = lines.next().unwrap_or_default().splitn(3, ' ');
  if !matches!(status.next(), Some("HTTP/1.0" | "HTTP/1.1")) {
    return Err(invalid("unsupported HTTP version"));
  }
  let code = status.next().unwrap_or_default();
  if code.len() != 3 || !code.bytes().all(|byte| byte.is_ascii_digit()) {
    return Err(invalid("invalid HTTP status"));
  }
  let code = code
    .parse::<u16>()
    .map_err(|_| invalid("invalid HTTP status"))?;
  if !(200..=599).contains(&code) {
    return Err(invalid("unsupported HTTP status"));
  }
  let mut length = None;
  for line in lines {
    let (name, value) = line
      .split_once(':')
      .ok_or_else(|| invalid("invalid HTTP header"))?;
    if name.is_empty()
      || !name
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
    {
      return Err(invalid("invalid HTTP header name"));
    }
    if name.eq_ignore_ascii_case("transfer-encoding") {
      return Err(invalid("unsupported HTTP transfer encoding"));
    }
    if name.eq_ignore_ascii_case("content-length") {
      let value = value.trim();
      if length.is_some() || value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(invalid("invalid HTTP content length"));
      }
      length = Some(
        value
          .parse::<usize>()
          .map_err(|_| invalid("invalid HTTP content length"))?,
      );
    }
  }
  let length = length.ok_or_else(|| invalid("missing HTTP content length"))?;
  if length > limit {
    return Err(invalid("owner HTTP response exceeds bound"));
  }
  Ok((code, length))
}

/// Uses one total deadline for connect, send and receive, with no retry after failure.
/// Replies require an unambiguous Content-Length and finish without waiting for peer EOF.
pub fn request(
  path: &Path,
  method: &str,
  route: &str,
  body: &[u8],
  response_limit: usize,
  timeout: Duration,
) -> io::Result<Response> {
  if !matches!(method, "GET" | "POST")
    || !route.starts_with('/')
    || !route.bytes().all(|byte| byte.is_ascii_graphic())
  {
    return Err(io::Error::new(
      io::ErrorKind::InvalidInput,
      "invalid owner HTTP route",
    ));
  }
  let deadline = Instant::now()
    .checked_add(timeout)
    .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "HTTP timeout overflow"))?;
  let mut stream = crate::bridge::connect_bounded(path, remaining(deadline)?)?;
  let header = format!("{method} {route} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
  write_until(&mut stream, header.as_bytes(), deadline)?;
  write_until(&mut stream, body, deadline)?;
  let mut response = Vec::new();
  let mut chunk = [0; 8192];
  let separator = loop {
    let available = MAX_HEADER_BYTES - response.len();
    if available == 0 {
      return Err(invalid("owner HTTP headers exceed bound"));
    }
    let count = read_until(&mut stream, &mut chunk[..available], deadline)?;
    response.extend_from_slice(&chunk[..count]);
    if let Some(index) = response.windows(4).position(|bytes| bytes == b"\r\n\r\n") {
      break index;
    }
  };
  let (status, length) = response_head(&response[..separator], response_limit)?;
  let mut body = response.split_off(separator + 4);
  if body.len() > length {
    return Err(invalid("owner HTTP response exceeds content length"));
  }
  // Read only the declared body. Peer shutdown is not part of response completion.
  while body.len() < length {
    let available = (length - body.len()).min(chunk.len());
    let count = read_until(&mut stream, &mut chunk[..available], deadline)?;
    body.extend_from_slice(&chunk[..count]);
  }
  Ok(Response { status, body })
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::{
    os::unix::net::UnixListener,
    sync::{
      atomic::{AtomicU64, Ordering},
      mpsc,
    },
    thread,
  };

  fn peer(
    reply: impl FnOnce(&mut UnixStream) + Send + 'static,
  ) -> (std::path::PathBuf, thread::JoinHandle<()>) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
      "isos-http-{}-{}.sock",
      std::process::id(),
      NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let listener = UnixListener::bind(&path).unwrap();
    let cleanup = path.clone();
    let task = thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
      let mut request = Vec::new();
      let mut byte = [0];
      while !request.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).unwrap();
        request.push(byte[0]);
      }
      reply(&mut stream);
      std::fs::remove_file(cleanup).unwrap();
    });
    (path, task)
  }

  #[test]
  fn content_length_completes_before_peer_close() {
    let (done, wait) = mpsc::channel();
    let (path, server) = peer(move |stream| {
      stream
        .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}")
        .unwrap();
      wait.recv_timeout(Duration::from_secs(2)).unwrap();
    });
    let reply = request(
      &path,
      "GET",
      "/v1/health",
      b"",
      2,
      Duration::from_millis(500),
    );
    done.send(()).unwrap();
    server.join().unwrap();
    let reply = reply.unwrap();
    assert_eq!(reply.status, 200);
    assert_eq!(reply.body, b"{}");
  }

  #[test]
  fn fragmented_headers_and_body_preserve_domain_error() {
    let (path, server) = peer(|stream| {
      for byte in b"HTTP/1.0 409 Conflict\r\ncontent-length: 2\r\n\r\n{}" {
        stream.write_all(&[*byte]).unwrap();
      }
    });
    let reply = request(&path, "GET", "/v1/health", b"", 2, Duration::from_secs(1)).unwrap();
    server.join().unwrap();
    assert_eq!(reply.status, 409);
    assert_eq!(reply.body, b"{}");
  }

  #[test]
  fn malformed_or_oversized_response_fails_closed() {
    for reply in [
      "HTTP/1.1 200 OK\r\n\r\n{}",
      "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nContent-Length: 2\r\n\r\n{}",
      "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nTransfer-Encoding: chunked\r\n\r\n{}",
      "HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\n{}",
      "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{",
      "HTTP/1.1 2000 Invalid\r\nContent-Length: 2\r\n\r\n{}",
      "HTTP/1.1 200 OK\r\nContent-Length: +2\r\n\r\n{}",
    ] {
      let (path, server) = peer(move |stream| {
        let _ = stream.write_all(reply.as_bytes());
      });
      assert!(
        request(&path, "GET", "/v1/health", b"", 2, Duration::from_secs(1)).is_err(),
        "{reply}"
      );
      server.join().unwrap();
    }
  }

  #[test]
  fn headers_have_an_independent_byte_bound() {
    let (path, server) = peer(|stream| {
      let _ = stream.write_all(
        format!(
          "HTTP/1.1 200 OK\r\nX-Padding: {}",
          "x".repeat(MAX_HEADER_BYTES)
        )
        .as_bytes(),
      );
    });
    assert_eq!(
      request(
        &path,
        "GET",
        "/v1/health",
        b"",
        16 * 1024 * 1024,
        Duration::from_secs(1)
      )
      .unwrap_err()
      .kind(),
      io::ErrorKind::InvalidData
    );
    server.join().unwrap();
  }

  #[test]
  fn trickled_headers_and_body_share_one_deadline() {
    for body in [false, true] {
      let (path, server) = peer(move |stream| {
        if body {
          stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n")
            .unwrap();
        }
        for _ in 0..100 {
          if stream.write_all(b"x").is_err() {
            break;
          }
          thread::sleep(Duration::from_millis(10));
        }
      });
      let start = Instant::now();
      let error = request(
        &path,
        "GET",
        "/v1/health",
        b"",
        100,
        Duration::from_millis(60),
      )
      .unwrap_err();
      assert!(matches!(
        error.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
      ));
      assert!(start.elapsed() < Duration::from_millis(500));
      server.join().unwrap();
    }
  }
}
