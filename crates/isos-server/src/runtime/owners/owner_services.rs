//! Idle owner setup services. Runtime workers remain behind the admitted Run path.

use crate::{
  app::config::{self, Paths},
  runtime::{logs::LogStore, process::core_bins},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
  fs,
  io::Read,
  os::unix::{
    fs::{FileTypeExt, PermissionsExt},
    process::CommandExt,
  },
  path::{Path, PathBuf},
  process::{Child, Command, Stdio},
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
  },
  thread::JoinHandle,
  time::{Duration, Instant},
};

const PROBE_TIMEOUT: Duration = Duration::from_millis(500);
const START_TIMEOUT: Duration = Duration::from_secs(5);
pub(crate) type SharedOwners = Arc<std::sync::Mutex<OwnerServices>>;

pub(crate) fn supervisor(paths: &Paths) -> SharedOwners {
  Arc::new(std::sync::Mutex::new(OwnerServices::new(paths)))
}

struct OwnerService {
  key: String,
  socket: PathBuf,
  child: Option<Child>,
}

pub(crate) struct OwnerServices {
  paths: Paths,
  active: Vec<OwnerService>,
  pending: Vec<(String, JoinHandle<Result<OwnerService>>)>,
  issues: Vec<(String, String)>,
}

fn protocol_core(key: &str) -> Result<&'static str> {
  match key {
    "ei" => Ok("ei"),
    "eos" => Ok("eos"),
    _ if key.strip_prefix("eos-").is_some_and(|id| {
      !id.is_empty()
        && id
          .bytes()
          .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    }) =>
    {
      Ok("eos")
    }
    _ => anyhow::bail!("unknown owner key {key}"),
  }
}

pub(crate) fn selected_keys(paths: &Paths, deployment: &str) -> Vec<String> {
  let graph = fs::read(paths.node_graph_path(deployment))
    .ok()
    .and_then(|bytes| {
      crate::domain::graph::graph_contract::parse(&bytes)
        .ok()
        .map(|saved| saved.value)
    });
  if let Some(graph) = graph
    && graph["version"] == "0.3.1"
    && let Some(instances) = graph["eos_instances"].as_object()
  {
    let mut keys = instances
      .keys()
      .map(|id| format!("eos-{id}"))
      .collect::<Vec<_>>();
    keys.push("ei".into());
    return keys;
  }
  vec!["eos".into(), "ei".into()]
}

pub(crate) fn running_keys(paths: &Paths) -> Vec<String> {
  let mut keys = fs::read_dir(&paths.runtime)
    .ok()
    .into_iter()
    .flatten()
    .filter_map(Result::ok)
    .filter_map(|entry| {
      let name = entry.file_name().into_string().ok()?;
      let key = name.strip_suffix("-owner.sock")?;
      protocol_core(key).ok()?;
      Some(key.to_owned())
    })
    .collect::<Vec<_>>();
  keys.sort();
  keys.dedup();
  keys
}

pub(crate) fn socket(paths: &Paths, core: &str) -> PathBuf {
  paths.runtime.join(format!("{core}-owner.sock"))
}

fn executable(key: &str) -> Result<PathBuf> {
  match protocol_core(key)? {
    "eos" => core_bins::resolve("aether-profile"),
    "ei" => {
      let directory = std::env::var_os("ISOS_EI_BIN_DIR")
        .context("configure paths.ei_bin_dir for the EI owner service")?;
      let path = PathBuf::from(directory).join("ei-config");
      ensure!(
        path.is_file(),
        "EI owner service is unavailable at {}",
        path.display()
      );
      Ok(path)
    }
    _ => anyhow::bail!("unknown owner core {key}"),
  }
}

fn probe_state(path: &Path, key: &str) -> Result<Value> {
  let core = protocol_core(key)?;
  let reply =
    island_foundation::http::request(path, "GET", "/v1/health", b"", 1024 * 1024, PROBE_TIMEOUT)?;
  ensure!(reply.status == 200, "owner health rejected");
  let value: Value = serde_json::from_slice(&reply.body)?;
  ensure!(
    value["schema_version"] == 1
      && value["core"] == core
      && matches!(
        value["state"].as_str(),
        Some("starting" | "idle" | "ready" | "running" | "exited" | "degraded" | "failed")
      ),
    "owner health identity mismatch"
  );
  Ok(value)
}

fn probe(path: &Path, core: &str) -> Result<()> {
  ensure!(
    probe_state(path, core)?["state"] != "starting",
    "owner setup is still starting"
  );
  Ok(())
}

pub(crate) fn selected_identity(paths: &Paths, core: &str) -> Result<Value> {
  probe_state(&socket(paths, core), core)
}

fn identity_matches(paths: &Paths, deployment: &str, core: &str, health: &Value) -> Result<bool> {
  let path = paths.runtime.join(format!("{deployment}.owner-run.json"));
  let receipt = match fs::File::open(path) {
    Ok(file) => {
      let mut bytes = Vec::new();
      file.take(4097).read_to_end(&mut bytes)?;
      ensure!(bytes.len() <= 4096, "owner run receipt exceeds bound");
      Some(serde_json::from_slice::<Value>(&bytes)?)
    }
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
    Err(error) => return Err(error.into()),
  };
  Ok(match receipt {
    Some(receipt) => {
      health["run_id"] == receipt["run_id"]
        && health["revision"] == receipt["revision"]
        && match receipt.get("core_sessions") {
          Some(sessions) => sessions[core].as_str().is_some_and(|id| {
            island_foundation::identity::Id::parse(id).is_ok() && health["session_id"] == id
          }),
          None => health["session_id"].is_null(),
        }
    }
    None => health["run_id"].is_null() && health["revision"].is_null(),
  })
}

fn launch(
  paths: &Paths,
  deployment: &str,
  key: String,
  setup: super::startup::Setup,
) -> Result<OwnerService> {
  let result = launch_inner(paths, deployment, key);
  *setup.lock().unwrap() = if result.is_ok() { "ready" } else { "failed" };
  result
}

fn launch_inner(paths: &Paths, deployment: &str, key: String) -> Result<OwnerService> {
  let core = protocol_core(&key)?;
  let socket = socket(paths, &key);
  let metadata = fs::symlink_metadata(&socket);
  if let Ok(metadata) = metadata {
    ensure!(
      metadata.file_type().is_socket(),
      "owner socket path is not a socket: {}",
      socket.display()
    );
    if let Ok(mut health) = probe_state(&socket, core) {
      let deadline = Instant::now() + START_TIMEOUT;
      while health["state"] == "starting" {
        ensure!(Instant::now() < deadline, "{core} owner is still starting");
        std::thread::sleep(Duration::from_millis(50));
        health = probe_state(&socket, core)?;
      }
      ensure!(
        identity_matches(paths, deployment, &key, &health)?,
        "{core} owner run identity differs from IsOS receipt"
      );
      return Ok(OwnerService {
        key,
        socket,
        child: None,
      });
    }
    // A saturated or inaccessible socket may still belong to a live owner.
    // Only an absent listener permits replacing its stale pathname.
    match island_foundation::bridge::connect_bounded(&socket, PROBE_TIMEOUT) {
      Err(error)
        if matches!(
          error.kind(),
          std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::NotFound
        ) => {}
      _ => anyhow::bail!(
        "owner socket has an incompatible or unavailable active service: {}",
        socket.display()
      ),
    }
    match fs::remove_file(&socket) {
      Ok(()) => {}
      Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
      Err(error) => return Err(error.into()),
    }
  }
  let binary = executable(&key)?;
  let log_dir = crate::runtime::logs::directory(paths, deployment)?;
  fs::create_dir_all(&log_dir)?;
  fs::set_permissions(&log_dir, fs::Permissions::from_mode(0o700))?;
  let mut command = Command::new(binary);
  command
    .arg("owner")
    .arg("--socket")
    .arg(&socket)
    .env(format!("{}_LOG_DIR", core.to_ascii_uppercase()), &log_dir)
    .env(format!("{}_LOG_STEM", core.to_ascii_uppercase()), &key)
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());
  crate::runtime::logs::configure_child(&mut command, &log_dir);
  unsafe {
    command.pre_exec(|| {
      if libc::setsid() < 0 {
        return Err(std::io::Error::last_os_error());
      }
      Ok(())
    });
  }
  let mut child = command
    .spawn()
    .with_context(|| format!("start {core} owner service"))?;
  let deadline = Instant::now() + START_TIMEOUT;
  loop {
    if probe(&socket, core).is_ok() {
      return Ok(OwnerService {
        key,
        socket,
        child: Some(child),
      });
    }
    if let Some(status) = child.try_wait()? {
      anyhow::bail!("{core} owner service exited before ready: {status}");
    }
    if Instant::now() >= deadline {
      let _ = child.kill();
      let _ = child.wait();
      anyhow::bail!("{core} owner service did not become ready");
    }
    std::thread::sleep(Duration::from_millis(50));
  }
}

impl OwnerServices {
  pub(crate) fn new(paths: &Paths) -> Self {
    Self {
      paths: paths.clone(),
      active: Vec::new(),
      pending: Vec::new(),
      issues: Vec::new(),
    }
  }

  pub(crate) fn start_initial(&mut self, deployment: &str) {
    let mut keys = selected_keys(&self.paths, deployment);
    // Use the legacy EOS endpoint when there is no instance to select.
    // Multi-EOS deployments cannot be admitted yet.
    match keys.len() {
      1 => keys.insert(0, "eos".into()),
      2 => (),
      _ => keys.retain(|key| key == "ei"),
    }
    if let Err(error) = self.schedule(deployment, &keys, || false) {
      tracing::warn!(event_code = "owner_service_startup_failed", "{error:#}");
    }
  }

  /// Start requested setup services and wait for readiness before Run or a
  /// manual launch request proceeds.
  pub(crate) fn ensure(
    &mut self,
    deployment: &str,
    keys: &[String],
    cancelled: impl Fn() -> bool,
  ) -> Result<()> {
    self.schedule(deployment, keys, &cancelled)?;
    self.wait_ready(keys, cancelled)
  }

  fn schedule(
    &mut self,
    deployment: &str,
    keys: &[String],
    cancelled: impl Fn() -> bool,
  ) -> Result<()> {
    self.poll();
    for key in keys {
      ensure!(!cancelled(), "deployment startup cancelled");
      // An attached service can exit independently of this manager.
      if let Some(index) = self.active.iter().position(|service| service.key == *key) {
        let service = &self.active[index];
        match probe(&service.socket, key) {
          Ok(()) => continue,
          Err(error) if service.child.is_some() => {
            return Err(error)
              .with_context(|| format!("{key} owner is alive but failed its health check"));
          }
          Err(_) => {
            self.active.remove(index);
          }
        }
      }
      if self.pending.iter().any(|(pending, _)| pending == key) {
        continue;
      }
      self.issues.retain(|(failed, _)| failed != key);
      let paths = self.paths.clone();
      let deployment = deployment.to_owned();
      let key = key.clone();
      let steps = super::startup::begin(&paths.runtime, &key);
      self.pending.push((
        key.clone(),
        std::thread::spawn(move || launch(&paths, &deployment, key, steps)),
      ));
    }
    Ok(())
  }

  fn wait_ready(&mut self, keys: &[String], cancelled: impl Fn() -> bool) -> Result<()> {
    let deadline = Instant::now() + START_TIMEOUT + 3 * PROBE_TIMEOUT;
    loop {
      ensure!(!cancelled(), "deployment startup cancelled");
      self.poll();
      if let Some((key, reason)) = self.issues.iter().find(|(key, _)| keys.contains(key)) {
        anyhow::bail!("{key} owner service unavailable: {reason}");
      }
      if keys
        .iter()
        .all(|key| self.active.iter().any(|service| &service.key == key))
      {
        return Ok(());
      }
      ensure!(
        Instant::now() < deadline,
        "owner setup services did not become ready"
      );
      std::thread::sleep(Duration::from_millis(50));
    }
  }

  /// Qualification owns an isolated scope; reap only children this handle spawned.
  pub(crate) fn shutdown_owned(&mut self) {
    for (_, task) in self.pending.drain(..) {
      if let Ok(Ok(service)) = task.join() {
        self.active.push(service);
      }
    }
    for service in &mut self.active {
      if let Some(child) = service.child.as_mut() {
        let _ = child.kill();
        let _ = child.wait();
        let _ = fs::remove_file(&service.socket);
      }
    }
  }

  pub(crate) fn poll(&mut self) {
    let mut index = 0;
    while index < self.pending.len() {
      if !self.pending[index].1.is_finished() {
        index += 1;
        continue;
      }
      let (key, task) = self.pending.remove(index);
      match task.join() {
        Ok(Ok(service)) => {
          self.issues.retain(|(failed, _)| failed != &key);
          tracing::info!(
            event_code = "owner_service_connected",
            core = %key,
            "owner service ready"
          );
          self.active.push(service);
        }
        Ok(Err(error)) => {
          tracing::warn!(event_code = "owner_service_unavailable", core = %key, "{error:#}");
          self.issues.retain(|(failed, _)| failed != &key);
          self.issues.push((key, error.to_string()));
        }
        Err(_) => {
          tracing::error!(event_code = "owner_service_launch_panicked", core = %key);
          self.issues.retain(|(failed, _)| failed != &key);
          self
            .issues
            .push((key, "owner service launch panicked".into()));
        }
      }
    }
    let mut index = 0;
    while index < self.active.len() {
      let service = &mut self.active[index];
      let failure = match service.child.as_mut() {
        Some(child) => match child.try_wait() {
          Ok(Some(status)) => Some(format!("exited: {status}")),
          Err(error) => Some(format!("poll failed: {error}")),
          Ok(None) => None,
        },
        None => None,
      };
      if let Some(reason) = failure {
        let mut service = self.active.remove(index);
        if let Some(child) = service.child.as_mut()
          && child.try_wait().ok().flatten().is_some()
        {
          let _ = fs::remove_file(&service.socket);
        }
        tracing::error!(
          event_code = "owner_service_failed",
          core = %service.key,
          "{reason}"
        );
        self.issues.push((service.key, reason));
        // Never restart an owner automatically after uncertain failure.
      } else {
        index += 1;
      }
    }
  }
}

pub(crate) fn setup_version(paths: &Paths, deployment: &str, core: &str) -> Result<String> {
  let key = selected_keys(paths, deployment)
    .into_iter()
    .find(|key| protocol_core(key).ok() == Some(core) && socket(paths, key).exists())
    .context("selected setup service is not listening")?;
  let response = island_foundation::http::request(
    &socket(paths, &key),
    "GET",
    "/v1/setup-identity",
    &[],
    4096,
    Duration::from_millis(500),
  )?;
  ensure!(response.status == 200, "setup identity unavailable");
  let identity: Value = serde_json::from_slice(&response.body)?;
  ensure!(identity["core"] == core, "setup identity core mismatch");
  Ok(
    identity["version"]
      .as_str()
      .filter(|version| !version.is_empty())
      .context("setup identity has no version")?
      .to_owned(),
  )
}

pub(crate) fn health_report(paths: &Paths) -> Value {
  let mut startup = super::startup::snapshot(&paths.runtime);
  let mut keys = running_keys(paths);
  keys.extend(startup.keys().cloned());
  keys.sort();
  keys.dedup();
  let owners = std::thread::scope(|scope| {
    let probes = keys.into_iter().filter_map(|key| {
      let core = protocol_core(&key).ok()?;
      let setup = startup.remove(&key);
      Some(scope.spawn(move || {
        match probe_state(&socket(paths, &key), &key) {
          Ok(value) => {
            let state = if setup == Some("starting") { json!("starting") } else { value["state"].clone() };
            let mut report = json!({"id":key,"core":core,"state":state,"run_id":value["run_id"],"revision":value["revision"],"session_id":value["session_id"]});
            if let Some(processes) = value["processes"].as_array() {
              report["processes"] = json!(processes);
              report["current_process"] = value["current_process"].clone();
            }
            report
          }
          Err(error) => {
            let state = if setup == Some("starting") { "starting" } else { "unavailable" };
            let mut report = json!({"id":key,"core":core,"state":state});
            if state == "unavailable" {
              report["reason"] = json!(error.to_string());
            }
            if let Some(setup) = setup {
              let state = if setup == "ready" { "exited" } else { setup };
              report["processes"] = json!([{"id":"setup","state":state,"pid":null}]);
            }
            report
          }
        }
      }))
    }).collect::<Vec<_>>();
    probes
      .into_iter()
      .map(|probe| probe.join().expect("owner health probe panicked"))
      .collect::<Vec<_>>()
  });
  json!({"owners": owners})
}

pub(crate) fn log_page(paths: &Paths, core: &str, after: u64) -> Result<Value> {
  let reply = island_foundation::http::request(
    &socket(paths, core),
    "GET",
    &format!("/v1/logs?after={after}"),
    b"",
    131_072,
    PROBE_TIMEOUT,
  )?;
  ensure!(reply.status == 200, "owner log request rejected");
  let page: Value = serde_json::from_slice(&reply.body)?;
  ensure!(
    page["schema_version"] == 1
      && page["core"] == protocol_core(core)?
      && page["next_cursor"].as_u64().is_some(),
    "owner log identity mismatch"
  );
  ensure!(
    page["entries"]
      .as_array()
      .is_some_and(|entries| entries.len() <= 2048),
    "owner log page exceeds record bound"
  );
  Ok(page)
}

pub(crate) struct OwnerLogPump {
  stop: Arc<AtomicBool>,
  task: Option<JoinHandle<()>>,
}

impl OwnerLogPump {
  pub(crate) fn start(paths: &Paths, deployment: &str) -> Result<Self> {
    let store = LogStore::new(paths, deployment)?;
    let paths = paths.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let signal = stop.clone();
    let deployment = deployment.to_owned();
    let task = std::thread::spawn(move || {
      let mut cursors = std::collections::BTreeMap::<String, u64>::new();
      while !signal.load(Ordering::Relaxed) {
        let selected = selected_keys(&paths, &deployment);
        for batch in selected.chunks(8) {
          let pages = std::thread::scope(|scope| {
            let requests = batch
              .iter()
              .map(|core| {
                let cursor_file = store
                  .state_root()
                  .join("owner-pool")
                  .join(format!("{core}.cursor"));
                let cursor = *cursors.entry(core.clone()).or_insert_with(|| {
                  fs::read_to_string(&cursor_file)
                    .ok()
                    .and_then(|raw| raw.trim().parse().ok())
                    .unwrap_or(0)
                });
                let paths = &paths;
                let page = scope.spawn(move || log_page(paths, core, cursor));
                (core, cursor, cursor_file, page)
              })
              .collect::<Vec<_>>();
            requests
              .into_iter()
              .filter_map(|(core, cursor, cursor_file, task)| {
                Some((core, cursor, cursor_file, task.join().ok()?.ok()?))
              })
              .collect::<Vec<_>>()
          });
          for (core, cursor, cursor_file, page) in pages {
            let Some(next) = page["next_cursor"].as_u64() else {
              continue;
            };
            let Some(entries) = page["entries"].as_array() else {
              continue;
            };
            let selected: Vec<Value> = entries
              .iter()
              .filter_map(|entry| {
                let mut entry = entry.clone();
                let level = entry["level"].as_str()?;
                entry["level"] = match level {
                  "warning" => json!("warn"),
                  "critical" => json!("error"),
                  "info" | "warn" | "error" => json!(level),
                  _ => return None,
                };
                Some(entry)
              })
              .collect();
            if store
              .append_owner_pool(protocol_core(core).unwrap_or("eos"), &selected)
              .is_err()
            {
              continue;
            }
            if next != cursor
              && config::atomic_write(&cursor_file, next.to_string().as_bytes()).is_ok()
            {
              cursors.insert(core.clone(), next);
            }
          }
        }
        std::thread::sleep(Duration::from_millis(250));
      }
    });
    Ok(Self {
      stop,
      task: Some(task),
    })
  }
}

impl Drop for OwnerLogPump {
  fn drop(&mut self) {
    self.stop.store(true, Ordering::Relaxed);
    if let Some(task) = self.task.take() {
      let _ = task.join();
    }
  }
}

/// Bind a runtime HTTP request to the exact active owner from the durable run receipt.
pub(crate) fn setup_active(
  paths: &Paths,
  deployment: &str,
  core: &str,
  request: &Value,
) -> Result<Value> {
  let mut request = request.clone();
  let receipt = crate::runtime::manager::owner_deployment::selected(paths, deployment)?
    .context("owner runtime receipt is unavailable")?;
  ensure!(
    receipt["run_id"] == request["run_id"] && receipt["revision"] == request["revision"],
    "owner runtime request has a stale deployment identity"
  );
  if let Some(sessions) = receipt.get("core_sessions") {
    request["core_session_id"] = sessions
      .get(core)
      .context("owner session not selected")?
      .clone();
  }
  let mut reply = setup(paths, core, &request)?;
  ensure!(
    reply["ok"] != true
      || request
        .get("core_session_id")
        .is_none_or(|session| reply["core_session_id"] == *session),
    "owner runtime reply did not confirm the current core session; stop and restart if the owner is from an older build"
  );
  if let Some(fields) = reply.as_object_mut() {
    fields.remove("core_session_id");
  }
  Ok(reply)
}

/// Send a bounded setup request to an already-started owner service.
pub(crate) fn setup(paths: &Paths, core: &str, request: &Value) -> Result<Value> {
  protocol_core(core)?;
  let op = request["op"]
    .as_str()
    .context("setup request lacks operation")?;
  ensure!(
    matches!(
      op,
      "identity"
        | "catalog"
        | "options"
        | "validate"
        | "render"
        | "run"
        | "status"
        | "stop"
        | "stop_dispatcher"
        | "activate"
        | "result"
        | "monitor"
        | "status_snapshot"
        | "vision_frame"
        | "latest_output"
        | "vision_subscribe"
        | "camera_control"
        | "robot-input"
        | "robot-status"
        | "model-monitor"
        | "debug-read"
        | "debug-pub"
        | "debug-capabilities"
        | "debug-endpoint"
    ),
    "unsupported owner setup operation"
  );
  let path = socket(paths, core);
  let mut body = request.clone();
  body["schema_version"] = json!(1);
  let body = serde_json::to_vec(&body)?;
  ensure!(
    body.len() <= 1024 * 1024,
    "owner setup request exceeds 1 MiB"
  );
  let response_limit: usize = if matches!(op, "vision_frame" | "latest_output") {
    // The registered frame payload can be 20 MiB before the owner envelope.
    24 * 1024 * 1024
  } else {
    4 * 1024 * 1024
  };
  let service_wait = if op == "debug-endpoint" {
    request["deadline_ms"].as_u64().unwrap_or(0).min(60000)
  } else {
    0
  };
  let response = island_foundation::http::request(
    &path,
    "POST",
    &format!("/v1/{op}"),
    &body,
    response_limit,
    Duration::from_millis(10000 + service_wait),
  )
  .with_context(|| format!("{core} owner exchange failed at {}", path.display()))?;
  ensure!(
    matches!(response.status, 200 | 400 | 409 | 422 | 500 | 501 | 503),
    "owner setup transport rejected request"
  );
  let reply: Value = serde_json::from_slice(&response.body)?;
  Ok(reply)
}

#[cfg(test)]
mod tests {
  #[test]
  fn startup_is_visible_before_the_owner_socket_exists() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let steps = super::super::startup::begin(&paths.runtime, "ei");
    let report = health_report(&paths);
    assert_eq!(report["owners"][0]["state"], "starting");
    assert_eq!(report["owners"][0]["processes"][0]["id"], "setup");
    assert_eq!(report["owners"][0]["processes"][0]["state"], "starting");
    *steps.lock().unwrap() = "failed";
    let report = health_report(&paths);
    assert_eq!(report["owners"][0]["state"], "unavailable");
    assert_eq!(report["owners"][0]["processes"][0]["state"], "failed");
  }

  use super::*;

  #[test]
  fn automatic_run_waits_for_owner_readiness_and_surfaces_failure_or_cancellation() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let mut services = OwnerServices {
      paths,
      active: Vec::new(),
      pending: Vec::new(),
      issues: Vec::new(),
    };
    let keys = vec!["eos".into(), "ei".into()];
    let started = Instant::now();
    for key in ["eos", "ei"] {
      let key = key.to_owned();
      let owner_socket = socket(&services.paths, &key);
      services.pending.push((
        key.clone(),
        std::thread::spawn(move || {
          std::thread::sleep(Duration::from_millis(30));
          Ok(OwnerService {
            key,
            socket: owner_socket,
            child: None,
          })
        }),
      ));
    }
    services.wait_ready(&keys, || false).unwrap();
    assert!(started.elapsed() >= Duration::from_millis(30));
    assert_eq!(services.active.len(), 2);
    assert!(
      services
        .wait_ready(&keys, || true)
        .unwrap_err()
        .to_string()
        .contains("cancelled")
    );
    services
      .issues
      .push(("ei".into(), "fixture launch rejected".into()));
    assert!(
      services
        .wait_ready(&keys, || false)
        .unwrap_err()
        .to_string()
        .contains("fixture launch rejected")
    );
  }

  #[test]
  fn current_saved_graph_selects_each_eos_instance_owner() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let mut graph = serde_json::json!({"version":crate::domain::graph::graph_contract::SAVED_VERSION,"robots":{"r":{"name":"Robot"}},"eos_instances":{"left":{"robot_id":"r"},"right":{"robot_id":"r"}},"nodes":{}});
    crate::domain::graph::requirements::refresh(&mut graph).unwrap();
    crate::app::config::atomic_write(
      &paths.node_graph_path("default"),
      &serde_json::to_vec(&graph).unwrap(),
    )
    .unwrap();
    assert_eq!(
      selected_keys(&paths, "default"),
      vec!["eos-left", "eos-right", "ei"]
    );
  }

  use std::io::Write;

  #[test]
  fn stalled_owner_health_probes_share_one_timeout_window() {
    let temporary = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temporary.path().join("config"),
      data: temporary.path().join("data"),
      runtime: temporary.path().join("run"),
      qualification_projection: None,
    };
    fs::create_dir_all(&paths.runtime).unwrap();
    let servers = ["ei", "eos-left", "eos-right"].map(|key| {
      let listener = std::os::unix::net::UnixListener::bind(socket(&paths, key)).unwrap();
      std::thread::spawn(move || {
        let (_stream, _) = listener.accept().unwrap();
        std::thread::sleep(Duration::from_millis(700));
      })
    });
    let start = Instant::now();
    let report = health_report(&paths);
    assert!(
      start.elapsed() < Duration::from_millis(1200),
      "health probes ran serially"
    );
    assert_eq!(report["owners"].as_array().unwrap().len(), 3);
    assert!(
      report["owners"]
        .as_array()
        .unwrap()
        .iter()
        .all(|owner| owner["state"] == "unavailable")
    );
    for server in servers {
      server.join().unwrap();
    }
  }

  #[test]
  fn vision_reply_keeps_a_registered_twenty_megabyte_frame() {
    let temporary = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temporary.path().join("config"),
      data: temporary.path().join("data"),
      runtime: temporary.path().join("run"),
      qualification_projection: None,
    };
    fs::create_dir_all(&paths.runtime).unwrap();
    let listener = std::os::unix::net::UnixListener::bind(socket(&paths, "eos")).unwrap();
    let server = std::thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      let mut reader = std::io::BufReader::new(&mut stream);
      let mut content_length = 0;
      loop {
        let mut line = String::new();
        std::io::BufRead::read_line(&mut reader, &mut line).unwrap();
        if line == "\r\n" {
          break;
        }
        if let Some(length) = line.strip_prefix("Content-Length: ") {
          content_length = length.trim().parse::<usize>().unwrap();
        }
      }
      let mut request_body = vec![0; content_length];
      reader.read_exact(&mut request_body).unwrap();
      drop(reader);
      let body = json!({"ok":true,"frame":{"data":"a".repeat(20 * 1024 * 1024)}}).to_string();
      write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
        body.len()
      )
      .unwrap();
      stream.write_all(body.as_bytes()).unwrap();
    });
    let reply = setup(&paths, "eos", &json!({"op":"vision_frame"})).unwrap();
    server.join().unwrap();
    assert_eq!(
      reply["frame"]["data"].as_str().unwrap().len(),
      20 * 1024 * 1024
    );
  }

  #[test]
  fn owner_reattach_requires_retained_run_identity() {
    let temporary = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temporary.path().join("config"),
      data: temporary.path().join("data"),
      runtime: temporary.path().join("run"),
      qualification_projection: None,
    };
    fs::create_dir_all(&paths.runtime).unwrap();
    let idle = json!({"run_id":null,"revision":null});
    assert!(identity_matches(&paths, "demo", "ei", &idle).unwrap());
    let running = json!({"run_id":"r1","revision":"a".repeat(64)});
    assert!(!identity_matches(&paths, "demo", "ei", &running).unwrap());
    fs::write(
      paths.runtime.join("demo.owner-run.json"),
      json!({"run_id":"r1","revision":"a".repeat(64)}).to_string(),
    )
    .unwrap();
    assert!(identity_matches(&paths, "demo", "ei", &running).unwrap());
    assert!(!identity_matches(&paths, "demo", "ei", &idle).unwrap());
    assert!(
      !identity_matches(
        &paths,
        "demo",
        "ei",
        &json!({"run_id":"r2","revision":"a".repeat(64)})
      )
      .unwrap()
    );
    let session_id = "id1_0123456789abcdef0123456789abcdef";
    fs::write(
      paths.runtime.join("demo.owner-run.json"),
      json!({"run_id":"r1","revision":"a".repeat(64),"core_sessions":{"ei":session_id}})
        .to_string(),
    )
    .unwrap();
    assert!(!identity_matches(&paths, "demo", "ei", &running).unwrap());
    let mut running = running;
    running["session_id"] = json!(session_id);
    assert!(identity_matches(&paths, "demo", "ei", &running).unwrap());
    assert!(!identity_matches(&paths, "demo", "eos", &running).unwrap());
  }
}

#[cfg(test)]
mod qualification_cleanup_tests {
  use super::*;
  #[test]
  fn scoped_cleanup_reaps_pending_owned_children_and_preserves_borrowed_socket() {
    let temp = tempfile::tempdir().unwrap();
    let owned_socket = temp.path().join("owned.sock");
    let borrowed_socket = temp.path().join("borrowed.sock");
    fs::write(&owned_socket, b"owned").unwrap();
    fs::write(&borrowed_socket, b"borrowed").unwrap();
    let child = Command::new("sleep").arg("60").spawn().unwrap();
    let pid = child.id();
    let service = OwnerService {
      key: "eos-test".into(),
      socket: owned_socket.clone(),
      child: Some(child),
    };
    let mut owners = OwnerServices {
      paths: Paths {
        config: temp.path().join("config"),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
        qualification_projection: None,
      },
      active: vec![OwnerService {
        key: "eos".into(),
        socket: borrowed_socket.clone(),
        child: None,
      }],
      pending: vec![("eos-test".into(), std::thread::spawn(move || Ok(service)))],
      issues: vec![],
    };
    owners.shutdown_owned();
    assert!(!owned_socket.exists());
    assert!(borrowed_socket.exists());
    assert_eq!(unsafe { libc::kill(pid as i32, 0) }, -1);
  }
}

#[cfg(test)]
mod launch_tests {
  use super::*;
  use std::{io::Write, os::unix::net::UnixListener};

  #[test]
  fn failed_launch_is_retried_only_on_request_and_reuses_the_repaired_owner() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let mut owners = OwnerServices::new(&paths);
    let keys = ["ei".to_owned()];
    let socket = socket(&paths, "ei");
    fs::write(&socket, b"not a listener").unwrap();
    owners.poll();
    assert!(owners.pending.is_empty());
    assert!(owners.issues.is_empty());
    assert!(owners.ensure("default", &keys, || false).is_err());
    assert_eq!(owners.issues.len(), 1);
    fs::remove_file(&socket).unwrap();

    let listener = UnixListener::bind(&socket).unwrap();
    let server = std::thread::spawn(move || {
      for _ in 0..2 {
        let (mut stream, _) = listener.accept().unwrap();
        let mut body = String::new();
        let mut reader = std::io::BufReader::new(&mut stream);
        while std::io::BufRead::read_line(&mut reader, &mut body).unwrap() > 0 {
          if body.ends_with("\r\n\r\n") {
            break;
          }
        }
        let reply = r#"{"schema_version":1,"core":"ei","state":"idle"}"#;
        write!(
          stream,
          "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
          reply.len(),
          reply
        )
        .unwrap();
      }
    });
    owners.poll();
    assert!(owners.active.is_empty());
    assert!(owners.pending.is_empty());
    owners.ensure("default", &keys, || false).unwrap();
    owners.ensure("default", &keys, || false).unwrap();
    assert!(owners.issues.is_empty());
    assert_eq!(owners.active.len(), 1);
    assert!(owners.active[0].child.is_none());
    assert!(!super::socket(&paths, "eos").exists());
    server.join().unwrap();
  }
}
