//! Qualified Linux single-process borrower host. Fork/clone and fd transfer are denied;
//! every mapping holder therefore exits with the supervised direct child. General package
//! workers are not qualified by this host and must use copies.
use super::*;
use std::process::{Command, ExitStatus};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub struct IsolatedJob {
  receiver: mpsc::Receiver<Result<ExitStatus>>,
  cancel: Cancellation,
}
impl IsolatedJob {
  pub fn wait(&self, timeout: Duration) -> Result<ExitStatus> {
    self
      .receiver
      .recv_timeout(timeout)
      .map_err(|_| PoolError::Timeout)?
  }
  pub fn cancel(&self) {
    self.cancel.cancel();
  }
}
impl Drop for IsolatedJob {
  fn drop(&mut self) {
    self.cancel.cancel();
  }
}

impl PoolBroker {
  /// Runs a dedicated, restricted single-process consumer. EOS_POOL_FD is a sealed,
  /// read-only payload and EOS_POOL_BYTES is its exact length. No fd escapes this host.
  /// The guard and task remain charged even if the caller abandons the job.
  #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
  pub fn spawn_isolated(
    &self,
    node: &str,
    pool: &str,
    request: ReadRequest,
    mut command: Command,
    task_timeout: Duration,
  ) -> Result<IsolatedJob> {
    use std::os::fd::FromRawFd;
    use std::os::unix::process::CommandExt;
    use std::sync::atomic::Ordering;
    let grace = {
      let s = self.inner.state.lock().unwrap();
      let n = s.nodes.get(node).ok_or(PoolError::Unauthorized)?;
      if !matches!(n.config.isolation, Isolation::Supervised { .. }) {
        return Err(PoolError::BorrowUnsupported);
      }
      Duration::from_millis(n.config.release_grace_ms)
    };
    let cancel = Cancellation::default();
    let task = self.begin_task(node, task_timeout)?;
    let sample = self.borrow(node, pool, request, &cancel)?;
    let mapping = match sample.block.bytes.as_ref() {
      super::broker::Storage::Shared(m) => m,
      _ => return Err(PoolError::BorrowUnsupported),
    };
    // SAFETY: duplicate is uniquely owned and closed in the parent after spawn.
    let fd = unsafe { libc::fcntl(mapping.descriptor(), libc::F_DUPFD_CLOEXEC, 3) };
    if fd < 0 {
      return Err(PoolError::Io);
    }
    let inherited = unsafe { std::fs::File::from_raw_fd(fd) };
    command
      .env("EOS_POOL_FD", fd.to_string())
      .env("EOS_POOL_BYTES", sample.as_bytes().len().to_string());
    let mut filter = process_filter();
    // This qualified host has a fixed single-process profile. Payload mappings and
    // interpreter/runtime space have distinct finite allowances; no package chooses them.
    let address_space = sample
      .as_bytes()
      .len()
      .checked_add(64 * 1024 * 1024)
      .ok_or(PoolError::ResourceExhausted)? as libc::rlim_t;
    let cpu_seconds = task_timeout.as_secs().saturating_add(2) as libc::rlim_t;
    // SAFETY: pre_exec performs only async-signal-safe syscalls over prepared data.
    unsafe {
      command.pre_exec(move || {
        if libc::fcntl(fd, libc::F_SETFD, 0) < 0 {
          return Err(std::io::Error::last_os_error());
        }
        for (resource, limit) in [
          (libc::RLIMIT_AS, address_space),
          (libc::RLIMIT_CPU, cpu_seconds),
          (libc::RLIMIT_NOFILE, 64),
        ] {
          let value = libc::rlimit {
            rlim_cur: limit,
            rlim_max: limit,
          };
          if libc::setrlimit(resource, &value) != 0 {
            return Err(std::io::Error::last_os_error());
          }
        }
        restrict_process(&mut filter)?;
        Ok(())
      });
    }
    command
      .stdin(std::process::Stdio::null())
      .stdout(std::process::Stdio::null())
      .stderr(std::process::Stdio::null());
    let child = command.spawn().map_err(|_| PoolError::Io)?;
    drop(inherited);
    let (sender, receiver) = mpsc::sync_channel(1);
    let monitor_cancel = cancel.clone();
    let deadline = Instant::now() + task_timeout;
    // The host task is counted against node.max_tasks before a supervisor lane is created.
    // A failed monitor spawn kills the child; unproven exit keeps its mapping charged.
    let payload = std::sync::Arc::new(std::sync::Mutex::new(Some((child, sample, task))));
    let thread_payload = payload.clone();
    if std::thread::Builder::new()
      .name("eos-pool-worker".into())
      .stack_size(128 * 1024)
      .spawn(move || {
        let (mut child, sample, task) = thread_payload.lock().unwrap().take().unwrap();
        let mut cancelling = None;
        loop {
          match child.try_wait() {
            Ok(Some(status)) => {
              let result = if cancelling.is_some() {
                Err(PoolError::Cancelled)
              } else {
                task.accept_result().map(|()| status)
              };
              // Actual child exit is the proof required to drop the guard and reclaim mapping.
              drop(sample);
              drop(task);
              let _ = sender.send(result);
              break;
            }
            Ok(None) => {}
            Err(_) => {
              // No exit proof: retain both child and guard, continue bounded polling.
              if cancelling.is_none() {
                cancelling = Some(Instant::now());
              }
            }
          }
          if monitor_cancel.0.load(Ordering::Acquire)
            || sample.is_expired()
            || Instant::now() >= deadline
          {
            cancelling.get_or_insert_with(Instant::now);
          }
          if cancelling.is_some_and(|at: Instant| at.elapsed() >= grace) {
            let _ = child.kill();
          }
          std::thread::sleep(Duration::from_millis(2));
        }
      })
      .is_err()
    {
      // This path is exceptionally rare. Retain the mapping if exit cannot be proved.
      if let Some((mut child, sample, task)) = payload.lock().unwrap().take() {
        let _ = child.kill();
        if !matches!(child.try_wait(), Ok(Some(_))) {
          std::mem::forget((child, sample, task));
        }
      }
      return Err(PoolError::ResourceExhausted);
    }
    Ok(IsolatedJob { receiver, cancel })
  }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn process_filter() -> Vec<libc::sock_filter> {
  // Filter architecture before syscall numbers to reject alternate ABI bypasses.
  #[cfg(target_arch = "x86_64")]
  const ARCH: u32 = 0xc000003e;
  #[cfg(target_arch = "aarch64")]
  const ARCH: u32 = 0xc00000b7;
  let stmt = |code, k| libc::sock_filter {
    code,
    jt: 0,
    jf: 0,
    k,
  };
  let jump = |k, jt, jf| libc::sock_filter {
    code: 0x15,
    jt,
    jf,
    k,
  };
  let mut filter = vec![
    stmt(0x20, 4),
    jump(ARCH, 1, 0),
    stmt(0x06, libc::SECCOMP_RET_KILL_PROCESS),
    stmt(0x20, 0),
  ];
  let denied = [
    libc::SYS_clone,
    libc::SYS_clone3,
    libc::SYS_fork,
    libc::SYS_vfork,
    libc::SYS_sendmsg,
    libc::SYS_sendmmsg,
    libc::SYS_ptrace,
    libc::SYS_process_vm_writev,
    libc::SYS_kill,
    libc::SYS_tkill,
    libc::SYS_tgkill,
    libc::SYS_pidfd_send_signal,
    // No async syscall bypass or kernel-held zero-copy references may outlive exit.
    libc::SYS_io_uring_setup,
    libc::SYS_io_uring_enter,
    libc::SYS_io_uring_register,
    libc::SYS_sendfile,
    libc::SYS_splice,
    libc::SYS_vmsplice,
    libc::SYS_tee,
    libc::SYS_copy_file_range,
  ];
  // x32 syscall ABI must not bypass the native-number deny list.
  filter.push(libc::sock_filter {
    code: 0x45,
    jt: 0,
    jf: 1,
    k: 0x40000000,
  });
  filter.push(stmt(0x06, libc::SECCOMP_RET_KILL_PROCESS));
  for syscall in denied {
    filter.push(jump(syscall as u32, 0, 1));
    filter.push(stmt(0x06, libc::SECCOMP_RET_ERRNO | libc::EPERM as u32));
  }
  filter.push(stmt(0x06, libc::SECCOMP_RET_ALLOW));
  filter
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
unsafe fn restrict_process(filter: &mut [libc::sock_filter]) -> std::io::Result<()> {
  let program = libc::sock_fprog {
    len: filter.len() as u16,
    filter: filter.as_mut_ptr(),
  };
  if unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) } != 0
    || unsafe { libc::prctl(libc::PR_SET_SECCOMP, libc::SECCOMP_MODE_FILTER, &program) } != 0
  {
    return Err(std::io::Error::last_os_error());
  }
  Ok(())
}
