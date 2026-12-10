//! Temporary packed-vector Unix-stream peer, not an EOS implementation.
use std::io::{Read, Write};
use std::os::fd::FromRawFd;
use std::os::unix::net::UnixStream;

fn main() -> std::io::Result<()> {
  let fd: i32 = std::env::args()
    .nth(1)
    .expect("fd")
    .parse()
    .expect("fd integer");
  // The launcher transfers ownership of exactly this inherited socket.
  let mut socket = unsafe { UnixStream::from_raw_fd(fd) };
  socket.set_read_timeout(Some(std::time::Duration::from_secs(5)))?;
  socket.set_write_timeout(Some(std::time::Duration::from_secs(5)))?;
  loop {
    let mut header = [0; 4];
    socket.read_exact(&mut header)?;
    let length = u32::from_be_bytes(header) as usize;
    assert!(length <= 1 << 20, "oversize frame");
    let mut data = vec![0; length];
    socket.read_exact(&mut data)?;
    if data == b"stop" {
      return Ok(());
    }
    assert!(length >= 56, "short vector");
    for chunk in data[8..56].chunks_exact(8) {
      assert_eq!(f64::from_be_bytes(chunk.try_into().unwrap()), 0.25);
    }
    assert!(data[56..].iter().all(|byte| *byte == b'x'));
    socket.write_all(&8_u32.to_be_bytes())?;
    socket.write_all(&data[..8])?;
  }
}
