//! Bounded, owner-only per-deployment logs and cursor reads.

pub(crate) mod manager_log;
pub(crate) mod progress;
use crate::app::config::Paths;
use crate::runtime::owners::{dependent_stop, event_policy};
mod cursor;
mod layout;
pub(crate) mod node;
pub(crate) use layout::{selected as directory, launch_guard};
mod core_files;
mod retained;
use anyhow::{Context, Result, ensure};
pub use cursor::{CurrentError, CurrentQuery};
use serde_json::{Value, json};
#[cfg(test)]
use std::sync::mpsc::Receiver;
use std::{
  collections::BTreeMap,
  fs::{self, File, OpenOptions},
  io::{BufRead, BufReader, Read, Seek, SeekFrom},
  os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
  path::{Path, PathBuf},
  sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicU64, Ordering},
  },
};
#[cfg(test)]
use std::collections::BTreeSet;
#[cfg(test)]
use std::time::{Duration, Instant};

const DEFAULT_MAX_BYTES: u64 = 8_388_608;
const DEFAULT_BACKUPS: u8 = 5;
const MAX_READ_BYTES: u64 = 65_536;
static WRITE_FAILED: AtomicU64 = AtomicU64::new(0);
static DEPLOYMENT_LOSSES: OnceLock<Mutex<BTreeMap<PathBuf, Arc<AtomicU64>>>> = OnceLock::new();

fn saturating_increment(counter: &AtomicU64) {
  let mut current = counter.load(Ordering::Relaxed);
  loop {
    let next = current.saturating_add(1);
    match counter.compare_exchange_weak(current, next, Ordering::Relaxed, Ordering::Relaxed) {
      Ok(_) => return,
      Err(observed) => current = observed,
    }
  }
}

/// Child configuration is resolved by the owner before any node starts.
pub(crate) fn configure_child(command: &mut std::process::Command, directory: &Path) {
  command.env("ISOS_LOG_DIR", directory);
  for (key, default) in [
    ("ISOS_LOG_LEVEL", "info"),
    ("ISOS_LOG_DETAIL", "standard"),
    ("ISOS_LOG_FLOW_INTERVAL_MS", "1000"),
    ("ISOS_LOG_MAX_BYTES", "8388608"),
    ("ISOS_LOG_BACKUPS", "5"),
  ] {
    command.env(
      key,
      std::env::var(key).unwrap_or_else(|_| default.to_owned()),
    );
  }
}

pub struct LogContext<'a> {
  pub run_id: Option<&'a str>,
  pub correlation_id: Option<&'a str>,
  pub node_path: Option<&'a str>,
  pub fields: Value,
}

#[derive(Clone)]
pub struct LogStore {
  root: PathBuf,
  state: PathBuf,
  data: PathBuf,
  deployment: String,
  runtime: PathBuf,
  max_bytes: u64,
  backups: u8,
  level: u8,
  policy: island_foundation::logging::LogPolicy,
  lock: Arc<Mutex<()>>,
  #[cfg(test)]
  suppression: Arc<Mutex<BTreeMap<String, (Instant, u32)>>>,
  losses: Arc<AtomicU64>,
}

fn token_valid(value: &str, max: usize) -> bool {
  !value.is_empty()
    && value.len() <= max
    && value
      .bytes()
      .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Query one existing correlation field; canonical IDs select their complete scope.
/// Legacy strings keep exact matching, and ancestry never grants owner authority.
struct CorrelationFilter<'a> {
  query: Option<&'a str>,
  scope: Option<island_foundation::identity::Id>,
}

impl<'a> CorrelationFilter<'a> {
  fn new(query: Option<&'a str>) -> Self {
    Self {
      query,
      scope: query.and_then(|value| island_foundation::identity::Id::parse(value).ok()),
    }
  }

  fn matches(&self, candidate: Option<&str>) -> bool {
    let Some(query) = self.query else { return true };
    candidate.is_some_and(|value| {
      value == query
        || self.scope.as_ref().is_some_and(|scope| {
          island_foundation::identity::Id::parse(value).is_ok_and(|id| scope.is_ancestor_of(&id))
        })
    })
  }
}

fn source_valid(source: &str) -> bool {
  token_valid(source, 48)
}

fn event_code_valid(code: &str) -> bool {
  !code.is_empty()
    && code.len() <= 64
    && code
      .bytes()
      .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

pub fn valid_source(source: &str) -> bool {
  source_valid(source) && !matches!(source, "all" | "services" | "events")
}

fn shared_lock() -> Arc<Mutex<()>> {
  static LOCK: OnceLock<Arc<Mutex<()>>> = OnceLock::new();
  LOCK.get_or_init(|| Arc::new(Mutex::new(()))).clone()
}

fn shared_losses(root: &Path) -> Arc<AtomicU64> {
  DEPLOYMENT_LOSSES
    .get_or_init(|| Mutex::new(BTreeMap::new()))
    .lock()
    .unwrap()
    .entry(root.to_path_buf())
    .or_insert_with(|| Arc::new(AtomicU64::new(0)))
    .clone()
}

pub use island_foundation::logging::level_rank;

#[cfg(test)]
fn private_dir(path: &Path) -> Result<()> {
  fs::create_dir_all(path)?;
  fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
  Ok(())
}

fn utc_timestamp() -> Result<String> {
  island_foundation::time::utc_timestamp().map_err(anyhow::Error::msg)
}

fn ordered_event(value: &Value) -> Result<Vec<u8>> {
  let mut event = value.clone();
  let source = value["source"].as_str().unwrap_or("manager");
  if source == "browser" {
    event["source"] = json!("isos.ui.browser@aether-v0.2.2");
  } else if !source.contains('@') {
    event["source"] = json!(format!("isos.runtime.{source}.event@aether-v0.2.2"));
  }
  event["core"] = json!("isos");
  if let Some(message) = event["message"].as_str() {
    event["message"] = json!(island_foundation::logging::sanitize_text(message, 4096));
  }
  Ok(serde_json::to_vec(&event)?)
}

pub fn jsonl_line(value: &Value) -> Result<String> {
  Ok(String::from_utf8(ordered_event(value)?)?)
}

pub(crate) fn terminal_line(value: &Value, color: bool) -> Result<String> {
  let line = readable_line(value)?;
  let line = line.trim_end();
  Ok(if color {
    island_foundation::logging::color_readable(line, value["level"].as_str().unwrap_or("info"))
  } else {
    line.to_owned()
  })
}

fn readable_line(value: &Value) -> Result<String> {
  island_foundation::logging::render_readable(value).map_err(anyhow::Error::msg)
}

fn owner_pool_line(
  core: &str,
  record: &Value,
  run_id: impl FnOnce() -> String,
) -> Result<Option<Vec<u8>>> {
  let source = record["source"]
    .as_str()
    .context("owner log source missing")?;
  ensure!(
    source
      .strip_prefix(core)
      .is_some_and(|suffix| suffix.starts_with('.'))
      && source.ends_with("@aether-v0.2.2"),
    "owner log source mismatch"
  );
  ensure!(
    core_files::has_event_code(record),
    "invalid owner log event code"
  );
  ensure!(
    matches!(record["level"].as_str(), Some("info" | "warn" | "error")),
    "invalid owner log level"
  );
  let timestamp = record["timestamp"]
    .as_str()
    .context("owner log timestamp missing")?;
  chrono::DateTime::parse_from_rfc3339(timestamp)?;
  ensure!(
    record["message"]
      .as_str()
      .is_some_and(|message| message.len() <= 4096),
    "invalid owner log message"
  );
  if matches!(
    record["fields"]["log_kind"].as_str(),
    Some("flow" | "detail")
  ) {
    return Ok(None);
  }
  let mut value = record.clone();
  if value["run_id"].is_null() {
    value["run_id"] = json!(run_id());
  }
  let mut line = serde_json::to_vec(&value)?;
  line.push(b'\n');
  ensure!(line.len() <= 8192, "owner log entry exceeds bound");
  Ok(Some(line))
}

impl LogStore {
  pub fn new(paths: &Paths, deployment: &str) -> Result<Self> {
    Self::try_new(paths, deployment, true).inspect_err(|_| saturating_increment(&WRITE_FAILED))
  }

  fn try_new(paths: &Paths, deployment: &str, initialize: bool) -> Result<Self> {
    ensure!(source_valid(deployment), "invalid deployment for logs");
    let max_bytes = std::env::var("ISOS_LOG_MAX_BYTES")
      .ok()
      .map(|v| v.parse())
      .transpose()?
      .unwrap_or(DEFAULT_MAX_BYTES);
    let backups = std::env::var("ISOS_LOG_BACKUPS")
      .ok()
      .map(|v| v.parse())
      .transpose()?
      .unwrap_or(DEFAULT_BACKUPS);
    let level = std::env::var("ISOS_LOG_LEVEL").unwrap_or_else(|_| "info".into());
    let level =
      level_rank(&level).context("ISOS_LOG_LEVEL must be trace, debug, info, warn, or error")?;
    ensure!(
      (65_536..=100_000_000).contains(&max_bytes),
      "ISOS_LOG_MAX_BYTES must be 65536..100000000"
    );
    ensure!(
      (1..=10).contains(&backups),
      "ISOS_LOG_BACKUPS must be 1..10"
    );
    let policy = island_foundation::logging::LogPolicy {
      level: std::env::var("ISOS_LOG_LEVEL").unwrap_or_else(|_| "info".into()),
      detail: std::env::var("ISOS_LOG_DETAIL").unwrap_or_else(|_| "standard".into()),
      flow_interval_ms: std::env::var("ISOS_LOG_FLOW_INTERVAL_MS")
        .ok()
        .map(|v| v.parse())
        .transpose()?
        .unwrap_or(1000),
    };
    policy.validate().map_err(anyhow::Error::msg)?;
    let root = layout::selected_path(paths, deployment)?;
    let state = paths.log_state(deployment);
    if !initialize {
      layout::inspect_directory(&root)?;
      layout::inspect_directory(&state)?;
    }
    let fresh_root = !state.exists()
      && !root.join("isos.jsonl").exists()
      && !paths
        .runtime
        .join(format!("{deployment}.owner-run.json"))
        .try_exists()?;
    if initialize {
      layout::directory(&root)?;
      layout::directory(&state)?;
      layout::directory(&state.join("owner-pool"))?;
      for core in ["eos", "ei"] {
        let file = OpenOptions::new()
          .create(true)
          .append(true)
          .mode(0o600)
          .open(state.join("owner-pool").join(format!("{core}.jsonl")))?;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
      }
      let file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(root.join("isos.jsonl"))?;
      file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    let store = Self {
      root: root.clone(),
      state,
      data: paths.data.clone(),
      deployment: deployment.to_owned(),
      runtime: paths.runtime.clone(),
      max_bytes,
      backups,
      level,
      policy,
      lock: shared_lock(),
      #[cfg(test)]
      suppression: Arc::new(Mutex::new(BTreeMap::new())),
      losses: shared_losses(&root),
    };
    if initialize && let Err(error) = cursor::initialize(&store, fresh_root) {
      saturating_increment(&WRITE_FAILED);
      saturating_increment(&store.losses);
      eprintln!("isos cursor initialization failed: {error:#}");
    }
    Ok(store)
  }

  #[cfg(test)]
  pub(crate) fn with_policy(mut self, policy: island_foundation::logging::LogPolicy) -> Self {
    policy.validate().unwrap();
    self.level = level_rank(&policy.level).unwrap();
    self.policy = policy;
    self
  }

  pub fn root(&self) -> &Path {
    &self.root
  }

  pub fn state_root(&self) -> &Path {
    &self.state
  }

  #[cfg(test)]
  pub fn deployment(&self) -> &str {
    &self.deployment
  }

  /// A new manager launch owns replacement; reads and owner reattachment do not.
  pub fn begin_launch(paths: &Paths, deployment: &str) -> Result<Self> {
    let settings = layout::settings()?;
    let store = Self::new(paths, deployment)?;
    let mut keys = crate::runtime::owners::owner_services::selected_keys(paths, deployment);
    keys.extend(crate::runtime::owners::owner_services::running_keys(paths));
    let attached = keys.iter().any(|key| {
      let socket = crate::runtime::owners::owner_services::socket(paths, key);
      !matches!(island_foundation::bridge::connect_bounded(&socket, std::time::Duration::from_millis(100)),
        Err(error) if matches!(error.kind(),std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::NotFound))
    });
    if attached {
      layout::adopt_bootstrap(paths, &store)?;
      return Ok(store);
    }
    if paths
      .runtime
      .join(format!("{deployment}.owner-run.json"))
      .exists()
    {
      let run_id = store.current_run_id();
      if !run_id.starts_with('r')
        || dependent_stop::recover(paths, deployment, &run_id).outcome != "confirmed"
      {
        return Ok(store);
      }
    }
    match store.run_identity() {
      (None, "none") => {}
      (Some(run_id), "known")
        if dependent_stop::recover(paths, deployment, &run_id).outcome == "confirmed" =>
      {
        cursor::reset_confirmed_history(&store)?;
      }
      _ => return Ok(store),
    }
    let fresh_producers = settings.new_session();
    layout::begin(
      paths,
      deployment,
      settings,
      island_foundation::logging::WriteConfig {
        max_bytes: store.max_bytes,
        backups: store.backups,
      },
      &store.policy,
    )?;
    if fresh_producers {
      store.reset_owner_cursors()?;
    }
    let store = Self::new(paths, deployment)?;
    store.begin_manager_session()?;
    Ok(store)
  }

  fn reset_owner_cursors(&self) -> Result<()> {
    for entry in fs::read_dir(self.state.join("owner-pool"))? {
      let entry = entry?;
      let name = entry.file_name().to_string_lossy().into_owned();
      let Some(core) = name.strip_suffix(".cursor") else {
        continue;
      };
      ensure!(valid_source(core), "invalid owner source cursor identity");
      let metadata = fs::symlink_metadata(entry.path())?;
      ensure!(
        metadata.is_file() && metadata.nlink() == 1 && metadata.uid() == unsafe { libc::geteuid() },
        "unsafe owner source cursor"
      );
      crate::app::config::atomic_write(&entry.path(), b"0")?;
    }
    Ok(())
  }

  /// Keep selected owner records in IsOS storage for UI reconnection.
  pub fn append_owner_pool(&self, core: &str, records: &[Value]) -> Result<()> {
    ensure!(matches!(core, "eos" | "ei"), "invalid owner log core");
    let path = self.state.join("owner-pool").join(format!("{core}.jsonl"));
    let mut mismatches = 0;
    let run_id = std::cell::OnceCell::new();
    {
      let _guard = self.lock.lock().unwrap();
      for record in records {
        match owner_pool_line(core, record, || {
          run_id.get_or_init(|| self.current_run_id()).clone()
        }) {
          Ok(Some(line)) => self.append_file(&path, &line)?,
          Ok(None) => {}
          Err(_) => mismatches += 1,
        }
      }
    }
    if mismatches != 0 {
      let _ = self.append_diagnostic(
        "warn",
        "owner_log_records_skipped",
        &format!("Skipped {mismatches} invalid {core} owner log records"),
      );
    }
    Ok(())
  }

  /// Diagnostic scope during startup, before workers establish an active run.
  pub(crate) fn startup_scope_id(&self) -> String {
    self.current_run_id()
  }

  fn current_run_id(&self) -> String {
    let path = self
      .runtime
      .join(format!("{}.owner-run.json", self.deployment));
    OpenOptions::new()
      .read(true)
      .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
      .open(path)
      .ok()
      .and_then(|file| {
        let metadata = file.metadata().ok()?;
        if !metadata.is_file() || metadata.len() > 32_768 {
          return None;
        }
        let mut bytes = Vec::new();
        file.take(32_769).read_to_end(&mut bytes).ok()?;
        (bytes.len() <= 32_768).then_some(bytes)
      })
      .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
      .and_then(|value| {
        value["run_id"]
          .as_str()
          .filter(|id| id.starts_with('r') && token_valid(id, 64))
          .map(str::to_owned)
      })
      .unwrap_or_else(|| crate::runtime::manager::manager_session_id().to_owned())
  }

  #[cfg(test)]
  pub fn publish_run(&self, run_id: &str) -> Result<()> {
    cursor::publish_run(self, run_id)
  }

  pub fn inspect_run_identity(paths: &Paths, deployment: &str) -> (Option<String>, &'static str) {
    let Ok(store) = Self::try_new(paths, deployment, false) else {
      return (None, "unavailable");
    };
    if store.state.try_exists().is_ok_and(|exists| !exists)
      && store
        .root
        .join("isos.jsonl")
        .try_exists()
        .is_ok_and(|exists| !exists)
      && paths
        .runtime
        .join(format!("{deployment}.owner-run.json"))
        .try_exists()
        .is_ok_and(|exists| !exists)
    {
      return (None, "none");
    }
    store.run_identity()
  }

  pub fn run_identity(&self) -> (Option<String>, &'static str) {
    cursor::status(self)
  }

  pub fn manager_scope_id(&self) -> Option<String> {
    cursor::manager_scope_id(self)
  }

  pub fn begin_manager_session(&self) -> Result<()> {
    cursor::begin_manager_session(self)
  }

  #[cfg(test)]
  pub fn read_current(&self, query: CurrentQuery<'_>) -> std::result::Result<Value, CurrentError> {
    cursor::read_current(self, query)
  }

  pub fn read_local_current(
    &self,
    paths: &Paths,
    run_id: Option<&str>,
    query: CurrentQuery<'_>,
  ) -> std::result::Result<Value, CurrentError> {
    core_files::read_current(self, paths, run_id, query)
  }

  fn path(&self, source: &str) -> Result<PathBuf> {
    ensure!(source_valid(source), "invalid log source");
    Ok(self.root.join("isos.jsonl"))
  }

  fn append_file(&self, path: &Path, line: &[u8]) -> Result<()> {
    island_foundation::logging::append_bytes(
      path,
      line,
      island_foundation::logging::WriteConfig {
        max_bytes: self.max_bytes,
        backups: self.backups,
      },
    )?;
    Ok(())
  }

  pub fn append(&self, source: &str, level: &str, message: &str) -> Result<()> {
    self.append_event(source, level, "message", message)
  }

  /// Detailed owner-only diagnostics are kept outside the public event cursor.
  pub fn append_diagnostic(&self, level: &str, event_code: &str, message: &str) -> Result<()> {
    ensure!(event_code_valid(event_code), "invalid log event code");
    let rank = level_rank(level).context("invalid log level")?;
    if rank < self.level.min(2) {
      return Ok(());
    }
    let message = if message.len() > 4096 {
      &message[..message.floor_char_boundary(4096)]
    } else {
      message
    };
    let value = json!({"timestamp":utc_timestamp()?,"level":level,"source":"isos.runtime.manager.diagnostic@aether-v0.2.2","message":island_foundation::logging::sanitize_text(message,4096),"event_code":event_code,"run_id":self.current_run_id(),"fields":{"log_kind":"detail"}});
    let _guard = self.lock.lock().unwrap();
    self.append_record(&self.root.join("isos.jsonl"), &value)
  }

  #[cfg(test)]
  pub fn append_supervisor(
    &self,
    role: &str,
    level: &str,
    code: &str,
    message: &str,
  ) -> Result<()> {
    ensure!(
      source_valid(role) && event_code_valid(code),
      "invalid supervisor log identity"
    );
    self.append_process(role, level, code, message)
  }

  pub fn append_process(
    &self,
    process: &str,
    level: &str,
    code: &str,
    message: &str,
  ) -> Result<()> {
    ensure!(
      source_valid(process) && event_code_valid(code),
      "invalid process log identity"
    );
    let message = &message[..message.floor_char_boundary(4096)];
    let value = json!({"timestamp":utc_timestamp()?,"level":level,"source":format!("isos.runtime.{process}.event@aether-v0.2.2"),"event_code":code,"message":island_foundation::logging::sanitize_text(message,4096),"run_id":self.current_run_id(),"fields":{"log_kind":if matches!(code,"stdout"|"stderr") {"detail"} else {"status"}}});
    let _guard = self.lock.lock().unwrap();
    self.append_record(&self.root.join("isos.jsonl"), &value)
  }

  pub fn append_event(
    &self,
    source: &str,
    level: &str,
    event_code: &str,
    message: &str,
  ) -> Result<()> {
    self.append_event_context(
      source,
      level,
      event_code,
      message,
      LogContext {
        run_id: None,
        correlation_id: None,
        node_path: None,
        fields: json!({}),
      },
    )
  }

  pub fn append_event_context(
    &self,
    source: &str,
    level: &str,
    event_code: &str,
    message: &str,
    context: LogContext<'_>,
  ) -> Result<()> {
    self.append_context(source, level, event_code, message, context, false)
  }

  pub(crate) fn append_retained_event_context(
    &self,
    source: &str,
    level: &str,
    event_code: &str,
    message: &str,
    context: LogContext<'_>,
  ) -> Result<()> {
    self.append_context(source, level, event_code, message, context, true)
  }

  fn append_context(
    &self,
    source: &str,
    level: &str,
    event_code: &str,
    message: &str,
    context: LogContext<'_>,
    retain: bool,
  ) -> Result<()> {
    let LogContext {
      run_id,
      correlation_id,
      node_path,
      fields,
    } = context;
    ensure!(valid_source(source), "invalid log source");
    ensure!(event_code_valid(event_code), "invalid log event code");
    for id in [run_id, correlation_id].into_iter().flatten() {
      ensure!(token_valid(id, 64), "invalid log correlation ID");
    }
    ensure!(
      node_path.is_none_or(|path| event_policy::node_pointer(path, "isos")),
      "invalid log node path"
    );
    let object = fields.as_object().context("log fields must be an object")?;
    ensure!(object.len() <= 12, "too many log fields");
    ensure!(
      serde_json::to_vec(&fields)?.len() <= 4096,
      "log fields too large"
    );
    for (key, value) in object {
      ensure!(
        source_valid(key) && key.len() <= 48,
        "invalid log field name"
      );
      ensure!(
        value.is_null()
          || value.is_boolean()
          || value.is_number()
          || value
            .as_str()
            .is_some_and(|s| s.len() <= 256 && !s.chars().any(char::is_control)),
        "invalid log field value"
      );
    }
    let rank = level_rank(level).context("invalid log level")?;
    let skip_standard = rank < self.level.min(2)
      && !matches!(
        event_code,
        "deployment_starting"
          | "deployment_stopping"
          | "deployment_ready"
          | "deployment_failed"
          | "deployment_stopped"
          | "child_restart_attempt"
          | "child_restart_ready"
          | "package_load_failed"
          | "package_verified"
          | "events_suppressed"
      );
    if skip_standard && !retain {
      return Ok(());
    }
    let _guard = self.lock.lock().unwrap();
    let path = self.path(source)?;
    let message = if message.len() > 4096 {
      &message[..message.floor_char_boundary(4096)]
    } else {
      message
    };
    let mut safe_message = message.to_owned();
    let value = loop {
      let candidate = json!({"timestamp":utc_timestamp()?,"level":level,"source":source,
                "core":if source == "eos" || source == "bridge" || source == "config" { "eos" } else if source == "ei" { "ei" } else { "isos" },
                "node_path":node_path,"event_code":event_code,"message":safe_message,"pid":std::process::id(),
                "run_id":run_id.map(str::to_owned).unwrap_or_else(|| self.current_run_id()),"correlation_id":correlation_id,"fields":fields});
      if ordered_event(&candidate)?.len() < event_policy::MAX_STORED_LINE {
        break candidate;
      }
      ensure!(
        !safe_message.is_empty(),
        "log event exceeds stored line limit"
      );
      safe_message.pop();
    };
    let journal = retain
      .then(|| self.append_retained_record(event_code, &value))
      .transpose();
    if !skip_standard {
      self.append_record(&path, &value)?;
    }
    journal.map(|_| ())
  }

  fn append_record(&self, path: &Path, value: &Value) -> Result<()> {
    let mut line = ordered_event(value)?;
    line.push(b'\n');
    ensure!(
      line.len() <= event_policy::MAX_STORED_LINE,
      "log event exceeds stored line limit"
    );
    let stored: Value = serde_json::from_slice(&line)?;
    ensure!(
      path == self.root.join("isos.jsonl"),
      "invalid manager diagnostic sink"
    );
    let result = island_foundation::logging::append_record(
      &self.root,
      "isos",
      &stored,
      island_foundation::logging::WriteConfig {
        max_bytes: self.max_bytes,
        backups: self.backups,
      },
      &self.policy,
    )
    .map_err(anyhow::Error::from);
    if result.is_err() {
      saturating_increment(&WRITE_FAILED);
      saturating_increment(&self.losses);
    }
    result
  }

  #[cfg(test)]
  pub fn append_selected(&self, value: &Value) -> Result<()> {
    let source = value["source"].as_str().context("selected event source")?;
    ensure!(
      matches!(source, "eos" | "bridge" | "config" | "ei"),
      "invalid selected source"
    );
    level_rank(value["level"].as_str().context("selected event level")?)
      .context("selected event level")?;
    let code = value["event_code"]
      .as_str()
      .context("selected event code")?;
    let run_id = value["run_id"].as_str().context("selected event run")?;
    let eligible = matches!(code, "ei_discovery_lost" | "ei_execution_rejected");
    let terminal = code.ends_with("_stopped")
      || code.ends_with("_start_failed")
      || code.ends_with("_terminal")
      || code == "ei_operation_unknown";
    // Serialize admission and the append. A failed first write must not
    // become the representative event for the next sixty seconds.
    let _guard = self.lock.lock().unwrap();
    let mut summaries = Vec::new();
    let mut suppress = false;
    let mut pending_key = None;
    {
      let mut table = self.suppression.lock().unwrap();
      let now = Instant::now();
      if eligible {
        let key = format!(
          "{run_id}|{source}|{}|{code}|{}|{}",
          value["node_path"].as_str().unwrap_or(""),
          value["correlation_id"].as_str().unwrap_or(""),
          value["fields"]["reason_code"].as_str().unwrap_or("")
        );
        if let Some((at, count)) = table.get_mut(&key) {
          if now.duration_since(*at) < Duration::from_secs(60) {
            *count = count.saturating_add(1);
            suppress = true;
          } else {
            if *count > 0 {
              summaries.push((source.to_owned(), code.to_owned(), *count));
            }
            pending_key = Some((key, now));
          }
        } else if table.len() < 256 {
          pending_key = Some((key, now));
        }
      }
      if terminal {
        for (key, (_, count)) in table.iter_mut() {
          if key.starts_with(&format!("{run_id}|")) && *count > 0 {
            let parts: Vec<_> = key.split('|').collect();
            summaries.push((parts[1].to_owned(), parts[3].to_owned(), *count));
            *count = 0;
          }
        }
      }
    }
    if suppress {
      return Ok(());
    }
    for (suppressed_source, suppressed_event_code, count) in summaries {
      let summary = json!({"timestamp":utc_timestamp()?,
                "level":"info","source":"isos","core":"isos","node_path":null,
                "event_code":"events_suppressed","run_id":run_id,"correlation_id":null,
                "message":"Repeated child events suppressed","pid":std::process::id(),
                "fields":{"suppressed_source":suppressed_source,"suppressed_event_code":suppressed_event_code,"count":count}});
      let _ = self.append_record(&self.path("isos")?, &summary);
    }
    let result = self.append_record(&self.path(source)?, value);
    if result.is_ok()
      && let Some((key, now)) = pending_key
    {
      self.suppression.lock().unwrap().insert(key, (now, 0));
    }
    result
  }

  #[cfg(test)]
  fn append_raw(&self, path: &Path, raw: &[u8]) {
    let _guard = self.lock.lock().unwrap();
    if let Err(error) = self.append_file(path, raw) {
      saturating_increment(&WRITE_FAILED);
      saturating_increment(&self.losses);
      eprintln!("isos capture sink failed at {}: {error:#}", path.display());
    }
  }

  pub fn read(&self, source: &str, cursor: Option<&str>, limit: usize) -> Result<Value> {
    self.read_filtered(source, cursor, limit, None)
  }

  pub fn read_filtered(
    &self,
    source: &str,
    cursor: Option<&str>,
    limit: usize,
    min_level: Option<&str>,
  ) -> Result<Value> {
    ensure!((1..=200).contains(&limit), "log limit must be 1..200");
    let min_rank = min_level
      .map(|level| level_rank(level).context("invalid log level"))
      .transpose()?;
    let path = self.path(source)?;
    let mut file =
      File::open(&path).with_context(|| format!("log source {source} is unavailable"))?;
    let meta = file.metadata()?;
    // Inodes can be reused during rapid rotation. Birth time is stable
    // while a file is appended and changes when a replacement is created.
    let birth_ns = meta
      .created()
      .ok()
      .and_then(|created| created.duration_since(std::time::UNIX_EPOCH).ok())
      .map_or(0, |duration| duration.as_nanos());
    let identity = format!("{:x}-{:x}-{birth_ns:x}", meta.dev(), meta.ino());
    let mut offset = 0_u64;
    let mut rotated = false;
    if let Some(cursor) = cursor {
      let (id, position) = cursor.rsplit_once(':').context("invalid log cursor")?;
      let position = position
        .parse::<u64>()
        .context("invalid log cursor offset")?;
      if id == identity && position <= meta.len() {
        offset = position;
      } else {
        rotated = true;
      }
    }
    file.seek(SeekFrom::Start(offset))?;
    let mut reader = BufReader::new(file.take(MAX_READ_BYTES));
    let mut lines = Vec::new();
    let mut consumed = 0_u64;
    while lines.len() < limit {
      let mut raw = Vec::new();
      let size = reader.read_until(b'\n', &mut raw)?;
      if size == 0 {
        break;
      }
      if raw.last() != Some(&b'\n') && raw.len() == 8193 {
        break;
      }
      consumed += size as u64;
      if let Ok(value) = serde_json::from_slice::<Value>(&raw)
        && core_files::source_matches(
          source,
          value["core"].as_str().unwrap_or("isos"),
          value["source"].as_str().unwrap_or(""),
        )
        && min_rank.is_none_or(|rank| {
          value["level"]
            .as_str()
            .and_then(level_rank)
            .is_some_and(|level| level >= rank)
        })
      {
        lines.push(value);
      }
    }
    let next_cursor = format!("{identity}:{}", offset + consumed);
    Ok(json!({"lines":lines,"next_cursor":next_cursor,"rotated":rotated}))
  }

  pub fn tail_filtered(
    &self,
    source: &str,
    limit: usize,
    min_level: Option<&str>,
  ) -> Result<Vec<Value>> {
    core_files::tail(self, source, min_level.unwrap_or("trace"), limit)
  }
}

pub struct ChildAdmission {
  #[cfg(test)]
  #[expect(
    dead_code,
    reason = "test-only admission metadata retained for owner regression coverage"
  )]
  pub nodes: Option<Arc<BTreeSet<String>>>,
  #[cfg(test)]
  #[expect(
    dead_code,
    reason = "test-only admission metadata retained for owner regression coverage"
  )]
  pub skill_pins: BTreeSet<(String, String)>,
}

pub fn capture<R: std::io::Read + Send + 'static>(
  reader: R,
  store: LogStore,
  source: String,
  stream: &'static str,
  run_id: String,
  pid: u32,
  admission: Option<Arc<ChildAdmission>>,
) {
  std::thread::spawn(move || {
    capture_stream(
      reader,
      store,
      source,
      stream,
      &run_id,
      pid,
      admission.as_deref(),
    )
  });
}

/// The selected EOS stdout is inspected as raw bytes before any P06 log processing.
/// The channel receives one bounded transcript only after EOF; a descendant-held
/// writer therefore cannot accidentally satisfy the owner proof.
#[cfg(test)]
pub struct EosStdout {
  pub frame: Option<Vec<u8>>,
  pub at: Instant,
  pub eof: bool,
  pub invalid: bool,
}

#[cfg(test)]
pub fn capture_eos_stdout<R: Read + Send + 'static>(
  reader: R,
  store: LogStore,
  run_id: String,
  pid: u32,
) -> Receiver<EosStdout> {
  let (sender, receiver) = std::sync::mpsc::sync_channel(4);
  std::thread::spawn(move || {
    let raw_dir = store.root.join("capture");
    let raw_path = raw_dir.join("eos.stdout.txt");
    let raw_enabled = private_dir(&store.root.join("capture"))
      .and_then(|_| private_dir(&raw_dir))
      .is_ok();
    let mut reader = BufReader::new(reader);
    let mut count = 0;
    loop {
      let mut line = Vec::new();
      let result = Read::by_ref(&mut reader)
        .take(4097)
        .read_until(b'\n', &mut line);
      match result {
        Ok(0) => break,
        Err(_) => {
          let _ = sender.try_send(EosStdout {
            frame: None,
            at: Instant::now(),
            eof: false,
            invalid: true,
          });
          return;
        }
        Ok(_) => {
          let mut candidate = line
            .windows(b"eos_terminal_stop".len())
            .any(|bytes| bytes == b"eos_terminal_stop");
          let mut invalid = line.len() > 4096 || line.last() != Some(&b'\n');
          if line.last() != Some(&b'\n') {
            loop {
              let mut rest = Vec::new();
              match Read::by_ref(&mut reader)
                .take(4097)
                .read_until(b'\n', &mut rest)
              {
                Ok(0) | Err(_) => {
                  invalid = true;
                  break;
                }
                Ok(_) => {
                  if raw_enabled {
                    store.append_raw(&raw_path, &rest);
                  }
                  candidate |= rest
                    .windows(b"eos_terminal_stop".len())
                    .any(|bytes| bytes == b"eos_terminal_stop");
                  if rest.last() == Some(&b'\n') {
                    break;
                  }
                }
              }
            }
          }
          if candidate {
            count += 1;
            let _ = sender.try_send(EosStdout {
              frame: if !invalid && count <= 2 {
                Some(line.clone())
              } else {
                None
              },
              at: Instant::now(),
              eof: false,
              invalid: invalid || count > 2,
            });
          }
          if raw_enabled {
            store.append_raw(&raw_path, &line);
          }
        }
      }
    }
    let _ = (run_id, pid); // Pipe ownership is bound by its creating spawn.
    let _ = sender.try_send(EosStdout {
      frame: None,
      at: Instant::now(),
      eof: true,
      invalid: false,
    });
  });
  receiver
}

fn capture_stream<R: std::io::Read>(
  reader: R,
  store: LogStore,
  source: String,
  stream: &str,
  _run_id: &str,
  _pid: u32,
  _admission: Option<&ChildAdmission>,
) {
  read_bounded_lines(reader, |message| {
    let _ = store.append_process(
      &source,
      if stream == "stderr" { "warn" } else { "info" },
      stream,
      message,
    );
  });
}

fn read_bounded_lines(reader: impl Read, mut record: impl FnMut(&str)) {
  let mut reader = BufReader::new(reader);
  let mut discarding = false;
  loop {
    let mut raw = Vec::new();
    let Ok(size) = Read::by_ref(&mut reader)
      .take(4097)
      .read_until(b'\n', &mut raw)
    else {
      break;
    };
    if size == 0 {
      break;
    }
    let complete = raw.last() == Some(&b'\n');
    if discarding {
      if complete {
        discarding = false;
      }
      continue;
    }
    if !complete {
      discarding = true;
      continue;
    }
    let message = String::from_utf8_lossy(&raw);
    record(message.trim_end());
  }
}

#[cfg(test)]
mod readable_tests {
  use super::*;

  #[test]
  fn one_record_stays_on_one_readable_line() {
    let value = json!({"source":"isos.runtime.manager.diagnostic@aether-v0.2.2","level":"warn","timestamp":"2026-11-15T10:24:39.132Z","event_code":"owner_unavailable","message":"required owner\nis unavailable"});
    let line = readable_line(&value).unwrap();
    assert_eq!(line.lines().count(), 1);
    assert!(line.starts_with(
      "isos.runtime.manager.diagnostic@IsOS-aether-v0.2.2[WARN][2026-11-15T10:24:39.132Z]: "
    ));
    assert!(line.contains("required owner\\nis unavailable"));
  }
}
