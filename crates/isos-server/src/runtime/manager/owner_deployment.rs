//! Durable identity for the two independently supervised owner workers.
use super::*;
use crate::domain::graph::multi_eos::source_bindings;
use sha2::{Digest, Sha256};
use std::{
  os::{
    fd::AsRawFd,
    unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
  },
  path::{Path, PathBuf},
};
use std::sync::{
  Arc, Mutex, OnceLock,
  atomic::{AtomicBool, Ordering},
};

// Owner lifecycle fields plus up to the package manager's 256 exact receipts.
const MAX_OWNER_RECEIPT_BYTES: u64 = 128 * 1024;

struct StartupControl {
  cancel: AtomicBool,
  phase: Mutex<String>,
}

fn startups() -> &'static Mutex<std::collections::BTreeMap<String, Arc<StartupControl>>> {
  static STARTUPS: OnceLock<Mutex<std::collections::BTreeMap<String, Arc<StartupControl>>>> =
    OnceLock::new();
  STARTUPS.get_or_init(|| Mutex::new(std::collections::BTreeMap::new()))
}

pub(super) fn register_startup(name: &str) -> Result<()> {
  let mut active = startups()
    .lock()
    .map_err(|_| anyhow::anyhow!("startup registry poisoned"))?;
  ensure!(
    !active.contains_key(name),
    "deployment startup is already in progress"
  );
  active.insert(
    name.into(),
    Arc::new(StartupControl {
      cancel: AtomicBool::new(false),
      phase: Mutex::new("checking_source".into()),
    }),
  );
  Ok(())
}

pub(super) fn finish_startup(name: &str) {
  if let Ok(mut active) = startups().lock() {
    active.remove(name);
  }
}

pub(super) fn cancel_startup(name: &str) {
  if let Ok(active) = startups().lock()
    && let Some(control) = active.get(name)
  {
    control.cancel.store(true, Ordering::SeqCst);
  }
}

pub(super) fn cancel_all_startups_and_wait() -> Result<()> {
  {
    let active = startups()
      .lock()
      .map_err(|_| anyhow::anyhow!("startup registry poisoned"))?;
    for control in active.values() {
      control.cancel.store(true, Ordering::SeqCst);
    }
  }
  let deadline = Instant::now() + Duration::from_secs(5);
  loop {
    if startups()
      .lock()
      .map_err(|_| anyhow::anyhow!("startup registry poisoned"))?
      .is_empty()
    {
      return Ok(());
    }
    ensure!(
      Instant::now() < deadline,
      "startup cancellation did not finish before manager shutdown"
    );
    std::thread::sleep(Duration::from_millis(20));
  }
}

fn startup_control(name: &str) -> Option<Arc<StartupControl>> {
  startups().lock().ok()?.get(name).cloned()
}

fn startup_phase(name: &str, phase: impl Into<String>) {
  if let Some(control) = startup_control(name)
    && let Ok(mut current) = control.phase.lock()
  {
    *current = phase.into();
  }
}

struct ReceiptLock(fs::File);

impl ReceiptLock {
  fn take(paths: &config::Paths, name: &str) -> Result<Self> {
    fs::create_dir_all(&paths.runtime)?;
    let file = fs::OpenOptions::new()
      .create(true)
      .truncate(false)
      .read(true)
      .write(true)
      .mode(0o600)
      .open(paths.runtime.join(format!("{name}.owner-run.lock")))?;
    ensure!(
      unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } == 0,
      "cannot lock owner-run receipt"
    );
    Ok(Self(file))
  }
}

impl Drop for ReceiptLock {
  fn drop(&mut self) {
    unsafe {
      libc::flock(self.0.as_raw_fd(), libc::LOCK_UN);
    }
  }
}

fn state_path(paths: &config::Paths, name: &str) -> std::path::PathBuf {
  paths.runtime.join(format!("{name}.owner-run.json"))
}

fn ensure_retired_ui_stopped(paths: &config::Paths, name: &str) -> Result<()> {
  // A receipt means the prior manager may still own a child. Never treat
  // this evidence as an empty owner set or attempt the retired protocol.
  let path = paths.runtime.join(format!("{name}.isos-external.json"));
  match fs::symlink_metadata(path) {
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
    Err(error) => Err(error.into()),
    Ok(_) => anyhow::bail!(
      "retired IsOS UI worker receipt remains; stop this deployment using the previous IsOS version"
    ),
  }
}

fn last_stop_path(paths: &config::Paths, name: &str) -> std::path::PathBuf {
  paths.runtime.join(format!("{name}.last-owner-stop.json"))
}

fn emergency_marker_path(paths: &config::Paths, name: &str) -> std::path::PathBuf {
  paths.runtime.join(format!("{name}.emergency-stopped"))
}

fn cross_owner_edges(graph: &Value, source_core: &str, target_core: &str) -> Vec<Value> {
  let mut edges = Vec::new();
  let Some(layers) = graph["cores"][target_core]["layers"].as_object() else {
    return edges;
  };
  for (layer, layer_value) in layers {
    let Some(groups) = layer_value["groups"].as_object() else {
      continue;
    };
    for (group, group_value) in groups {
      let Some(nodes) = group_value["nodes"].as_object() else {
        continue;
      };
      for (node_id, node) in nodes {
        let Some(inputs) = node["inputs"].as_object() else {
          continue;
        };
        for (input, binding) in inputs {
          for binding in source_bindings(binding) {
            let (Some(source), Some(output)) =
              (binding["node"].as_str(), binding["output"].as_str())
            else {
              continue;
            };
            if source.split('/').next() == Some(source_core) {
              edges.push(json!({"source":source,"output":output,
                "target":format!("{target_core}/{layer}/{group}/{node_id}"),"input":input}));
            }
          }
        }
      }
    }
  }
  edges
}

fn multi_cross_owner_edges(
  graph: &Value,
  source_core: &str,
  target_core: &str,
  instance_id: &str,
) -> Vec<Value> {
  let mut edges = Vec::new();
  let target_layers = if target_core == "eos" {
    &graph["eos_instances"][instance_id]["layers"]
  } else {
    &graph["cores"][target_core]["layers"]
  };
  let Some(layers) = target_layers.as_object() else {
    return edges;
  };
  for (layer, layer_value) in layers {
    let Some(groups) = layer_value["groups"].as_object() else {
      continue;
    };
    for (group, group_value) in groups {
      let Some(nodes) = group_value["nodes"].as_object() else {
        continue;
      };
      for (node_id, node) in nodes {
        let Some(inputs) = node["inputs"].as_object() else {
          continue;
        };
        for (input, binding) in inputs {
          for binding in source_bindings(binding) {
            let (Some(source), Some(output)) =
              (binding["node"].as_str(), binding["output"].as_str())
            else {
              continue;
            };
            if source_core == "eos" {
              let prefix = format!("eos/{instance_id}/");
              let Some(local_source) = source.strip_prefix(&prefix) else {
                continue;
              };
              edges.push(
                json!({"source":format!("eos/{local_source}"),"source_identity":source,"output":output,
                "target":format!("{target_core}/{layer}/{group}/{node_id}"),"input":input}),
              );
            } else if source.split('/').next() == Some(source_core) {
              edges.push(json!({"source":source,"output":output,
                "target":format!("eos/{instance_id}/{layer}/{group}/{node_id}"),"input":input}));
            }
          }
        }
      }
    }
  }
  edges
}

pub(crate) fn selected_owner_cores(graph: &Value) -> Vec<String> {
  let mut cores = if graph["version"] == "0.3.1" {
    graph["eos_instances"]
      .as_object()
      .into_iter()
      .flat_map(|instances| instances.keys().map(|id| format!("eos-{id}")))
      .collect::<Vec<_>>()
  } else {
    vec!["eos".into()]
  };
  if crate::domain::graph::graph_contract::ei_owner_selected(graph) {
    cores.push("ei".into());
  }
  cores
}

pub(crate) fn package_service_name(name: &str, instance_id: &str) -> String {
  format!("{name}-eos-{instance_id}")
}

fn selected_eos_ids(graph: &Value) -> Vec<String> {
  graph["eos_instances"]
    .as_object()
    .into_iter()
    .flat_map(|instances| instances.keys().cloned())
    .collect()
}

fn valid_instance_id(id: &str) -> bool {
  !id.is_empty()
    && id.len() <= 48
    && id
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn valid_owner_key(key: &str) -> bool {
  matches!(key, "ei" | "eos") || key.strip_prefix("eos-").is_some_and(valid_instance_id)
}

pub(crate) fn emergency_stopped(paths: &config::Paths, name: &str) -> bool {
  fs::read(emergency_marker_path(paths, name)).is_ok_and(|bytes| bytes == b"emergency_stop_v1")
    && interrupted_receipt(paths, name).is_ok_and(|receipt| receipt.is_none())
}

pub(super) fn is_current(source: &str) -> bool {
  serde_json::from_str::<Value>(source).is_ok_and(|graph| {
    if graph["version"] == "0.3.1" {
      crate::domain::graph::multi_eos::to_multi_internal(&graph).is_ok()
    } else {
      graph["version"] == graph_contract::SAVED_VERSION
        && graph_contract::to_internal(&graph).is_ok()
    }
  })
}

pub(crate) fn selected(paths: &config::Paths, name: &str) -> Result<Option<Value>> {
  match fs::read(state_path(paths, name)) {
    Ok(bytes) => {
      let receipt = serde_json::from_slice(&bytes)?;
      ensure!(
        valid_core_sessions(&receipt),
        "invalid owner-run core sessions"
      );
      Ok(Some(receipt))
    }
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
    Err(error) => Err(error.into()),
  }
}

/// Cheap durable admission fence for a previously admitted camera lease.
/// Stop persists pending before contacting owners; owner service still checks live health.
pub(crate) fn data_admitted(
  paths: &config::Paths,
  name: &str,
  run_id: &str,
  revision: &str,
) -> Result<bool> {
  if emergency_marker_path(paths, name).exists() {
    return Ok(false);
  }
  Ok(selected(paths, name)?.is_some_and(|state| {
    state["run_id"] == run_id
      && state["revision"] == revision
      && state["pending"] == false
      && state["stopped"].as_array().is_some_and(Vec::is_empty)
  }))
}

fn interrupted_receipt(paths: &config::Paths, name: &str) -> Result<Option<Vec<u8>>> {
  read_owner_receipt(state_path(paths, name))
}

fn read_owner_receipt(path: std::path::PathBuf) -> Result<Option<Vec<u8>>> {
  let metadata = match fs::symlink_metadata(&path) {
    Ok(metadata) => metadata,
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
    Err(error) => return Err(error.into()),
  };
  ensure!(
    metadata.file_type().is_file()
      && metadata.uid() == unsafe { libc::geteuid() }
      && metadata.nlink() == 1
      && metadata.permissions().mode() & 0o7777 == 0o600
      && metadata.len() <= MAX_OWNER_RECEIPT_BYTES,
    "unsafe owner-run receipt"
  );
  let file = fs::OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
    .open(path)?;
  let opened = file.metadata()?;
  ensure!(
    metadata.ino() == opened.ino() && metadata.dev() == opened.dev(),
    "owner-run receipt changed while opening"
  );
  let mut bytes = Vec::new();
  file
    .take(MAX_OWNER_RECEIPT_BYTES + 1)
    .read_to_end(&mut bytes)?;
  ensure!(
    bytes.len() as u64 <= MAX_OWNER_RECEIPT_BYTES,
    "owner-run receipt changed while read"
  );
  let value: Value = serde_json::from_slice(&bytes)?;
  ensure!(
    value.as_object().is_some_and(|fields| {
      fields.len()
        == 5
          + usize::from(fields.contains_key("eos_instances"))
          + usize::from(fields.contains_key("stop_requested"))
          + usize::from(fields.contains_key("core_sessions"))
          + usize::from(fields.contains_key("package_inventory"))
        && fields
          .get("stop_requested")
          .is_none_or(|value| value == true)
        && fields.contains_key("run_id")
        && fields.contains_key("revision")
        && fields.contains_key("pending")
        && fields.contains_key("attempted")
        && fields.contains_key("stopped")
    }) && value["run_id"].as_str().is_some_and(|id| {
      id.starts_with('r')
        && id.len() <= 64
        && id
          .bytes()
          .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    }) && value["revision"]
      .as_str()
      .is_some_and(|revision| revision.len() == 64
        && revision
          .bytes()
          .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
      && valid_core_sessions(&value)
      && value["pending"].is_boolean()
      && value["attempted"].as_array().is_some_and(|items| items
        .iter()
        .all(|item| item.as_str().is_some_and(valid_owner_key)))
      && value["stopped"].as_array().is_some_and(|items| items
        .iter()
        .all(|item| item.as_str().is_some_and(valid_owner_key)))
      && value
        .get("package_inventory")
        .is_none_or(crate::domain::graph::generated::valid_package_inventory)
      && value
        .get("eos_instances")
        .is_none_or(|instances| instances.is_null()
          || instances.as_array().is_some_and(|items| items
            .iter()
            .all(|item| item.as_str().is_some_and(valid_instance_id)))),
    "invalid owner-run receipt"
  );
  Ok(Some(bytes))
}

pub(crate) fn interrupted_run_id(paths: &config::Paths, name: &str) -> Result<Option<String>> {
  interrupted_receipt(paths, name)?.map_or(Ok(None), |bytes| {
    let value: Value = serde_json::from_slice(&bytes)?;
    Ok(value["run_id"].as_str().map(str::to_owned))
  })
}

/// Persist the operator's recovery decision before retiring an unconfirmed receipt.
pub(crate) fn publish_operator_recovery(
  paths: &config::Paths,
  name: &str,
  run_id: &str,
) -> Result<()> {
  let _lock = ReceiptLock::take(paths, name)?;
  ensure!(
    super::socket::manager_absent(paths),
    "stop the IsOS manager before operator recovery"
  );
  let bytes = interrupted_receipt(paths, name)?.context("owner-run receipt is absent")?;
  let receipt: Value = serde_json::from_slice(&bytes)?;
  ensure!(receipt["run_id"] == run_id, "owner-run identity changed");
  let record = json!({
    "schema_version": 1,
    "deployment": name,
    "run_id": run_id,
    "revision": receipt["revision"],
    "receipt_sha256": hex::encode(Sha256::digest(&bytes)),
    "recovery_method": "operator_attestation"
  });
  let audit = paths
    .data
    .join("stops")
    .join(name)
    .join(format!("{run_id}.operator-recovery.json"));
  ensure!(
    interrupted_receipt(paths, name)?.as_deref() == Some(bytes.as_slice()),
    "owner-run receipt changed during recovery"
  );
  ensure!(
    fs::symlink_metadata(&audit).is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound),
    "owner-run recovery already recorded"
  );
  config::atomic_write(&audit, &serde_json::to_vec(&record)?)?;
  fs::remove_file(state_path(paths, name))?;
  Ok(())
}

/// Retire an interrupted receipt only after the emergency process sweep succeeds.
/// This audit records an unproven physical outcome; it is not owner Stop proof.
pub(crate) fn publish_emergency_recovery(paths: &config::Paths, name: &str) -> Result<()> {
  let _lock = ReceiptLock::take(paths, name)?;
  ensure!(
    super::socket::manager_absent(paths),
    "IsOS manager remains available after emergency Stop"
  );
  let Some(bytes) = interrupted_receipt(paths, name)? else {
    config::atomic_write(&emergency_marker_path(paths, name), b"emergency_stop_v1")?;
    return Ok(());
  };
  let receipt: Value = serde_json::from_slice(&bytes)?;
  let run_id = receipt["run_id"]
    .as_str()
    .context("owner-run ID is absent")?;
  let record = json!({
    "schema_version": 1,
    "deployment": name,
    "run_id": run_id,
    "revision": receipt["revision"],
    "receipt_sha256": hex::encode(Sha256::digest(&bytes)),
    "recovery_method": "emergency_signal_unproven",
    "physical_safety": "unproven"
  });
  let audit = paths
    .data
    .join("stops")
    .join(name)
    .join(format!("{run_id}.emergency-stop.json"));
  ensure!(
    interrupted_receipt(paths, name)?.as_deref() == Some(bytes.as_slice()),
    "owner-run receipt changed during emergency Stop"
  );
  ensure!(
    fs::symlink_metadata(&audit).is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound),
    "emergency Stop was already recorded"
  );
  config::atomic_write(&audit, &serde_json::to_vec(&record)?)?;
  fs::remove_file(state_path(paths, name))?;
  config::atomic_write(&emergency_marker_path(paths, name), b"emergency_stop_v1")?;
  Ok(())
}

fn valid_core_sessions(receipt: &Value) -> bool {
  let Some(sessions) = receipt.get("core_sessions") else {
    return true;
  };
  let Some(sessions) = sessions.as_object() else {
    return false;
  };
  let Some(attempted) = receipt["attempted"].as_array() else {
    return false;
  };
  let mut configured = std::collections::BTreeSet::from(["isos".to_owned()]);
  if let Some(instances) = receipt["eos_instances"].as_array() {
    for instance in instances {
      let Some(instance) = instance.as_str().filter(|id| valid_instance_id(id)) else {
        return false;
      };
      configured.insert(format!("eos-{instance}"));
    }
  } else {
    configured.insert("eos".to_owned());
  }
  if sessions.contains_key("ei") {
    configured.insert("ei".to_owned());
  }
  let mut unique = std::collections::BTreeSet::new();
  configured.len() == sessions.len()
    && sessions.iter().all(|(core, id)| {
      configured.contains(core)
        && id
          .as_str()
          .is_some_and(|id| island_foundation::identity::Id::parse(id).is_ok() && unique.insert(id))
    })
    && attempted.iter().all(|core| {
      core
        .as_str()
        .is_some_and(|core| valid_owner_key(core) && sessions.contains_key(core))
    })
    && (receipt["pending"] == true
      || sessions
        .keys()
        .all(|core| core == "isos" || attempted.iter().any(|owner| owner == core)))
}

fn new_core_session() -> Result<String> {
  Ok(
    island_foundation::identity::Id::random()
      .map_err(|error| anyhow::anyhow!("allocate core session identity: {error}"))?
      .to_string(),
  )
}

fn call(paths: &config::Paths, core: &str, request: Value) -> Result<Value> {
  let reply = crate::runtime::owners::owner_services::setup(paths, core, &request)?;
  let expected_core = if core.starts_with("eos-") {
    "eos"
  } else {
    core
  };
  ensure!(
    reply["ok"] == true && reply["core"] == expected_core,
    "{core} owner rejected {}: {}",
    request["op"],
    reply
  );
  ensure!(
    request
      .get("session_id")
      .is_none_or(|id| reply["session_id"] == *id),
    "{core} owner replied with a mismatched core session"
  );
  Ok(reply)
}

fn identity_request(core: &str, op: &str, state: &Value) -> Value {
  let mut request = json!({"core":if core.starts_with("eos-") {"eos"} else {core},"op":op,"run_id":state["run_id"],"revision":state["revision"]});
  if let Some(session_id) = state["core_sessions"].get(core) {
    request["session_id"] = session_id.clone();
  }
  request
}

#[derive(Debug)]
pub(super) struct OwnerRunConflict {
  pub core: String,
  pub run_id: Value,
  pub revision: Value,
}

impl std::fmt::Display for OwnerRunConflict {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(
      f,
      "{} owner still holds a run; resolve its Stop proof before starting a new run",
      self.core
    )
  }
}

impl std::error::Error for OwnerRunConflict {}

fn ensure_idle_owner(core: &str, health: &Value) -> Result<()> {
  if !health["run_id"].is_null() || !health["revision"].is_null() {
    return Err(anyhow::Error::new(OwnerRunConflict {
      core: core.to_owned(),
      run_id: health["run_id"].clone(),
      revision: health["revision"].clone(),
    }));
  }
  Ok(())
}

fn ensure_selected_owners_idle(paths: &config::Paths, graph: &Value) -> Result<()> {
  for core in selected_owner_cores(graph) {
    let health = crate::runtime::owners::owner_services::selected_identity(paths, &core)
      .with_context(|| format!("{core} owner health unavailable before Run"))?;
    ensure_idle_owner(&core, &health)?;
    ensure!(
      health.get("session_id").is_some()
        && health["data_session_version"] == island_foundation::contract::PEER_SESSION_VERSION,
      "{core} owner does not support session-fenced data; stop the old owner and restart with the matching build"
    );
  }
  Ok(())
}

fn read_run_graph(
  paths: &config::Paths,
  name: &str,
  expected: Option<&str>,
) -> Result<(PathBuf, String, Value)> {
  let graph_path = paths.node_graph_path(name);
  let source = fs::read_to_string(&graph_path)?;
  ensure!(is_current(&source), "saved graph is not a three-core graph");
  let revision = graph_contract::revision(source.as_bytes());
  if let Some(expected) = expected {
    ensure!(
      expected == revision,
      "saved graph revision changed; reload before run"
    );
  }
  let graph = graph_contract::parse(source.as_bytes())?.value;
  Ok((graph_path, revision, graph))
}

fn verify_run_graph(
  paths: &config::Paths,
  name: &str,
  expected_path: &Path,
  expected_revision: &str,
) -> Result<()> {
  let current = paths.node_graph_path(name);
  ensure!(
    current == expected_path,
    "saved graph binding changed; reload before run"
  );
  ensure!(
    starter::revision(&current)? == expected_revision,
    "saved graph revision changed; reload before run"
  );
  Ok(())
}

fn preflight_available_owners(paths: &config::Paths, graph: &Value) -> Result<()> {
  // An owner can still be offline before explicit launch. Its health is
  // mandatory at the Run boundary following validation.
  for core in selected_owner_cores(graph) {
    if let Ok(health) = crate::runtime::owners::owner_services::selected_identity(paths, &core) {
      ensure_idle_owner(&core, &health)?;
    }
  }
  Ok(())
}

fn prepare_run_graph(
  paths: &config::Paths,
  name: &str,
  graph_path: &Path,
  revision: &str,
  control: Option<&Arc<StartupControl>>,
) -> Result<()> {
  ensure!(
    !control.is_some_and(|control| control.cancel.load(Ordering::SeqCst)),
    "deployment startup cancelled"
  );
  startup_phase(name, "validating_graph");
  tracing::info!(
    event_code = "deployment_graph_validation_started",
    "Validating deployment graph before owner start"
  );
  // prepare_run validates the saved graph and compares its rendered snapshot.
  // Repeating graph Apply preparation here doubles owner and package reads.
  core_setup::prepare_run(paths, name, revision)?;
  ensure!(
    paths.node_graph_path(name) == graph_path,
    "saved graph binding changed; reload before run"
  );
  ensure!(
    starter::revision(graph_path)? == revision,
    "saved graph revision changed during core setup"
  );
  Ok(())
}

fn owner_stop_terminal(receipt: &Value, complete: bool) -> Value {
  if receipt["pending"] != true
    || (receipt["stop_requested"] != true
      && !receipt["stopped"]
        .as_array()
        .is_some_and(|ids| !ids.is_empty()))
  {
    return Value::Null;
  }
  let stopped = receipt["stopped"].as_array();
  let acknowledged = |id: &Value| stopped.is_some_and(|list| list.contains(id));
  let attempted = receipt["attempted"].as_array();
  let confirmed = complete && attempted.is_some_and(|ids| ids.iter().all(acknowledged));
  // Preserve the acknowledgment order of a completed Stop receipt.
  let processes = (if confirmed { stopped } else { attempted })
    .into_iter()
    .flatten()
    .map(|id| {
      let ok = acknowledged(id);
      json!({"id":id, "outcome":if ok { "confirmed" } else { "unknown" },
      "reason_code":if ok { None } else { Some("stop_interrupted") }})
    })
    .collect::<Vec<_>>();
  json!({"outcome":if confirmed { "confirmed" } else { "unknown" },
    "run_id":receipt["run_id"], "reason_code":if confirmed { None } else { Some("stop_interrupted") },
    "processes":processes})
}

fn completed_owner_stop(paths: &config::Paths, name: &str) -> Result<Value> {
  if emergency_stopped(paths, name) {
    return Ok(Value::Null);
  }
  let Some(bytes) = read_owner_receipt(last_stop_path(paths, name))? else {
    return Ok(Value::Null);
  };
  Ok(owner_stop_terminal(&serde_json::from_slice(&bytes)?, true))
}

/// An active receipt without a Stop request returns Some(null); legacy recovery
/// applies only when neither an active nor completed owner receipt exists.
pub(crate) fn offline_owner_stop(paths: &config::Paths, name: &str) -> Result<Option<Value>> {
  ensure_retired_ui_stopped(paths, name)?;
  if let Some(bytes) = interrupted_receipt(paths, name)? {
    return Ok(Some(owner_stop_terminal(
      &serde_json::from_slice(&bytes)?,
      false,
    )));
  }
  let terminal = completed_owner_stop(paths, name)?;
  Ok((!terminal.is_null()).then_some(terminal))
}

pub(crate) fn status(paths: &config::Paths, name: &str) -> Result<Value> {
  ensure_retired_ui_stopped(paths, name)?;
  let saved_revision = starter::revision(&paths.node_graph_path(name)).ok();
  if let Some(control) = startup_control(name) {
    let phase = control
      .phase
      .lock()
      .map_err(|_| anyhow::anyhow!("startup phase poisoned"))?
      .clone();
    return Ok(
      json!({"schema_version":"0.1.0","saved_revision":saved_revision,
      "active_revision":null,"state":if control.cancel.load(Ordering::SeqCst) {"stopping"} else {"starting"},
      "startup_phase":phase,"last_error":null,"packages":[],"processes":[],
      "run_id":null,"run_id_state":"unknown","terminal":null}),
    );
  }
  let Some(state) = selected(paths, name)? else {
    let terminal = completed_owner_stop(paths, name)?;
    return Ok(
      json!({"schema_version":"0.1.0","saved_revision":saved_revision,"active_revision":null,"state":"stopped","last_error":null,"packages":[],"processes":[],"run_id":null,"run_id_state":"unknown","terminal":terminal}),
    );
  };
  let mut processes = Vec::new();
  let mut healthy = state["pending"] != true;
  let mut failures = Vec::new();
  let run_id = state["run_id"].as_str().context("run ID is missing")?;
  let revision = state["revision"]
    .as_str()
    .context("run revision is missing")?;
  // These are independent read-only checks. Keep their replies ordered for callers,
  // but do not make a slow owner hold up every other health check in the queue.
  let attempted = state["attempted"]
    .as_array()
    .into_iter()
    .flatten()
    .filter_map(Value::as_str)
    .map(str::to_owned)
    .collect::<Vec<_>>();
  let (owner_results, services_result) = std::thread::scope(|scope| {
    let owners = attempted
      .iter()
      .map(|core| {
        let request = identity_request(core, "status", &state);
        scope.spawn(move || call(paths, core, request))
      })
      .collect::<Vec<_>>();
    let services = scope.spawn(|| super::package_services::status(paths, name, run_id, revision));
    (
      owners
        .into_iter()
        .map(|handle| {
          handle
            .join()
            .unwrap_or_else(|_| Err(anyhow::anyhow!("owner status probe panicked")))
        })
        .collect::<Vec<_>>(),
      services
        .join()
        .unwrap_or_else(|_| Err(anyhow::anyhow!("package service status probe panicked"))),
    )
  });
  for (core, result) in attempted.iter().zip(owner_results) {
    if state["stopped"]
      .as_array()
      .is_some_and(|items| items.iter().any(|item| item == core))
    {
      healthy = false;
      processes.push(json!({"id":core,"core":core,"state":"stopped"}));
      continue;
    }
    match result {
      Ok(reply) => {
        let state_name = reply["state"].as_str().unwrap_or("unknown");
        healthy &= matches!(state_name, "running" | "ready");
        processes.push(json!({"id":core,"core":core,"state":state_name,"health":reply}));
      }
      Err(error) => {
        healthy = false;
        failures.push(format!("{core}: {error}"));
        processes
          .push(json!({"id":core,"core":core,"state":"unavailable","error":error.to_string()}));
      }
    }
  }
  match services_result {
    Ok(services) => {
      healthy &= services["ready"] == true;
      if let Some(children) = services["children"].as_array() {
        processes.extend(children.iter().cloned());
      }
    }
    Err(error) => {
      healthy = false;
      failures.push(format!("package services: {error}"));
      processes.push(json!({"id":"isos-package-services","core":"isos","state":"unavailable","error":error.to_string()}));
    }
  }
  if let Some(ids) = state["eos_instances"].as_array() {
    for id in ids.iter().filter_map(Value::as_str) {
      let service_name = package_service_name(name, id);
      match super::package_services::status(paths, &service_name, run_id, revision) {
        Ok(services) => {
          healthy &= services["ready"] == true;
          if let Some(children) = services["children"].as_array() {
            processes.extend(children.iter().cloned());
          }
        }
        Err(error) => {
          healthy = false;
          failures.push(format!("package services {id}: {error}"));
        }
      }
    }
  }
  // Owner-managed entries are not automatically restarted within a run. Keep
  // the required client field even for owner and package-service projections.
  for process in &mut processes {
    if let Some(fields) = process.as_object_mut() {
      fields.entry("restarts").or_insert(json!(0));
    }
  }
  Ok(
    json!({"schema_version":"0.1.0","saved_revision":saved_revision,"active_revision":state["revision"],"state":if healthy {"running"} else {"degraded"},"last_error":if healthy {Value::Null} else if failures.is_empty() {json!("deployment startup or owner Stop is incomplete")} else {json!(failures.join("; "))},"data_admission_open":state["pending"] == false && state["stopped"].as_array().is_some_and(Vec::is_empty),"packages":[],"processes":processes,"run_id":state["run_id"],"core_sessions":state["core_sessions"],"run_id_state":"known","terminal":owner_stop_terminal(&state, false)}),
  )
}

pub(crate) fn stop(paths: &config::Paths, name: &str) -> Result<Value> {
  let _lock = ReceiptLock::take(paths, name)?;
  stop_unlocked(paths, name)
}

pub(crate) fn stop_dispatcher(
  paths: &config::Paths,
  name: &str,
  expected_revision: &str,
  instance_id: &str,
  dispatcher_id: &str,
) -> Result<Value> {
  let _lock = ReceiptLock::take(paths, name)?;
  ensure!(
    valid_instance_id(instance_id) && valid_instance_id(dispatcher_id),
    "invalid dispatcher identity"
  );
  let state = selected(paths, name)?.context("deployment is not running")?;
  ensure!(
    state["pending"] == false && state["revision"] == expected_revision,
    "active run revision differs"
  );
  let owner_key = format!("eos-{instance_id}");
  ensure!(
    state["attempted"]
      .as_array()
      .is_some_and(|items| items.iter().any(|item| item == &owner_key)),
    "EOS instance was not started"
  );
  ensure!(
    !state["stopped"]
      .as_array()
      .is_some_and(|items| items.iter().any(|item| item == &owner_key)),
    "EOS instance is stopped"
  );
  let saved = graph_contract::read(&paths.node_graph_path(name))?;
  ensure!(
    saved.revision == expected_revision,
    "saved graph revision changed"
  );
  let path = format!("eos/{instance_id}/dispatcher/parts/{dispatcher_id}");
  let flat = crate::domain::graph::multi_eos::to_multi_flat(&saved.value)?;
  ensure!(
    crate::domain::graph::multi_eos::is_parts_dispatcher(&flat["nodes"][&path]),
    "selected dispatcher is not in active graph"
  );
  let local = format!("eos/dispatcher/parts/{dispatcher_id}");
  let reply = crate::runtime::owners::owner_services::setup_active(
    paths,
    name,
    &owner_key,
    &json!({"core":"eos","op":"stop_dispatcher",
    "run_id":state["run_id"],"revision":state["revision"],"dispatcher":local}),
  )?;
  ensure!(
    reply["ok"] == true && reply["core"] == "eos",
    "{owner_key} owner rejected stop_dispatcher: {reply}"
  );
  Ok(reply)
}

fn stop_unlocked(paths: &config::Paths, name: &str) -> Result<Value> {
  let Some(mut state) = selected(paths, name)? else {
    ensure_retired_ui_stopped(paths, name)?;
    return Ok(json!({"stopped":[],"terminal":null}));
  };
  // Persist the admission fence before contacting any owner; failed Stop stays closed.
  state["pending"] = json!(true);
  state["stop_requested"] = json!(true);
  config::atomic_write(&state_path(paths, name), &serde_json::to_vec(&state)?)?;
  let mut stopped: Vec<String> = state["stopped"]
    .as_array()
    .into_iter()
    .flatten()
    .filter_map(Value::as_str)
    .map(str::to_owned)
    .collect();
  let mut failures = Vec::new();
  if let Err(error) = ensure_retired_ui_stopped(paths, name) {
    failures.push(error.to_string());
  }
  let attempted = state["attempted"]
    .as_array()
    .into_iter()
    .flatten()
    .filter_map(Value::as_str)
    .map(str::to_owned)
    .collect::<Vec<_>>();
  for core in attempted.iter().rev() {
    if stopped.iter().any(|item| item == core) {
      continue;
    }
    match call(paths, core, identity_request(core, "stop", &state)) {
      Ok(_) => {
        stopped.push(core.to_owned());
        state["stopped"] = json!(stopped);
        config::atomic_write(&state_path(paths, name), &serde_json::to_vec(&state)?)?;
      }
      Err(error) => failures.push(format!("{core}: {error}")),
    }
  }
  let service_names = state["eos_instances"]
    .as_array()
    .map(|ids| {
      ids
        .iter()
        .filter_map(Value::as_str)
        .map(|id| (format!("eos-{id}"), package_service_name(name, id)))
        .collect::<Vec<_>>()
    })
    .unwrap_or_else(|| vec![("eos".to_owned(), name.to_owned())]);
  for (owner, service_name) in service_names {
    // An attempted owner may still hold adapters into its service. Retain the
    // child and receipt until that exact owner confirms Stop. A service never
    // handed to an owner can still be reaped during startup rollback.
    if attempted.iter().any(|core| core == &owner) && !stopped.iter().any(|core| core == &owner) {
      continue;
    }
    if let Err(error) = super::package_services::stop_candidate_services(
      paths,
      &service_name,
      state["run_id"].as_str().context("run ID is missing")?,
      state["revision"]
        .as_str()
        .context("run revision is missing")?,
    ) {
      failures.push(format!("package services {service_name}: {error}"));
    }
  }
  ensure!(
    failures.is_empty(),
    "owner Stop unconfirmed: {}",
    failures.join("; ")
  );
  // Retire the run and publish its acknowledged Stop in one atomic rename.
  fs::rename(state_path(paths, name), last_stop_path(paths, name))?;
  Ok(json!({"stopped":stopped, "terminal":owner_stop_terminal(&state, true)}))
}

fn run_stage(paths: &config::Paths, name: &str, stage: &str, started: Instant, ok: bool) {
  let result = crate::runtime::logs::LogStore::new(paths, name).and_then(|store| {
    store.append_event_context(
      "isos",
      "info",
      "deployment_run_stage",
      "Deployment Run stage completed",
      crate::runtime::logs::LogContext {
        run_id: None,
        correlation_id: None,
        node_path: None,
        fields: json!({"stage":stage,"elapsed_ms":started.elapsed().as_millis() as u64,"ok":ok}),
      },
    )
  });
  if let Err(error) = result {
    tracing::warn!("cannot record deployment stage timing: {error}");
  }
}

pub(crate) fn run(
  paths: &config::Paths,
  name: &str,
  expected: Option<&str>,
  restart: bool,
  owners: &SharedOwners,
) -> Result<Value> {
  let _lock = ReceiptLock::take(paths, name)?;
  ensure_retired_ui_stopped(paths, name)?;
  crate::domain::profiles::ensure_no_cutover(paths)?;
  let control = startup_control(name);
  ensure!(
    !control
      .as_ref()
      .is_some_and(|control| control.cancel.load(Ordering::SeqCst)),
    "deployment startup cancelled"
  );
  let (graph_path, revision, graph) = read_run_graph(paths, name, expected)?;
  crate::domain::graph::eos_topology::check_supported(&graph)?;
  startup_phase(name, "waiting_for_setup");
  // Preserve a surviving owner's run conflict and Stop diagnostics before
  // attempting to attach. Check again after graph preparation to fence races.
  if selected(paths, name)?.is_none() {
    preflight_available_owners(paths, &graph)?;
  }
  owners
    .lock()
    .map_err(|_| anyhow::anyhow!("owner supervisor unavailable"))?
    .ensure(name, &selected_owner_cores(&graph), || {
      INTERRUPTED.load(Ordering::SeqCst)
        || control
          .as_ref()
          .is_some_and(|control| control.cancel.load(Ordering::SeqCst))
    })?;
  let progress = crate::runtime::logs::progress::Progress::start(
    paths,
    name,
    "graph_preparation",
    "Validating graph and preparing configuration",
    None,
  );
  let started_at = Instant::now();
  let prepared = prepare_run_graph(paths, name, &graph_path, &revision, control.as_ref());
  run_stage(
    paths,
    name,
    "graph_preparation",
    started_at,
    prepared.is_ok(),
  );
  progress.finish(prepared.is_ok());
  prepared?;
  if selected(paths, name)?.is_some() {
    ensure!(restart, "deployment is already running; use Restart");
    startup_phase(name, "stopping_previous_run");
    stop_unlocked(paths, name)?;
  }
  startup_phase(name, "verifying_launch_inputs");
  // Serialize final selection verification and the durable startup receipt with
  // shared-store removal and profile changes. The receipt protects live bytes
  // after these locks are released.
  let progress = crate::runtime::logs::progress::Progress::start(
    paths,
    name,
    "launch_selection",
    "Verifying packages and launch inputs",
    None,
  );
  let selection_started = Instant::now();
  let store_lock = crate::domain::profiles::StoreLock::take(paths)?;
  // A failed cutover can leave a journal after preflight. Recheck while
  // holding the store lock that protects both activation and the Run receipt.
  crate::domain::profiles::ensure_no_cutover(paths)?;
  crate::domain::graph::requirements::check_isos(&graph, env!("CARGO_PKG_VERSION"))?;
  if crate::domain::profiles::metadata(paths)?.is_some() {
    ensure!(
      paths.generated(name).join("selection.json").is_file(),
      "profile package selections changed; Apply the graph again before Run"
    );
  }
  let verified = crate::domain::packages::verify_graph_packages(paths, &graph)?;
  let package_inventory = crate::domain::graph::generated::package_inventory(&verified)?;
  // A surviving owner may still fence an older run after IsOS lost its receipt.
  // Catch that conflict before writing a new receipt or starting sidecars.
  ensure_selected_owners_idle(paths, &graph)?;
  let packages: Vec<Value> = verified
    .iter()
    .map(|package| {
      json!({"id":package.release.id,"version":package.release.version,
      "path":package.store,"payload_root":package.root})
    })
    .collect();
  let run_id = next_run_id()?;
  ensure!(
    !control
      .as_ref()
      .is_some_and(|control| control.cancel.load(Ordering::SeqCst)),
    "deployment startup cancelled"
  );
  startup_phase(name, "preparing_owner_requests");
  tracing::info!(
    event_code = "deployment_owners_starting",
    "Starting deployment owners"
  );
  let mut requests = Vec::new();
  let mut core_sessions = serde_json::Map::new();
  core_sessions.insert("isos".into(), json!(new_core_session()?));
  let selected_cores = selected_owner_cores(&graph);
  for core in &selected_cores {
    core_sessions.insert(core.clone(), json!(new_core_session()?));
  }
  for core in selected_cores {
    let session_id = &core_sessions[&core];
    let eos_instance = core.strip_prefix("eos-");
    let executable = if core == "eos" || eos_instance.is_some() {
      crate::runtime::process::core_bins::resolve("aether-runtime")?
    } else {
      std::path::PathBuf::from(
        std::env::var_os("ISOS_EI_BIN_DIR").context("ISOS_EI_BIN_DIR is required")?,
      )
      .join("ei")
    };
    let digest = hex::encode(Sha256::digest(fs::read(&executable)?));
    let projection = if let Some(id) = eos_instance {
      crate::domain::graph::multi_eos::eos_owner_projection(&graph, id)?
    } else if graph["version"] == "0.3.1" && core == "ei" {
      json!({"version":"0.2.1","robot":{"id":"fleet","name":"Fleet"},"cores":{"ei":graph["cores"]["ei"]}})
    } else {
      crate::domain::graph::single_core::owner_projection(&graph, &core)?
    };
    let mut endpoints = if let Some(id) = eos_instance {
      core_setup::instance_endpoints(paths, name, &graph, id)?
    } else if graph["version"] == "0.3.1" {
      core_setup::endpoints(paths, name, &graph)?
    } else {
      core_setup::endpoints(paths, name, &projection)?
    };
    if (core == "eos" || eos_instance.is_some())
      && let Some(peer_session) = core_sessions.get("ei")
    {
      endpoints["ei_owner_socket"] = json!({"path":crate::runtime::owners::owner_services::socket(paths, "ei"),"session_id":peer_session});
      endpoints["eos_to_ei_edges"] = Value::Array(if let Some(id) = eos_instance {
        multi_cross_owner_edges(&graph, "eos", "ei", id)
      } else {
        cross_owner_edges(&projection, "eos", "ei")
      });
    }
    if core == "ei" {
      if graph["version"] == "0.3.1"
        && graph["eos_instances"]
          .as_object()
          .is_some_and(|instances| !instances.is_empty())
      {
        endpoints["eos_owners"] = Value::Object(graph["eos_instances"].as_object().into_iter().flatten().map(|(id, instance)| {
          (id.clone(), json!({"transport":"uds","path":crate::runtime::owners::owner_services::socket(paths, &format!("eos-{id}")),"robot_id":instance["robot_id"],"session_id":core_sessions.get(&format!("eos-{id}"))}))
        }).collect());
      } else if graph["version"] != "0.3.1" {
        endpoints["eos_owner"] = json!({"transport":"uds","path":crate::runtime::owners::owner_services::socket(paths, "eos"),"session_id":core_sessions.get("eos")});
      }
      endpoints["ei_to_eos_edges"] = Value::Array(if graph["version"] == "0.3.1" {
        selected_eos_ids(&graph)
          .into_iter()
          .flat_map(|id| multi_cross_owner_edges(&graph, "ei", "eos", &id))
          .collect()
      } else {
        cross_owner_edges(&graph, "ei", "eos")
      });
    }
    let request = json!({"core":if eos_instance.is_some() {"eos"} else {&core},"op":"run","run_id":run_id,"session_id":session_id,"revision":revision,"graph":projection,"endpoints":endpoints,"packages":packages,"launch":{"sha256":digest,"args":[],"env":{}}});
    let environment = if core == "ei" {
      Some(crate::domain::graph::generated::ei_launch_env(&graph)?)
    } else {
      None
    };
    core_setup::check_extension_support(paths, &core, &verified, environment.as_ref(), false)?;
    requests.push((core, request));
  }
  // Apply and cutover publish under the same store lock. Verify the pool path
  // as well as its bytes before making this proposal durable.
  crate::domain::graph::graph_apply::check_service_dependencies(&graph, &verified)?;
  verify_run_graph(paths, name, &graph_path, &revision)?;
  run_stage(paths, name, "launch_selection", selection_started, true);
  progress.finish(true);
  // An admitted run supersedes any previous deployment Stop evidence.
  match fs::remove_file(last_stop_path(paths, name)) {
    Ok(()) => {}
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
    Err(error) => return Err(error.into()),
  }
  let mut state = json!({"run_id":run_id,"revision":revision,"pending":true,"attempted":[],"stopped":[],
    "package_inventory":package_inventory,"core_sessions":core_sessions,"eos_instances":if graph["version"] == "0.3.1" {json!(selected_eos_ids(&graph))} else {Value::Null}});
  config::atomic_write(&state_path(paths, name), &serde_json::to_vec(&state)?)?;
  drop(store_lock);
  match fs::remove_file(emergency_marker_path(paths, name)) {
    Ok(()) => {}
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
    Err(error) => return Err(error.into()),
  }
  let mut started = Vec::new();
  startup_phase(name, "starting_package_services");
  let mut package_handoffs = std::collections::BTreeMap::new();
  let progress = crate::runtime::logs::progress::Progress::start(
    paths,
    name,
    "package_services",
    "Starting package services",
    Some(&run_id),
  );
  let services_started = Instant::now();
  if graph["version"] == "0.3.1" {
    for id in selected_eos_ids(&graph) {
      let projection = crate::domain::graph::multi_eos::eos_service_projection(&graph, &id)?;
      let service_name = package_service_name(name, &id);
      match super::package_services::start_candidate_services(
        paths,
        &service_name,
        name,
        &projection,
        &run_id,
        &revision,
        &verified,
      ) {
        Ok(handoff) => {
          package_handoffs.insert(format!("eos-{id}"), handoff);
        }
        Err(error) => {
          startup_phase(name, "rolling_back_startup");
          let _ = stop_unlocked(paths, name);
          return Err(error);
        }
      }
    }
  } else {
    match super::package_services::start_candidate_services(
      paths, name, name, &graph, &run_id, &revision, &verified,
    ) {
      Ok(handoff) => {
        package_handoffs.insert("eos".to_owned(), handoff);
      }
      Err(error) => {
        startup_phase(name, "rolling_back_startup");
        let _ = stop_unlocked(paths, name);
        return Err(error);
      }
    }
  }
  run_stage(paths, name, "package_services", services_started, true);
  progress.finish(true);
  for (core, request) in requests {
    startup_phase(name, format!("starting_owner:{core}"));
    let mut request = request;
    if core == "eos" || core.starts_with("eos-") {
      request["endpoints"]["package_services"] = package_handoffs
        .get(&core)
        .cloned()
        .unwrap_or_else(|| json!({}));
    }
    state["attempted"].as_array_mut().unwrap().push(json!(core));
    config::atomic_write(&state_path(paths, name), &serde_json::to_vec(&state)?)?;
    let progress = crate::runtime::logs::progress::Progress::start(
      paths,
      name,
      &core,
      &format!("Starting owner {core}"),
      Some(&run_id),
    );
    let owner_started = Instant::now();
    let result = call(paths, &core, request);
    run_stage(paths, name, &core, owner_started, result.is_ok());
    progress.finish(result.is_ok());
    match result {
      Ok(_) => started.push(core),
      Err(error) => {
        // The failed owner may have accepted Run before its reply was lost.
        // The durable attempted list lets Stop fence that owner as well.
        startup_phase(name, "rolling_back_startup");
        let _ = stop_unlocked(paths, name);
        return Err(error);
      }
    }
  }
  startup_phase(name, "confirming_run");
  state["pending"] = json!(false);
  config::atomic_write(&state_path(paths, name), &serde_json::to_vec(&state)?)?;
  if let Ok(store) = crate::runtime::logs::LogStore::new(paths, name)
    && let Err(error) = store.append_event(
      "isos",
      "info",
      "deployment_run_ready",
      "Deployment running: all selected owners and services are ready",
    )
  {
    tracing::warn!("cannot record deployment readiness: {error}");
  }
  Ok(
    json!({"started":started,"active_revision":revision,"run_id":run_id,"core_sessions":state["core_sessions"]}),
  )
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn run_checks_bound_path_even_when_another_graph_has_the_same_revision() {
    let dir = tempfile::tempdir().unwrap();
    let paths = config::Paths {
      config: dir.path().join("config"),
      data: dir.path().join("data"),
      runtime: dir.path().join("run"),
      qualification_projection: None,
    };
    let name = "default";
    // Use the existing unbound demo fallback for the original snapshot.
    let saved = paths.graph_pool_path("demo");
    let candidate = paths.graph_pool_path("candidate");
    config::atomic_write(&saved, b"original").unwrap();
    config::atomic_write(&candidate, b"original").unwrap();
    let revision = starter::revision(&saved).unwrap();
    verify_run_graph(&paths, name, &saved, &revision).unwrap();

    paths.bind_graph(name, "candidate").unwrap();
    assert_eq!(starter::revision(&candidate).unwrap(), revision);
    let error = verify_run_graph(&paths, name, &saved, &revision).unwrap_err();
    assert!(error.to_string().contains("saved graph binding changed"));

    config::atomic_write(&candidate, b"edited").unwrap();
    let error = verify_run_graph(&paths, name, &candidate, &revision).unwrap_err();
    assert!(error.to_string().contains("saved graph revision changed"));
  }

  #[test]
  fn owner_receipt_accepts_a_bounded_exact_inventory_and_legacy_receipts() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("last-owner-stop.json");
    let mut receipt = json!({
      "run_id":"r-example","revision":"a".repeat(64),"pending":false,"attempted":[],"stopped":[]
    });
    let write = |receipt: &Value| {
      config::atomic_write(&file, &serde_json::to_vec(receipt).unwrap()).unwrap();
    };
    write(&receipt);
    assert!(read_owner_receipt(file.clone()).unwrap().is_some());
    let mut packages = vec![json!({
      "id":"vendor/uuid","version":"1.0.0","receipt_sha256":"c".repeat(64),
      "package_uuid":"16ecf74b-ff53-4eb3-a849-1f49b2ead970"
    })];
    packages.extend((0..64).map(|index| {
      json!({
        "id":format!("vendor/dep-{index}"),"version":"1.0.0","receipt_sha256":"b".repeat(64)
      })
    }));
    receipt["package_inventory"] = json!(packages);
    write(&receipt);
    assert!(fs::metadata(&file).unwrap().len() > 4096);
    assert!(read_owner_receipt(file.clone()).unwrap().is_some());
    receipt["package_inventory"][0]["receipt_sha256"] = json!("bad-digest");
    write(&receipt);
    assert!(read_owner_receipt(file).is_err());
  }

  #[test]
  fn session_receipt_requires_all_selected_and_attempted_owner_sessions() {
    let mut receipt = json!({
      "pending":false,
      "attempted":["eos-primary","ei"],
      "eos_instances":["primary"],
      "core_sessions":{
        "isos":"id1_00000000000000000000000000000001",
        "eos-primary":"id1_00000000000000000000000000000002",
        "ei":"id1_00000000000000000000000000000003"
      }
    });
    assert!(valid_core_sessions(&receipt));
    assert_eq!(
      identity_request("eos-primary", "stop", &receipt)["session_id"],
      receipt["core_sessions"]["eos-primary"]
    );
    let sessions = receipt["core_sessions"].as_object_mut().unwrap();
    sessions.remove("ei");
    assert!(!valid_core_sessions(&receipt));
    receipt["core_sessions"]
      .as_object_mut()
      .unwrap()
      .remove("eos-primary");
    receipt["attempted"] = json!([]);
    receipt["pending"] = json!(true);
    assert!(!valid_core_sessions(&receipt));
    receipt.as_object_mut().unwrap().remove("core_sessions");
    assert!(valid_core_sessions(&receipt));
  }

  #[test]
  fn new_run_preflight_rejects_owner_holding_prior_run() {
    ensure_idle_owner("eos", &json!({"run_id":null,"revision":null})).unwrap();
    let error = ensure_idle_owner(
      "eos",
      &json!({"run_id":"r-prior","revision":"a".repeat(64)}),
    )
    .unwrap_err();
    let conflict = error.downcast_ref::<OwnerRunConflict>().unwrap();
    assert_eq!(conflict.core, "eos");
    assert_eq!(conflict.run_id, "r-prior");
    assert_eq!(conflict.revision, "a".repeat(64));
    assert!(error.to_string().contains("resolve its Stop proof"));
  }

  #[test]
  fn retired_ui_receipt_does_not_allow_stop_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let paths = config::Paths {
      config: dir.path().join("config"),
      data: dir.path().join("data"),
      runtime: dir.path().join("run"),
      qualification_projection: None,
    };
    let name = "retired-worker";
    fs::create_dir_all(&paths.runtime).unwrap();
    config::atomic_write(
      &state_path(&paths, name),
      &serde_json::to_vec(&json!({
        "run_id":"r-old","revision":"a".repeat(64),"pending":false,"attempted":[],"stopped":[]
      }))
      .unwrap(),
    )
    .unwrap();
    let receipt = paths.runtime.join(format!("{name}.isos-external.json"));
    fs::write(&receipt, "former owner receipt").unwrap();
    let error = stop(&paths, name).unwrap_err();
    assert!(error.to_string().contains("previous IsOS version"));
    assert!(receipt.is_file());
    assert!(!last_stop_path(&paths, name).exists());
    let run = selected(&paths, name).unwrap().unwrap();
    assert_eq!(run["stop_requested"], true);
    assert_eq!(run["pending"], true);
  }

  #[test]
  fn startup_status_hides_prior_run_and_shows_cancellation() {
    let dir = tempfile::tempdir().unwrap();
    let paths = config::Paths {
      config: dir.path().join("config"),
      data: dir.path().join("data"),
      runtime: dir.path().join("run"),
      qualification_projection: None,
    };
    let name = "startup-status-test";
    fs::create_dir_all(&paths.runtime).unwrap();
    config::atomic_write(
      &state_path(&paths, name),
      &serde_json::to_vec(&json!({
        "run_id":"r-old","revision":"a".repeat(64),"pending":false,"attempted":[],"stopped":[]
      }))
      .unwrap(),
    )
    .unwrap();
    register_startup(name).unwrap();
    startup_phase(name, "validating_graph");
    let pending = status(&paths, name).unwrap();
    assert_eq!(pending["state"], "starting");
    assert_eq!(pending["startup_phase"], "validating_graph");
    assert!(pending["run_id"].is_null());
    for phase in [
      "starting_package_services",
      "starting_owner:eos-primary",
      "starting_owner:ei",
      "confirming_run",
    ] {
      startup_phase(name, phase);
      let pending = status(&paths, name).unwrap();
      assert_eq!(pending["startup_phase"], phase);
      assert!(pending["run_id"].is_null());
    }
    cancel_startup(name);
    let stopping = status(&paths, name).unwrap();
    assert_eq!(stopping["state"], "stopping");
    assert!(stopping["run_id"].is_null());
    finish_startup(name);
  }

  #[test]
  fn empty_ei_shell_does_not_start_or_report_ei_owner() {
    let hardware_only = json!({"version":"0.2.1","cores":{
      "isos":{"layers":{}},"ei":{"layers":{}},
      "eos":{"layers":{"hardware":{"groups":{"camera":{"nodes":{"front":{}}}}}}}
    }});
    assert_eq!(selected_owner_cores(&hardware_only), vec!["eos"]);
    let mut with_ei = hardware_only;
    with_ei["cores"]["ei"]["layers"]["bridge"] = json!({"groups":{}});
    assert_eq!(selected_owner_cores(&with_ei), vec!["eos", "ei"]);
  }

  #[test]
  fn run_rejects_multi_eos_topology_before_starting_owners() {
    let dir = tempfile::tempdir().unwrap();
    let paths = config::Paths {
      config: dir.path().join("config"),
      data: dir.path().join("data"),
      runtime: dir.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let name = "default";
    let mut graph = crate::domain::graph::starter::test_draft_flat(&paths, name).unwrap();
    graph["eos_instances"]["secondary"] = graph["eos_instances"]["primary"].clone();
    config::atomic_write(
      &paths.node_graph_path(name),
      &serde_json::to_vec(&graph).unwrap(),
    )
    .unwrap();
    let owners = crate::runtime::owners::owner_services::supervisor(&paths);
    let error = run(&paths, name, None, false, &owners).unwrap_err();
    let diagnostic = error.downcast_ref::<graph_contract::Diagnostic>().unwrap();
    assert_eq!(
      diagnostic.code,
      crate::domain::graph::eos_topology::NOT_IMPLEMENTED
    );
    assert!(!state_path(&paths, name).exists());
  }

  #[test]
  fn fleet_owner_selection_and_receipt_keep_instance_identity() {
    let graph = json!({"version":"0.3.1","eos_instances":{
      "arm_a":{"robot_id":"robot_a","layers":{}},
      "arm_b":{"robot_id":"robot_b","layers":{}}
    },"cores":{"ei":{"layers":{}}}});
    assert_eq!(selected_owner_cores(&graph), vec!["eos-arm_a", "eos-arm_b"]);
    let dir = tempfile::tempdir().unwrap();
    let paths = config::Paths {
      config: dir.path().join("config"),
      data: dir.path().join("data"),
      runtime: dir.path().join("run"),
      qualification_projection: None,
    };
    fs::create_dir_all(&paths.runtime).unwrap();
    let receipt = json!({"run_id":"r42","revision":"a".repeat(64),"pending":false,
      "attempted":["eos-arm_a","eos-arm_b"],"stopped":["eos-arm_a"],
      "eos_instances":["arm_a","arm_b"]});
    config::atomic_write(
      &state_path(&paths, "fleet"),
      &serde_json::to_vec(&receipt).unwrap(),
    )
    .unwrap();
    assert!(interrupted_receipt(&paths, "fleet").unwrap().is_some());
    let mut invalid = receipt;
    invalid["attempted"] = json!(["eos-../escape"]);
    config::atomic_write(
      &state_path(&paths, "fleet"),
      &serde_json::to_vec(&invalid).unwrap(),
    )
    .unwrap();
    assert!(interrupted_receipt(&paths, "fleet").is_err());
  }

  #[test]
  fn fleet_routes_preserve_target_instance_and_local_eos_path() {
    let graph = json!({"version":"0.3.1","eos_instances":{
      "left":{"layers":{"dispatcher":{"groups":{"parts":{"nodes":{"drive":{"inputs":{
        "command":{"node":"ei/bridge/output/forwarder","output":"command"}
      }}}}}}}}
    },"cores":{"ei":{"layers":{"bridge":{"groups":{"sensor":{"nodes":{"feedback":{"inputs":{
      "observation":{"node":"eos/left/hardware/mock/arm","output":"state"}
    }}}}}}}}}});
    let outbound = multi_cross_owner_edges(&graph, "ei", "eos", "left");
    assert_eq!(outbound[0]["target"], "eos/left/dispatcher/parts/drive");
    let inbound = multi_cross_owner_edges(&graph, "eos", "ei", "left");
    assert_eq!(inbound[0]["source"], "eos/hardware/mock/arm");
    assert_eq!(inbound[0]["source_identity"], "eos/left/hardware/mock/arm");
    assert_eq!(inbound[0]["target"], "ei/bridge/sensor/feedback");
    assert!(multi_cross_owner_edges(&graph, "eos", "ei", "right").is_empty());
  }

  #[test]
  fn fleet_sources_keep_distinct_authored_wire_identity() {
    let graph = json!({"cores":{"ei":{"layers":{"bridge":{"groups":{"command":{"nodes":{
      "left":{"inputs":{"snapshot":{"node":"eos/left/interface/egress/status","output":"snapshot"}}},
      "right":{"inputs":{"snapshot":{"node":"eos/right/interface/egress/status","output":"snapshot"}}}
    }}}}}}}});
    let left = multi_cross_owner_edges(&graph, "eos", "ei", "left");
    let right = multi_cross_owner_edges(&graph, "eos", "ei", "right");
    assert_eq!(left[0]["source"], right[0]["source"]);
    assert_eq!(left[0]["source"], "eos/interface/egress/status");
    assert_eq!(
      left[0]["source_identity"],
      "eos/left/interface/egress/status"
    );
    assert_eq!(
      right[0]["source_identity"],
      "eos/right/interface/egress/status"
    );
    assert_ne!(left[0]["source_identity"], right[0]["source_identity"]);
  }

  #[test]
  fn owner_route_projection_keeps_wrapped_single_and_many_sources() {
    let first = json!({"node":"ei/bridge/output/first","output":"activation"});
    let second = json!({"node":"ei/bridge/output/second","output":"activation"});
    let local = json!({"node":"eos/interface/ingress/local","output":"activation"});
    let expected = |source: &str| {
      json!({"source":source,"output":"activation",
        "target":"eos/interface/ingress/trigger","input":"activation"})
    };
    for (binding, expected) in [
      (first.clone(), vec![expected("ei/bridge/output/first")]),
      (
        json!({"sources":first,"desired_rate_hz":{"min":1}}),
        vec![expected("ei/bridge/output/first")],
      ),
      (
        json!([first, local, second]),
        vec![
          expected("ei/bridge/output/first"),
          expected("ei/bridge/output/second"),
        ],
      ),
      (
        json!({"sources":[first, local, second],"desired_rate_hz":{"min":1}}),
        vec![
          expected("ei/bridge/output/first"),
          expected("ei/bridge/output/second"),
        ],
      ),
    ] {
      let graph = json!({"cores":{"eos":{"layers":{"interface":{"groups":{
        "ingress":{"nodes":{"trigger":{"inputs":{"activation":binding}}}}
      }}}}}});
      assert_eq!(cross_owner_edges(&graph, "ei", "eos"), expected);
    }
  }

  #[test]
  fn fleet_route_projection_keeps_wrapped_ei_sources_in_the_selected_owner() {
    let sources = json!([
      {"node":"ei/bridge/output/first","output":"activation"},
      {"node":"eos/left/interface/ingress/local","output":"activation"},
      {"node":"ei/bridge/output/second","output":"activation"}
    ]);
    let graph = json!({"eos_instances":{"left":{"layers":{"interface":{"groups":{
      "ingress":{"nodes":{"trigger":{"inputs":{
        "activation":{"sources":sources,"desired_rate_hz":{"min":1}}
      }}}}
    }}}}}});
    assert_eq!(
      multi_cross_owner_edges(&graph, "ei", "eos", "left"),
      vec![
        json!({"source":"ei/bridge/output/first","output":"activation",
        "target":"eos/left/interface/ingress/trigger","input":"activation"}),
        json!({"source":"ei/bridge/output/second","output":"activation",
        "target":"eos/left/interface/ingress/trigger","input":"activation"}),
      ]
    );
    assert!(multi_cross_owner_edges(&graph, "ei", "eos", "right").is_empty());
  }

  #[test]
  fn fleet_route_projection_partitions_fan_in_without_losing_source_identity() {
    let sources = json!([
      {"node":"eos/left/interface/egress/status","output":"snapshot"},
      {"node":"eos/right/interface/egress/status","output":"snapshot"},
      {"node":"ei/bridge/input/local","output":"snapshot"}
    ]);
    for binding in [
      sources.clone(),
      json!({"sources":sources,"desired_rate_hz":{"min":1}}),
    ] {
      let graph = json!({"cores":{"ei":{"layers":{"bridge":{"groups":{
        "input":{"nodes":{"status":{"inputs":{"snapshot":binding}}}}
      }}}}}});
      for instance in ["left", "right"] {
        assert_eq!(
          multi_cross_owner_edges(&graph, "eos", "ei", instance),
          vec![json!({"source":"eos/interface/egress/status",
            "source_identity":format!("eos/{instance}/interface/egress/status"),
            "output":"snapshot","target":"ei/bridge/input/status","input":"snapshot"})]
        );
      }
    }
  }

  #[test]
  fn owner_route_projection_contains_only_declared_cross_core_inputs() {
    let graph: Value = serde_json::from_slice(
      &fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
          .join("../../tests/fixtures/graph/demo-only.nodes.json"),
      )
      .unwrap(),
    )
    .unwrap();
    assert_eq!(
      cross_owner_edges(&graph, "ei", "eos"),
      vec![
        json!({"source":"ei/bridge/output/forwarder","output":"activation",
        "target":"eos/interface/ingress/trigger","input":"activation"})
      ]
    );
    assert_eq!(cross_owner_edges(&graph, "eos", "ei"), Vec::<Value>::new());
  }
  use std::io::{Read, Write};
  use std::os::unix::net::UnixListener;

  fn paths(root: &std::path::Path) -> config::Paths {
    let runtime = root.join("run");
    fs::create_dir_all(&runtime).unwrap();
    config::Paths {
      config: root.join("config"),
      data: root.join("data"),
      runtime,
      qualification_projection: None,
    }
  }

  fn service_receipt(paths: &config::Paths, name: &str) -> std::path::PathBuf {
    let path = paths.runtime.join(format!("{name}.package-services.json"));
    fs::write(
      &path,
      serde_json::to_vec(&json!({"run_id":"run-1","revision":"rev-1","children":[]})).unwrap(),
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    path
  }

  #[test]
  fn failed_legacy_stop_retains_service_receipt_until_owner_confirms() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths(dir.path());
    config::atomic_write(&state_path(&paths,"legacy"),&serde_json::to_vec(&json!({"run_id":"run-1","revision":"rev-1","pending":false,"attempted":["eos"],"stopped":[]})).unwrap()).unwrap();
    let receipt = service_receipt(&paths, "legacy");
    let before = fs::read(&receipt).unwrap();
    let eos = owner(
      &paths,
      "eos",
      vec![
        json!({"ok":false,"core":"eos"}),
        json!({"ok":true,"core":"eos"}),
      ],
    );
    assert!(stop(&paths, "legacy").is_err());
    assert_eq!(fs::read(&receipt).unwrap(), before);
    assert_eq!(
      selected(&paths, "legacy").unwrap().unwrap()["pending"],
      true
    );
    let reply = stop(&paths, "legacy").unwrap();
    assert_eq!(reply["terminal"]["outcome"], "confirmed");
    assert!(reply["terminal"]["reason_code"].is_null());
    assert_eq!(
      reply["terminal"]["processes"],
      json!([{"id":"eos","outcome":"confirmed","reason_code":null}])
    );
    assert!(!receipt.exists());
    eos.join().unwrap();
  }

  #[test]
  fn partial_multi_stop_cleans_only_confirmed_owner_services() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths(dir.path());
    config::atomic_write(&state_path(&paths,"multi"),&serde_json::to_vec(&json!({"run_id":"run-1","revision":"rev-1","pending":false,"eos_instances":["left","right"],"attempted":["eos-left","eos-right"],"stopped":[]})).unwrap()).unwrap();
    let left = service_receipt(&paths, &package_service_name("multi", "left"));
    let right = service_receipt(&paths, &package_service_name("multi", "right"));
    let left_owner = owner(
      &paths,
      "eos-left",
      vec![
        json!({"ok":false,"core":"eos"}),
        json!({"ok":true,"core":"eos"}),
      ],
    );
    let right_owner = owner(&paths, "eos-right", vec![json!({"ok":true,"core":"eos"})]);
    assert!(stop(&paths, "multi").is_err());
    assert!(left.exists());
    assert!(!right.exists());
    assert_eq!(
      selected(&paths, "multi").unwrap().unwrap()["stopped"],
      json!(["eos-right"])
    );
    stop(&paths, "multi").unwrap();
    assert!(!left.exists());
    left_owner.join().unwrap();
    right_owner.join().unwrap();
  }

  #[test]
  fn startup_rollback_reaps_services_not_handed_to_any_owner() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths(dir.path());
    for (name, instances, service) in [
      ("legacy", Value::Null, "legacy".to_owned()),
      (
        "multi",
        json!(["primary"]),
        package_service_name("multi", "primary"),
      ),
    ] {
      config::atomic_write(&state_path(&paths,name),&serde_json::to_vec(&json!({"run_id":"run-1","revision":"rev-1","pending":true,"eos_instances":instances,"attempted":[],"stopped":[]})).unwrap()).unwrap();
      let receipt = service_receipt(&paths, &service);
      stop(&paths, name).unwrap();
      assert!(!receipt.exists());
      assert!(!state_path(&paths, name).exists());
    }
  }
  #[test]
  fn camera_lease_checks_durable_stop_fence_and_identity() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(temp.path());
    let mut receipt = json!({"run_id":"r42","revision":"rev","pending":false,"stopped":[]});
    let write = |value: &Value| {
      config::atomic_write(
        &state_path(&paths, "test"),
        &serde_json::to_vec(value).unwrap(),
      )
      .unwrap()
    };
    assert!(!data_admitted(&paths, "test", "r42", "rev").unwrap());
    write(&receipt);
    assert!(data_admitted(&paths, "test", "r42", "rev").unwrap());
    assert!(!data_admitted(&paths, "test", "foreign", "rev").unwrap());
    assert!(!data_admitted(&paths, "test", "r42", "foreign").unwrap());
    receipt["pending"] = json!(true);
    write(&receipt);
    assert!(!data_admitted(&paths, "test", "r42", "rev").unwrap());
    receipt["pending"] = json!(false);
    receipt["stopped"] = json!(["eos"]);
    write(&receipt);
    assert!(!data_admitted(&paths, "test", "r42", "rev").unwrap());
    receipt["stopped"] = json!([]);
    write(&receipt);
    config::atomic_write(&emergency_marker_path(&paths, "test"), b"stop").unwrap();
    assert!(!data_admitted(&paths, "test", "r42", "rev").unwrap());
  }
  #[test]
  fn failed_stop_persists_closed_data_admission() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(temp.path());
    let receipt = json!({"run_id":"r42","revision":"a".repeat(64),"pending":false,"attempted":["eos"],"stopped":[]});
    config::atomic_write(
      &state_path(&paths, "test"),
      &serde_json::to_vec(&receipt).unwrap(),
    )
    .unwrap();
    assert!(stop_unlocked(&paths, "test").is_err());
    assert_eq!(selected(&paths, "test").unwrap().unwrap()["pending"], true);
    let snapshot = status(&paths, "test").unwrap();
    assert_eq!(snapshot["state"], "degraded");
    assert_eq!(snapshot["data_admission_open"], false);
  }

  #[test]
  fn operator_recovery_requires_exact_receipt_and_persists_audit() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(temp.path());
    let receipt = json!({"run_id":"r42","revision":"a".repeat(64),"pending":false,"attempted":["eos","ei"],"stopped":[]});
    config::atomic_write(
      &state_path(&paths, "test"),
      &serde_json::to_vec(&receipt).unwrap(),
    )
    .unwrap();
    assert_eq!(
      interrupted_run_id(&paths, "test").unwrap().as_deref(),
      Some("r42")
    );
    assert!(publish_operator_recovery(&paths, "test", "r43").is_err());
    assert!(state_path(&paths, "test").exists());
    publish_operator_recovery(&paths, "test", "r42").unwrap();
    assert!(!state_path(&paths, "test").exists());
    let audit: Value = serde_json::from_slice(
      &fs::read(paths.data.join("stops/test/r42.operator-recovery.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(audit["recovery_method"], "operator_attestation");
    assert_eq!(audit["revision"], "a".repeat(64));
    assert!(publish_operator_recovery(&paths, "test", "r42").is_err());
  }

  #[test]
  fn emergency_recovery_records_unproven_outcome_without_matching_run_id() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(temp.path());
    let receipt = json!({"run_id":"r42","revision":"a".repeat(64),"pending":false,"attempted":["eos","ei"],"stopped":[]});
    config::atomic_write(
      &state_path(&paths, "test"),
      &serde_json::to_vec(&receipt).unwrap(),
    )
    .unwrap();
    publish_emergency_recovery(&paths, "test").unwrap();
    assert!(!state_path(&paths, "test").exists());
    let audit: Value = serde_json::from_slice(
      &fs::read(paths.data.join("stops/test/r42.emergency-stop.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(audit["recovery_method"], "emergency_signal_unproven");
    assert_eq!(audit["physical_safety"], "unproven");
  }

  #[test]
  fn pending_profile_cutover_blocks_start_and_restart_before_owner_setup() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(temp.path());
    let profile = crate::domain::profiles::Profile {
      name: "fixture".into(),
      home: temp.path().into(),
      store: temp.path().join("store"),
    };
    config::atomic_write(
      &paths.config.join("profile.json"),
      &serde_json::to_vec(&profile).unwrap(),
    )
    .unwrap();
    config::atomic_write(
      &crate::domain::profiles::cutover_journal::path(&paths),
      b"incomplete journal",
    )
    .unwrap();
    let completed = json!({
      "run_id":"r42","revision":"a".repeat(64),"pending":true,
      "stop_requested":true,"attempted":["eos"],"stopped":["eos"]
    });
    config::atomic_write(
      &last_stop_path(&paths, "test"),
      &serde_json::to_vec(&completed).unwrap(),
    )
    .unwrap();

    let blocked = crate::domain::profiles::ensure_no_cutover(&paths)
      .unwrap_err()
      .to_string();
    let owners = crate::runtime::owners::owner_services::supervisor(&paths);
    for restart in [false, true] {
      let error = run(&paths, "test", None, restart, &owners).unwrap_err();
      assert_eq!(error.to_string(), blocked);
      assert!(!state_path(&paths, "test").exists());
    }
    assert_eq!(
      status(&paths, "test").unwrap()["terminal"]["outcome"],
      "confirmed"
    );
    assert!(stop(&paths, "test").is_ok());
  }

  #[test]
  fn rejected_new_run_preserves_emergency_stop_marker() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(temp.path());
    config::atomic_write(&emergency_marker_path(&paths, "test"), b"emergency_stop_v1").unwrap();
    let graph = paths.node_graph_path("test");
    config::atomic_write(&graph, b"{}").unwrap();
    assert!(
      run(
        &paths,
        "test",
        None,
        false,
        &crate::runtime::owners::owner_services::supervisor(&paths)
      )
      .is_err()
    );
    assert!(emergency_stopped(&paths, "test"));
  }

  fn owner(
    paths: &config::Paths,
    core: &'static str,
    replies: Vec<Value>,
  ) -> std::thread::JoinHandle<()> {
    let socket = crate::runtime::owners::owner_services::socket(paths, core);
    let listener = UnixListener::bind(socket).unwrap();
    std::thread::spawn(move || {
      for reply in replies {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        loop {
          let mut chunk = [0; 4096];
          let count = stream.read(&mut chunk).unwrap();
          assert!(count > 0);
          request.extend_from_slice(&chunk[..count]);
          let Some(separator) = request.windows(4).position(|bytes| bytes == b"\r\n\r\n") else {
            continue;
          };
          let headers = std::str::from_utf8(&request[..separator]).unwrap();
          let length: usize = headers
            .lines()
            .find_map(|line| line.strip_prefix("Content-Length: "))
            .unwrap()
            .parse()
            .unwrap();
          if request.len() >= separator + 4 + length {
            break;
          }
        }
        assert!(
          std::str::from_utf8(&request)
            .unwrap()
            .starts_with("POST /v1/stop ")
        );
        let body = reply.to_string();
        write!(
          stream,
          "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
          body.len()
        )
        .unwrap();
      }
    })
  }

  #[test]
  fn partial_stop_keeps_proof_and_retries_only_unconfirmed_owner() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths(dir.path());
    let name = "test";
    let ei_session = "id1_00000000000000000000000000000002";
    let eos_session = "id1_00000000000000000000000000000003";
    let state = json!({"run_id":"run-1","revision":"a".repeat(64),"pending":false,"attempted":["ei","eos"],"stopped":[],
      "core_sessions":{"isos":"id1_00000000000000000000000000000001","ei":ei_session,"eos":eos_session}});
    config::atomic_write(
      &state_path(&paths, name),
      &serde_json::to_vec(&state).unwrap(),
    )
    .unwrap();
    let ei = owner(
      &paths,
      "ei",
      vec![json!({"ok":true,"core":"ei","session_id":ei_session})],
    );
    let eos = owner(
      &paths,
      "eos",
      vec![
        json!({"ok":true,"core":"eos","session_id":ei_session}),
        json!({"ok":true,"core":"eos","session_id":eos_session}),
      ],
    );

    assert!(stop(&paths, name).unwrap_err().to_string().contains("eos"));
    let persisted: Value =
      serde_json::from_slice(&fs::read(state_path(&paths, name)).unwrap()).unwrap();
    assert_eq!(persisted["stopped"], json!(["ei"]));
    let partial = offline_owner_stop(&paths, name).unwrap().unwrap();
    assert_eq!(partial["outcome"], "unknown");
    assert_eq!(partial["processes"][0]["outcome"], "confirmed");
    assert_eq!(partial["processes"][1]["outcome"], "unknown");
    let result = stop(&paths, name).unwrap();
    assert_eq!(result["stopped"], json!(["ei", "eos"]));
    assert!(!state_path(&paths, name).exists());
    let complete = status(&paths, name).unwrap()["terminal"].clone();
    assert_eq!(complete["run_id"], "run-1");
    assert_eq!(complete["outcome"], "confirmed");
    assert_eq!(offline_owner_stop(&paths, name).unwrap().unwrap(), complete);
    // A pending start for another run must mask the old Stop confirmation.
    let newer = json!({"run_id":"run-2","revision":"b".repeat(64),"pending":true,"attempted":[],"stopped":[]});
    config::atomic_write(
      &state_path(&paths, name),
      &serde_json::to_vec(&newer).unwrap(),
    )
    .unwrap();
    assert!(status(&paths, name).unwrap()["terminal"].is_null());
    assert!(offline_owner_stop(&paths, name).unwrap().unwrap().is_null());
    ei.join().unwrap();
    eos.join().unwrap();
  }

  #[test]
  fn interrupted_run_remains_degraded_until_stop_is_confirmed() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths(dir.path());
    let name = "test";
    let state =
      json!({"run_id":"run-2","revision":"rev-2","pending":true,"attempted":["eos"],"stopped":[]});
    config::atomic_write(
      &state_path(&paths, name),
      &serde_json::to_vec(&state).unwrap(),
    )
    .unwrap();
    assert_eq!(status(&paths, name).unwrap()["state"], "degraded");
    let eos = owner(&paths, "eos", vec![json!({"ok":true,"core":"eos"})]);
    let result = stop(&paths, name).unwrap();
    assert_eq!(result["stopped"], json!(["eos"]));
    assert!(!state_path(&paths, name).exists());
    eos.join().unwrap();
  }
}
