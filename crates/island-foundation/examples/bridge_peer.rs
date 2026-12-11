//! Test peer: one connection, HELLO/DATA/CLOSE become correlated ACK frames.
#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
  use island_foundation::bridge::{receive_frame, send_frame, Kind};
  use std::io::Write;
  let path = std::env::args_os().nth(1).expect("socket path required");
  let listener = std::os::unix::net::UnixListener::bind(&path)?;
  println!("ready");
  std::io::stdout().flush()?;
  let result = (|| {
    let (mut stream, _) = listener.accept()?;
    stream.set_read_timeout(Some(std::time::Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(std::time::Duration::from_secs(10)))?;
    while let Some(mut frame) = receive_frame(&mut stream)? {
      let close = frame.kind == Kind::Close;
      frame.kind = Kind::Ack;
      send_frame(&mut stream, &frame)?;
      if close {
        break;
      }
    }
    Ok(())
  })();
  std::fs::remove_file(path)?;
  result
}
#[cfg(not(target_os = "linux"))]
fn main() {
  panic!("Linux required");
}
