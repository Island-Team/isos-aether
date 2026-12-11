use super::{PoolError, Result};

/// EOS policy wrapper around the shared immutable CPU allocation mechanism.
pub struct SharedMapping {
  #[cfg(target_os = "linux")]
  inner: island_foundation::memory::SharedMapping,
}
impl SharedMapping {
  pub fn new(bytes: &[u8]) -> Result<Self> {
    if bytes.is_empty() {
      return Err(PoolError::InvalidSample);
    }
    #[cfg(target_os = "linux")]
    {
      island_foundation::memory::SharedMapping::new(bytes)
        .map(|inner| Self { inner })
        .map_err(|_| PoolError::Io)
    }
    #[cfg(not(target_os = "linux"))]
    {
      Err(PoolError::BorrowUnsupported)
    }
  }
  pub fn as_bytes(&self) -> &[u8] {
    #[cfg(target_os = "linux")]
    {
      self.inner.as_bytes()
    }
    #[cfg(not(target_os = "linux"))]
    {
      &[]
    }
  }
  #[cfg(target_os = "linux")]
  pub(crate) fn descriptor(&self) -> std::os::fd::RawFd {
    self.inner.descriptor()
  }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
  use super::*;
  #[test]
  fn committed_mapping_rejects_writes_resize_and_writable_mmap() {
    let map = SharedMapping::new(b"immutable").unwrap();
    assert_eq!(map.as_bytes(), b"immutable");
    let fd = map.descriptor();
    assert_eq!(unsafe { libc::pwrite(fd, b"X".as_ptr().cast(), 1, 0) }, -1);
    assert_eq!(unsafe { libc::ftruncate(fd, 1) }, -1);
    let write = unsafe {
      libc::mmap(
        std::ptr::null_mut(),
        9,
        libc::PROT_READ | libc::PROT_WRITE,
        libc::MAP_SHARED,
        fd,
        0,
      )
    };
    assert_eq!(write, libc::MAP_FAILED);
  }
}
