//! Blocking framed Unix stream codec. Serialize access to each direction; abandon the connection
//! after any framing/I/O error. Caller sets read/write deadlines and enforces route/session policy.
use crate::memory::SharedMapping;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;

pub use crate::contract::{HEADER_LEN, MAX_METADATA, MAX_PAYLOAD};
use crate::contract::{
  FRAME_VERSION, MAGIC, SHM, KIND_HELLO, KIND_DATA, KIND_ACK, KIND_CLOSE, KIND_ERROR,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
  Hello = KIND_HELLO,
  Data = KIND_DATA,
  Ack = KIND_ACK,
  Close = KIND_CLOSE,
  Error = KIND_ERROR,
}
impl TryFrom<u8> for Kind {
  type Error = io::Error;
  fn try_from(value: u8) -> io::Result<Self> {
    match value {
      KIND_HELLO => Ok(Self::Hello),
      KIND_DATA => Ok(Self::Data),
      KIND_ACK => Ok(Self::Ack),
      KIND_CLOSE => Ok(Self::Close),
      KIND_ERROR => Ok(Self::Error),
      _ => Err(invalid("unknown frame kind")),
    }
  }
}
#[derive(Debug)]
pub enum Payload {
  Inline(Vec<u8>),
  Shared(SharedMapping),
}
impl Payload {
  pub fn as_bytes(&self) -> &[u8] {
    match self {
      Self::Inline(bytes) => bytes,
      Self::Shared(mapping) => mapping.as_bytes(),
    }
  }
}
#[derive(Debug)]
pub struct Frame {
  pub kind: Kind,
  pub sequence: u64,
  pub metadata: Vec<u8>,
  pub payload: Payload,
}

pub fn send_frame(stream: &mut UnixStream, frame: &Frame) -> io::Result<()> {
  let timeout = stream.write_timeout()?;
  let deadline = timeout.and_then(|duration| std::time::Instant::now().checked_add(duration));
  let result = send_frame_until(stream, frame, deadline);
  let restored = stream.set_write_timeout(timeout);
  match result {
    Err(error) => Err(error),
    Ok(()) => restored,
  }
}
fn send_frame_until(
  stream: &mut UnixStream,
  frame: &Frame,
  deadline: Option<std::time::Instant>,
) -> io::Result<()> {
  validate_lengths(frame.metadata.len(), frame.payload.as_bytes().len())?;
  std::str::from_utf8(&frame.metadata).map_err(|_| invalid("metadata is not UTF8"))?;
  let flags = if matches!(frame.payload, Payload::Shared(_)) {
    SHM
  } else {
    0
  };
  let mut header = [0u8; HEADER_LEN];
  header[..4].copy_from_slice(MAGIC);
  header[4] = FRAME_VERSION;
  header[5] = frame.kind as u8;
  header[6..8].copy_from_slice(&flags.to_be_bytes());
  header[8..12].copy_from_slice(&(frame.metadata.len() as u32).to_be_bytes());
  header[12..16].copy_from_slice(&(frame.payload.as_bytes().len() as u32).to_be_bytes());
  header[16..24].copy_from_slice(&frame.sequence.to_be_bytes());
  let fd = match &frame.payload {
    Payload::Shared(mapping) => Some(mapping.descriptor()),
    _ => None,
  };
  // Rights accompany only the first byte, making their frame association unambiguous.
  let sent = send_header_until(stream, &header, fd, deadline)?;
  write_all_until(stream, &header[sent..], deadline)?;
  write_all_until(stream, &frame.metadata, deadline)?;
  if let Payload::Inline(bytes) = &frame.payload {
    write_all_until(stream, bytes, deadline)?;
  }
  Ok(())
}

/// None denotes clean EOF before the first frame byte; EOF inside a frame is an error.
pub fn receive_frame(stream: &mut UnixStream) -> io::Result<Option<Frame>> {
  receive_frame_with_limit(stream, MAX_PAYLOAD)
}

/// Applies an owner-specific payload budget before allocation or mapping.
pub fn receive_frame_with_limit(
  stream: &mut UnixStream,
  max_payload: usize,
) -> io::Result<Option<Frame>> {
  let timeout = stream.read_timeout()?;
  let deadline = timeout.and_then(|duration| std::time::Instant::now().checked_add(duration));
  let result = receive_frame_until(stream, max_payload, deadline);
  let restored = stream.set_read_timeout(timeout);
  match result {
    Err(error) => Err(error),
    Ok(frame) => {
      restored?;
      Ok(frame)
    }
  }
}
fn receive_frame_until(
  stream: &mut UnixStream,
  max_payload: usize,
  deadline: Option<std::time::Instant>,
) -> io::Result<Option<Frame>> {
  let mut header = [0u8; HEADER_LEN];
  let Some((first, descriptors)) = receive_first(stream, deadline)? else {
    return Ok(None);
  };
  header[0] = first;
  read_exact_plain(stream, &mut header[1..], deadline)?;
  if &header[..4] != MAGIC || header[4] != FRAME_VERSION {
    return Err(invalid("unsupported bridge header"));
  }
  let kind = Kind::try_from(header[5])?;
  let flags = u16::from_be_bytes(header[6..8].try_into().unwrap());
  if flags & !SHM != 0 {
    return Err(invalid("unknown frame flags"));
  }
  let metadata_len = u32::from_be_bytes(header[8..12].try_into().unwrap()) as usize;
  let payload_len = u32::from_be_bytes(header[12..16].try_into().unwrap()) as usize;
  validate_lengths(metadata_len, payload_len)?;
  if payload_len > max_payload {
    return Err(invalid("frame exceeds owner byte budget"));
  }
  let shared = flags & SHM != 0;
  if descriptors.len() != usize::from(shared) {
    return Err(invalid("unexpected descriptor count"));
  }
  let sequence = u64::from_be_bytes(header[16..24].try_into().unwrap());
  let mut metadata = vec![0; metadata_len];
  read_exact_plain(stream, &mut metadata, deadline)?;
  std::str::from_utf8(&metadata).map_err(|_| invalid("metadata is not UTF8"))?;
  let payload = if shared {
    Payload::Shared(SharedMapping::from_owned_fd(
      descriptors.into_iter().next().unwrap(),
      payload_len,
    )?)
  } else {
    let mut bytes = vec![0; payload_len];
    read_exact_plain(stream, &mut bytes, deadline)?;
    Payload::Inline(bytes)
  };
  Ok(Some(Frame {
    kind,
    sequence,
    metadata,
    payload,
  }))
}

/// Linux authenticated peer UID; this is an identity input, not authorization by itself.
pub fn peer_uid(stream: &UnixStream) -> io::Result<u32> {
  let mut credentials = std::mem::MaybeUninit::<libc::ucred>::uninit();
  let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
  // SAFETY: live socket and correctly sized writable credentials/length.
  if unsafe {
    libc::getsockopt(
      stream.as_raw_fd(),
      libc::SOL_SOCKET,
      libc::SO_PEERCRED,
      credentials.as_mut_ptr().cast(),
      &mut len,
    )
  } < 0
  {
    return Err(io::Error::last_os_error());
  }
  if len as usize != std::mem::size_of::<libc::ucred>() {
    return Err(invalid("invalid peer credentials"));
  }
  Ok(unsafe { credentials.assume_init() }.uid)
}
fn validate_lengths(metadata: usize, payload: usize) -> io::Result<()> {
  if metadata > MAX_METADATA || payload > MAX_PAYLOAD {
    Err(invalid("frame exceeds byte limits"))
  } else {
    Ok(())
  }
}
fn invalid(message: &str) -> io::Error {
  io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
fn send_first(stream: &UnixStream, byte: u8, fd: Option<RawFd>) -> io::Result<()> {
  send_header(stream, &[byte], fd).map(|_| ())
}
#[cfg(test)]
fn send_header(stream: &UnixStream, header: &[u8], fd: Option<RawFd>) -> io::Result<usize> {
  send_header_until(stream, header, fd, None)
}
fn set_write_remaining(
  stream: &UnixStream,
  deadline: Option<std::time::Instant>,
) -> io::Result<()> {
  if let Some(deadline) = deadline {
    let remaining = deadline
      .checked_duration_since(std::time::Instant::now())
      .filter(|remaining| !remaining.is_zero())
      .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "frame write deadline expired"))?;
    stream.set_write_timeout(Some(remaining))?;
  }
  Ok(())
}
fn write_all_until(
  stream: &mut UnixStream,
  mut bytes: &[u8],
  deadline: Option<std::time::Instant>,
) -> io::Result<()> {
  while !bytes.is_empty() {
    set_write_remaining(stream, deadline)?;
    let count = unsafe {
      libc::send(
        stream.as_raw_fd(),
        bytes.as_ptr().cast(),
        bytes.len(),
        libc::MSG_NOSIGNAL
          | if deadline.is_some() {
            libc::MSG_DONTWAIT
          } else {
            0
          },
      )
    };
    let written = if count < 0 {
      Err(io::Error::last_os_error())
    } else {
      Ok(count as usize)
    };
    match written {
      Ok(0) => {
        return Err(io::Error::new(
          io::ErrorKind::WriteZero,
          "frame write returned zero",
        ))
      }
      Ok(count) => bytes = &bytes[count..],
      Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
      Err(error) if error.kind() == io::ErrorKind::WouldBlock && deadline.is_some() => {
        wait_writable(stream, deadline.unwrap())?;
        continue;
      }
      Err(error) => return Err(error),
    }
  }
  Ok(())
}
fn wait_writable(stream: &UnixStream, deadline: std::time::Instant) -> io::Result<()> {
  loop {
    let remaining = deadline
      .checked_duration_since(std::time::Instant::now())
      .filter(|remaining| !remaining.is_zero())
      .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "frame write deadline expired"))?;
    let millis = remaining
      .as_millis()
      .saturating_add(1)
      .min(i32::MAX as u128) as i32;
    let mut fd = libc::pollfd {
      fd: stream.as_raw_fd(),
      events: libc::POLLOUT,
      revents: 0,
    };
    let ready = unsafe { libc::poll(&mut fd, 1, millis) };
    if ready > 0 {
      return Ok(());
    }
    if ready < 0 {
      let error = io::Error::last_os_error();
      if error.kind() != io::ErrorKind::Interrupted {
        return Err(error);
      }
    }
  }
}
fn send_header_until(
  stream: &UnixStream,
  header: &[u8],
  fd: Option<RawFd>,
  deadline: Option<std::time::Instant>,
) -> io::Result<usize> {
  let mut iov = libc::iovec {
    iov_base: header.as_ptr().cast_mut().cast(),
    iov_len: header.len(),
  };
  // usize storage ensures cmsghdr alignment.
  let mut control = [0usize; 8];
  let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
  msg.msg_iov = &mut iov;
  msg.msg_iovlen = 1;
  if let Some(fd) = fd {
    msg.msg_control = control.as_mut_ptr().cast();
    msg.msg_controllen = unsafe { libc::CMSG_SPACE(std::mem::size_of::<RawFd>() as u32) } as usize;
    unsafe {
      let cmsg = libc::CMSG_FIRSTHDR(&msg);
      (*cmsg).cmsg_level = libc::SOL_SOCKET;
      (*cmsg).cmsg_type = libc::SCM_RIGHTS;
      (*cmsg).cmsg_len = libc::CMSG_LEN(std::mem::size_of::<RawFd>() as u32) as usize;
      std::ptr::write_unaligned(libc::CMSG_DATA(cmsg).cast::<RawFd>(), fd);
    }
  }
  loop {
    set_write_remaining(stream, deadline)?;
    // SAFETY: iovec and optional ancillary storage remain live through sendmsg.
    let sent = unsafe {
      libc::sendmsg(
        stream.as_raw_fd(),
        &msg,
        libc::MSG_NOSIGNAL
          | if deadline.is_some() {
            libc::MSG_DONTWAIT
          } else {
            0
          },
      )
    };
    if sent > 0 {
      return Ok(sent as usize);
    }
    if sent < 0 {
      let error = io::Error::last_os_error();
      if error.kind() == io::ErrorKind::Interrupted {
        continue;
      }
      if let (io::ErrorKind::WouldBlock, Some(deadline)) = (error.kind(), deadline) {
        wait_writable(stream, deadline)?;
        continue;
      }
      return Err(error);
    }
    return Err(io::Error::new(
      io::ErrorKind::WriteZero,
      "frame header write returned zero",
    ));
  }
}
fn receive_first(
  stream: &UnixStream,
  deadline: Option<std::time::Instant>,
) -> io::Result<Option<(u8, Vec<OwnedFd>)>> {
  let mut byte = [0u8; 1];
  let (count, descriptors) = receive_chunk(stream, &mut byte, deadline)?;
  Ok(if count == 0 {
    None
  } else {
    Some((byte[0], descriptors))
  })
}

fn read_exact_plain(
  stream: &UnixStream,
  mut bytes: &mut [u8],
  deadline: Option<std::time::Instant>,
) -> io::Result<()> {
  while !bytes.is_empty() {
    let (count, descriptors) = receive_chunk(stream, bytes, deadline)?;
    if !descriptors.is_empty() {
      return Err(invalid("descriptors must accompany first header byte"));
    }
    if count == 0 {
      return Err(io::Error::new(
        io::ErrorKind::UnexpectedEof,
        "incomplete frame",
      ));
    }
    bytes = &mut bytes[count..];
  }
  Ok(())
}

fn receive_chunk(
  stream: &UnixStream,
  bytes: &mut [u8],
  deadline: Option<std::time::Instant>,
) -> io::Result<(usize, Vec<OwnedFd>)> {
  // Linux SCM_MAX_FD is 253. Collect every delivered fd even on malformed frames/truncation.
  let mut control = [0usize; 256];
  loop {
    let mut iov = libc::iovec {
      iov_base: bytes.as_mut_ptr().cast(),
      iov_len: bytes.len(),
    };
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = control.as_mut_ptr().cast();
    msg.msg_controllen = std::mem::size_of_val(&control);
    if let Some(deadline) = deadline {
      let remaining = deadline
        .checked_duration_since(std::time::Instant::now())
        .filter(|remaining| !remaining.is_zero())
        .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "frame deadline expired"))?;
      stream.set_read_timeout(Some(remaining))?;
    }
    let count = unsafe { libc::recvmsg(stream.as_raw_fd(), &mut msg, libc::MSG_CMSG_CLOEXEC) };
    if count < 0 {
      let error = io::Error::last_os_error();
      if error.kind() == io::ErrorKind::Interrupted {
        continue;
      }
      return Err(error);
    }
    let mut descriptors = Vec::new();
    let mut unknown = false;
    // SAFETY: kernel filled msg_control within its supplied size; CMSG helpers enforce bounds.
    unsafe {
      let mut cmsg = libc::CMSG_FIRSTHDR(&msg);
      while !cmsg.is_null() {
        let base = libc::CMSG_LEN(0) as usize;
        if (*cmsg).cmsg_len < base {
          unknown = true;
          break;
        }
        if (*cmsg).cmsg_level == libc::SOL_SOCKET && (*cmsg).cmsg_type == libc::SCM_RIGHTS {
          let bytes = (*cmsg).cmsg_len - base;
          if !bytes.is_multiple_of(std::mem::size_of::<RawFd>()) {
            unknown = true;
          }
          for index in 0..bytes / std::mem::size_of::<RawFd>() {
            let fd = std::ptr::read_unaligned(libc::CMSG_DATA(cmsg).cast::<RawFd>().add(index));
            descriptors.push(OwnedFd::from_raw_fd(fd));
          }
        } else {
          unknown = true;
        }
        cmsg = libc::CMSG_NXTHDR(&msg, cmsg);
      }
    }
    if unknown || msg.msg_flags & (libc::MSG_CTRUNC | libc::MSG_TRUNC) != 0 {
      return Err(invalid("invalid ancillary data"));
    }
    return Ok((count as usize, descriptors));
  }
}

/// Connects a pathname Unix socket within a monotonic deadline and returns a blocking stream.
/// A full Linux AF_UNIX listen backlog is rejected immediately with EAGAIN; no bytes are sent.
/// Read/write timeouts remain unset for the caller to configure independently.
pub fn connect_bounded(
  path: &std::path::Path,
  timeout: std::time::Duration,
) -> io::Result<UnixStream> {
  use std::os::unix::ffi::OsStrExt;
  if timeout.is_zero() {
    return Err(io::Error::new(
      io::ErrorKind::InvalidInput,
      "zero connection timeout",
    ));
  }
  let deadline = std::time::Instant::now()
    .checked_add(timeout)
    .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "connection timeout overflow"))?;
  let mut address: libc::sockaddr_un = unsafe { std::mem::zeroed() };
  address.sun_family = libc::AF_UNIX as libc::sa_family_t;
  let name = path.as_os_str().as_bytes();
  if name.is_empty() || name.len() >= address.sun_path.len() || name.contains(&0) {
    return Err(io::Error::new(
      io::ErrorKind::InvalidInput,
      "invalid Unix socket path",
    ));
  }
  for (target, source) in address.sun_path.iter_mut().zip(name) {
    *target = *source as libc::c_char;
  }
  // SAFETY: fresh socket is uniquely owned; nonblocking connect cannot wait on a full backlog.
  let raw = unsafe {
    libc::socket(
      libc::AF_UNIX,
      libc::SOCK_STREAM | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK,
      0,
    )
  };
  if raw < 0 {
    return Err(io::Error::last_os_error());
  }
  let fd = unsafe { OwnedFd::from_raw_fd(raw) };
  let length =
    (std::mem::offset_of!(libc::sockaddr_un, sun_path) + name.len() + 1) as libc::socklen_t;
  let result = unsafe {
    libc::connect(
      fd.as_raw_fd(),
      (&address as *const libc::sockaddr_un).cast(),
      length,
    )
  };
  if result < 0 {
    let error = io::Error::last_os_error();
    // Linux AF_UNIX reports EAGAIN for a full backlog. Reject immediately; no bytes were sent.
    if error.raw_os_error() != Some(libc::EINPROGRESS) {
      return Err(error);
    }
    loop {
      let remaining = deadline
        .checked_duration_since(std::time::Instant::now())
        .filter(|remaining| !remaining.is_zero())
        .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "connection deadline expired"))?;
      let millis = remaining
        .as_millis()
        .saturating_add(1)
        .min(i32::MAX as u128) as i32;
      let mut poll = libc::pollfd {
        fd: fd.as_raw_fd(),
        events: libc::POLLOUT,
        revents: 0,
      };
      let ready = unsafe { libc::poll(&mut poll, 1, millis) };
      if ready < 0 {
        let error = io::Error::last_os_error();
        if error.kind() == io::ErrorKind::Interrupted {
          continue;
        }
        return Err(error);
      }
      if ready == 0 {
        continue;
      }
      let mut error = 0i32;
      let mut len = std::mem::size_of::<i32>() as libc::socklen_t;
      if unsafe {
        libc::getsockopt(
          fd.as_raw_fd(),
          libc::SOL_SOCKET,
          libc::SO_ERROR,
          (&mut error as *mut i32).cast(),
          &mut len,
        )
      } < 0
      {
        return Err(io::Error::last_os_error());
      }
      if error != 0 {
        return Err(io::Error::from_raw_os_error(error));
      }
      break;
    }
  }
  let stream = UnixStream::from(fd);
  stream.set_nonblocking(false)?;
  Ok(stream)
}

/// Single-owner synchronous client session. Any request failure permanently fences the session;
/// callers may reconnect for future work but must not replay an uncertain operation automatically.
pub struct Channel {
  stream: UnixStream,
  next_sequence: u64,
  reply_limit: usize,
  hello_metadata: Vec<u8>,
  closed: bool,
}
impl Channel {
  pub fn connect(
    path: impl AsRef<std::path::Path>,
    hello_metadata: &[u8],
    reply_limit: usize,
    timeout: std::time::Duration,
  ) -> io::Result<Self> {
    let stream = connect_bounded(path.as_ref(), timeout)?;
    if peer_uid(&stream)? != unsafe { libc::geteuid() } {
      return Err(io::Error::new(
        io::ErrorKind::PermissionDenied,
        "bridge peer UID differs",
      ));
    }
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    let mut channel = Self {
      stream,
      next_sequence: 1,
      reply_limit,
      hello_metadata: Vec::new(),
      closed: false,
    };
    let hello = Frame {
      kind: Kind::Hello,
      sequence: 0,
      metadata: hello_metadata.to_vec(),
      payload: Payload::Inline(Vec::new()),
    };
    match channel.exchange(&hello) {
      Ok(reply) => {
        if !reply.payload.as_bytes().is_empty() {
          channel.fence();
          return Err(invalid("HELLO acknowledgement must have an empty payload"));
        }
        channel.hello_metadata = reply.metadata;
      }
      Err(error) => {
        channel.fence();
        return Err(error);
      }
    }
    Ok(channel)
  }

  /// Successful HELLO reply metadata for the owner to validate peer identity/capabilities.
  pub fn hello_metadata(&self) -> &[u8] {
    &self.hello_metadata
  }

  /// A clone for cancellation via shutdown; never use it for competing reads or writes.
  pub fn control(&self) -> io::Result<UnixStream> {
    self.stream.try_clone()
  }

  pub fn request(
    &mut self,
    metadata: &[u8],
    payload: &[u8],
    shm_threshold: Option<usize>,
  ) -> io::Result<Frame> {
    if self.closed {
      return Err(io::Error::new(
        io::ErrorKind::NotConnected,
        "bridge session is closed",
      ));
    }
    let result = (|| {
      validate_lengths(metadata.len(), payload.len())?;
      let sequence = self.next_sequence;
      self.next_sequence = self
        .next_sequence
        .checked_add(1)
        .ok_or_else(|| invalid("sequence exhausted"))?;
      let payload = if !payload.is_empty()
        && shm_threshold.is_some_and(|threshold| payload.len() >= threshold)
      {
        Payload::Shared(SharedMapping::new(payload)?)
      } else {
        Payload::Inline(payload.to_vec())
      };
      self.exchange(&Frame {
        kind: Kind::Data,
        sequence,
        metadata: metadata.to_vec(),
        payload,
      })
    })();
    if result.is_err() {
      self.fence();
    }
    result
  }

  fn exchange(&mut self, frame: &Frame) -> io::Result<Frame> {
    send_frame(&mut self.stream, frame)?;
    let reply = receive_frame_with_limit(&mut self.stream, self.reply_limit)?
      .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "bridge closed before reply"))?;
    if reply.sequence != frame.sequence || !matches!(reply.kind, Kind::Ack | Kind::Error) {
      return Err(invalid("uncorrelated bridge reply"));
    }
    if reply.kind == Kind::Error {
      return Err(invalid("bridge peer rejected request"));
    }
    Ok(reply)
  }
  fn fence(&mut self) {
    self.closed = true;
    let _ = self.stream.shutdown(std::net::Shutdown::Both);
  }
}
impl Drop for Channel {
  fn drop(&mut self) {
    self.fence();
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::net::Shutdown;
  use std::io::{Read, Write};
  fn inline(sequence: u64) -> Frame {
    Frame {
      kind: Kind::Data,
      sequence,
      metadata: b"{}".to_vec(),
      payload: Payload::Inline(b"sample".to_vec()),
    }
  }
  #[test]
  fn repeated_mixed_frames_and_clean_eof() {
    let (mut sender, mut receiver) = UnixStream::pair().unwrap();
    let thread = std::thread::spawn(move || {
      for sequence in 0..100 {
        let mut frame = inline(sequence);
        if sequence % 2 == 0 {
          frame.payload = Payload::Shared(SharedMapping::new(b"sample").unwrap());
        }
        send_frame(&mut sender, &frame).unwrap();
      }
    });
    assert_eq!(peer_uid(&receiver).unwrap(), unsafe { libc::getuid() });
    for sequence in 0..100 {
      let frame = receive_frame(&mut receiver).unwrap().unwrap();
      assert_eq!(frame.sequence, sequence);
      assert_eq!(frame.payload.as_bytes(), b"sample");
    }
    assert!(receive_frame(&mut receiver).unwrap().is_none());
    thread.join().unwrap();
  }
  #[test]
  fn fragmented_header_and_payload() {
    let (mut sender, mut receiver) = UnixStream::pair().unwrap();
    let thread = std::thread::spawn(move || {
      let (mut encoder, mut encoded) = UnixStream::pair().unwrap();
      send_frame(&mut encoder, &inline(9)).unwrap();
      encoder.shutdown(Shutdown::Write).unwrap();
      let mut bytes = Vec::new();
      encoded.read_to_end(&mut bytes).unwrap();
      for byte in bytes {
        sender.write_all(&[byte]).unwrap();
      }
    });
    assert_eq!(receive_frame(&mut receiver).unwrap().unwrap().sequence, 9);
    thread.join().unwrap();
  }
  #[test]
  fn truncated_and_invalid_headers_rejected() {
    for bytes in [vec![b'A'], vec![0; HEADER_LEN]] {
      let (mut sender, mut receiver) = UnixStream::pair().unwrap();
      sender.write_all(&bytes).unwrap();
      sender.shutdown(Shutdown::Write).unwrap();
      assert!(receive_frame(&mut receiver).is_err());
    }
    let (mut sender, mut receiver) = UnixStream::pair().unwrap();
    let mut header = [0; HEADER_LEN];
    header[..4].copy_from_slice(MAGIC);
    header[4] = FRAME_VERSION;
    header[5] = 2;
    header[8..12].copy_from_slice(&((MAX_METADATA + 1) as u32).to_be_bytes());
    sender.write_all(&header).unwrap();
    assert!(receive_frame(&mut receiver).is_err());
  }
  #[test]
  fn unexpected_or_missing_rights_rejected() {
    for shared in [false, true] {
      let (mut sender, mut receiver) = UnixStream::pair().unwrap();
      let mapping = SharedMapping::new(b"sample").unwrap();
      let mut header = [0; HEADER_LEN];
      header[..4].copy_from_slice(MAGIC);
      header[4] = FRAME_VERSION;
      header[5] = 2;
      header[6..8].copy_from_slice(&u16::from(shared).to_be_bytes());
      send_first(
        &sender,
        header[0],
        if shared {
          None
        } else {
          Some(mapping.descriptor())
        },
      )
      .unwrap();
      sender.write_all(&header[1..]).unwrap();
      assert!(receive_frame(&mut receiver).is_err());
    }
  }
  #[test]
  fn lengths_utf8_and_shared_size_rejected() {
    let (mut sender, mut receiver) = UnixStream::pair().unwrap();
    let mut frame = inline(0);
    frame.metadata = vec![0xff];
    assert!(send_frame(&mut sender, &frame).is_err());
    let mapping = SharedMapping::new(b"sample").unwrap();
    let mut header = [0; HEADER_LEN];
    header[..4].copy_from_slice(MAGIC);
    header[4] = FRAME_VERSION;
    header[5] = 2;
    header[6..8].copy_from_slice(&SHM.to_be_bytes());
    header[12..16].copy_from_slice(&7u32.to_be_bytes());
    send_first(&sender, header[0], Some(mapping.descriptor())).unwrap();
    sender.write_all(&header[1..]).unwrap();
    assert!(receive_frame(&mut receiver).is_err());
  }
  #[test]
  fn owner_budget_and_late_descriptors_rejected() {
    let (mut sender, mut receiver) = UnixStream::pair().unwrap();
    send_frame(&mut sender, &inline(0)).unwrap();
    assert!(receive_frame_with_limit(&mut receiver, 5).is_err());
    let (mut sender, mut receiver) = UnixStream::pair().unwrap();
    let mapping = SharedMapping::new(b"sample").unwrap();
    sender.write_all(b"A").unwrap();
    send_first(&sender, b'I', Some(mapping.descriptor())).unwrap();
    sender.shutdown(Shutdown::Write).unwrap();
    assert!(receive_frame(&mut receiver).is_err());
  }

  #[test]
  fn imported_descriptor_has_close_on_exec() {
    let (mut sender, mut receiver) = UnixStream::pair().unwrap();
    let frame = Frame {
      kind: Kind::Data,
      sequence: 0,
      metadata: vec![],
      payload: Payload::Shared(SharedMapping::new(b"sample").unwrap()),
    };
    send_frame(&mut sender, &frame).unwrap();
    let received = receive_frame(&mut receiver).unwrap().unwrap();
    let Payload::Shared(mapping) = received.payload else {
      panic!("expected shared");
    };
    assert_ne!(
      unsafe { libc::fcntl(mapping.descriptor(), libc::F_GETFD) } & libc::FD_CLOEXEC,
      0
    );
  }
  #[test]
  fn multiple_descriptors_rejected() {
    let (mut sender, mut receiver) = UnixStream::pair().unwrap();
    let mapping = SharedMapping::new(b"sample").unwrap();
    let mut header = [0u8; HEADER_LEN];
    header[..4].copy_from_slice(MAGIC);
    header[4] = FRAME_VERSION;
    header[5] = 2;
    header[6..8].copy_from_slice(&SHM.to_be_bytes());
    header[12..16].copy_from_slice(&6u32.to_be_bytes());
    let mut control = [0usize; 8];
    let mut iov = libc::iovec {
      iov_base: header.as_mut_ptr().cast(),
      iov_len: 1,
    };
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = control.as_mut_ptr().cast();
    msg.msg_controllen =
      unsafe { libc::CMSG_SPACE((2 * std::mem::size_of::<RawFd>()) as u32) } as usize;
    unsafe {
      let cmsg = libc::CMSG_FIRSTHDR(&msg);
      (*cmsg).cmsg_level = libc::SOL_SOCKET;
      (*cmsg).cmsg_type = libc::SCM_RIGHTS;
      (*cmsg).cmsg_len = libc::CMSG_LEN((2 * std::mem::size_of::<RawFd>()) as u32) as usize;
      let data = libc::CMSG_DATA(cmsg).cast::<RawFd>();
      std::ptr::write_unaligned(data, mapping.descriptor());
      std::ptr::write_unaligned(data.add(1), mapping.descriptor());
      assert_eq!(
        libc::sendmsg(sender.as_raw_fd(), &msg, libc::MSG_NOSIGNAL),
        1
      );
    }
    sender.write_all(&header[1..]).unwrap();
    assert!(receive_frame(&mut receiver).is_err());
  }
  fn channel_server(wrong_sequence: bool) -> (std::path::PathBuf, std::thread::JoinHandle<()>) {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
      "isos-foundation-{}-{}.sock",
      std::process::id(),
      COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    let cleanup = path.clone();
    let thread = std::thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      stream
        .set_read_timeout(Some(std::time::Duration::from_secs(2)))
        .unwrap();
      let mut hello = receive_frame(&mut stream).unwrap().unwrap();
      assert_eq!(hello.kind, Kind::Hello);
      assert_eq!(hello.sequence, 0);
      hello.kind = Kind::Ack;
      send_frame(&mut stream, &hello).unwrap();
      let requests = if wrong_sequence { 1 } else { 2 };
      for expected in 1..=requests {
        let mut frame = receive_frame(&mut stream).unwrap().unwrap();
        assert_eq!(frame.sequence, expected);
        assert_eq!(frame.kind, Kind::Data);
        assert_eq!(matches!(frame.payload, Payload::Shared(_)), expected == 2);
        frame.kind = Kind::Ack;
        if wrong_sequence {
          frame.sequence += 1;
        }
        send_frame(&mut stream, &frame).unwrap();
      }
      assert!(receive_frame(&mut stream).unwrap().is_none());
      std::fs::remove_file(cleanup).unwrap();
    });
    (path, thread)
  }

  #[test]
  fn channel_handshake_inline_and_shared() {
    let (path, server) = channel_server(false);
    let mut channel =
      Channel::connect(path, b"{}", MAX_PAYLOAD, std::time::Duration::from_secs(1)).unwrap();
    assert_eq!(channel.hello_metadata(), b"{}");
    let reply = channel.request(b"{}", b"first", Some(16)).unwrap();
    assert_eq!(reply.payload.as_bytes(), b"first");
    let reply = channel.request(b"{}", b"second", Some(1)).unwrap();
    assert_eq!(reply.payload.as_bytes(), b"second");
    channel.control().unwrap().shutdown(Shutdown::Both).unwrap();
    drop(channel);
    server.join().unwrap();
  }

  #[test]
  fn channel_wrong_sequence_fences_without_retry() {
    let (path, server) = channel_server(true);
    let mut channel =
      Channel::connect(path, b"{}", MAX_PAYLOAD, std::time::Duration::from_secs(1)).unwrap();
    assert!(channel.request(b"{}", b"first", None).is_err());
    assert_eq!(
      channel.request(b"{}", b"second", None).unwrap_err().kind(),
      io::ErrorKind::NotConnected
    );
    server.join().unwrap();
  }

  #[test]
  fn frame_timeout_is_total_and_restored() {
    let (mut sender, mut receiver) = UnixStream::pair().unwrap();
    let timeout = std::time::Duration::from_millis(40);
    receiver.set_read_timeout(Some(timeout)).unwrap();
    let thread = std::thread::spawn(move || {
      for byte in b"AIB1".iter().chain(std::iter::repeat_n(&0u8, 24)) {
        if sender.write_all(&[*byte]).is_err() {
          break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
      }
    });
    let started = std::time::Instant::now();
    assert!(receive_frame(&mut receiver).is_err());
    assert!(started.elapsed() < std::time::Duration::from_millis(150));
    assert_eq!(receiver.read_timeout().unwrap(), Some(timeout));
    drop(receiver);
    thread.join().unwrap();
  }
  #[test]
  fn channel_connect_rejects_full_backlog_without_blocking() {
    let path = std::env::temp_dir().join(format!(
      "isos-foundation-backlog-{}.sock",
      std::process::id()
    ));
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    assert_eq!(unsafe { libc::listen(listener.as_raw_fd(), 1) }, 0);
    let mut clients = Vec::new();
    // Linux permits backlog+1 pending connections; never use a blocking fill operation.
    for _ in 0..2 {
      clients.push(connect_bounded(&path, std::time::Duration::from_millis(40)).unwrap());
    }
    let started = std::time::Instant::now();
    assert!(Channel::connect(
      &path,
      b"{}",
      MAX_PAYLOAD,
      std::time::Duration::from_millis(40)
    )
    .is_err());
    assert!(started.elapsed() < std::time::Duration::from_millis(500));
    drop(clients);
    drop(listener);
    std::fs::remove_file(path).unwrap();
  }

  #[test]
  fn frame_write_timeout_is_total_and_restored() {
    let (mut sender, mut receiver) = UnixStream::pair().unwrap();
    let size = 4096i32;
    assert_eq!(
      unsafe {
        libc::setsockopt(
          sender.as_raw_fd(),
          libc::SOL_SOCKET,
          libc::SO_SNDBUF,
          (&size as *const i32).cast(),
          std::mem::size_of::<i32>() as libc::socklen_t,
        )
      },
      0
    );
    let timeout = std::time::Duration::from_millis(40);
    sender.set_write_timeout(Some(timeout)).unwrap();
    let thread = std::thread::spawn(move || {
      let mut bytes = [0u8; 8192];
      while receiver.read(&mut bytes).unwrap_or(0) > 0 {
        std::thread::sleep(std::time::Duration::from_millis(5));
      }
    });
    let frame = Frame {
      kind: Kind::Data,
      sequence: 0,
      metadata: vec![],
      payload: Payload::Inline(vec![0; 4 * 1024 * 1024]),
    };
    let started = std::time::Instant::now();
    assert!(send_frame(&mut sender, &frame).is_err());
    assert!(started.elapsed() < std::time::Duration::from_millis(500));
    assert_eq!(sender.write_timeout().unwrap(), Some(timeout));
    drop(sender);
    thread.join().unwrap();
  }
  #[test]
  fn shared_frame_golden_corpus() {
    for (source, expected) in [
      (
        include_str!("../../../contract/foundation/transport/fixtures/frame_valid.json"),
        true,
      ),
      (
        include_str!("../../../contract/foundation/transport/fixtures/frame_invalid.json"),
        false,
      ),
    ] {
      let cases: serde_json::Value = serde_json::from_str(source).unwrap();
      for case in cases.as_array().unwrap() {
        let hex = case["wire_hex"].as_str().unwrap();
        let bytes: Vec<u8> = (0..hex.len())
          .step_by(2)
          .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
          .collect();
        let (mut sender, mut receiver) = UnixStream::pair().unwrap();
        sender.write_all(&bytes).unwrap();
        sender.shutdown(Shutdown::Write).unwrap();
        assert_eq!(
          receive_frame(&mut receiver).is_ok(),
          expected,
          "{}",
          case["id"]
        );
      }
    }
  }
  #[test]
  fn channel_rejects_nonempty_hello_acknowledgement() {
    let path = std::env::temp_dir().join(format!(
      "isos-foundation-hello-payload-{}.sock",
      std::process::id()
    ));
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    let peer = std::thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      let mut frame = receive_frame(&mut stream).unwrap().unwrap();
      frame.kind = Kind::Ack;
      frame.payload = Payload::Inline(vec![1]);
      send_frame(&mut stream, &frame).unwrap();
      assert!(receive_frame(&mut stream).unwrap().is_none());
    });
    assert!(
      Channel::connect(&path, b"{}", MAX_PAYLOAD, std::time::Duration::from_secs(1)).is_err()
    );
    peer.join().unwrap();
    std::fs::remove_file(path).unwrap();
  }
}
