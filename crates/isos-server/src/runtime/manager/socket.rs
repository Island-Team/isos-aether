use super::*;

pub(super) const MAX_PENDING_CLIENTS: usize = 16;
const MAX_REQUEST_BYTES: usize = 2_000_000;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(2);

type CompleteRequest = (UnixStream, Vec<u8>);

pub(super) struct RequestIntake {
  ready: std::sync::mpsc::Receiver<CompleteRequest>,
  stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
  task: Option<std::thread::JoinHandle<()>>,
}

impl RequestIntake {
  pub fn start(listener: UnixListener) -> std::io::Result<Self> {
    listener.set_nonblocking(true)?;
    let (send, ready) = std::sync::mpsc::sync_channel(MAX_PENDING_CLIENTS);
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let signal = stop.clone();
    let task = std::thread::Builder::new()
      .name("manager-intake".into())
      .spawn(move || {
        let mut clients = Vec::<PendingClient>::new();
        while !signal.load(Ordering::Relaxed) {
          for _ in 0..MAX_PENDING_CLIENTS {
            match listener.accept() {
              Ok((stream, _)) if clients.len() < MAX_PENDING_CLIENTS => {
                if let Ok(client) = PendingClient::new(stream) {
                  clients.push(client);
                }
              }
              Ok(_) => {}
              Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
              Err(error) => {
                tracing::warn!(
                  event_code = "manager_accept_failed",
                  "API accept: {error:#}"
                );
                break;
              }
            }
          }
          let mut index = 0;
          while index < clients.len() {
            match clients[index].poll() {
              Ok(None) => index += 1,
              Ok(Some(bytes)) => {
                let client = clients.remove(index);
                // Queue capacity is separate from incomplete-client capacity. Refuse
                // excess requests without blocking other clients' intake deadlines.
                let _ = send.try_send((client.stream, bytes));
              }
              Err(_) => {
                clients.remove(index);
              }
            }
          }
          std::thread::sleep(Duration::from_millis(10));
        }
      })?;
    Ok(Self {
      ready,
      stop,
      task: Some(task),
    })
  }

  pub fn next(&self) -> Option<CompleteRequest> {
    self.ready.try_recv().ok()
  }
}

impl Drop for RequestIntake {
  fn drop(&mut self) {
    self.stop.store(true, Ordering::Relaxed);
    if let Some(task) = self.task.take() {
      let _ = task.join();
    }
  }
}

/// Incremental intake keeps partial clients outside serialized manager dispatch.
pub(super) struct PendingClient {
  pub stream: UnixStream,
  bytes: Vec<u8>,
  deadline: Instant,
}

impl PendingClient {
  pub fn new(stream: UnixStream) -> std::io::Result<Self> {
    stream.set_nonblocking(true)?;
    Ok(Self {
      stream,
      bytes: Vec::new(),
      deadline: Instant::now() + REQUEST_TIMEOUT,
    })
  }

  pub fn poll(&mut self) -> std::io::Result<Option<Vec<u8>>> {
    if Instant::now() >= self.deadline {
      return Err(std::io::ErrorKind::TimedOut.into());
    }
    // Limit each client's work per turn, even when it continuously supplies bytes.
    let mut chunk = [0; 8192];
    for _ in 0..8 {
      let count = match self.stream.read(&mut chunk) {
        Ok(0) => return Err(std::io::ErrorKind::UnexpectedEof.into()),
        Ok(count) => count,
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => return Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
        Err(error) => return Err(error),
      };
      let end = chunk[..count].iter().position(|byte| *byte == b'\n');
      self
        .bytes
        .extend_from_slice(&chunk[..end.map_or(count, |index| index + 1)]);
      if self.bytes.len() > MAX_REQUEST_BYTES {
        return Err(std::io::Error::new(
          std::io::ErrorKind::InvalidData,
          "API request exceeds 2 MB",
        ));
      }
      if end.is_some() {
        self.stream.set_nonblocking(false)?;
        return Ok(Some(std::mem::take(&mut self.bytes)));
      }
    }
    Ok(None)
  }
}

fn client_disconnected(error: &anyhow::Error) -> bool {
  fn expected(kind: std::io::ErrorKind) -> bool {
    matches!(
      kind,
      std::io::ErrorKind::BrokenPipe
        | std::io::ErrorKind::ConnectionReset
        | std::io::ErrorKind::ConnectionAborted
    )
  }
  error.chain().any(|cause| {
    cause
      .downcast_ref::<std::io::Error>()
      .is_some_and(|error| expected(error.kind()))
      || cause
        .downcast_ref::<serde_json::Error>()
        .and_then(serde_json::Error::io_error_kind)
        .is_some_and(expected)
  })
}

pub(crate) fn handle_client(
  paths: &config::Paths,
  service_manager: &mut services::ServiceManager,
  owners: &SharedOwners,
  stream: UnixStream,
  line: &[u8],
) -> Result<()> {
  let accepted_at = Instant::now();
  let accept_monotonic_ms = monotonic_millis();
  stream.set_write_timeout(Some(Duration::from_secs(2)))?;
  let request = serde_json::from_slice::<WireRequest>(line)
    .map_err(anyhow::Error::from)
    .and_then(|request| {
      request.validate()?;
      Ok(request.command)
    });
  if let Ok(request) = &request
    && (matches!(request.op(), "deployment_start" | "deployment_restart")
      || request.op() == "deployment_status")
    && std::env::var_os("ISOS_PHASE_TIMING").is_some()
  {
    eprintln!(
      "q03_phase_timing operation={} phase=manager_decode phase_ms={} elapsed_ms={} monotonic_ms={} accept_monotonic_ms={accept_monotonic_ms}",
      request.op(),
      accepted_at.elapsed().as_millis(),
      accepted_at.elapsed().as_millis(),
      monotonic_millis()
    );
  }
  if let Ok(command) = &request
    && matches!(
      command,
      WireCommand::DeploymentStart(_) | WireCommand::DeploymentRestart(_)
    )
  {
    let name = config::deployment_name(command.deployment().map(str::to_owned));
    if let Err(error) = process::validate_deployment_name(&name) {
      return complete_client(paths, service_manager, owners, stream, Err(error));
    }
    let mut startup_manager = match services::ServiceManager::new(paths, &name) {
      Ok(manager) => manager,
      Err(error) => return complete_client(paths, service_manager, owners, stream, Err(error)),
    };
    if let Err(error) = owner_deployment::register_startup(&name) {
      return complete_client(paths, service_manager, owners, stream, Err(error));
    }
    let paths = paths.clone();
    let owners = owners.clone();
    std::thread::spawn(move || {
      if let Err(error) = complete_client(&paths, &mut startup_manager, &owners, stream, request) {
        tracing::warn!(
          event_code = "manager_start_client_failed",
          "startup client: {error:#}"
        );
      }
      owner_deployment::finish_startup(&name);
    });
    return Ok(());
  }
  complete_client(paths, service_manager, owners, stream, request)
}

fn complete_client(
  paths: &config::Paths,
  service_manager: &mut services::ServiceManager,
  owners: &SharedOwners,
  mut stream: UnixStream,
  request: Result<WireCommand>,
) -> Result<()> {
  let failed_deployment = request
    .as_ref()
    .ok()
    .filter(|request| {
      matches!(
        request.op(),
        "deployment_start" | "deployment_restart" | "deployment_stop"
      )
    })
    .map(|request| config::deployment_name(request.deployment().map(str::to_owned)));
  let readonly_status = request
    .as_ref()
    .is_ok_and(|request| request.op() == "deployment_status");
  let clear_error = request
    .as_ref()
    .ok()
    .is_some_and(|request| matches!(request.op(), "deployment_start" | "deployment_restart"));
  let request_correlation = required_correlation_id();
  let outcome = request.and_then(|request| api_call(paths, service_manager, owners, request));
  if let Err(error) = &outcome {
    tracing::warn!(
      event_code = "manager_request_failed",
      "manager request failed: {error:#}"
    );
  }
  if let Some(name) =
    failed_deployment.filter(|name| process::validate_deployment_name(name).is_ok())
  {
    let path = paths.runtime.join(format!("{name}.last-error"));
    match &outcome {
      Err(error) => {
        let message: String = error.to_string().chars().take(4096).collect();
        let _ = config::atomic_write(&path, message.as_bytes());
      }
      Ok(_) if clear_error => {
        let _ = fs::remove_file(path);
      }
      _ => {}
    }
  }
  let response = match outcome {
    Ok(data) => ApiResponse {
      schema_version: "0.1.0".into(),
      ok: true,
      data,
      error: None,
    },
    Err(error) => ApiResponse {
      schema_version: "0.1.0".into(),
      ok: false,
      data: error
        .chain()
        .find_map(|cause| {
          cause
            .downcast_ref::<graph_contract::Diagnostic>()
            .map(|diagnostic| json!({"diagnostics":[diagnostic]}))
            .or_else(|| {
              cause
                .downcast_ref::<crate::domain::packages::PackageFailure>()
                .map(|failure| json!({"diagnostics":[failure.diagnostic()]}))
            })
            .or_else(|| {
              cause
                .downcast_ref::<crate::domain::graph::generated::Diagnostic>()
                .map(|diagnostic| json!({"diagnostics":[diagnostic]}))
            })
            .or_else(|| {
              cause
                .downcast_ref::<config::StopBudgetDiagnostic>()
                .map(|diagnostic| json!({"diagnostics":[diagnostic]}))
            })
            .or_else(|| {
              cause
                .downcast_ref::<owner_deployment::OwnerRunConflict>()
                .map(|conflict| json!({"diagnostics":[{
                  "path":format!("/owners/{}", conflict.core),
                  "code":"run_conflict",
                  "message":conflict.to_string(),
                  "run_id":conflict.run_id.as_str().filter(|value| value.len() <= 128 && value.is_ascii()),
                  "revision":conflict.revision.as_str().filter(|value| value.len() <= 128 && value.is_ascii())
                }]}))
            })
        })
        .unwrap_or(Value::Null),
      error: Some(WireError {
        code: if error.to_string().starts_with("unsupported_schema_version:") {
          "unsupported_schema_version".to_owned()
        } else {
          "manager_operation_failed".to_owned()
        },
        message: error.to_string(),
        correlation_id: request_correlation,
      }),
    },
  };
  let mut response = response;
  if let Some(error) = response.error.as_mut()
    && let Some(code) = response.data["diagnostics"][0]["code"].as_str()
  {
    error.code = code.to_owned();
  }
  let mut bytes = serde_json::to_vec(&response)?;
  bytes.push(b'\n');
  let deadline = Instant::now() + Duration::from_secs(2);
  let result = (|| -> std::io::Result<()> {
    let mut remaining = bytes.as_slice();
    while !remaining.is_empty() {
      let timeout = deadline
        .checked_duration_since(Instant::now())
        .filter(|value| !value.is_zero())
        .ok_or(std::io::ErrorKind::TimedOut)?;
      stream.set_write_timeout(Some(timeout))?;
      match stream.write(remaining) {
        Ok(0) => return Err(std::io::ErrorKind::WriteZero.into()),
        Ok(count) => remaining = &remaining[count..],
        Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
        Err(error) => return Err(error),
      }
    }
    Ok(())
  })();
  if let Err(error) = result {
    let error = anyhow::Error::new(error);
    if readonly_status && client_disconnected(&error) {
      return Ok(());
    }
    return Err(error);
  }
  Ok(())
}

pub(super) fn manager_absent(paths: &config::Paths) -> bool {
  matches!(island_foundation::bridge::connect_bounded(&paths.socket(), Duration::from_millis(500)),
    Err(error) if matches!(error.kind(), std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::NotFound))
}

pub(crate) fn bind_daemon(paths: &config::Paths) -> Result<UnixListener> {
  paths.prepare()?;
  let path = paths.socket();
  if path.exists() {
    ensure!(
      manager_absent(paths),
      "manager socket is already active or unavailable"
    );
    fs::remove_file(&path)?;
  }
  let listener = UnixListener::bind(&path)?;
  fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
  listener.set_nonblocking(true)?;
  Ok(listener)
}

#[cfg(test)]
mod disconnect_tests {
  use super::*;

  #[test]
  fn saturated_manager_socket_is_never_replaced_or_declared_absent() {
    use std::os::fd::AsRawFd;
    let temp = tempfile::tempdir().unwrap();
    let paths = config::Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let listener = UnixListener::bind(paths.socket()).unwrap();
    assert_eq!(unsafe { libc::listen(listener.as_raw_fd(), 1) }, 0);
    let _clients: Vec<_> = (0..2)
      .map(|_| {
        island_foundation::bridge::connect_bounded(&paths.socket(), Duration::from_millis(50))
          .unwrap()
      })
      .collect();
    assert!(!manager_absent(&paths));
    assert!(bind_daemon(&paths).is_err());
    assert!(paths.socket().exists());
  }

  #[test]
  fn complete_requests_survive_a_slow_dispatch_queue() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("manager.sock");
    let intake = RequestIntake::start(UnixListener::bind(&path).unwrap()).unwrap();
    let mut first = UnixStream::connect(&path).unwrap();
    let mut second = UnixStream::connect(&path).unwrap();
    first.write_all(b"{\"first\":true}\n").unwrap();
    second.write_all(b"{\"second\":true}\n").unwrap();
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
      if intake.next().is_some() {
        break;
      }
      assert!(Instant::now() < deadline);
      std::thread::sleep(Duration::from_millis(10));
    }
    // Simulate serialized domain work while the independent reader completes input.
    std::thread::sleep(REQUEST_TIMEOUT + Duration::from_millis(100));
    assert_eq!(intake.next().unwrap().1, b"{\"second\":true}\n");
    drop(intake);
    let mut byte = [0];
    second
      .set_read_timeout(Some(Duration::from_secs(1)))
      .unwrap();
    assert_eq!(second.read(&mut byte).unwrap(), 0);
  }

  #[test]
  fn incomplete_client_does_not_block_a_complete_request() {
    let (mut slow, receiver) = UnixStream::pair().unwrap();
    let mut partial = PendingClient::new(receiver).unwrap();
    slow.write_all(b"{\"schema_version\":").unwrap();
    assert!(partial.poll().unwrap().is_none());
    let (mut sender, receiver) = UnixStream::pair().unwrap();
    let mut ready = PendingClient::new(receiver).unwrap();
    sender.write_all(b"{}\n").unwrap();
    assert_eq!(ready.poll().unwrap().unwrap(), b"{}\n");
    assert!(partial.poll().unwrap().is_none());
    partial.deadline = Instant::now();
    slow.write_all(b"1").unwrap();
    assert_eq!(
      partial.poll().unwrap_err().kind(),
      std::io::ErrorKind::TimedOut
    );
  }

  #[test]
  fn incomplete_eof_and_oversized_manager_request_reject() {
    let (mut sender, receiver) = UnixStream::pair().unwrap();
    let mut client = PendingClient::new(receiver).unwrap();
    sender.write_all(b"{}").unwrap();
    drop(sender);
    assert_eq!(
      client.poll().unwrap_err().kind(),
      std::io::ErrorKind::UnexpectedEof
    );
    let (mut sender, receiver) = UnixStream::pair().unwrap();
    let mut client = PendingClient::new(receiver).unwrap();
    client.bytes.resize(MAX_REQUEST_BYTES, b' ');
    sender.write_all(b"\n").unwrap();
    assert_eq!(
      client.poll().unwrap_err().kind(),
      std::io::ErrorKind::InvalidData
    );
  }

  #[test]
  fn expected_peer_close_does_not_hide_other_client_errors() {
    let closed = anyhow::Error::new(std::io::Error::from(std::io::ErrorKind::BrokenPipe));
    assert!(client_disconnected(&closed));
    let reset = anyhow::Error::new(std::io::Error::from(std::io::ErrorKind::ConnectionReset));
    assert!(client_disconnected(&reset));
    let invalid = anyhow::anyhow!("invalid request");
    assert!(!client_disconnected(&invalid));
  }
}
