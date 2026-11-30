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
const SETUP_RETRY_DELAY: Duration = Duration::from_secs(5);

struct OwnerService {
  key: String,
  socket: PathBuf,
  child: Option<Child>,
}

pub(crate) struct OwnerServices {
  paths: Paths,
  deployment: String,
  known: std::collections::BTreeSet<String>,
  active: Vec<OwnerService>,
  pending: Vec<(String, JoinHandle<Result<OwnerService>>)>,
  issues: Vec<(String, String)>,
  setup_retries: std::collections::BTreeMap<String, Instant>,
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
  let reply = isos_foundation::http::request(path, "GET", "/v1/health", b"", 8192, PROBE_TIMEOUT)?;
  ensure!(reply.status == 200, "owner health rejected");
  let value: Value = serde_json::from_slice(&reply.body)?;
  ensure!(
    value["schema_version"] == 1
      && value["core"] == core
      && matches!(
        value["state"].as_str(),
        Some("idle" | "ready" | "running" | "exited" | "degraded" | "failed")
      ),
    "owner health identity mismatch"
  );
  Ok(value)
}

fn probe(path: &Path, core: &str) -> Result<()> {
  probe_state(path, core).map(|_| ())
}

pub(crate) fn selected_identity(paths: &Paths, core: &str) -> Result<Value> {
  probe_state(&socket(paths, core), core)
}

fn identity_matches(paths: &Paths, deployment: &str, health: &Value) -> Result<bool> {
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
      health["run_id"] == receipt["run_id"] && health["revision"] == receipt["revision"]
    }
    None => health["run_id"].is_null() && health["revision"].is_null(),
  })
}

fn launch(paths: &Paths, deployment: &str, key: String) -> Result<OwnerService> {
  let core = protocol_core(&key)?;
  let socket = socket(paths, &key);
  let metadata = fs::symlink_metadata(&socket);
  if let Ok(metadata) = metadata {
    ensure!(
      metadata.file_type().is_socket(),
      "owner socket path is not a socket: {}",
      socket.display()
    );
    if let Ok(health) = probe_state(&socket, core) {
      ensure!(
        identity_matches(paths, deployment, &health)?,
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
    match isos_foundation::bridge::connect_bounded(&socket, PROBE_TIMEOUT) {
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
  pub(crate) fn start(paths: &Paths, deployment: &str) -> Self {
    let mut services = Self {
      paths: paths.clone(),
      deployment: deployment.to_owned(),
      known: std::collections::BTreeSet::new(),
      active: Vec::new(),
      pending: Vec::new(),
      issues: Vec::new(),
      setup_retries: std::collections::BTreeMap::new(),
    };
    for key in selected_keys(paths, deployment) {
      services.known.insert(key.clone());
      let paths = paths.clone();
      let deployment = deployment.to_owned();
      services.pending.push((
        key.clone(),
        std::thread::spawn(move || launch(&paths, &deployment, key)),
      ));
    }
    services
  }

  /// Automatic Run must wait for the asynchronous setup services before sending
  /// requests. Retrying a failed Run exchange could repeat an admitted action.
  pub(crate) fn wait_ready(&mut self, cancelled: impl Fn() -> bool) -> Result<()> {
    let deadline = Instant::now() + START_TIMEOUT;
    loop {
      ensure!(!cancelled(), "deployment startup cancelled");
      self.poll();
      let selected = selected_keys(&self.paths, &self.deployment);
      if let Some((key, reason)) = self.issues.iter().find(|(key, _)| selected.contains(key)) {
        anyhow::bail!("{key} owner service unavailable: {reason}");
      }
      if selected
        .iter()
        .all(|key| self.active.iter().any(|service| &service.key == key))
      {
        return Ok(());
      }
      ensure!(
        Instant::now() < deadline,
        "owner setup services did not become ready before Run"
      );
      std::thread::sleep(Duration::from_millis(50));
    }
  }

  /// Qualification owns an isolated scope; reap only children this handle spawned.
  pub(crate) fn shutdown_owned(&mut self) {
    self.setup_retries.clear();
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
    self.poll_with(launch);
  }

  fn poll_with(&mut self, launch_owner: fn(&Paths, &str, String) -> Result<OwnerService>) {
    for key in selected_keys(&self.paths, &self.deployment) {
      if self.known.insert(key.clone()) {
        let paths = self.paths.clone();
        let deployment = self.deployment.clone();
        self.pending.push((
          key.clone(),
          std::thread::spawn(move || launch_owner(&paths, &deployment, key)),
        ));
      }
    }
    // Retry only setup services that have never become ready. An owner lost
    // after connection may retain run authority and must not be restarted here.
    let due: Vec<_> = self
      .setup_retries
      .iter()
      .filter(|(_, deadline)| Instant::now() >= **deadline)
      .map(|(key, _)| key.clone())
      .collect();
    let selected = selected_keys(&self.paths, &self.deployment);
    for key in due {
      self.setup_retries.remove(&key);
      if !selected.contains(&key)
        || self.pending.iter().any(|(pending, _)| pending == &key)
        || self.active.iter().any(|service| service.key == key)
      {
        continue;
      }
      let paths = self.paths.clone();
      let deployment = self.deployment.clone();
      self.pending.push((
        key.clone(),
        std::thread::spawn(move || launch_owner(&paths, &deployment, key)),
      ));
    }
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
          self.setup_retries.remove(&key);
          tracing::info!(
            event_code = "owner_service_connected",
            core = %key,
            "owner service ready"
          );
          self.active.push(service);
        }
        Ok(Err(error)) => {
          tracing::warn!(event_code = "owner_service_unavailable", core = %key, "{error:#}");
          self
            .setup_retries
            .insert(key.clone(), Instant::now() + SETUP_RETRY_DELAY);
          self.issues.retain(|(failed, _)| failed != &key);
          self.issues.push((key, error.to_string()));
        }
        Err(_) => {
          tracing::error!(event_code = "owner_service_launch_panicked", core = %key);
          self
            .setup_retries
            .insert(key.clone(), Instant::now() + SETUP_RETRY_DELAY);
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

pub(crate) fn health_report(paths: &Paths) -> Value {
  let owners = std::thread::scope(|scope| {
    let probes = running_keys(paths)
    .into_iter()
    .map(|key| scope.spawn(move || {
      let core = protocol_core(&key).expect("running owner keys have a valid core");
      let path = socket(paths, &key);
      match probe_state(&path, &key) {
        Ok(value) => json!({"id":key,"core":value["core"],"state":value["state"],"run_id":value["run_id"],"revision":value["revision"]}),
        Err(error) => json!({"id":key,"core":core,"state":"unavailable","reason":error.to_string()}),
      }
    }))
    .collect::<Vec<_>>();
    probes
      .into_iter()
      .map(|probe| probe.join().expect("owner health probe panicked"))
      .collect::<Vec<_>>()
  });
  json!({"owners": owners})
}

pub(crate) fn log_page(paths: &Paths, core: &str, after: u64) -> Result<Value> {
  let reply = isos_foundation::http::request(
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
        for core in selected_keys(&paths, &deployment) {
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
          let Ok(page) = log_page(&paths, &core, cursor) else {
            continue;
          };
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
            .append_owner_pool(protocol_core(&core).unwrap_or("eos"), &selected)
            .is_err()
          {
            continue;
          }
          if next != cursor
            && config::atomic_write(&cursor_file, next.to_string().as_bytes()).is_ok()
          {
            cursors.insert(core, next);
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
  let response = isos_foundation::http::request(
    &path,
    "POST",
    &format!("/v1/{op}"),
    &body,
    response_limit,
    Duration::from_secs(10),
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
  use super::*;

  #[test]
  fn automatic_run_waits_for_owner_readiness_and_surfaces_failure_or_cancellation() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
    };
    let mut services = OwnerServices {
      paths,
      deployment: "default".into(),
      known: ["eos".into(), "ei".into()].into_iter().collect(),
      active: Vec::new(),
      pending: Vec::new(),
      issues: Vec::new(),
      setup_retries: Default::default(),
    };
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
    services.wait_ready(|| false).unwrap();
    assert!(started.elapsed() >= Duration::from_millis(30));
    assert_eq!(services.active.len(), 2);
    assert!(
      services
        .wait_ready(|| true)
        .unwrap_err()
        .to_string()
        .contains("cancelled")
    );
    services
      .issues
      .push(("ei".into(), "fixture launch rejected".into()));
    assert!(
      services
        .wait_ready(|| false)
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
    };
    fs::create_dir_all(&paths.runtime).unwrap();
    let idle = json!({"run_id":null,"revision":null});
    assert!(identity_matches(&paths, "demo", &idle).unwrap());
    let running = json!({"run_id":"r1","revision":"a".repeat(64)});
    assert!(!identity_matches(&paths, "demo", &running).unwrap());
    fs::write(
      paths.runtime.join("demo.owner-run.json"),
      json!({"run_id":"r1","revision":"a".repeat(64)}).to_string(),
    )
    .unwrap();
    assert!(identity_matches(&paths, "demo", &running).unwrap());
    assert!(!identity_matches(&paths, "demo", &idle).unwrap());
    assert!(
      !identity_matches(
        &paths,
        "demo",
        &json!({"run_id":"r2","revision":"a".repeat(64)})
      )
      .unwrap()
    );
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
      },
      deployment: "test".into(),
      known: Default::default(),
      active: vec![OwnerService {
        key: "eos".into(),
        socket: borrowed_socket.clone(),
        child: None,
      }],
      pending: vec![("eos-test".into(), std::thread::spawn(move || Ok(service)))],
      issues: vec![],
      setup_retries: Default::default(),
    };
    owners.shutdown_owned();
    assert!(!owned_socket.exists());
    assert!(borrowed_socket.exists());
    assert_eq!(unsafe { libc::kill(pid as i32, 0) }, -1);
  }
}

#[cfg(test)]
mod setup_retry_tests {
  use super::*;

  fn fake_launch(paths: &Paths, _: &str, key: String) -> Result<OwnerService> {
    let attempts = paths.config.join("attempts");
    let count = fs::read_to_string(&attempts)
      .unwrap_or_else(|_| "0".into())
      .parse::<u32>()
      .unwrap();
    fs::write(attempts, (count + 1).to_string())?;
    ensure!(
      paths.config.join("repaired").exists(),
      "fixture unavailable"
    );
    Ok(OwnerService {
      socket: socket(paths, &key),
      key,
      child: None,
    })
  }

  #[test]
  fn failed_initial_setup_retries_after_delay_and_clears_issue_on_repair() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().into(),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
    };
    let mut owners = OwnerServices {
      paths,
      deployment: "default".into(),
      known: ["eos".into(), "ei".into()].into_iter().collect(),
      active: Vec::new(),
      pending: Vec::new(),
      issues: Vec::new(),
      setup_retries: [("ei".into(), Instant::now())].into_iter().collect(),
    };
    owners.poll_with(fake_launch);
    for _ in 0..100 {
      if owners.pending.is_empty() {
        break;
      }
      std::thread::sleep(Duration::from_millis(1));
      owners.poll_with(fake_launch);
    }
    assert_eq!(owners.issues.len(), 1);
    assert_eq!(owners.issues[0].0, "ei");
    assert!(owners.setup_retries["ei"] > Instant::now());
    for _ in 0..3 {
      owners.poll_with(fake_launch);
    }
    assert_eq!(
      fs::read_to_string(temp.path().join("attempts")).unwrap(),
      "1"
    );
    fs::write(temp.path().join("repaired"), b"").unwrap();
    owners.setup_retries.insert("ei".into(), Instant::now());
    owners.poll_with(fake_launch);
    for _ in 0..100 {
      if owners.pending.is_empty() {
        break;
      }
      std::thread::sleep(Duration::from_millis(1));
      owners.poll_with(fake_launch);
    }
    assert_eq!(owners.active.len(), 1);
    assert!(owners.issues.is_empty());
    assert!(owners.setup_retries.is_empty());
    assert_eq!(
      fs::read_to_string(temp.path().join("attempts")).unwrap(),
      "2"
    );
    owners.poll_with(fake_launch);
    assert!(owners.pending.is_empty());
  }

  #[test]
  fn connected_owner_failure_does_not_schedule_automatic_restart() {
    let temp = tempfile::tempdir().unwrap();
    let mut child = Command::new("sh").args(["-c", "exit 1"]).spawn().unwrap();
    child.wait().unwrap();
    let mut owners = OwnerServices {
      paths: Paths {
        config: temp.path().into(),
        data: temp.path().join("data"),
        runtime: temp.path().join("run"),
      },
      deployment: "default".into(),
      known: ["eos".into(), "ei".into()].into_iter().collect(),
      active: vec![OwnerService {
        key: "ei".into(),
        socket: temp.path().join("ei.sock"),
        child: Some(child),
      }],
      pending: Vec::new(),
      issues: Vec::new(),
      setup_retries: Default::default(),
    };
    owners.poll_with(fake_launch);
    assert!(owners.active.is_empty());
    assert_eq!(owners.issues.len(), 1);
    assert!(owners.setup_retries.is_empty());
    assert!(owners.pending.is_empty());
  }
}
