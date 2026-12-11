//! Immutable CPU storage suitable for passing between trusted Linux processes.
use std::fs::File;
use std::io::{self, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::ptr::NonNull;

pub use crate::contract::REQUIRED_SEALS;

/// Owns an immutable, sealed memfd and its read-only mapping. Empty mappings are rejected.
/// Borrowed views cannot outlive this owner; duplicating the descriptor preserves the backing store.
#[derive(Debug)]
pub struct SharedMapping {
  file: File,
  ptr: NonNull<libc::c_void>,
  len: usize,
}
// SAFETY: all mutation and resizing are sealed before mapping; only immutable views are exposed.
unsafe impl Send for SharedMapping {}
// SAFETY: shared access cannot mutate either the mapping or its backing file.
unsafe impl Sync for SharedMapping {}
impl SharedMapping {
  pub fn new(bytes: &[u8]) -> io::Result<Self> {
    if bytes.is_empty() {
      return Err(invalid("empty shared buffer"));
    }
    // SAFETY: constant NUL-terminated name, flags valid; returned fd becomes uniquely owned.
    let fd = unsafe {
      libc::memfd_create(
        c"isos-foundation".as_ptr(),
        libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING,
      )
    };
    if fd < 0 {
      return Err(io::Error::last_os_error());
    }
    let mut file = unsafe { File::from_raw_fd(fd) };
    file.write_all(bytes)?;
    // SAFETY: live fd, seals applied before any mapping or export.
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_ADD_SEALS, REQUIRED_SEALS) } < 0 {
      return Err(io::Error::last_os_error());
    }
    Self::from_owned_fd(file.into(), bytes.len())
  }

  /// Takes ownership, validates immutable size and seals, then maps read-only.
  /// Failure closes the descriptor. Callers must enforce their byte quota before invoking this.
  pub fn from_owned_fd(fd: OwnedFd, exact_len: usize) -> io::Result<Self> {
    if exact_len == 0 {
      return Err(invalid("empty shared buffer"));
    }
    let file = File::from(fd);
    // Verify immutability before observing length: a writer must not resize and seal between
    // fstat and seal validation. F_GET_SEALS also rejects ordinary filesystem files.
    let seals = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GET_SEALS) };
    if seals < 0 || seals & REQUIRED_SEALS != REQUIRED_SEALS {
      return Err(invalid("shared buffer is not fully sealed"));
    }
    let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: stat is writable and fd remains live.
    if unsafe { libc::fstat(file.as_raw_fd(), stat.as_mut_ptr()) } < 0 {
      return Err(io::Error::last_os_error());
    }
    let stat = unsafe { stat.assume_init() };
    if stat.st_mode & libc::S_IFMT != libc::S_IFREG
      || stat.st_size < 0
      || stat.st_size as u64 != exact_len as u64
    {
      return Err(invalid("shared buffer type or length mismatch"));
    }
    // SAFETY: validated immutable file length, mapping exposes no mutation.
    let ptr = unsafe {
      libc::mmap(
        std::ptr::null_mut(),
        exact_len,
        libc::PROT_READ,
        libc::MAP_SHARED,
        file.as_raw_fd(),
        0,
      )
    };
    if ptr == libc::MAP_FAILED {
      return Err(io::Error::last_os_error());
    }
    let Some(ptr) = NonNull::new(ptr) else {
      unsafe {
        libc::munmap(ptr, exact_len);
      }
      return Err(invalid("null shared mapping"));
    };
    Ok(Self {
      file,
      ptr,
      len: exact_len,
    })
  }

  pub fn as_bytes(&self) -> &[u8] {
    // SAFETY: mapping remains live for self and cannot change size or contents.
    unsafe { std::slice::from_raw_parts(self.ptr.as_ptr().cast(), self.len) }
  }
  /// Borrowed descriptor; callers must not close it. The underlying data is permanently sealed.
  pub fn descriptor(&self) -> RawFd {
    self.file.as_raw_fd()
  }
  pub fn duplicate_fd(&self) -> io::Result<OwnedFd> {
    self.file.as_fd().try_clone_to_owned()
  }
}
use std::os::fd::AsFd;
impl Drop for SharedMapping {
  fn drop(&mut self) {
    // SAFETY: unique mapping ownership; all borrowed views have ended.
    unsafe {
      libc::munmap(self.ptr.as_ptr(), self.len);
    }
  }
}
fn invalid(message: &str) -> io::Error {
  io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn immutable_and_importable() {
    let map = SharedMapping::new(b"immutable").unwrap();
    assert_eq!(map.as_bytes(), b"immutable");
    assert_eq!(
      unsafe { libc::pwrite(map.descriptor(), b"x".as_ptr().cast(), 1, 0) },
      -1
    );
    assert_eq!(unsafe { libc::ftruncate(map.descriptor(), 1) }, -1);
    let imported = SharedMapping::from_owned_fd(map.duplicate_fd().unwrap(), 9).unwrap();
    drop(map);
    assert_eq!(imported.as_bytes(), b"immutable");
    assert!(SharedMapping::from_owned_fd(imported.duplicate_fd().unwrap(), 8).is_err());
    assert!(SharedMapping::new(b"").is_err());
  }
  #[test]
  fn unsealed_rejected() {
    let fd = unsafe {
      libc::memfd_create(
        c"unsealed".as_ptr(),
        libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING,
      )
    };
    let mut file = unsafe { File::from_raw_fd(fd) };
    file.write_all(b"abc").unwrap();
    assert!(SharedMapping::from_owned_fd(file.into(), 3).is_err());
  }
}
