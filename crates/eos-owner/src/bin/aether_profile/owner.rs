//! Persistent EOS setup and arm activation runtime owner endpoint.
#[path = "dispatcher_wire.rs"]
mod dispatcher_wire;
use dispatcher_wire::{command_receipt, owner_command, validate_sdk_dispatcher_batch, DispatcherGrant};
use eos_builtin_nodes::contracts::RECEIPT_TYPE;

use crate::node_diagnostics::NodeDiagnostics;
use std::{
  borrow::Cow,
  collections::{BTreeMap, BTreeSet},
  error::Error,
  fs::{self, File},
  io::{BufRead, BufReader, Read, Write},
  os::unix::{
    fs::{FileTypeExt, PermissionsExt},
    net::{UnixListener, UnixStream},
    process::CommandExt,
  },
  path::Path,
  process::{Child, Command},
  sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
  },
  time::{Duration, Instant},
};

use eos_profile::{NodeKind, NodeTypeRegistry, Profile};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use crate::pool_runtime::OutputPools;
#[path = "owner_camera.rs"]
mod camera;
#[path = "owner_transport.rs"]
mod transport;
#[path = "process_inventory.rs"]
mod process_inventory;

fn applied_robot_profile(request: &Value) -> Result<Option<(String, Value)>, &'static str> {
  let core = &request["graph"]["cores"]["eos"];
  let nodes = core["layers"]["pool"]["groups"]["status"]["nodes"].as_object();
  let mut declared = nodes
    .into_iter()
    .flatten()
    .filter(|(_, node)| node["node_type"] == eos_lib::ROBOT_PROFILE_NODE);
  let Some((id, _)) = declared.next() else {
    return if request.get("robot_profile").is_none() {
      Ok(None)
    } else {
      Err("unexpected_robot_profile")
    };
  };
  if declared.next().is_some() {
    return Err("duplicate_robot_profile");
  }
  let owner = core["instance_id"]
    .as_str()
    .ok_or("robot_profile_owner_missing")?;
  let artifact = &request["robot_profile"];
  if artifact["node"] != format!("eos/{owner}/pool/status/{id}") {
    return Err("applied_robot_profile_missing");
  }
  let raw = &artifact["profile_raw"];
  let markdown = &artifact["profile_markdown"];
  if raw["format"] != eos_lib::ROBOT_PROFILE_FORMAT
    || raw["revision"] != request["revision"]
    || raw["robot"] != request["graph"]["robot"]
    || markdown.as_str().is_none_or(str::is_empty)
    || [raw, markdown].into_iter().any(|view| {
      serde_json::to_vec(view).map_or(true, |bytes| bytes.len() > eos_lib::ROBOT_PROFILE_MAX_BYTES)
    })
  {
    return Err("invalid_applied_robot_profile");
  }
  if artifact["markdown_digest"]
    != format!(
      "{:x}",
      Sha256::digest(markdown.as_str().unwrap().as_bytes())
    )
  {
    return Err("robot_profile_digest_mismatch");
  }
  let mut fingerprint = raw.clone();
  let digest = fingerprint
    .as_object_mut()
    .and_then(|object| object.remove("digest"));
  let canonical = serde_json::to_vec(&fingerprint).map_err(|_| "invalid_applied_robot_profile")?;
  if digest != Some(json!(format!("{:x}", Sha256::digest(canonical)))) {
    return Err("robot_profile_digest_mismatch");
  }
  Ok(Some((format!("eos/pool/status/{id}"), artifact.clone())))
}

// A declared node setting owns capture cadence; adapter frequency is legacy fallback.
fn source_frequency(node: &eos_profile::NodeProfile, registry: &NodeTypeRegistry) -> Option<f64> {
  let setting = registry
    .get(&node.node_type)?
    .settings
    .iter()
    .find(|s| s.name == "capture_frequency_hz");
  let value = if let Some(setting) = setting {
    node
      .settings
      .get("capture_frequency_hz")
      .or(setting.default.as_ref())
  } else {
    node.adapter.settings.get("frequency_hz")
  }?;
  value
    .as_float()
    .or_else(|| value.as_integer().map(|n| n as f64))
}

const MAX_REQUEST: usize = 1024 * 1024;
// Defaults for small control replies; admitted native data replies derive bounds from the graph.
const MAX_REPLY: usize = 24 * 1024 * 1024;
use crate::native_worker_exchange::exchange as native_worker_exchange;
const MAX_HEADER: usize = 8192;
static SHUTDOWN_REQUESTED: AtomicBool = AtomicBool::new(false);

extern "C" fn request_shutdown(_: libc::c_int) {
  SHUTDOWN_REQUESTED.store(true, Ordering::SeqCst);
}

#[derive(Default)]
struct State {
  processes: process_inventory::Inventory,
  robot_profile: Option<(String, Value)>,
  debug_endpoints: BTreeMap<(String, String), String>,
  debug_inputs: BTreeMap<(String, String), String>,
  sdk_receipts: BTreeMap<String, Value>,
  sdk_step_receipts: BTreeMap<String, Value>,
  sdk_dispatcher_grants: BTreeMap<String, DispatcherGrant>,
  cpu_bridge: Option<super::bridge::Server>,
  cpu_outgoing: Arc<super::bridge::Outgoing>,
  child: Option<Child>,
  demo_activation_enabled: bool,
  mock_child: Option<Child>,
  mock_socket: std::path::PathBuf,
  mock_observer: String,
  cross_links: Vec<CrossLink>,
  last_mock_sequence: u64,
  skipped_mock_samples: u64,
  cross_error: Option<String>,
  cross_sampler: Option<CrossSampler>,
  observation_pools: Option<Arc<OutputPools>>,
  pool_sources: BTreeSet<(String, String)>,
  status_readers: BTreeMap<String, StatusReader>,
  service_endpoints: Vec<(Value, eos_profile::NodeProfile)>,
  service_probe: Option<std::thread::JoinHandle<ServiceHealth>>,
  service_probe_index: usize,
  service_probe_after: Option<Instant>,
  package_child: Option<super::package_runtime::ProcessChild>,
  package_inputs: super::package_runtime::PackageInputs,
  package_socket: std::path::PathBuf,
  run_id: String,
  session_id: Option<String>,
  robot_id: String,
  eos_instance: String,
  pool_domain: Option<crate::pool::PoolDomain>,
  stopping: bool,
  inference_nodes: BTreeSet<String>,
  export_nodes: BTreeSet<String>,
  export_registry: Option<NodeTypeRegistry>,
  export_sequences: BTreeMap<(String, String), u64>,
  export_next: usize,
  export_poll_after: Option<Instant>,
  export_sender: Option<std::sync::mpsc::SyncSender<DeferredExportReply>>,
  export_completions: Option<std::sync::mpsc::Receiver<DeferredExportReply>>,
  input_admission: Arc<AtomicBool>,
  input_slot: Arc<AtomicBool>,
  input_sender: Option<std::sync::mpsc::SyncSender<DeferredInferenceReply>>,
  input_completions: Option<std::sync::mpsc::Receiver<DeferredInferenceReply>>,
  input_replies: Vec<DeferredHttpReply>,
  pending_forward: Option<PendingForward>,
  input_reply_control: Option<UnixStream>,
  revision: String,
  worker_socket: std::path::PathBuf,
  worker_loss_reported: bool,
  admitted_node_logs: Vec<NodeDiagnostics>,
  native: bool,
  mixed: bool,
  ei_socket: Option<std::path::PathBuf>,
  ei_links: Vec<EiLink>,
  event_outputs: BTreeSet<(String, String)>,
  event_after_sequence: u64,
  event_poll_after: Option<Instant>,
  event_reply: Option<std::sync::mpsc::Receiver<DeferredEventReply>>,
  native_inputs: Vec<InputLink>,
  native_outputs: BTreeMap<(String, String), String>,
  native_output_limits: BTreeMap<(String, String), u64>,
  native_reply_limit: usize,
  native_reply_scratch: usize,
  native_observers: Vec<String>,
  vision_transfers: BTreeMap<String, String>,
  vision_ports: BTreeMap<String, String>,
  vision_token: String,
  camera_sessions: BTreeMap<String, camera::Session>,
  camera_controls: Vec<eos_profile::camera_control::Binding>,
  external_dispatchers: BTreeMap<String, super::external_dispatcher::DispatcherClient>,
  external_part_owners: BTreeMap<(String, String), (String, String)>,
  external_ports: BTreeMap<(String, String), String>,
  external_types: BTreeMap<String, String>,
  external_frames: BTreeMap<String, String>,
  external_joints: BTreeMap<String, Vec<String>>,
  external_limits: BTreeMap<String, Value>,
  part_conversions: BTreeMap<String, Value>,
  admission_token: String,
}

fn admitted_output_limit(
  registry: &NodeTypeRegistry,
  limits: &BTreeMap<(String, String), u64>,
  node: &str,
  port: &str,
  data_type: &str,
) -> u64 {
  limits
    .get(&(node.into(), port.into()))
    .copied()
    .or_else(|| {
      registry
        .data_type(data_type)
        .map(|descriptor| descriptor.max_payload_bytes)
    })
    .unwrap_or(0)
}

fn native_data_exchange(state: &State, request: &Value) -> Result<Value, String> {
  owner_bounded_exchange_with_limits(
    &state.worker_socket,
    request,
    state.native_reply_limit.max(MAX_REPLY),
    state.native_reply_scratch.max(100 * 1024 * 1024),
  )
}

#[derive(Default)]
struct CrossSnapshot {
  sequence: u64,
  skipped: u64,
  error: Option<String>,
  source_error: Option<String>,
}

#[derive(Clone)]
struct StatusReader {
  source_node: String,
  source_port: String,
  max_age: Duration,
}

fn configure_status_readers(state: &mut State, profile: &Profile) -> Result<(), String> {
  let mut readers = BTreeMap::new();
  for node in profile
    .all_nodes()
    .filter(|node| node.node_type == "eos.hardware.status.pool@v0.2")
  {
    let source_node = node
      .settings
      .get("source_node")
      .and_then(|value| value.as_str())
      .ok_or("status_source_required")?;
    let source_port = node
      .settings
      .get("source_port")
      .and_then(|value| value.as_str())
      .ok_or("status_source_required")?;
    let max_age_ms = node
      .settings
      .get("max_age_ms")
      .and_then(|value| value.as_integer())
      .unwrap_or(50);
    if source_node != state.mock_observer
      || source_port != "observation"
      || !(1..=5000).contains(&max_age_ms)
    {
      return Err("status_source_unsupported".into());
    }
    readers.insert(
      node.path().to_owned(),
      StatusReader {
        source_node: source_node.to_owned(),
        source_port: source_port.to_owned(),
        max_age: Duration::from_millis(max_age_ms as u64),
      },
    );
  }
  state.status_readers = readers;
  Ok(())
}

struct CrossSampler {
  stop: Arc<AtomicBool>,
  snapshot: Arc<Mutex<CrossSnapshot>>,
  pools: Arc<OutputPools>,
  thread: Option<std::thread::JoinHandle<()>>,
  delivery_thread: Option<std::thread::JoinHandle<()>>,
}

fn sync_cross_sampler(state: &mut State) {
  let Some(sampler) = state.cross_sampler.as_ref() else {
    return;
  };
  if let Ok(snapshot) = sampler.snapshot.lock() {
    state.last_mock_sequence = snapshot.sequence;
    state.skipped_mock_samples = snapshot.skipped;
    if state.cross_error.as_deref() == Some("service_unavailable") {
      return;
    }
    state.cross_error = snapshot
      .error
      .clone()
      .or_else(|| snapshot.source_error.clone());
  }
}

fn signal_cross_sampler(state: &State) {
  if let Some(sampler) = state.cross_sampler.as_ref() {
    sampler.stop.store(true, Ordering::SeqCst);
    sampler.pools.stop();
  }
}

fn stop_cross_sampler(state: &mut State) {
  if let Some(mut sampler) = state.cross_sampler.take() {
    sampler.stop.store(true, Ordering::SeqCst);
    sampler.pools.stop();
    if let Some(thread) = sampler.thread.take() {
      let _ = thread.join();
    }
    if let Some(thread) = sampler.delivery_thread.take() {
      let _ = thread.join();
    }
    if let Ok(snapshot) = sampler.snapshot.lock() {
      state.last_mock_sequence = snapshot.sequence;
      state.skipped_mock_samples = snapshot.skipped;
      if let Some(error) = snapshot.error.as_ref() {
        state.cross_error = Some(error.clone());
      }
    }
  }
}

fn start_cross_sampler(state: &mut State, registry: &NodeTypeRegistry) -> Result<(), String> {
  let stop = Arc::new(AtomicBool::new(false));
  let snapshot = Arc::new(Mutex::new(CrossSnapshot::default()));
  let ceiling = eos_profile::pool::mock_compatibility_reservation()
    .map_err(|error| error.to_string())? as usize;
  let domain = state
    .pool_domain
    .get_or_insert_with(|| crate::pool::PoolDomain::new(ceiling));
  domain
    .set_ceiling(ceiling)
    .map_err(|error| error.to_string())?;
  let pools = Arc::new(OutputPools::configured_in_domain(
    &state.run_id,
    &state.revision,
    &[(
      state.mock_observer.clone(),
      "observation".into(),
      "arm_monitor_state@v0.2".into(),
      1024 * 1024,
    )],
    &json!({"robot_id":if state.robot_id.is_empty(){"runtime"}else{&state.robot_id},"eos_instance":if state.eos_instance.is_empty(){"eos"}else{&state.eos_instance},"pool_budget_bytes":ceiling}),
    Some(domain),
  )?);

  let mut route = State {
    run_id: state.run_id.clone(),
    revision: state.revision.clone(),
    mock_socket: state.mock_socket.clone(),
    mock_observer: state.mock_observer.clone(),
    worker_socket: state.worker_socket.clone(),
    admission_token: state.admission_token.clone(),
    observation_pools: Some(Arc::clone(&pools)),
    ..State::default()
  };
  let delivery = State {
    run_id: state.run_id.clone(),
    revision: state.revision.clone(),
    mock_observer: state.mock_observer.clone(),
    worker_socket: state.worker_socket.clone(),
    cross_links: state.cross_links.clone(),
    pool_sources: state.pool_sources.clone(),
    admission_token: state.admission_token.clone(),
    native_outputs: state.native_outputs.clone(),
    native_output_limits: state.native_output_limits.clone(),
    native_reply_limit: state.native_reply_limit,
    native_reply_scratch: state.native_reply_scratch,
    ..State::default()
  };
  // One latest-value slot and one active delivery; no history/backlog accumulates.
  let pending = Arc::new(Mutex::new(None::<Value>));
  let delivery_pending = Arc::clone(&pending);
  let delivery_stop = Arc::clone(&stop);
  let delivery_snapshot = Arc::clone(&snapshot);
  let delivery_registry = registry.clone();
  let delivery_thread = std::thread::spawn(move || {
    while !delivery_stop.load(Ordering::SeqCst) {
      let payload = delivery_pending
        .lock()
        .ok()
        .and_then(|mut slot| slot.take());
      if let Some(payload) = payload {
        let mut outputs = Vec::new();
        let result = if payload["@pool_source_unavailable"] == true {
          native_worker_exchange(&delivery.worker_socket, &json!({"op":"pool_source_unavailable","run_id":delivery.run_id,"revision":delivery.revision,"admission_token":delivery.admission_token,"source_node":delivery.mock_observer,"source_port":"observation"})).and_then(|reply| if reply["ok"] == true { Ok(()) } else { Err("pool_source_invalidation_failed".into()) })
        } else {
          forward_mock_observation(&delivery, &delivery_registry, &payload, &mut outputs)
        };
        if let Ok(mut snapshot) = delivery_snapshot.lock() {
          snapshot.error = result.err();
        }
      } else {
        std::thread::sleep(Duration::from_millis(1));
      }
    }
  });
  let registry = registry.clone();
  let thread_stop = Arc::clone(&stop);
  let thread_snapshot = Arc::clone(&snapshot);
  let native_mirror = state
    .pool_sources
    .contains(&(state.mock_observer.clone(), "observation".into()));
  let thread = std::thread::spawn(move || {
    let mut unavailable_sent = false;
    while !thread_stop.load(Ordering::SeqCst) {
      let previous_sequence = route.last_mock_sequence;
      match route_mock_observation(&mut route, &registry) {
        Ok(reply) => {
          unavailable_sent = false;
          if route.last_mock_sequence > previous_sequence {
            if let Some(payload) = reply["outputs"]
              .as_array()
              .and_then(|outputs| outputs.first())
              .map(|output| output["output"]["payload"].clone())
            {
              if let Ok(mut slot) = pending.lock() {
                *slot = Some(payload);
              }
            }
          }
          if let Ok(mut snapshot) = thread_snapshot.lock() {
            snapshot.source_error = None;
            snapshot.sequence = route.last_mock_sequence;
            snapshot.skipped = route.skipped_mock_samples;
          }
        }
        Err(error) => {
          if native_mirror && !unavailable_sent {
            // Serialize source loss after any in-flight sample forwarding, so a
            // delayed older sample cannot restore a pool after loss notification.
            if let Ok(mut slot) = pending.lock() {
              *slot = Some(json!({"@pool_source_unavailable":true}));
            }
            unavailable_sent = true;
          }
          if let Some(pools) = route.observation_pools.as_ref() {
            pools.unavailable(&route.mock_observer);
          }
          mark_cross_error(&mut route, &error);
          if let Ok(mut snapshot) = thread_snapshot.lock() {
            snapshot.source_error = Some(error);
          }
          // Consumer failures do not stop device observation collection.
        }
      }
      // The worker's own sampler controls when a new source sequence exists.
      // Yield between reads without imposing an additional observation rate.
      std::thread::sleep(Duration::from_millis(1));
    }
  });
  state.cross_sampler = Some(CrossSampler {
    stop,
    snapshot,
    pools,
    thread: Some(thread),
    delivery_thread: Some(delivery_thread),
  });
  Ok(())
}

#[derive(Clone)]
struct EiLink {
  source: String,
  source_identity: Option<String>,
  output: String,
  target: String,
  input: String,
}
impl EiLink {
  fn wire_source(&self) -> &str {
    self.source_identity.as_deref().unwrap_or(&self.source)
  }
}
impl State {
  fn immediate_ei_links(&self) -> impl Iterator<Item = &EiLink> {
    // The export pump delivers combined status from the run's canonical cache.
    // An observe/input reply must not independently replay it to listeners.
    self.ei_links.iter().filter(|link| {
      !self
        .event_outputs
        .contains(&(link.source.clone(), link.output.clone()))
        && (link.output != "snapshot" || !self.export_nodes.contains(&link.source))
    })
  }
}
#[derive(Clone)]
struct InputLink {
  source: String,
  output: String,
  target: String,
  input: String,
  data_type: String,
}
#[derive(Clone)]
struct CrossLink {
  source: String,
  output: String,
  target: String,
  input: String,
  data_type: String,
}

fn retire_cpu_outgoing(state: &mut State) {
  // Active tasks retain the retired pool until their slot guards exit. New runs
  // receive a fresh cache, so historical endpoint paths cannot exhaust capacity.
  let retired = std::mem::take(&mut state.cpu_outgoing);
  retired.close();
}

fn forward_ei_input(
  socket: &Path,
  run_id: &str,
  revision: &str,
  link: &EiLink,
  payload: &Value,
  (pool, generation): (&super::bridge::Outgoing, &AtomicBool),
) -> Result<(), String> {
  let body = pool.input_envelope(
    json!({"schema_version":1,"core":"ei","op":"input","run_id":run_id,"revision":revision,
    "source_node":link.wire_source(),"source_port":link.output,"node":link.target,"port":link.input,"payload":payload}),
    None,
  )?;
  let body = serde_json::to_vec(&body).map_err(|error| error.to_string())?;
  pool.request(socket, run_id, revision, &body, generation)
}

fn route_mock_observation(state: &mut State, registry: &NodeTypeRegistry) -> Result<Value, String> {
  let run_id = &state.run_id;
  let revision = &state.revision;
  let source = &state.mock_observer;
  let observation = native_worker_exchange(
    &state.mock_socket,
    &json!({"schema_version":1,"core":"eos","op":"observe_output","run_id":run_id,
      "revision":revision,"node":source,"port":"observation"}),
  )?;
  if observation["schema_version"] != 1
    || observation["core"] != "eos"
    || observation["ok"] != true
    || observation["run_id"] != *run_id
    || observation["revision"] != *revision
    || observation["node"] != *source
    || observation["port"] != "observation"
  {
    return Err("mock_observation_invalid".into());
  }
  let payload = &observation["payload"];
  registry
    .validate_data_payload("arm_monitor_state@v0.2", payload)
    .map_err(|_| "mock_observation_payload_invalid")?;
  let mut outputs = vec![json!({"node":source,"output":{"port":"observation","payload":payload}})];
  let sequence = payload["sequence"]
    .as_u64()
    .ok_or("mock_observation_payload_invalid")?;
  if sequence <= state.last_mock_sequence {
    return Ok(
      json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,
      "revision":revision,"outputs":outputs}),
    );
  }
  if let Some(pools) = state.observation_pools.as_ref() {
    pools.publish(
      source,
      "observation",
      sequence,
      &json!({"port":"observation","payload":payload}),
    )?;
  }
  forward_mock_observation(state, registry, payload, &mut outputs)?;
  let skipped = sequence.saturating_sub(state.last_mock_sequence.saturating_add(1));
  if skipped > 0 {
    let previous = state.skipped_mock_samples;
    state.skipped_mock_samples = previous.saturating_add(skipped);
    if previous == 0 || state.skipped_mock_samples / 100 > previous / 100 {
      let _ = super::eos_log::append_with_run(
        "warn",
        "eos.aether_profile.owner",
        &format!(
          "EOS observation sampler skipped {skipped} sequences; total {}",
          state.skipped_mock_samples
        ),
        Some(run_id),
      );
    }
  }
  state.last_mock_sequence = sequence;
  Ok(
    json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"outputs":outputs}),
  )
}

fn forward_mock_observation(
  state: &State,
  registry: &NodeTypeRegistry,
  payload: &Value,
  outputs: &mut Vec<Value>,
) -> Result<(), String> {
  let run_id = &state.run_id;
  let revision = &state.revision;
  let source = &state.mock_observer;
  let sequence = payload["sequence"]
    .as_u64()
    .ok_or("mock_observation_payload_invalid")?;
  if state
    .pool_sources
    .contains(&(source.clone(), "observation".into()))
  {
    let reply = native_data_exchange(
      state,
      &json!({"op":"pool_publish","run_id":run_id,"revision":revision,"admission_token":state.admission_token,"source_node":source,"source_port":"observation","sequence":sequence,"payload":payload}),
    )?;
    if reply["ok"] != true {
      return Err("pool_source_delivery_failed".into());
    }
    if let Some(emitted) = reply["outputs"].as_array() {
      outputs.extend(emitted.iter().cloned());
    }
  }
  if state.cross_links.len() > 256 {
    return Err("cross_worker_delivery_limit".into());
  }
  for link in state.cross_links.iter().filter(|link| {
    link.source == *source
      && link.output == "observation"
      && !state
        .pool_sources
        .contains(&(link.source.clone(), link.output.clone()))
  }) {
    registry
      .validate_data_payload(&link.data_type, payload)
      .map_err(|_| "mock_observation_payload_invalid")?;
    let reply = native_data_exchange(
      state,
      &json!({"op":"input","run_id":run_id,"revision":revision,
        "source_node":link.source,"source_port":link.output,"node":link.target,
        "port":link.input,"payload":payload}),
    )?;
    if reply["ok"] != true {
      return Err("cross_worker_delivery_failed".into());
    }
    let emitted = reply["outputs"]
      .as_array()
      .ok_or("cross_worker_outputs_invalid")?;
    for output in emitted {
      let node = output["node"]
        .as_str()
        .ok_or("cross_worker_output_invalid")?;
      let port = output["output"]["port"]
        .as_str()
        .ok_or("cross_worker_output_invalid")?;
      let data_type = state
        .native_outputs
        .get(&(node.to_owned(), port.to_owned()))
        .ok_or("cross_worker_output_invalid")?;
      if registry.data_type(data_type).is_some() {
        registry
          .validate_data_payload_with_limit(
            data_type,
            &output["output"]["payload"],
            admitted_output_limit(registry, &state.native_output_limits, node, port, data_type),
          )
          .map_err(|_| "cross_worker_output_invalid")?;
      }
    }
    outputs.extend(emitted.iter().cloned());
    if outputs.len() > 256 {
      return Err("cross_worker_delivery_limit".into());
    }
  }
  Ok(())
}

fn mark_cross_error(state: &mut State, reason: &str) {
  if state.cross_error.is_none() {
    let _ = super::eos_log::append_with_run(
      "error",
      "eos.aether_profile.owner",
      &format!("EOS cross-worker observation delivery failed: {reason}"),
      Some(&state.run_id),
    );
    state.cross_error = Some(reason.to_owned());
  }
}

fn pool_observation_waiting(reason: &str) -> bool {
  matches!(
    reason,
    "pool_snapshot_warming_up" | "pool_Stale" | "pool_Empty" | "pool_NoNewSample"
  )
}

fn mark_native_observation_error(state: &mut State, reason: &str) {
  if pool_observation_waiting(reason) {
    return;
  }
  if state.cross_error.is_none() {
    let _ = super::eos_log::append_with_run(
      "error",
      "eos.aether_profile.owner",
      &format!("EOS native observation route failed: {reason}"),
      Some(&state.run_id),
    );
    state.cross_error = Some(reason.to_owned());
  }
}

const SERVICE_PROBE_BUDGET: Duration = Duration::from_secs(3);
const SERVICE_FIRST_ATTEMPT: Duration = Duration::from_secs(1);
const SERVICE_RETRY_DELAY: Duration = Duration::from_millis(50);
const SERVICE_SWEEP_INTERVAL: Duration = Duration::from_millis(500);

struct ServiceHealth {
  node: eos_profile::NodeProfile,
  result: Result<(), &'static str>,
  attempts: u8,
  elapsed: Duration,
}

fn check_selected_services(state: &mut State) {
  if state.cross_error.is_some()
    || state.run_id.is_empty()
    || state.stopping
    || state.service_endpoints.is_empty()
  {
    return;
  }
  if let Some(probe) = &state.service_probe {
    if !probe.is_finished() {
      return;
    }
    let probe = state.service_probe.take().expect("finished service probe");
    let Ok(health) = probe.join() else {
      mark_native_observation_error(state, "service_unavailable");
      return;
    };
    record_service_health(&health, &state.run_id, &state.revision, &state.eos_instance);
    if health.result.is_err() {
      state.cross_error = Some("service_unavailable".into());
      return;
    }
    if state.service_probe_index == 0 {
      state.service_probe_after = Some(Instant::now() + SERVICE_SWEEP_INTERVAL);
    }
  }
  if state
    .service_probe_after
    .is_some_and(|after| Instant::now() < after)
  {
    return;
  }
  let (handoff, node) = state.service_endpoints[state.service_probe_index].clone();
  let run_id = state.run_id.clone();
  let revision = state.revision.clone();
  let active = state.input_admission.clone();
  match std::thread::Builder::new()
    .name("eos-service-health".into())
    .spawn(move || check_service_health(&handoff, node, &run_id, &revision, Some(&active)))
  {
    Ok(probe) => {
      state.service_probe = Some(probe);
      state.service_probe_index = (state.service_probe_index + 1) % state.service_endpoints.len();
    }
    Err(_) => {
      mark_native_observation_error(state, "service_unavailable");
    }
  }
}

fn record_service_health(health: &ServiceHealth, run_id: &str, revision: &str, instance: &str) {
  let (level, code, outcome) = match health.result {
    Err(reason) => ("error", "node_service_lost", reason),
    Ok(()) if health.attempts > 1 => ("info", "node_service_recovered", "ready_after_retry"),
    Ok(()) => return,
  };
  if let Some(log) = NodeDiagnostics::new(health.node.path(), run_id, revision, instance) {
    log.record(
      level,
      code,
      &format!(
        "EOS package service health: {outcome}, attempts={}, elapsed_ms={}, budget_ms={}",
        health.attempts,
        health.elapsed.as_millis(),
        SERVICE_PROBE_BUDGET.as_millis()
      ),
      None,
    );
  }
}

fn check_service_health(
  handoff: &Value,
  node: eos_profile::NodeProfile,
  run_id: &str,
  revision: &str,
  active: Option<&AtomicBool>,
) -> ServiceHealth {
  let started = Instant::now();
  let (result, attempts) = retry_service_health(started, |deadline| {
    if active.is_some_and(|active| !active.load(Ordering::Acquire)) {
      return Err("service_probe_cancelled");
    }
    probe_service_handoff(handoff, &node, run_id, revision, deadline)
  });
  ServiceHealth {
    node,
    result,
    attempts,
    elapsed: started.elapsed(),
  }
}

fn retry_service_health(
  started: Instant,
  mut probe: impl FnMut(Instant) -> Result<(), &'static str>,
) -> (Result<(), &'static str>, u8) {
  let result = probe(started + SERVICE_FIRST_ATTEMPT);
  let deadline = started + SERVICE_PROBE_BUDGET;
  if result != Err("service_not_ready") || Instant::now() + SERVICE_RETRY_DELAY >= deadline {
    return (result, 1);
  }
  std::thread::sleep(SERVICE_RETRY_DELAY);
  (probe(deadline), 2)
}

fn adapter_command_payload<'a>(
  node_type: &str,
  port: &eos_profile::Port,
  payload: &'a Value,
) -> Result<Cow<'a, Value>, &'static str> {
  if port
    .contract
    .as_ref()
    .is_some_and(|c| c.owner == "isos" && c.id == port.data_type.id() && c.version == "1.1")
  {
    // Registered 1.1 ports carry the exact bounded package payload. Dispatcher
    // reservation, run fences and native Stop proof are unchanged.
    return Ok(Cow::Borrowed(payload));
  }
  let standard = port.contract.as_ref().is_some_and(|contract| {
    contract.owner == "isos" && contract.id == port.data_type.id() && contract.version == "1.0"
  });
  eos_builtin_nodes::hardware::command_for_adapter(node_type, &port.name, payload, standard)
}

fn worker_stop_proof(socket: &Path) -> Result<(), String> {
  let deadline = Instant::now() + Duration::from_secs(2);
  let mut worker = island_foundation::bridge::connect_bounded(socket, Duration::from_secs(2))
    .map_err(|_| "worker Stop endpoint unavailable")?;
  worker
    .set_write_timeout(Some(Duration::from_secs(2)))
    .map_err(|_| "worker Stop timeout setup failed")?;
  worker
    .write_all(b"stop\n")
    .map_err(|_| "worker Stop request failed")?;
  let mut bytes = Vec::new();
  loop {
    let remaining = deadline
      .checked_duration_since(Instant::now())
      .ok_or("worker Stop proof timed out")?;
    worker
      .set_read_timeout(Some(remaining))
      .map_err(|_| "worker Stop timeout setup failed")?;
    let mut buffer = [0u8; 512];
    let count = worker
      .read(&mut buffer)
      .map_err(|_| "worker Stop proof timed out")?;
    if count == 0 {
      return Err("worker Stop proof missing".into());
    }
    bytes.extend_from_slice(&buffer[..count]);
    if bytes.len() > 512 {
      return Err("worker Stop proof exceeds limit".into());
    }
    match serde_json::from_slice::<Value>(&bytes) {
      Ok(value) if value["ok"] == true => return Ok(()),
      Ok(_) => return Err("worker Stop proof rejected".into()),
      Err(error) if error.is_eof() => (),
      Err(_) => return Err("worker Stop proof invalid".into()),
    }
  }
}

fn stop_child(child: &mut Child, socket: &Path) -> Result<(), String> {
  worker_stop_proof(socket)?;
  for _ in 0..40 {
    match child.try_wait() {
      Ok(Some(_)) => return cleanup_worker_socket(socket),
      Ok(None) => std::thread::sleep(Duration::from_millis(25)),
      Err(error) => return Err(format!("worker wait failed: {error}")),
    }
  }
  match child.kill() {
    Ok(()) => {}
    Err(_error) if child.try_wait().ok().flatten().is_some() => {
      return cleanup_worker_socket(socket);
    }
    Err(error) => return Err(format!("worker kill failed: {error}")),
  }
  child
    .wait()
    .map_err(|error| format!("worker reap failed: {error}"))?;
  cleanup_worker_socket(socket)
}

fn cleanup_worker_socket(socket: &Path) -> Result<(), String> {
  match fs::remove_file(socket) {
    Ok(()) => Ok(()),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
    Err(error) => Err(format!("worker socket cleanup failed: {error}")),
  }
}

fn abort_package_child(state: &mut State) {
  if let Some(mut process) = state.package_child.take() {
    let _ = process.stop_with_proof(|| Err("native adapter Stop unavailable".into()));
  }
  if !state.package_socket.as_os_str().is_empty() {
    let _ = fs::remove_file(&state.package_socket);
    state.package_socket.clear();
  }
}

fn rollback_native_start(state: &mut State) -> bool {
  let admission_closed = state
    .external_dispatchers
    .values()
    .all(|dispatcher| dispatcher.close().is_ok());
  if !admission_closed {
    return false;
  }
  if let Some(child) = state.child.as_mut() {
    if stop_child(child, &state.worker_socket).is_err() {
      return false;
    }
    state.child = None;
  }
  if let Some(process) = state.package_child.as_mut() {
    if process.stop_with_proof(|| Ok(())).is_err() {
      return false;
    }
    state.package_child = None;
  }
  if !state.package_socket.as_os_str().is_empty() {
    let _ = fs::remove_file(&state.package_socket);
    state.package_socket.clear();
  }
  state.run_id.clear();
  state.session_id = None;
  state.revision.clear();
  state.worker_socket.clear();
  state.worker_loss_reported = false;
  state.native = false;
  state.mixed = false;
  state.demo_activation_enabled = false;
  state.mock_child = None;
  state.mock_socket.clear();
  state.mock_observer.clear();
  state.sdk_receipts.clear();
  state.sdk_step_receipts.clear();
  state.sdk_dispatcher_grants.clear();
  state.cross_links.clear();
  state.last_mock_sequence = 0;
  state.skipped_mock_samples = 0;
  state.cross_error = None;
  state.service_endpoints.clear();
  state.service_probe = None;
  state.service_probe_index = 0;
  state.service_probe_after = None;
  state.ei_socket = None;
  state.ei_links.clear();
  state.event_outputs.clear();
  state.event_after_sequence = 0;
  state.event_poll_after = None;
  state.event_reply = None;
  state.native_inputs.clear();
  state.inference_nodes.clear();
  state.input_admission.store(false, Ordering::Release);
  state.native_outputs.clear();
  state.debug_inputs.clear();
  state.debug_endpoints.clear();
  state.native_output_limits.clear();
  state.native_reply_limit = 0;
  state.native_reply_scratch = 0;
  state.native_observers.clear();
  state.vision_transfers.clear();
  state.vision_ports.clear();
  state.vision_token.clear();
  state.camera_sessions.clear();
  state.camera_controls.clear();
  state.external_dispatchers.clear();
  state.external_part_owners.clear();
  state.external_ports.clear();
  state.external_types.clear();
  state.external_frames.clear();
  state.external_joints.clear();
  state.external_limits.clear();
  state.admission_token.clear();
  true
}

fn rollback_mixed_start_failure(state: &mut State, mock: &mut State, failure: Value) -> Value {
  state.mock_child = mock.child.take();
  state.mock_socket = std::mem::take(&mut mock.worker_socket);
  state.mixed = true;
  let uncertain = |error: String| {
    json!({"schema_version":1,"core":"eos","ok":false,
    "state":"stop_uncertain","run_id":state.run_id,"revision":state.revision,"error":error})
  };
  if state
    .external_dispatchers
    .values()
    .any(|dispatcher| dispatcher.close().is_err())
  {
    return uncertain("dispatcher_admission_close_failed".into());
  }
  if let Some(child) = state.mock_child.as_mut() {
    if let Err(error) = stop_child(child, &state.mock_socket) {
      return uncertain(error);
    }
    state.mock_child = None;
  }
  if let Some(child) = state.child.as_mut() {
    if let Err(error) = stop_child(child, &state.worker_socket) {
      return uncertain(error);
    }
    state.child = None;
  }
  if let Some(process) = state.package_child.as_mut() {
    if let Err(error) = process.stop_with_proof(|| Ok(())) {
      return uncertain(error);
    }
    state.package_child = None;
  }
  if rollback_native_start(state) {
    failure
  } else {
    json!({"schema_version":1,"core":"eos","ok":false,"state":"stop_uncertain",
      "error":"startup_cleanup_unproven"})
  }
}

fn valid_button_source(path: &str) -> bool {
  let parts: Vec<_> = path.split('/').collect();
  matches!(parts.as_slice(), ["isos", "ui", "button", id] if !id.is_empty() && id.len() <= 48 && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')))
}

fn new_admission_token() -> Result<String, String> {
  let mut bytes = [0u8; 32];
  File::open("/dev/urandom")
    .and_then(|mut file| file.read_exact(&mut bytes))
    .map_err(|error| error.to_string())?;
  Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

// A hardware part selects one command input. Other declared inputs (for
// example mode) remain unavailable unless selected by that part's owner.
fn retain_owned_command_ports(
  ports: &mut BTreeMap<(String, String), String>,
  owners: &BTreeMap<(String, String), (String, String)>,
) -> bool {
  if ports
    .keys()
    .any(|(node, _)| !owners.keys().any(|(owned, _)| owned == node))
  {
    return false;
  }
  ports.retain(|binding, _| owners.contains_key(binding));
  true
}

fn matches_dispatcher_part(request: &Value, dispatcher_id: &str, part_port: &str) -> bool {
  request["dispatcher"] == format!("eos/dispatcher/parts/{dispatcher_id}")
    && request["part_port"] == part_port
}

/// IsOS supplies this run-scoped endpoint. Graph authors may select a service
/// instance, but cannot supply an endpoint, generation, or configuration hash.
fn service_handoff<'a>(
  request: &'a Value,
  node: &eos_profile::NodeProfile,
) -> Result<Option<&'a Value>, &'static str> {
  let Some(instance) = node.adapter.settings.get("service_instance") else {
    return Ok(None);
  };
  let Some(instance) = instance.as_str() else {
    return Err("invalid_service_instance");
  };
  let pin = node
    .adapter
    .package
    .as_ref()
    .ok_or("service_package_pin_missing")?;
  let handoff = &request["endpoints"]["package_services"][node.path()];
  let socket = handoff["socket_path"]
    .as_str()
    .ok_or("service_socket_missing")?;
  let generation = handoff["service_generation"]
    .as_str()
    .ok_or("service_generation_missing")?;
  let digest = handoff["config_digest"]
    .as_str()
    .ok_or("service_config_digest_missing")?;
  if handoff["package"]["id"] != pin.id
    || handoff["package"]["version"] != pin.version
    || handoff["service_instance"] != instance
    || !std::path::Path::new(socket).is_absolute()
    || socket.len() > 102
    || generation.is_empty()
    || generation.len() > 128
    || digest.len() != 64
    || !digest
      .bytes()
      .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    || node.adapter.settings.contains_key("socket_path")
    || node.adapter.settings.contains_key("service_generation")
    || node.adapter.settings.contains_key("config_digest")
  {
    return Err("service_handoff_mismatch");
  }
  Ok(Some(handoff))
}

fn probe_service_handoff(
  handoff: &Value,
  node: &eos_profile::NodeProfile,
  run_id: &str,
  revision: &str,
  deadline: Instant,
) -> Result<(), &'static str> {
  let pin = node
    .adapter
    .package
    .as_ref()
    .ok_or("service_package_pin_missing")?;
  let instance = node
    .adapter
    .settings
    .get("service_instance")
    .and_then(|value| value.as_str())
    .ok_or("invalid_service_instance")?;
  let device = node
    .adapter
    .settings
    .get("device_id")
    .and_then(|value| value.as_str())
    .filter(|value| !value.is_empty() && value.len() <= 128)
    .ok_or("service_device_missing")?;
  let expected = format!(
    "{:x}",
    Sha256::digest(
      format!(
        "{run_id}:{revision}:{}@{}/{}",
        pin.id, pin.version, instance
      )
      .as_bytes()
    )
  );
  if handoff["service_generation"] != expected {
    return Err("service_generation_mismatch");
  }
  let socket = handoff["socket_path"]
    .as_str()
    .ok_or("service_socket_missing")?;
  if Instant::now() >= deadline {
    return Err("service_not_ready");
  }
  let remaining = deadline
    .checked_duration_since(Instant::now())
    .ok_or("service_not_ready")?;
  let mut stream = island_foundation::bridge::connect_bounded(Path::new(socket), remaining)
    .map_err(|_| "service_not_ready")?;
  let mut health = json!({"version":"2.0.0","id":"eos-health","node":device,
    "op":"health","generation_id":expected});
  if node.node_type == eos_profile::camera_control::CONTROL_TYPE
    && handoff["service_instance"] == "native"
  {
    health["camera_control_only"] = json!(true);
  }
  let body = serde_json::to_vec(&health).map_err(|_| "service_not_ready")?;
  let mut header = [0u8; 8];
  header[..4].copy_from_slice(&(body.len() as u32).to_le_bytes());
  service_write_all(&mut stream, &header, deadline)?;
  service_write_all(&mut stream, &body, deadline)?;
  service_read_exact(&mut stream, &mut header, deadline)?;
  let metadata_size = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
  let payload_size = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
  if !(1..=65536).contains(&metadata_size) || payload_size != 0 {
    return Err("service_health_invalid_reply");
  }
  let mut metadata = vec![0u8; metadata_size];
  service_read_exact(&mut stream, &mut metadata, deadline)?;
  let reply: Value =
    serde_json::from_slice(&metadata).map_err(|_| "service_health_invalid_reply")?;
  if reply["version"] != "2.0.0" || reply["id"] != "eos-health" {
    return Err("service_health_invalid_reply");
  }
  let generation = reply["generation_id"].as_str();
  if generation.is_some_and(|generation| generation != expected) {
    return Err("service_generation_mismatch");
  }
  if reply["ok"] == false && reply["error"]["code"] == "device_unavailable" {
    return Err("service_not_ready");
  }
  if generation != Some(expected.as_str()) {
    return Err("service_generation_mismatch");
  }
  if reply["ok"] != true
    || reply["accepted"] != true
    || !reply["features"]
      .as_array()
      .is_some_and(|features| features.iter().any(|feature| feature == "strict-socket-v1"))
  {
    return Err("service_not_ready");
  }
  Ok(())
}

fn service_read_exact(
  stream: &mut UnixStream,
  mut bytes: &mut [u8],
  deadline: Instant,
) -> Result<(), &'static str> {
  while !bytes.is_empty() {
    service_io_timeout(stream, deadline)?;
    match stream.read(bytes) {
      Ok(0) => return Err("service_not_ready"),
      Ok(count) => bytes = &mut bytes[count..],
      Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
      Err(_) => return Err("service_not_ready"),
    }
  }
  Ok(())
}
fn service_write_all(
  stream: &mut UnixStream,
  mut bytes: &[u8],
  deadline: Instant,
) -> Result<(), &'static str> {
  while !bytes.is_empty() {
    service_io_timeout(stream, deadline)?;
    match stream.write(bytes) {
      Ok(0) => return Err("service_not_ready"),
      Ok(count) => bytes = &bytes[count..],
      Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
      Err(_) => return Err("service_not_ready"),
    }
  }
  Ok(())
}

fn service_io_timeout(stream: &UnixStream, deadline: Instant) -> Result<(), &'static str> {
  let remaining = deadline.saturating_duration_since(Instant::now());
  if remaining.is_zero() {
    return Err("service_not_ready");
  }
  stream
    .set_read_timeout(Some(remaining))
    .map_err(|_| "service_not_ready")?;
  stream
    .set_write_timeout(Some(remaining))
    .map_err(|_| "service_not_ready")?;
  Ok(())
}

fn lifecycle_http_status(op: &str, reply: &Value) -> u16 {
  if reply["ok"] == true {
    return 200;
  }
  if (op == "activate" || op == "result")
    && matches!(
      reply["error"].as_str(),
      Some("outcome_unknown" | "worker_unavailable")
    )
  {
    return 503;
  }
  422
}

fn journal_result(state: &State, event_id: &str) -> Value {
  let path = (if state.mixed {
    &state.mock_socket
  } else {
    &state.worker_socket
  })
  .with_file_name(format!("eos-commands-{}.jsonl", state.run_id));
  let Ok(file) = fs::File::open(path) else {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"worker_unavailable"});
  };
  let mut result = None;
  for line in BufReader::new(file).lines() {
    let Ok(line) = line else { break };
    let Ok(entry) = serde_json::from_str::<Value>(&line) else {
      break;
    };
    if entry["event_id"] == event_id {
      let candidate = &entry["result"];
      if candidate["run_id"] == state.run_id
        && candidate["revision"] == state.revision
        && candidate["event_id"] == event_id
        && candidate["ok"] == true
      {
        result = Some(candidate.clone());
      } else {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"outcome_unknown"});
      }
    }
  }
  let Some(mut result) = result else {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"event_not_found"});
  };
  if matches!(result["status"].as_str(), Some("accepted" | "running")) {
    result["status"] = json!("outcome_unknown");
  }
  result
}

fn worker_state(socket: &Path, run_id: &str) -> Option<&'static str> {
  let Ok(mut stream) = island_foundation::bridge::connect_bounded(socket, Duration::from_secs(2))
  else {
    return None;
  };
  if stream
    .set_read_timeout(Some(Duration::from_secs(1)))
    .is_err()
    || stream.write_all(b"status\n").is_err()
  {
    return None;
  }
  let mut bytes = Vec::new();
  let Ok(_) = stream.take(512).read_to_end(&mut bytes) else {
    return None;
  };
  let reply = serde_json::from_slice::<Value>(&bytes).ok()?;
  if reply["ok"] != true || reply["run_id"] != run_id {
    return None;
  }
  match reply["state"].as_str()? {
    "ready" => Some("ready"),
    "degraded" => Some("degraded"),
    "stale" => Some("stale"),
    "stopped" => Some("stopped"),
    _ => None,
  }
}

fn aggregate_worker_state(
  native: Option<&'static str>,
  mock: Option<&'static str>,
  mixed: bool,
) -> Option<&'static str> {
  if !mixed {
    return native;
  }
  let (Some(native), Some(mock)) = (native, mock) else {
    return None;
  };
  if native == "stale" || mock == "stale" {
    Some("stale")
  } else if native == "degraded" || mock == "degraded" {
    Some("degraded")
  } else if native == "ready" && mock == "ready" {
    Some("ready")
  } else {
    Some("stopped")
  }
}

pub fn serve_with_loader(
  socket: &Path,
  load: impl FnOnce()
    -> Result<(NodeTypeRegistry, super::package_runtime::PackageInputs), Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
  if !socket.is_absolute() {
    return Err("owner socket must be absolute".into());
  }
  if socket.exists() {
    if !fs::symlink_metadata(socket)?.file_type().is_socket() {
      return Err("owner socket already exists".into());
    }
    match island_foundation::bridge::connect_bounded(socket, Duration::from_secs(2)) {
      Err(error) if error.kind() == std::io::ErrorKind::ConnectionRefused => {
        fs::remove_file(socket)?
      }
      _ => return Err("owner socket already exists".into()),
    }
  }
  let parent = socket.parent().ok_or("owner socket has no parent")?;
  if !parent.is_dir() {
    return Err("owner socket parent does not exist".into());
  }
  let listener = UnixListener::bind(socket)?;
  // Signals are a local emergency stop lane. They do not depend on a saved
  // graph revision or run ID, and the owner still stops its child first.
  unsafe {
    libc::signal(
      libc::SIGINT,
      request_shutdown as *const () as libc::sighandler_t,
    );
    libc::signal(
      libc::SIGTERM,
      request_shutdown as *const () as libc::sighandler_t,
    );
  }
  listener.set_nonblocking(true)?;
  fs::set_permissions(socket, fs::Permissions::from_mode(0o600))?;
  let _ = super::eos_log::append_with_run(
    "info",
    "eos.aether_profile.owner",
    "EOS owner service listening",
    None,
  );
  let processes = process_inventory::Inventory::default();
  let incoming = transport::Incoming::start(listener, processes.clone())?;
  let (registry, package_inputs) = match load() {
    Ok(inputs) => inputs,
    Err(error) => {
      let _ = fs::remove_file(socket);
      return Err(error);
    }
  };
  processes.setup_ready();
  let registry = &registry;
  let mut state = State {
    processes,
    package_inputs,
    ..State::default()
  };
  while !SHUTDOWN_REQUESTED.load(Ordering::SeqCst) {
    flush_deferred_inputs(&mut state);
    flush_forward(&mut state);
    pump_events(&mut state);
    pump_exports(&mut state);
    if let Some((mut stream, bytes)) = incoming.next()? {
      stream.set_nonblocking(false)?;
      stream.set_write_timeout(Some(Duration::from_secs(2)))?;
      let _ = respond_buffered(&mut stream, bytes, registry, &mut state, socket, false);
    } else {
      std::thread::sleep(Duration::from_millis(1));
    }
    if let Some(job) = state
      .cpu_bridge
      .as_ref()
      .and_then(super::bridge::Server::next)
    {
      match job {
        super::bridge::Job::Hello {
          metadata,
          epoch,
          reply,
        } => {
          let live = state
            .child
            .as_mut()
            .is_some_and(|child| child.try_wait().ok().flatten().is_none());
          let accepted = state
            .cpu_bridge
            .as_ref()
            .is_some_and(|bridge| bridge.control.current(epoch))
            && !state.stopping
            && live
            && !state.run_id.is_empty()
            && metadata["run_id"] == state.run_id
            && metadata["revision"] == state.revision
            && state.cpu_outgoing.accepts_hello(&metadata);
          let value = if accepted {
            state
              .cpu_outgoing
              .inbound_ack(&state.run_id, &state.revision)
          } else {
            json!({"error":"bridge_run_unavailable"})
          };
          let _ = reply.send(value);
        }
        super::bridge::Job::Input {
          mut stream,
          run_id,
          revision,
          epoch,
        } => {
          if state
            .cpu_bridge
            .as_ref()
            .is_some_and(|bridge| bridge.control.current(epoch))
            && !state.stopping
            && run_id == state.run_id
            && revision == state.revision
          {
            let _ = respond(&mut stream, registry, &mut state, socket, true);
          } else {
            let _ = write_json(&mut stream, 409, &json!({"error":"bridge_run_unavailable"}));
          }
        }
      }
    }
  }
  drop(incoming);
  state.cpu_bridge.take();
  state.stopping = true;
  state.input_admission.store(false, Ordering::Release);
  retire_cpu_outgoing(&mut state);
  if let Some(stream) = state.input_reply_control.take() {
    let _ = stream.shutdown(std::net::Shutdown::Both);
  }
  state.input_replies.clear();
  state.pending_forward.take();
  signal_cross_sampler(&state);
  if state
    .external_dispatchers
    .values()
    .any(|dispatcher| dispatcher.close().is_err())
  {
    return Err("emergency dispatcher admission close failed".into());
  }
  if let Some(child) = state.mock_child.as_mut() {
    stop_child(child, &state.mock_socket)
      .map_err(|error| format!("emergency EOS mock worker stop failed: {error}"))?;
  }
  if let Some(child) = state.child.as_mut() {
    stop_child(child, &state.worker_socket)
      .map_err(|error| format!("emergency EOS worker stop failed: {error}"))?;
  }
  stop_cross_sampler(&mut state);
  if let Some(process) = state.package_child.as_mut() {
    process.stop_with_proof(|| Ok(()))?;
  }
  fs::remove_file(socket)?;
  Ok(())
}

fn respond(
  stream: &mut UnixStream,
  registry: &NodeTypeRegistry,
  state: &mut State,
  socket: &Path,
  bridged: bool,
) -> Result<(), Box<dyn Error>> {
  let mut bytes = Vec::new();
  loop {
    if bytes.len() > MAX_HEADER {
      return write_json(stream, 431, &json!({"error":"headers_too_large"}));
    }
    let mut chunk = [0u8; 1024];
    let count = stream.read(&mut chunk)?;
    if count == 0 {
      return Ok(());
    }
    bytes.extend_from_slice(&chunk[..count]);
    if bytes.windows(4).any(|part| part == b"\r\n\r\n") {
      break;
    }
  }
  respond_buffered(stream, bytes, registry, state, socket, bridged)
}

fn respond_buffered(
  stream: &mut UnixStream,
  mut bytes: Vec<u8>,
  registry: &NodeTypeRegistry,
  state: &mut State,
  socket: &Path,
  bridged: bool,
) -> Result<(), Box<dyn Error>> {
  let header_end = bytes
    .windows(4)
    .position(|part| part == b"\r\n\r\n")
    .ok_or("missing HTTP headers")?
    + 4;
  if header_end > MAX_HEADER {
    return write_json(stream, 431, &json!({"error":"headers_too_large"}));
  }
  let head = std::str::from_utf8(&bytes[..header_end])?.to_owned();
  let mut lines = head.split("\r\n");
  let request_line = lines.next().ok_or("missing request line")?;
  let mut parts = request_line.split_whitespace();
  let method = parts.next().unwrap_or("");
  let path = parts.next().unwrap_or("");
  if parts.next() != Some("HTTP/1.1") {
    return write_json(stream, 400, &json!({"error":"invalid_http"}));
  }
  let mut content_length = None;
  for line in lines.filter(|line| !line.is_empty()) {
    let Some((name, value)) = line.split_once(':') else {
      return write_json(stream, 400, &json!({"error":"invalid_header"}));
    };
    if name.eq_ignore_ascii_case("content-length") {
      if content_length.is_some() {
        return write_json(stream, 400, &json!({"error":"duplicate_length"}));
      }
      content_length = value.trim().parse::<usize>().ok();
    }
    if name.eq_ignore_ascii_case("transfer-encoding") {
      return write_json(
        stream,
        400,
        &json!({"error":"transfer_encoding_unsupported"}),
      );
    }
  }
  if method == "GET" && path == "/v1/health" {
    sync_cross_sampler(state);
    check_selected_services(state);
    let child_live = state
      .child
      .as_mut()
      .is_some_and(|child| child.try_wait().ok().flatten().is_none());
    let worker = child_live
      .then(|| worker_state(&state.worker_socket, &state.run_id))
      .flatten();
    let mock = if state.mixed {
      state.mock_child.as_mut().and_then(|child| {
        child
          .try_wait()
          .ok()
          .flatten()
          .is_none()
          .then(|| worker_state(&state.mock_socket, &state.run_id))
          .flatten()
      })
    } else {
      None
    };
    let actual = aggregate_worker_state(worker, mock, state.mixed);
    let combined = if state.cross_error.is_some() {
      None
    } else {
      actual
    };
    report_worker_loss(state, actual.is_some());
    let inhibited = state
      .external_dispatchers
      .values()
      .any(|dispatcher| dispatcher.uncertain());
    let dispatchers: BTreeMap<_, _> = state
      .external_dispatchers
      .iter()
      .map(|(id, dispatcher)| {
        (
          id.clone(),
          json!({"movement_inhibited":dispatcher.uncertain()}),
        )
      })
      .collect();
    return write_json(
      stream,
      200,
      &json!({"schema_version":1,"core":"eos","state":if inhibited && combined==Some("ready") {"degraded"} else {combined.unwrap_or(if state.run_id.is_empty() {"idle"} else {"failed"})},"run_id":if state.run_id.is_empty() {None} else {Some(state.run_id.as_str())},"session_id":state.session_id,"data_session_version":island_foundation::contract::PEER_SESSION_VERSION,"owner_event_session_version":island_foundation::contract::OWNER_PEER_SESSION_VERSION,"revision":if state.revision.is_empty() {None} else {Some(state.revision.as_str())},"movement_inhibited":inhibited,"dispatchers":dispatchers,"observation_samples_skipped":state.skipped_mock_samples,"setup_schema_version":3,"processes":state.processes.snapshot()["processes"],"data_admission_open":!state.stopping && !state.run_id.is_empty()}),
    );
  }
  if method == "GET" && path.starts_with("/v1/logs") {
    let Some(after) = path
      .strip_prefix("/v1/logs?after=")
      .and_then(|value| value.parse::<u64>().ok())
    else {
      return write_json(stream, 400, &json!({"error":"invalid_log_cursor"}));
    };
    return match super::owner_log::read_after(after) {
      Ok(page) => write_json(stream, 200, &page),
      Err(_) => write_json(stream, 503, &json!({"error":"owner_logs_unavailable"})),
    };
  }
  if method != "POST" {
    return write_json(stream, 405, &json!({"error":"method_not_allowed"}));
  }
  let Some(length) = content_length else {
    return write_json(stream, 411, &json!({"error":"length_required"}));
  };
  if length > MAX_REQUEST {
    return write_json(stream, 413, &json!({"error":"request_too_large"}));
  }
  let mut body = bytes.split_off(header_end);
  if body.len() > length {
    return write_json(stream, 400, &json!({"error":"invalid_length"}));
  }
  while body.len() < length {
    let mut chunk = [0u8; 8192];
    let read_size = chunk.len().min(length - body.len());
    let count = stream.read(&mut chunk[..read_size])?;
    if count == 0 {
      return write_json(stream, 400, &json!({"error":"truncated_body"}));
    }
    body.extend_from_slice(&chunk[..count]);
  }
  let Some(op) = path.strip_prefix("/v1/") else {
    return write_json(stream, 404, &json!({"error":"not_found"}));
  };
  if !matches!(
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
      | "input"
      | "command"
      | "observe"
      | "status_snapshot"
      | "pool_read"
      | "pool_metrics"
      | "vision_frame"
      | "latest_output"
      | "text-monitor"
      | "vision_subscribe"
      | "debug-capabilities"
      | "debug-endpoint"
      | "debug-read"
      | "debug-pub"
      | "camera_control"
  ) {
    return write_json(stream, 404, &json!({"error":"not_found"}));
  }
  let mut request: Value = match serde_json::from_slice(&body) {
    Ok(value) => value,
    Err(_) => return write_json(stream, 400, &json!({"error":"invalid_json"})),
  };
  let generic_input = op == "input" && bridged && state.cpu_outgoing.generic();
  let expected_version = if generic_input {
    island_foundation::contract::OWNER_EVENT_VERSION
  } else {
    1
  };
  if request["schema_version"].as_u64() != Some(expected_version as u64)
    || request["core"] != "eos"
    || request["op"] != op
  {
    return write_json(stream, 400, &json!({"error":"invalid_envelope"}));
  }
  let lifecycle_session = if matches!(op, "run" | "status" | "stop") {
    let session = request.get("session_id");
    if session.is_some_and(|value| {
      value
        .as_str()
        .is_none_or(|id| island_foundation::identity::Id::parse(id).is_err())
    }) {
      return write_json(stream, 400, &json!({"error":"invalid_core_session"}));
    }
    let session_id = session.and_then(Value::as_str);
    if (op != "run" || !state.run_id.is_empty()) && session_id != state.session_id.as_deref() {
      return write_json(stream, 409, &json!({"error":"core_session_mismatch"}));
    }
    session_id.map(str::to_owned)
  } else {
    None
  };
  let data_session = if !bridged
    && !matches!(
      op,
      "identity" | "catalog" | "options" | "validate" | "render" | "run" | "status" | "stop"
    ) {
    // Camera control already has its own session_id for the operator lease.
    let supplied = request
      .as_object_mut()
      .and_then(|body| body.remove("core_session_id"));
    let received = supplied.as_ref().and_then(Value::as_str);
    if supplied.is_some() && received.is_none() {
      return write_json(stream, 400, &json!({"error":"invalid_core_session"}));
    }
    if received != state.session_id.as_deref() {
      return write_json(stream, 409, &json!({"error":"core_session_mismatch"}));
    }
    received.map(str::to_owned)
  } else {
    None
  };
  if op == "input" && state.cpu_outgoing.requires_peer() && !bridged {
    return write_json(
      stream,
      409,
      &json!({"error":"session_fenced_bridge_required"}),
    );
  }
  if op == "input"
    && island_foundation::session::validate(
      if generic_input {
        "owner_event"
      } else {
        "owner_input"
      },
      &request,
    )
    .is_err()
  {
    return write_json(stream, 400, &json!({"error":"invalid_envelope"}));
  }
  let selected_registry = match request_registry(op, &request, registry, state) {
    Ok(registry) => registry,
    Err(error) => return write_json(stream, 422, &json!({"error":error})),
  };
  if op == "input"
    && request["node"]
      .as_str()
      .is_some_and(|node| state.inference_nodes.contains(node))
  {
    return defer_inference_input(stream, request, selected_registry, state);
  }
  let registry = &selected_registry;
  if matches!(
    op,
    "run"
      | "status"
      | "stop"
      | "stop_dispatcher"
      | "activate"
      | "result"
      | "input"
      | "command"
      | "observe"
      | "status_snapshot"
      | "pool_read"
      | "pool_metrics"
      | "vision_frame"
      | "latest_output"
      | "text-monitor"
      | "vision_subscribe"
      | "debug-capabilities"
      | "debug-endpoint"
      | "debug-read"
      | "debug-pub"
      | "camera_control"
  ) {
    if op == "run" && state.run_id.is_empty() && state.cpu_bridge.is_none() {
      match super::bridge::Server::bind(socket) {
        Ok(bridge) => state.cpu_bridge = Some(bridge),
        Err(error) => {
          return write_json(
            stream,
            503,
            &json!({"ok":false,"error":"owner_bridge_unavailable","diagnostic":error.to_string()}),
          );
        }
      }
    }
    let starting = op == "run" && state.run_id.is_empty();
    let robot_profile = if starting {
      match applied_robot_profile(&request) {
        Ok(profile) => profile,
        Err(error) => return write_json(stream, 422, &json!({"ok":false,"error":error})),
      }
    } else {
      None
    };
    let mut outgoing = None;
    if starting {
      let legacy = &request["endpoints"]["ei_owner_socket"];
      let generic = &request["endpoints"]["peer_owner_socket"];
      if !generic.is_null()
        && (!legacy.is_null()
          || request["endpoints"]["eos_to_ei_edges"]
            .as_array()
            .is_some_and(|edges| !edges.is_empty()))
      {
        return write_json(stream, 400, &json!({"error":"ambiguous_owner_peer"}));
      }
      let endpoint = if generic.is_null() { legacy } else { generic };
      let target = endpoint.get("session_id");
      let has_edges = request["endpoints"][if generic.is_null() {
        "eos_to_ei_edges"
      } else {
        "eos_to_peer_edges"
      }]
      .as_array()
      .is_some_and(|routes| !routes.is_empty());
      if !generic.is_null()
        || target.is_some()
        || (lifecycle_session.is_some() && (!endpoint.is_null() || has_edges))
      {
        let peer = lifecycle_session
          .as_deref()
          .zip(target.and_then(Value::as_str))
          .filter(|_| {
            endpoint["path"]
              .as_str()
              .is_some_and(|path| Path::new(path).is_absolute())
          })
          .and_then(|(source, target)| {
            island_foundation::session::PeerPair::new(source, target).ok()
          });
        let Some(peer) = peer else {
          return write_json(
            stream,
            400,
            &json!({"error":if generic.is_null() {"invalid_ei_owner_session"} else {"invalid_owner_peer_session"}}),
          );
        };
        outgoing = if generic.is_null() {
          Some(super::bridge::Outgoing::with_peer(peer))
        } else {
          let Some(role) = generic["core"].as_str() else {
            return write_json(stream, 400, &json!({"error":"invalid_owner_peer_role"}));
          };
          let hello = island_foundation::session::owner_hello(
            "eos",
            role,
            request["run_id"].as_str().unwrap_or_default(),
            request["revision"].as_str().unwrap_or_default(),
            &peer,
          );
          if island_foundation::session::validate("owner_hello", &hello).is_err() {
            return write_json(stream, 400, &json!({"error":"invalid_owner_peer_role"}));
          }
          Some(super::bridge::Outgoing::with_owner_peer(
            role.to_owned(),
            peer,
          ))
        };
      } else if request["endpoints"]["eos_to_peer_edges"]
        .as_array()
        .is_some_and(|edges| !edges.is_empty())
      {
        return write_json(stream, 400, &json!({"error":"owner_peer_missing"}));
      }
      state.processes.begin();
    }
    let mut reply = lifecycle(op, &request, registry, state, socket);
    if starting && !state.run_id.is_empty() {
      state.session_id = lifecycle_session.clone();
      if let Some(outgoing) = outgoing {
        state.cpu_outgoing = Arc::new(outgoing);
      }
    }
    if matches!(op, "run" | "stop") && state.run_id.is_empty() {
      state.session_id = None;
    }
    if let Some(session_id) = lifecycle_session.filter(|_| reply["ok"] == true) {
      reply["session_id"] = json!(session_id);
    }
    if let Some(session_id) = data_session.filter(|_| reply["ok"] == true) {
      reply["core_session_id"] = json!(session_id);
    }
    if starting {
      state.processes.finish(reply["ok"] == true);
    }
    if op == "stop" && reply["ok"] == true {
      state.robot_profile = None;
      state.processes.stopped();
    }
    if starting && reply["ok"] == true {
      state.robot_profile = robot_profile;
      state.admitted_node_logs = serde_json::to_string(&request["graph"])
        .ok()
        .and_then(|graph| Profile::from_json_with_registry(&graph, registry).ok())
        .map(|profile| {
          profile
            .all_nodes()
            .filter_map(|node| {
              NodeDiagnostics::new(
                node.path(),
                &state.run_id,
                &state.revision,
                &state.eos_instance,
              )
            })
            .collect()
        })
        .unwrap_or_default();
      for log in &state.admitted_node_logs {
        log.record(
          "info",
          "node_admitted",
          "EOS admitted this node into the active run",
          None,
        );
      }
    }
    if op == "stop" && reply["ok"] == true {
      for log in state.admitted_node_logs.drain(..) {
        log.record(
          "info",
          "node_retired",
          "EOS confirmed Stop for this node's run",
          None,
        );
      }
    }
    if matches!(op, "run" | "stop") && state.run_id.is_empty() {
      state.cpu_bridge.take();
    }
    if matches!(op, "run" | "stop") {
      let source = "eos.aether_profile.owner";
      let (level, message) = match (op, reply["ok"] == true) {
        ("run", true) => ("info", "EOS run ready".to_owned()),
        ("run", false) => (
          "error",
          format!(
            "EOS run failed: {}",
            reply["error"].as_str().unwrap_or("unknown")
          ),
        ),
        ("stop", true) => ("info", "EOS run stopped".to_owned()),
        ("stop", false) => (
          "error",
          format!(
            "EOS stop unconfirmed: {}",
            reply["error"].as_str().unwrap_or("unknown")
          ),
        ),
        _ => unreachable!(),
      };
      let _ = super::eos_log::append_with_run(level, source, &message, request["run_id"].as_str());
    }
    return write_json_limited(
      stream,
      lifecycle_http_status(op, &reply),
      &reply,
      state.native_reply_limit.max(MAX_REPLY),
    );
  }
  // The persistent transport has its own v1 envelope; owner setup uses v3.
  request["schema_version"] = json!(3);
  let reply = super::setup::handle(&request, registry);
  write_json(stream, if reply["ok"] == true { 200 } else { 422 }, &reply)
}

fn report_worker_loss(state: &mut State, live: bool) {
  if !live && !state.run_id.is_empty() && !state.worker_loss_reported {
    state.worker_loss_reported = true;
    for log in &state.admitted_node_logs {
      log.record(
        "error",
        "node_run_worker_lost",
        "EOS run worker became unavailable",
        None,
      );
    }
    let _ = super::eos_log::append_with_run(
      "error",
      "eos.aether_profile.owner",
      "EOS health worker unavailable",
      Some(&state.run_id),
    );
  }
}

fn run_native(
  request: &Value,
  registry: &NodeTypeRegistry,
  state: &mut State,
  socket: &Path,
  profile: &Profile,
  run_id: &str,
  revision: &str,
) -> Value {
  let eos_instance = profile
    .cores
    .get("eos")
    .and_then(|core| core.instance_id.clone())
    .unwrap_or_else(|| "eos".into());
  state.part_conversions = profile
    .all_nodes()
    .filter(|node| node.node_type == "eos.dispatcher.parts.part@v0.2")
    .filter_map(|node| {
      Some((
        node.settings.get("hardware_node")?.as_str()?.to_owned(),
        serde_json::to_value(&node.settings).ok()?,
      ))
    })
    .collect();

  if let Err(error) = eos_profile::camera_flow::validate_sources(profile, registry) {
    return json!({"ok":false,"error":"vision_source_invalid","diagnostic":error.to_string()});
  }
  let requested_vision = profile
    .cores
    .get("eos")
    .into_iter()
    .flat_map(|core| core.vision_sources.iter());
  let mut vision_transfers = BTreeMap::new();
  let mut vision_ports = BTreeMap::new();
  for (path, port) in requested_vision {
    let Some(source) = profile.node(path) else {
      return json!({"ok":false,"error":"vision_source_missing"});
    };
    let Some(definition) = registry.get(&source.node_type) else {
      return json!({"ok":false,"error":"vision_source_missing"});
    };
    if definition
      .implementation
      .as_ref()
      .is_some_and(|implementation| {
        matches!(
          implementation.abi.as_deref(),
          Some("isos_node_v1" | "isos_node_v2" | "isos_node_v3")
        )
      })
      && source_frequency(source, registry)
        .is_none_or(|hz| !hz.is_finite() || hz <= 0.0 || hz > 1000.0)
    {
      return json!({"schema_version":1,"core":"eos","ok":false,
        "error":"source_frequency_hz_required",
        "diagnostic":format!("Camera source {path} uses an observe callback; set declared settings.capture_frequency_hz to a finite value above 0 and at most 1000")});
    }
    vision_transfers.insert(path.clone(), path.clone());
    vision_ports.insert(path.clone(), port.clone());
  }
  let demo_nodes: BTreeSet<String> = if profile
    .all_nodes()
    .any(|node| node.node_type == "eos.hardware.mock.arm@v0.2")
  {
    match super::setup::demo_projection(profile) {
      Ok(projection) => projection
        .all_nodes()
        .map(|node| node.path().to_owned())
        .collect(),
      Err(reason) => {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_eos_graph","diagnostic":reason})
      }
    }
  } else {
    BTreeSet::new()
  };
  let process = state.package_inputs.process.clone();
  state.processes.queue("eos-runtime");
  if process.is_some() {
    state.processes.queue("package-worker");
  }
  let process_socket = socket.with_file_name("eos-package.sock");
  if let Some(launch) = &process {
    if !profile.all_nodes().any(|node| {
      node.path() == launch.node_path()
        && node.node_type == launch.node_type()
        && node.package.as_ref().is_some_and(|pin| {
          pin.id == launch.package_id() && pin.version == launch.package_version()
        })
    }) {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"package_process_not_in_graph"});
    }
  }
  if super::package_runtime::validate_inputs(&state.package_inputs, registry).is_err() {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"package_runtime_changed"});
  }
  let mut nodes = Vec::new();
  let mut edges = Vec::new();
  let output_limits = match eos_profile::pool::output_limits(profile, registry) {
    Ok(limits) => limits,
    Err(error) => return json!({"ok":false,"error":error.to_string()}),
  };
  let camera_controls = match eos_profile::camera_control::bindings(profile, registry) {
    Ok(routes) => routes,
    Err(error) => return json!({"ok":false,"error":error.to_string()}),
  };
  let mut native_inputs = Vec::new();
  let mut native_outputs = BTreeMap::new();
  let mut sdk_dispatcher_grants = BTreeMap::new();
  let mut native_observers = Vec::new();
  let mut external_ports = BTreeMap::new();
  let mut external_types = BTreeMap::new();
  let mut external_frames = BTreeMap::new();
  let mut external_joints = BTreeMap::new();
  let mut external_limits = BTreeMap::new();
  let mut external_bindings = Vec::new();
  let mut service_endpoints = Vec::new();
  for node in profile.all_nodes() {
    if node.node_type == eos_lib::ROBOT_PROFILE_NODE {
      continue;
    }
    let graph_dispatcher = eos_profile::is_dispatcher_type(&node.node_type)
      && (node.inputs.contains_key("request") || node.inputs.contains_key("step"));
    if demo_nodes.contains(node.path()) && !graph_dispatcher {
      continue;
    }
    if eos_profile::is_dispatcher_type(&node.node_type) && !graph_dispatcher {
      continue;
    }
    let Some(definition) = registry.get(&node.node_type) else {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"unknown_node_type"});
    };
    if eos_profile::pool::is_image_snapshot(&node.node_type) {
      vision_transfers.insert(node.path().to_owned(), node.path().to_owned());
      vision_ports.insert(node.path().to_owned(), "frame".into());
    }
    if process
      .as_ref()
      .is_some_and(|launch| launch.node_path() == node.path())
    {
      continue;
    }
    let service = match service_handoff(request, node) {
      Ok(service) => service,
      Err(error) => return json!({"schema_version":1,"core":"eos","ok":false,"error":error}),
    };
    if let Some(handoff) = service {
      let already_checked =
        service_endpoints
          .iter()
          .any(|(previous, selected): &(Value, eos_profile::NodeProfile)| {
            previous["socket_path"] == handoff["socket_path"]
              && previous["service_generation"] == handoff["service_generation"]
              && selected.adapter.settings.get("device_id")
                == node.adapter.settings.get("device_id")
          });
      if !already_checked {
        let health = check_service_health(handoff, node.clone(), run_id, revision, None);
        record_service_health(&health, run_id, revision, &eos_instance);
        if let Err(error) = health.result {
          return json!({"schema_version":1,"core":"eos","ok":false,"error":error});
        }
      }
      if !already_checked || node.node_type == eos_profile::camera_control::CONTROL_TYPE {
        service_endpoints.push((handoff.clone(), node.clone()));
      }
    }
    let pool_export = eos_profile::pool::is_export(&node.node_type, registry);
    let pool_ingest = eos_profile::pool::is_ingest(&node.node_type);
    let sdk = eos_builtin_nodes::declarations::registry()
      .get(&node.node_type)
      .is_some_and(|node| node.executable());
    if let Some(compiled) = eos_builtin_nodes::declarations::registry().get(&node.node_type) {
      if let Some(receipt) = compiled.dispatcher_receipt() {
        let dispatcher = if graph_dispatcher {
          node.path()
        } else {
          node
            .settings
            .get("dispatcher")
            .and_then(|value| value.as_str())
            .unwrap_or("")
        };
        if profile
          .node(dispatcher)
          .is_none_or(|node| !eos_profile::is_dispatcher_type(&node.node_type))
        {
          return json!({"ok":false,"error":"sdk_dispatcher_grant_invalid"});
        }
        if !compiled
          .outputs()
          .any(|port| port.name == receipt && port.datatype.id == RECEIPT_TYPE)
        {
          return json!({"ok":false,"error":"dispatcher_receipt_port_invalid"});
        };
        sdk_dispatcher_grants.insert(
          node.path().to_owned(),
          DispatcherGrant {
            dispatcher: dispatcher.into(),
            receipt: receipt.into(),
          },
        );
      }
    }
    let inference = eos_builtin_nodes::inference::definition(&node.node_type);
    let inference_provider = if let Some(descriptor) = inference {
      if node.package.is_some() {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"builtin_inference_package_forbidden"});
      }
      let settings = serde_json::to_value(&node.settings).unwrap_or(Value::Null);
      let Some(provider_id) = settings["provider_id"].as_str() else {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"inference_provider_id_missing"});
      };
      match crate::providers::configured(provider_id, descriptor.capability) {
        Ok(provider) => Some(provider),
        Err(error) => return json!({"schema_version":1,"core":"eos","ok":false,"error":error}),
      }
    } else {
      None
    };
    let library = if sdk || inference.is_some() || pool_export || pool_ingest {
      Path::new("")
    } else if service.is_some() && definition.kind != NodeKind::Software {
      let pin = node.adapter.package.as_ref().expect("checked service pin");
      if registry
        .package_for_adapter_family(&node.adapter.adapter_type)
        .is_none_or(|registered| registered.id != pin.id || registered.version != pin.version)
      {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"service_adapter_pin_mismatch"});
      }
      match registry.verified_adapter_library_for_family(&node.adapter.adapter_type) {
        Ok(path) => path,
        Err(_) => {
          return json!({"schema_version":1,"core":"eos","ok":false,"error":"adapter_library_unavailable"});
        }
      }
    } else if definition.kind == NodeKind::Camera {
      let family = &node.adapter.adapter_type;
      if process
        .as_ref()
        .is_none_or(|launch| launch.lifecycle_adapter() != family)
      {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"camera_process_binding_missing"});
      }
      let exact_pin = |pin: &eos_profile::PackageRef| {
        process.as_ref().is_some_and(|launch| {
          pin.id == launch.package_id() && pin.version == launch.package_version()
        })
      };
      if node
        .adapter
        .package
        .as_ref()
        .is_none_or(|pin| !exact_pin(pin))
        || node.package.as_ref().is_some_and(|pin| !exact_pin(pin))
        || registry
          .package_for_adapter_family(family)
          .is_none_or(|pin| !exact_pin(pin))
      {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"camera_package_binding_mismatch"});
      }
      match registry.verified_adapter_library_for_family(family) {
        Ok(path) => path,
        Err(_) => {
          return json!({"schema_version":1,"core":"eos","ok":false,"error":"adapter_library_unavailable"});
        }
      }
    } else if definition.kind == NodeKind::Software {
      match registry.verified_native_library_for_type(&node.node_type) {
        Ok(path) => path,
        Err(_) => {
          return json!({"schema_version":1,"core":"eos","ok":false,"error":"native_library_unavailable"});
        }
      }
    } else {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"native_actuator_requires_dispatcher"});
    };
    let mut instance = json!({"path":node.path(),"library":library,"node":node});
    if eos_profile::pool::is_snapshot(&node.node_type) {
      match eos_profile::capability::resolve(profile, registry, node) {
        Ok(Some(capabilities)) => instance["node"]["settings"]["capabilities"] = capabilities,
        Ok(None) => {}
        Err(error) => return json!({"ok":false,"error":error.to_string()}),
      }
    }
    if let Some(hz) = source_frequency(node, registry) {
      instance["node"]["adapter"]["settings"]["frequency_hz"] = json!(hz);
    }
    if pool_ingest {
      instance["builtin"] = json!("pool_ingest");
    }
    let (effective_inputs, effective_outputs) = match profile.effective_ports(node, registry) {
      Ok(ports) => ports,
      Err(error) => return json!({"ok":false,"error":error.to_string()}),
    };
    instance["max_output_bytes"] = json!(effective_outputs
      .iter()
      .filter_map(|port| output_limits.get(&(node.path().to_owned(), port.name.clone())))
      .try_fold(65536u64, |sum, bytes| sum.checked_add(*bytes))
      .unwrap_or(u64::MAX));
    instance["max_input_bytes"] = json!(node
      .inputs
      .values()
      .flat_map(|sources| sources.values())
      .filter_map(|source| output_limits.get(&(source.node.clone(), source.output.clone())))
      .copied()
      .max()
      .unwrap_or(1024 * 1024)
      .saturating_add(65536));
    let resource_limit = node
      .resources
      .values()
      .filter_map(|binding| {
        profile
          .cores
          .get("eos")
          .and_then(|core| core.pools.get(&binding.pool))
      })
      .map(|pool| pool.max_sample_bytes)
      .max()
      .unwrap_or(0)
      .saturating_add(65536);
    instance["max_input_bytes"] = json!(instance["max_input_bytes"]
      .as_u64()
      .unwrap_or(0)
      .max(resource_limit));
    if sdk {
      instance["builtin"] = json!("sdk");
    }
    if pool_export {
      instance["builtin"] = json!("pool_export");
      native_observers.push(node.path().to_owned());
    }
    if let Some(provider) = inference_provider {
      instance["builtin"] = json!("inference");
      instance["provider"] = serde_json::to_value(provider).unwrap_or(Value::Null);
    }
    if let Some(service) = service {
      instance["node"]["adapter"]["settings"]["socket_path"] = service["socket_path"].clone();
      instance["node"]["adapter"]["settings"]["service_generation"] =
        service["service_generation"].clone();
      instance["node"]["adapter"]["settings"]["config_digest"] = service["config_digest"].clone();
      let joint_pool_source = definition.kind == NodeKind::Manipulator
        && definition
          .implementation
          .as_ref()
          .and_then(|implementation| implementation.abi.as_deref())
          == Some("isos_node_v2")
        && effective_outputs.iter().any(|port| {
          port.name == "observation"
            && port.data_type.id() == "joint_state@v0.2"
            && port.data_class == Some(eos_profile::DataClass::Observation)
            && port.transport == Some(eos_profile::PortTransport::InProcess)
            && port.delivery_mode == eos_profile::DeliveryMode::Event
        })
        && profile.cores.get("eos").is_some_and(|core| {
          core.pools.values().any(|pool| {
            matches!(pool.kind, eos_profile::pool::PoolKind::Status)
              && pool.source_node == node.path()
              && pool.source_port == "observation"
              && pool.type_id == "joint_state@v0.2"
          })
        });
      let declared_pool_source = definition
        .implementation
        .as_ref()
        .is_some_and(|implementation| implementation.abi.as_deref() == Some("isos_node_v2"))
        && effective_inputs.iter().any(|port| {
          port
            .contract
            .as_ref()
            .is_some_and(|c| c.owner == "isos" && c.id == port.data_type.id() && c.version == "1.1")
        })
        && effective_outputs.iter().any(|port| {
          port.data_class == Some(eos_profile::DataClass::Observation)
            && port.transport == Some(eos_profile::PortTransport::InProcess)
            && port.delivery_mode == eos_profile::DeliveryMode::Event
            && profile.cores.get("eos").is_some_and(|core| {
              core.pools.values().any(|pool| {
                matches!(pool.kind, eos_profile::pool::PoolKind::Status)
                  && pool.source_node == node.path()
                  && pool.source_port == port.name
                  && pool.type_id == port.data_type.id()
              })
            })
        });
      if let Some(observation) = node
        .observation
        .as_ref()
        .filter(|_| joint_pool_source || declared_pool_source)
      {
        // The admitted hardware observation owns cadence for its routed status pool.
        instance["periodic_observation_hz"] = json!(observation.max_rate_hz.min(1000.0));
      }
      if !definition.outputs.is_empty() {
        native_observers.push(node.path().to_owned());
      }
      if definition.kind != NodeKind::Camera {
        external_types.insert(node.path().to_owned(), node.node_type.clone());
        external_frames.insert(node.path().to_owned(), node.frame_id.clone());
        if let Some(joints) = &node.joint_names {
          external_joints.insert(node.path().to_owned(), joints.clone());
        }
        if let Some(movement) = &node.movement {
          external_limits.insert(
            node.path().to_owned(),
            serde_json::to_value(&movement.limits).unwrap_or(Value::Null),
          );
        }
        for port in &definition.inputs {
          external_ports.insert(
            (node.path().to_owned(), port.name.clone()),
            port.data_type.id().to_owned(),
          );
          external_bindings.push(super::external_dispatcher::ExternalBinding {
            node: node.path().to_owned(),
            port: port.name.clone(),
          });
        }
      }
    } else if definition.kind == NodeKind::Camera {
      let declared_socket = process.as_ref().and_then(|launch| {
        profile
          .node(launch.node_path())
          .and_then(|backend| backend.settings.get("socket"))
          .and_then(|value| value.as_str())
      });
      let camera_socket = instance["node"]["adapter"]["settings"]["socket_path"].as_str();
      if camera_socket != Some("${socket}")
        && (declared_socket.is_none() || camera_socket != declared_socket)
      {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"camera_socket_binding_invalid"});
      }
      instance["node"]["adapter"]["settings"]["socket_path"] = json!(process_socket);
      native_observers.push(node.path().to_owned());
    }
    instance["node_type"] = json!(node.node_type);
    nodes.push(instance);
    for output in &effective_outputs {
      native_outputs.insert(
        (node.path().to_owned(), output.name.clone()),
        output.data_type.id().to_owned(),
      );
    }
    for (input, sources) in &node.inputs {
      if input == "control"
        && camera_controls
          .iter()
          .any(|binding| binding.source_path == node.path())
      {
        // The owner service consumes this declared route; native plugin inputs cannot bypass it.
        continue;
      }
      let Some(data_type) = effective_inputs
        .iter()
        .find(|port| port.name == *input)
        .map(|port| port.data_type.id())
      else {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"native_input_port_invalid"});
      };
      for source in sources.values() {
        if profile
          .node(&source.node)
          .is_some_and(|producer| eos_profile::is_dispatcher_type(&producer.node_type))
        {
          // Admission sends this command directly to the native adapter. The
          // graph edge is a typed ownership declaration, not a worker route.
          continue;
        }
        native_inputs.push(InputLink {
          source: source.node.clone(),
          output: source.output.clone(),
          target: node.path().into(),
          input: input.clone(),
          data_type: data_type.to_owned(),
        });
        if source.node.starts_with("eos/") {
          edges.push(
            json!({"source":source.node,"output":source.output,"target":node.path(),"input":input}),
          );
        }
      }
    }
  }
  if nodes.is_empty() {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_eos_graph"});
  }
  let generic_peer = !request["endpoints"]["peer_owner_socket"].is_null();
  let peer_endpoint = if generic_peer {
    "peer_owner_socket"
  } else {
    "ei_owner_socket"
  };
  let peer_routes = if generic_peer {
    "eos_to_peer_edges"
  } else {
    "eos_to_ei_edges"
  };
  let peer_role = if generic_peer {
    request["endpoints"][peer_endpoint]["core"]
      .as_str()
      .unwrap_or_default()
  } else {
    "ei"
  };
  let ei_socket = request["endpoints"][peer_endpoint]["path"]
    .as_str()
    .map(std::path::PathBuf::from);
  let mut ei_links = Vec::new();
  if let Some(links) = request["endpoints"][peer_routes].as_array() {
    for link in links {
      let Some((source, output, target, input)) = link["source"]
        .as_str()
        .zip(link["output"].as_str())
        .zip(link["target"].as_str().zip(link["input"].as_str()))
        .map(|((source, output), (target, input))| (source, output, target, input))
      else {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_ei_route"});
      };
      if target.split('/').next() != Some(peer_role)
        || !profile.all_nodes().any(|node| {
          node.path() == source
            && registry.get(&node.node_type).is_some_and(|definition| {
              definition.outputs.iter().any(|port| port.name == output)
                && (!generic_peer
                  || definition.bridge.as_ref().is_some_and(|bridge| {
                    bridge.adapter == "unix_socket"
                      && bridge.outputs.iter().any(|port| port == output)
                  }))
            })
        })
      {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_ei_route"});
      }
      let source_identity = match link.get("source_identity") {
        Some(Value::String(identity)) => {
          let expected = request["graph"]["cores"]["eos"]["instance_id"]
            .as_str()
            .map(|instance| {
              format!(
                "eos/{instance}/{}",
                source.strip_prefix("eos/").unwrap_or(source)
              )
            })
            .unwrap_or_else(|| source.to_owned());
          if identity != &expected {
            return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_ei_source_identity"});
          }
          Some(identity.clone())
        }
        None => None,
        Some(_) => {
          return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_ei_source_identity"});
        }
      };
      ei_links.push(EiLink {
        source: source.into(),
        source_identity,
        output: output.into(),
        target: target.into(),
        input: input.into(),
      });
    }
  }
  if !ei_links.is_empty()
    && ei_socket
      .as_ref()
      .is_none_or(|socket| !socket.is_absolute())
  {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_ei_socket"});
  }
  for link in &ei_links {
    if let Some(node) = profile.all_nodes().find(|node| {
      node.path() == link.source && eos_profile::pool::is_export(&node.node_type, registry)
    }) {
      let qualified = eos_profile::pool::is_image_snapshot(&node.node_type)
        || eos_profile::pool::is_snapshot(&node.node_type)
        || node
          .resources
          .get("data")
          .and_then(|binding| {
            profile
              .cores
              .get("eos")
              .and_then(|core| core.pools.get(&binding.pool))
              .map(|pool| {
                pool.max_sample_bytes <= 32 * 1024
                  && binding.selection != eos_profile::pool::PoolSelection::History
              })
          })
          .unwrap_or(false);
      if !qualified {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"ei_pool_route_unqualified"});
      }
    }
  }
  let event_outputs: BTreeSet<(String, String)> = if generic_peer {
    ei_links
      .iter()
      .filter(|link| {
        !demo_nodes.contains(&link.source)
          && profile.node(&link.source).is_some_and(|node| {
            !eos_profile::pool::is_export(&node.node_type, registry)
              && !eos_profile::is_dispatcher_type(&node.node_type)
          })
      })
      .map(|link| (link.source.clone(), link.output.clone()))
      .collect()
  } else {
    BTreeSet::new()
  };
  let executable = match std::env::current_exe() {
    Ok(path) => path.with_file_name("aether-runtime"),
    Err(_) => {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"runtime_unavailable"});
    }
  };
  let Ok(bytes) = fs::read(&executable) else {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"runtime_unavailable"});
  };
  if request["launch"]["sha256"] != format!("{:x}", Sha256::digest(&bytes))
    || request["launch"]["args"]
      .as_array()
      .is_none_or(|args| !args.is_empty())
    || request["launch"]["env"]
      .as_object()
      .is_none_or(|env| !env.is_empty())
  {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"launch_mismatch"});
  }
  let worker_socket = socket.with_file_name("eos-run.sock");
  if let Some(launch) = &process {
    if process_socket.exists() {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"package_socket_conflict"});
    }
    let args = match launch.arguments(&process_socket) {
      Ok(args) => args,
      Err(_) => {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"package_process_arguments_invalid"});
      }
    };
    state.processes.mark("package-worker", "starting", None);
    match super::package_runtime::ProcessChild::spawn(launch, &args) {
      Ok(child) => {
        state
          .processes
          .mark("package-worker", "starting", Some(child.pid()));
        state.package_child = Some(child);
      }
      Err(_) => {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"package_process_start_failed"});
      }
    }
    state.package_socket = process_socket.clone();
    for _ in 0..100 {
      if process_socket.exists() {
        break;
      }
      std::thread::sleep(Duration::from_millis(20));
    }
    if !process_socket.exists() {
      if let Some(child) = state.package_child.as_mut() {
        let _ = child.stop_with_proof(|| Err("adapter Stop unavailable".into()));
      }
      state.package_child = None;
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"package_process_not_ready"});
    }
  }
  if state.package_child.is_some() {
    state.processes.mark("package-worker", "ready", None);
  }
  if worker_socket.exists() {
    let _ = fs::remove_file(&worker_socket);
  }
  let has_mock_dispatcher = profile.all_nodes().any(|node| {
    eos_profile::is_dispatcher_type(&node.node_type)
      && node.dispatcher_parts().iter().any(|part| {
        profile
          .node(part["hardware_node"].as_str().unwrap_or(""))
          .is_some_and(|target| target.node_type == "eos.hardware.mock.arm@v0.2")
      })
  });
  let admission_token = match new_admission_token() {
    Ok(token) => token,
    Err(_) => {
      abort_package_child(state);
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"dispatcher_token_unavailable"});
    }
  };
  let vision_token = if vision_transfers.is_empty() {
    String::new()
  } else {
    match new_admission_token() {
      Ok(token) => token,
      Err(_) => {
        abort_package_child(state);
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"vision_token_unavailable"});
      }
    }
  };
  let mut grouped_bindings: BTreeMap<String, Vec<super::external_dispatcher::ExternalBinding>> =
    BTreeMap::new();
  let mut external_part_owners = BTreeMap::new();
  let mut claimed_hardware = BTreeSet::new();
  let explicit: Vec<_> = profile
    .all_nodes()
    .filter(|node| eos_profile::is_dispatcher_type(&node.node_type))
    .collect();
  if explicit.is_empty() {
    if !external_bindings.is_empty() {
      grouped_bindings.insert("default".into(), external_bindings);
    }
  } else {
    for dispatcher in explicit {
      let parts = dispatcher.dispatcher_parts();
      if parts.is_empty() {
        abort_package_child(state);
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"dispatcher_parts_invalid"});
      }
      for part in parts {
        let Some(table) = part.as_table() else {
          continue;
        };
        let field = |key| {
          table
            .get(key)
            .and_then(|value| value.as_str())
            .unwrap_or("")
        };
        let (port, node, input) = (
          field("port"),
          field("hardware_node"),
          field("hardware_input"),
        );
        let mock_arm = profile.node(node).is_some_and(|target| {
          target.node_type == "eos.hardware.mock.arm@v0.2" && input == "command"
        });
        if !claimed_hardware.insert(node.to_owned())
          || (!mock_arm && !external_ports.contains_key(&(node.to_owned(), input.to_owned())))
          || external_part_owners
            .insert(
              (node.to_owned(), input.to_owned()),
              (dispatcher.id.clone(), port.to_owned()),
            )
            .is_some()
        {
          abort_package_child(state);
          return json!({"schema_version":1,"core":"eos","ok":false,"error":"dispatcher_part_unavailable"});
        }
        grouped_bindings
          .entry(dispatcher.id.clone())
          .or_default()
          .push(super::external_dispatcher::ExternalBinding {
            node: node.to_owned(),
            port: input.to_owned(),
          });
      }
    }
    if !retain_owned_command_ports(&mut external_ports, &external_part_owners) {
      abort_package_child(state);
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"unowned_hardware_part"});
    }
  }
  let mut external_dispatchers = BTreeMap::new();
  for id in grouped_bindings.keys() {
    state.processes.queue(&format!("dispatcher:{id}"));
  }
  for (dispatcher_id, bindings) in grouped_bindings {
    let path = if dispatcher_id == "default" {
      socket.with_file_name(format!("eos-external-commands-{run_id}.jsonl"))
    } else {
      socket.with_file_name(format!(
        "eos-external-commands-{run_id}-{dispatcher_id}.jsonl"
      ))
    };
    let target = format!("dispatcher:{dispatcher_id}");
    state.processes.mark(&target, "starting", None);
    match super::external_dispatcher::DispatcherClient::spawn(
      super::external_dispatcher::DispatcherWorkerConfig {
        executable: &executable,
        path: &path,
        run_id,
        revision,
        robot_id: &profile.robot.id,
        dispatcher_id: &dispatcher_id,
        bindings,
        part_ports: &external_part_owners,
        worker_socket: &worker_socket,
        mock_worker_socket: has_mock_dispatcher
          .then(|| socket.with_file_name("eos-mock-run.sock"))
          .as_deref(),
        admission_token: &admission_token,
        trusted_mock_nodes: profile
          .all_nodes()
          .filter(|node| node.node_type == "eos.hardware.mock.arm@v0.2" && node.package.is_none())
          .map(|node| node.path().to_owned())
          .collect(),
      },
    ) {
      Ok(dispatcher) => {
        state
          .processes
          .mark(&target, "ready", Some(dispatcher.pid()));
        external_dispatchers.insert(dispatcher_id, dispatcher);
      }
      Err(_) => {
        abort_package_child(state);
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"dispatcher_unavailable"});
      }
    }
  }
  let core = profile.cores.get("eos");
  let pool_sources: BTreeSet<_> = core
    .into_iter()
    .flat_map(|core| core.pools.values())
    .filter(|pool| demo_nodes.contains(&pool.source_node))
    .map(|pool| (pool.source_node.clone(), pool.source_port.clone()))
    .chain(
      native_inputs
        .iter()
        .filter(|link| demo_nodes.contains(&link.source))
        .map(|link| (link.source.clone(), link.output.clone())),
    )
    .collect();
  let mut external_sources = Vec::new();
  for (node, port) in &pool_sources {
    let definition = profile
      .node(node)
      .and_then(|node| registry.get(&node.node_type))
      .and_then(|definition| {
        definition
          .outputs
          .iter()
          .find(|output| output.name == *port)
      });
    let Some(output) = definition else {
      return json!({"ok":false,"error":"pool_source_invalid"});
    };
    native_outputs.insert((node.clone(), port.clone()), output.data_type.id().into());
    external_sources.push(json!({"node":node,"port":port}));
  }
  let builtin = NodeTypeRegistry::builtin();
  let output_types: Vec<_> = native_outputs
    .iter()
    .map(|((node, port), data_type)| json!({"node":node,"port":port,"data_type":data_type,"max_sample_bytes":output_limits.get(&(node.clone(),port.clone()))}))
    .collect();
  let custom_ids: BTreeSet<_> = native_outputs
    .values()
    .filter(|id| builtin.data_type(id).is_none())
    .collect();
  let mut data_types = Vec::new();
  for id in custom_ids {
    let Some(descriptor) = registry.data_type(id) else {
      abort_package_child(state);
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"native_output_type_unavailable"});
    };
    data_types.push(descriptor);
  }
  let core = profile.cores.get("eos");
  let budget = match eos_profile::pool::runtime_budget(profile, registry) {
    Ok(budget) => budget,
    Err(error) => {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"pool_plan_invalid","diagnostic":error.to_string()});
    }
  };
  let native_budget = core
    .map(|core| core.pool_budget_bytes)
    .unwrap_or(1024 * 1024 * 1024)
    .saturating_sub(budget.mock_reserved_bytes);
  let config = json!({"run_id":run_id,"revision":revision,"robot_id":profile.robot.id,"eos_instance":core.and_then(|core|core.instance_id.as_deref()).unwrap_or("eos"),"nodes":nodes,"edges":edges,
    "pools":core.map(|core| &core.pools),"pool_budget_bytes":native_budget,"external_sources":external_sources,
    "output_types":output_types,"data_types":data_types,"admission_token":admission_token,"vision_token":vision_token,
    "event_outputs":event_outputs.iter().map(|(node,port)|json!({"node":node,"port":port})).collect::<Vec<_>>(),
    "vision_sources":vision_transfers.iter().map(|(path,node)|json!({"node":node,"port":vision_ports.get(path).map(String::as_str).unwrap_or("frame")})).collect::<Vec<_>>()});
  let Ok(config_bytes) = serde_json::to_vec(&config) else {
    abort_package_child(state);
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"native_graph_invalid"});
  };
  if config_bytes.len() > 1024 * 1024 {
    abort_package_child(state);
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"native_graph_too_large"});
  }
  let mut command = Command::new(executable);
  command
    .arg("--native-graph")
    .arg(&worker_socket)
    .arg(run_id)
    .arg(revision)
    .stdin(std::process::Stdio::piped());
  let parent_pid = unsafe { libc::getpid() };
  unsafe {
    command.pre_exec(move || {
      if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 || libc::getppid() != parent_pid {
        return Err(std::io::Error::other(
          "EOS owner exited during native worker spawn",
        ));
      }
      Ok(())
    });
  }
  state.processes.mark("eos-runtime", "starting", None);
  let Ok(mut child) = command.spawn() else {
    abort_package_child(state);
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"runtime_start_failed"});
  };
  state
    .processes
    .mark("eos-runtime", "starting", Some(child.id()));
  if child
    .stdin
    .take()
    .is_none_or(|mut input| input.write_all(&config_bytes).is_err())
  {
    let _ = child.kill();
    let _ = child.wait();
    abort_package_child(state);
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"runtime_config_failed"});
  }
  state.child = Some(child);
  state.run_id = run_id.into();
  state.revision = revision.into();
  state.robot_id = profile.robot.id.clone();
  state.eos_instance = eos_instance;
  state.stopping = false;
  state.input_admission = Arc::new(AtomicBool::new(true));
  state.worker_socket = worker_socket;
  state.worker_loss_reported = false;
  state.native = true;
  state.ei_socket = ei_socket;
  state.ei_links = ei_links;
  state.event_outputs = event_outputs;
  state.event_after_sequence = 0;
  state.event_poll_after = None;
  state.event_reply = None;
  state.export_nodes = profile
    .all_nodes()
    .filter(|node| {
      eos_profile::pool::is_export(&node.node_type, registry)
        && !eos_profile::pool::is_image_snapshot(&node.node_type)
    })
    .map(|node| node.path().to_owned())
    .collect();
  state.export_registry = Some(registry.clone());
  state.export_sequences.clear();
  state.export_next = 0;
  state.export_poll_after = None;
  state.inference_nodes = nodes
    .iter()
    .filter(|node| node["builtin"] == "inference")
    .filter_map(|node| node["path"].as_str().map(str::to_owned))
    .collect();
  state.debug_endpoints.clear();
  for node in profile.all_nodes() {
    if let Some(definition) = registry.get(&node.node_type) {
      for endpoint in &definition.endpoints {
        if node.debug_endpoints.contains(&endpoint.name)
          && endpoint.role == eos_node_interface::EndpointRole::Service
          && definition.safety_adapter_type.is_some()
          && definition
            .outputs
            .iter()
            .any(|port| port.name == endpoint.output && port.data_type.id() == RECEIPT_TYPE)
        {
          state.debug_endpoints.insert(
            (node.path().into(), endpoint.name.clone()),
            endpoint.input.clone(),
          );
        }
      }
    }
  }
  state.debug_inputs = profile
    .all_nodes()
    .flat_map(|node| {
      registry
        .get(&node.node_type)
        .into_iter()
        .flat_map(move |definition| {
          definition
            .inputs
            .iter()
            .filter(|port| node.debug_inputs.contains(&port.name))
            .map(move |port| {
              (
                (node.path().to_owned(), port.name.clone()),
                port.data_type.id().to_owned(),
              )
            })
        })
    })
    .collect();
  state.native_inputs = native_inputs;
  state.sdk_dispatcher_grants = sdk_dispatcher_grants;
  state.native_outputs = native_outputs;
  let (reply_limit, reply_scratch) = match eos_profile::pool::owner_reply_plan(&output_limits) {
    Ok(plan) => plan,
    Err(error) => return json!({"ok":false,"error":error.to_string()}),
  };
  state.native_reply_limit = reply_limit as usize;
  state.native_reply_scratch = reply_scratch as usize;
  state.native_output_limits = output_limits;
  state.pool_sources = pool_sources;
  state.service_endpoints = service_endpoints;
  state.native_observers = native_observers;
  state.vision_transfers = vision_transfers;
  state.camera_controls = camera_controls;
  state.vision_ports = vision_ports;
  state.vision_token = vision_token;
  state.external_ports = external_ports;
  state.external_types = external_types;
  state.external_frames = external_frames;
  state.external_joints = external_joints;
  state.external_limits = external_limits;
  state.external_dispatchers = external_dispatchers;
  state.external_part_owners = external_part_owners;
  state.admission_token = admission_token;
  // Native adapter initialization can take longer than a single status exchange.
  // Keep one startup deadline while allowing the child to finish opening its socket.
  const NATIVE_READY_TIMEOUT: Duration = Duration::from_secs(10);
  let ready_deadline = Instant::now() + NATIVE_READY_TIMEOUT;
  let ready = loop {
    if !state
      .child
      .as_mut()
      .is_some_and(|child| child.try_wait().ok().flatten().is_none())
      || Instant::now() >= ready_deadline
    {
      break false;
    }
    if state.worker_socket.exists() && worker_state(&state.worker_socket, run_id) == Some("ready") {
      break true;
    }
    std::thread::sleep(Duration::from_millis(25));
  };
  report_worker_loss(state, ready);
  if !ready {
    let stopped = rollback_native_start(state);
    return json!({"schema_version":1,"core":"eos","ok":false,"state":if stopped {"failed"} else {"stop_uncertain"},"run_id":run_id,"revision":revision,"error":"runtime_start_failed"});
  }
  state.processes.mark("eos-runtime", "ready", None);
  json!({"schema_version":1,"core":"eos","ok":true,"state":"ready","run_id":run_id,"revision":revision,"worker_pid":state.child.as_ref().map(Child::id),"error":null})
}

struct DemoWorkerPlan<'a> {
  worker_name: &'a str,
  shared_dispatchers: &'a BTreeSet<String>,
}

fn run_demo(
  request: &Value,
  state: &mut State,
  socket: &Path,
  profile: &Profile,
  run_id: &str,
  revision: &str,
  plan: DemoWorkerPlan<'_>,
) -> Value {
  state.part_conversions = profile
    .all_nodes()
    .filter(|node| node.node_type == "eos.dispatcher.parts.part@v0.2")
    .filter_map(|node| {
      Some((
        node.settings.get("hardware_node")?.as_str()?.to_owned(),
        serde_json::to_value(&node.settings).ok()?,
      ))
    })
    .collect();

  if profile.validate_demo_chain().is_err()
    || request["graph"]["cores"]
      .as_object()
      .is_none_or(|cores| cores.len() != 1 || !cores.contains_key("eos"))
  {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_eos_graph"});
  }
  state.demo_activation_enabled = profile.demo_activation_chain_complete();
  let Some(arm_node) = Some(profile).and_then(|profile| {
    profile
      .all_nodes()
      .find(|node| node.node_type == "eos.hardware.mock.arm@v0.2")
  }) else {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_eos_graph"});
  };
  let Some(joint_limit_rad) = arm_node
    .movement
    .as_ref()
    .and_then(|movement| movement.limits.max_joint_position_rad)
  else {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_eos_graph"});
  };
  let Some(joint_names) = arm_node.joint_names.as_ref() else {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_eos_graph"});
  };
  if joint_names.len() != 6 {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_eos_graph"});
  }
  let joint_names_csv = joint_names.join(",");
  let arm_path = arm_node.path().to_owned();
  let mock_dispatcher = profile.all_nodes().find(|node| {
    eos_profile::is_dispatcher_type(&node.node_type)
      && node
        .dispatcher_parts()
        .iter()
        .any(|part| part["hardware_node"].as_str() == Some(arm_path.as_str()))
  });
  if mock_dispatcher.is_some() && state.admission_token.is_empty() {
    state.admission_token = match new_admission_token() {
      Ok(token) => token,
      Err(_) => {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"dispatcher_token_unavailable"});
      }
    };
  }
  let Some(observer_path) = profile
    .all_nodes()
    .find(|node| node.node_type == "eos.hardware.mock.arm_observer@v0.2")
    .map(|node| node.path().to_owned())
  else {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_eos_graph"});
  };
  let sample_interval_ms = arm_node
    .settings
    .get("sample_interval_ms")
    .and_then(|value| value.as_integer())
    .unwrap_or(10);
  let freshness_timeout_ms = arm_node
    .settings
    .get("freshness_timeout_ms")
    .and_then(|value| value.as_integer())
    .unwrap_or(50);
  let executable = match std::env::current_exe() {
    Ok(path) => path.with_file_name("aether-runtime"),
    Err(_) => {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"runtime_unavailable"});
    }
  };
  let bytes = match fs::read(&executable) {
    Ok(bytes) => bytes,
    Err(_) => {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"runtime_unavailable"});
    }
  };
  let digest = format!("{:x}", Sha256::digest(&bytes));
  if request["launch"]["sha256"] != digest
    || !request["launch"]["args"]
      .as_array()
      .is_some_and(Vec::is_empty)
    || !request["launch"]["env"]
      .as_object()
      .is_some_and(serde_json::Map::is_empty)
  {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"launch_mismatch"});
  }
  let worker_socket = socket.with_file_name(plan.worker_name);
  if worker_socket.exists() {
    let _ = fs::remove_file(&worker_socket);
  }
  let mut command = Command::new(&executable);
  command
    .arg("--serve")
    .arg(&worker_socket)
    .arg("--run-id")
    .arg(run_id)
    .arg("--revision")
    .arg(revision)
    .arg("--joint-limit")
    .arg(joint_limit_rad.to_string())
    .arg("--source-node")
    .arg(&arm_path)
    .arg("--observer-node")
    .arg(&observer_path)
    .arg("--observation-source-node")
    .arg(&observer_path)
    .arg("--joint-names")
    .arg(joint_names_csv)
    .arg("--sample-interval-ms")
    .arg(sample_interval_ms.to_string())
    .arg("--freshness-timeout-ms")
    .arg(freshness_timeout_ms.to_string());
  if mock_dispatcher.is_some() {
    command.arg("--admission-token").arg(&state.admission_token);
  }
  let parent_pid = unsafe { libc::getpid() };
  unsafe {
    command.pre_exec(move || {
      if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
        return Err(std::io::Error::last_os_error());
      }
      if libc::getppid() != parent_pid {
        return Err(std::io::Error::other(
          "EOS owner exited during worker spawn",
        ));
      }
      Ok(())
    });
  }
  let target = "mock-runtime";
  state.processes.mark(target, "starting", None);
  let child = match command.spawn() {
    Ok(child) => child,
    Err(_) => {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"runtime_start_failed"});
    }
  };
  state.processes.mark(target, "starting", Some(child.id()));
  state.child = Some(child);
  state.run_id = run_id.into();
  state.revision = revision.into();
  state.robot_id = profile.robot.id.clone();
  state.eos_instance = profile
    .cores
    .get("eos")
    .and_then(|core| core.instance_id.clone())
    .unwrap_or_else(|| "eos".into());
  state.stopping = false;
  state.input_admission = Arc::new(AtomicBool::new(true));
  state.worker_socket = worker_socket;
  state.worker_loss_reported = false;
  state.native = false;
  for _ in 0..40 {
    if state.worker_socket.exists() {
      break;
    }
    std::thread::sleep(Duration::from_millis(25));
  }
  let ready = worker_state(&state.worker_socket, run_id) == Some("ready")
    && state
      .child
      .as_mut()
      .is_some_and(|child| child.try_wait().ok().flatten().is_none());
  if ready {
    state.external_ports.insert(
      (arm_path.clone(), "command".into()),
      "joint_position_command@v0.2".into(),
    );
    state
      .external_types
      .insert(arm_path.clone(), arm_node.node_type.clone());
    state
      .external_joints
      .insert(arm_path.clone(), joint_names.clone());
    if let Some(movement) = &arm_node.movement {
      state.external_limits.insert(
        arm_path.clone(),
        serde_json::to_value(&movement.limits).unwrap_or(Value::Null),
      );
    }
    if let Some(dispatcher) =
      mock_dispatcher.filter(|dispatcher| !plan.shared_dispatchers.contains(&dispatcher.id))
    {
      let parts = dispatcher.dispatcher_parts();
      let part_port = parts
        .iter()
        .find(|part| part["hardware_node"].as_str() == Some(arm_path.as_str()))
        .and_then(|part| part["port"].as_str())
        .unwrap_or("");
      let mut part_ports = BTreeMap::new();
      part_ports.insert(
        (arm_path.clone(), "command".into()),
        (dispatcher.id.clone(), part_port.into()),
      );
      let journal = socket.with_file_name(format!(
        "eos-external-commands-{run_id}-{}.jsonl",
        dispatcher.id
      ));
      let dispatcher_target = format!("dispatcher:{}", dispatcher.id);
      state.processes.mark(&dispatcher_target, "starting", None);
      let client = super::external_dispatcher::DispatcherClient::spawn(
        super::external_dispatcher::DispatcherWorkerConfig {
          executable: &executable,
          path: &journal,
          run_id,
          revision,
          robot_id: &profile.robot.id,
          dispatcher_id: &dispatcher.id,
          bindings: vec![super::external_dispatcher::ExternalBinding {
            node: arm_path.clone(),
            port: "command".into(),
          }],
          part_ports: &part_ports,
          worker_socket: &state.worker_socket,
          mock_worker_socket: None,
          admission_token: &state.admission_token,
          trusted_mock_nodes: profile
            .all_nodes()
            .filter(|node| node.node_type == "eos.hardware.mock.arm@v0.2" && node.package.is_none())
            .map(|node| node.path().to_owned())
            .collect(),
        },
      );
      let Ok(client) = client else {
        if let Some(child) = state.child.as_mut() {
          let _ = stop_child(child, &state.worker_socket);
        }
        state.child = None;
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"dispatcher_unavailable"});
      };
      state.external_part_owners.insert(
        (arm_path.clone(), "command".into()),
        (dispatcher.id.clone(), part_port.into()),
      );
      state
        .processes
        .mark(&dispatcher_target, "ready", Some(client.pid()));
      state
        .external_dispatchers
        .insert(dispatcher.id.clone(), client);
    }
  }
  if ready {
    state.processes.mark(target, "ready", None);
  }
  json!({"schema_version":1,"core":"eos","ok":ready,"state":if ready {"ready"} else {"failed"},"run_id":run_id,"revision":revision,"worker_pid":state.child.as_ref().map(Child::id),"error":if ready {Value::Null} else {json!("runtime_start_failed")}})
}

// Retain Run's verified catalog for its fenced exchanges without granting
// callers fresh package filesystem authority on individual commands.
fn request_registry(
  op: &str,
  request: &Value,
  fallback: &NodeTypeRegistry,
  state: &State,
) -> Result<NodeTypeRegistry, &'static str> {
  if op != "run"
    && !state.run_id.is_empty()
    && request["run_id"] == state.run_id
    && request["revision"] == state.revision
  {
    if let Some(registry) = &state.export_registry {
      return Ok(registry.clone());
    }
  }
  super::package_registry::selected(request, fallback)
}

/// The admitted hardware port owns its payload type; a caller may omit the
/// redundant hint, but cannot substitute an unknown target or another type.
fn validate_sdk_command_type(
  intent: &Value,
  ports: &BTreeMap<(String, String), String>,
) -> Result<(), &'static str> {
  if intent["op"] == "stop" {
    return Ok(());
  }
  let key = (
    intent["node"].as_str().unwrap_or("").to_owned(),
    intent["port"].as_str().unwrap_or("").to_owned(),
  );
  let expected = ports.get(&key).ok_or("command_port_not_declared")?;
  if let Some(actual) = intent.get("data_type") {
    if actual.as_str() != Some(expected.as_str()) {
      return Err("command_datatype_mismatch");
    }
  }
  Ok(())
}

fn execute_step(
  state: &State,
  registry: &NodeTypeRegistry,
  step: &Value,
  run_id: &str,
  revision: &str,
) -> Value {
  let receipt = |outcome: &str, error: Value, actions: Vec<Value>| {
    json!({"protocol":"robot_step_receipt/1","step_id":step["step_id"],"dispatcher":step["dispatcher"],
      "ok":outcome=="completed","outcome":outcome,"error":error,"actions":actions})
  };
  let rejected = |error| receipt("rejected", json!(error), Vec::new());
  let Some(dispatcher_id) = step["dispatcher"]
    .as_str()
    .and_then(|path| path.strip_prefix("eos/dispatcher/parts/"))
  else {
    return rejected("dispatcher_step_target_invalid");
  };
  let Some(dispatcher) = state.external_dispatchers.get(dispatcher_id) else {
    return rejected("dispatcher_unavailable");
  };
  let mut parts = BTreeSet::new();
  let mut nodes = BTreeSet::new();
  let mut prepared = Vec::new();
  for action in step["actions"].as_array().into_iter().flatten() {
    let part = action["part_port"].as_str().unwrap_or_default();
    let node = action["node"].as_str().unwrap_or_default();
    if action["dispatcher"] != step["dispatcher"] || !parts.insert(part) || !nodes.insert(node) {
      return rejected("dispatcher_step_part_conflict");
    }
    if let Err(error) = validate_sdk_command_type(action, &state.external_ports) {
      return rejected(error);
    }
    let command = owner_command(action, "command", run_id, revision);
    match prepare_external_command(state, registry, &command, run_id, revision) {
      Ok((id, action)) if id == dispatcher_id => prepared.push(action),
      Ok(_) => return rejected("dispatcher_step_target_invalid"),
      Err(error) => return rejected(error),
    }
  }
  match dispatcher.submit_step(&step["step_id"], &prepared) {
    Ok(result) => {
      let outcome = result["outcome"].as_str().unwrap_or("outcome_unknown");
      let actions = result["actions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|action| {
          json!({"event_id":action["command_id"],"dispatcher":step["dispatcher"],
          "ok":action["outcome"]=="completed","outcome":action["outcome"],"error":match action["outcome"].as_str() {
            Some("completed") => Value::Null,
            Some("rejected") => json!("dispatcher_action_rejected"),
            _ => json!("dispatcher_action_outcome_unknown"),
          }})
        })
        .collect();
      receipt(outcome, result["error"].clone(), actions)
    }
    Err(_) => receipt(
      "outcome_unknown",
      json!("dispatcher_step_outcome_unknown"),
      Vec::new(),
    ),
  }
}

fn prepare_external_command(
  state: &State,
  registry: &NodeTypeRegistry,
  request: &Value,
  run_id: &str,
  revision: &str,
) -> Result<(String, Value), &'static str> {
  let node = request["node"].as_str().ok_or("command_node_missing")?;
  let port = request["port"]
    .as_str()
    .ok_or("command_port_not_declared")?;
  let data_type = state
    .external_ports
    .get(&(node.to_owned(), port.to_owned()))
    .ok_or("command_port_not_declared")?;
  let conversion = state
    .part_conversions
    .get(node)
    .cloned()
    .unwrap_or(Value::Null);
  let delta = conversion["input_mode"] == "delta";
  let input_type = if delta {
    "joint_delta_command@v0.2"
  } else {
    data_type.as_str()
  };
  if registry
    .validate_data_payload(input_type, &request["payload"])
    .is_err()
  {
    return Err("invalid_command_payload");
  }
  let base_twist = matches!(
    data_type.as_str(),
    "base_twist_command@v0.2" | "base_twist_hold_command@v0.2"
  );
  if base_twist
    && state
      .external_frames
      .get(node)
      .is_none_or(|frame| request["payload"]["frame_id"] != *frame)
  {
    return Err("command_frame_mismatch");
  }
  let limits = state.external_limits.get(node).unwrap_or(&Value::Null);
  if base_twist
    && request["payload"].get("lease_ms").is_some()
    && request["payload"]["lease_ms"]
      .as_u64()
      .zip(limits["max_velocity_lease_ms"].as_u64())
      .is_none_or(|(lease, max)| lease > max)
  {
    return Err("command_lease_invalid");
  }
  if (data_type == "normalized_axes_command@v0.2"
    || (data_type == "base_motion_command@v0.1" && request["payload"].get("axes").is_some()))
    && request["payload"]["lease_ms"]
      .as_u64()
      .zip(limits["max_velocity_lease_ms"].as_u64())
      .is_none_or(|(lease, max)| lease > max)
  {
    return Err("command_lease_invalid");
  }
  if base_twist
    && [
      ("vx_m_s", "max_linear_m_s"),
      ("vy_m_s", "max_linear_m_s"),
      ("yaw_rate_rad_s", "max_angular_rad_s"),
    ]
    .iter()
    .any(|(field, limit)| {
      request["payload"][field]
        .as_f64()
        .zip(limits[limit].as_f64())
        .is_none_or(|(value, max)| !value.is_finite() || value.abs() > max)
    })
  {
    return Err("command_limit_exceeded");
  }
  if data_type == "end_effector_pose_command@v0.1" {
    if request["payload"]["reference"] == "absolute"
      && state
        .external_frames
        .get(node)
        .is_none_or(|frame| request["payload"]["frame_id"] != *frame)
    {
      return Err("command_frame_mismatch");
    }
    let bounded = request["payload"]["position_m"]
      .as_array()
      .and_then(|position| {
        position.iter().try_fold(0.0_f64, |norm, value| {
          value.as_f64().map(|coordinate| norm.hypot(coordinate))
        })
      })
      .zip(limits["max_end_effector_translation_m"].as_f64())
      .is_some_and(|(distance, limit)| distance.is_finite() && distance <= limit);
    if !bounded {
      return Err("command_limit_exceeded");
    }
  }
  if data_type == "joint_position_command@v0.2" {
    let actual = request["payload"]["joint_names"].as_array();
    let positions = request["payload"][if delta { "delta_rad" } else { "position_rad" }].as_array();
    if actual.is_none_or(|actual| {
      actual.len() != 6
        || positions.is_none_or(|positions| {
          positions.len() != actual.len()
            || positions.iter().any(|value| {
              value
                .as_f64()
                .zip(limits["max_joint_position_rad"].as_f64())
                .is_none_or(|(number, max)| !number.is_finite() || (!delta && number.abs() > max))
            })
        })
        || state.external_joints.get(node).is_some_and(|declared| {
          actual
            .iter()
            .map(|v| v.as_str().unwrap_or(""))
            .ne(declared.iter().map(String::as_str))
        })
    }) {
      return Err("command_joint_mismatch");
    }
  }
  let Some(node_type) = state.external_types.get(node).map(String::as_str) else {
    return Err("command_node_missing");
  };
  let Some(command_port) = registry
    .get(node_type)
    .and_then(|definition| definition.inputs.iter().find(|input| input.name == port))
  else {
    return Err("command_port_not_declared");
  };
  let mapped = if delta {
    Ok(Cow::Borrowed(&request["payload"]))
  } else {
    adapter_command_payload(node_type, command_port, &request["payload"])
  };
  let Ok(payload) = mapped else {
    return Err("invalid_command_mapping");
  };
  let dispatcher_id = state
    .external_part_owners
    .get(&(node.to_owned(), port.to_owned()))
    .map(|(id, _)| id.as_str())
    .unwrap_or("default");
  if let Some((id, part)) = state
    .external_part_owners
    .get(&(node.to_owned(), port.to_owned()))
  {
    if !matches_dispatcher_part(request, id, part) {
      return Err("dispatcher_part_identity_mismatch");
    }
  }

  let command_id = request["command_id"].as_str().ok_or("command_id_missing")?;
  let mut body = json!({"op":"command","run_id":run_id,"revision":revision,"node":node,"port":port,"payload":payload,"conversion":conversion,"command_id":command_id,"dispatcher":format!("eos/dispatcher/parts/{dispatcher_id}"),"part_port":state.external_part_owners.get(&(node.to_owned(), port.to_owned())).map(|(_, part)| part),"stop_epoch":"0","admission_token":state.admission_token});
  if let Some(deadline) = request.get("deadline_monotonic_ns") {
    body["deadline_monotonic_ns"] = deadline.clone();
  }
  let explicit_lease = request["payload"]["lease_ms"].as_u64();
  let hold = if base_twist {
    // For the adapter's default hold, use the declared upper bound.
    Some(
      explicit_lease
        .or_else(|| limits["max_velocity_lease_ms"].as_u64())
        .filter(|hold| *hold > 0)
        .ok_or("command_lease_invalid")?,
    )
  } else {
    explicit_lease
  };
  if let Some(hold) = hold {
    body["dispatcher_hold_ms"] = json!(hold);
  }
  let part_port = state
    .external_part_owners
    .get(&(node.to_owned(), port.to_owned()))
    .map(|(_, part)| part.as_str())
    .unwrap_or("");
  Ok((
    dispatcher_id.to_owned(),
    json!({"command_id":command_id,"node":node,"port":port,
    "part_port":part_port,"raw_payload":request["payload"],"body":body}),
  ))
}

fn lifecycle(
  op: &str,
  request: &Value,
  registry: &NodeTypeRegistry,
  state: &mut State,
  socket: &Path,
) -> Value {
  sync_cross_sampler(state);
  if matches!(op, "debug-read" | "debug-pub")
    && (request.as_object().is_none_or(|fields| {
      fields.len() != 9
        || fields.keys().any(|key| {
          !matches!(
            key.as_str(),
            "schema_version"
              | "core"
              | "op"
              | "run_id"
              | "revision"
              | "node"
              | "port"
              | "after_sequence"
              | "payload"
          )
        })
    }) || request["after_sequence"].as_u64().is_none()
      || request["node"].as_str().is_none_or(|node| node.len() > 196)
      || request["port"]
        .as_str()
        .is_none_or(|port| port.is_empty() || port.len() > 48))
  {
    return json!({"ok":false,"error":"invalid_debug_request"});
  }
  let run_id = request["run_id"].as_str().unwrap_or("");
  let revision = request["revision"].as_str().unwrap_or("");
  if run_id.is_empty()
    || run_id.len() > 128
    || !run_id
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    || revision.len() != 64
    || !revision.bytes().all(|byte| byte.is_ascii_hexdigit())
  {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_run_identity"});
  }
  let child_live = state
    .child
    .as_mut()
    .is_some_and(|child| child.try_wait().ok().flatten().is_none());
  // The latest-output request itself probes the worker and reports a failed
  // source. A separate status round trip for every frame serializes capture
  // behind two worker requests and substantially reduces delivered frame rate.
  let worker = if matches!(
    op,
    "latest_output"
      | "text-monitor"
      | "vision_subscribe"
      | "debug-capabilities"
      | "debug-endpoint"
      | "debug-read"
      | "debug-pub"
      | "camera_control"
      | "status_snapshot"
      | "pool_read"
      | "pool_metrics"
  ) {
    child_live.then_some("ready")
  } else {
    child_live
      .then(|| worker_state(&state.worker_socket, &state.run_id))
      .flatten()
  };
  let mock_worker = if state.mixed {
    state.mock_child.as_mut().and_then(|child| {
      child
        .try_wait()
        .ok()
        .flatten()
        .is_none()
        .then(|| {
          if matches!(
            op,
            "latest_output"
              | "text-monitor"
              | "vision_subscribe"
              | "debug-capabilities"
              | "debug-endpoint"
              | "debug-read"
              | "debug-pub"
              | "camera_control"
              | "status_snapshot"
              | "pool_read"
              | "pool_metrics"
          ) {
            Some("ready")
          } else {
            worker_state(&state.mock_socket, &state.run_id)
          }
        })
        .flatten()
    })
  } else {
    None
  };
  let combined = aggregate_worker_state(worker, mock_worker, state.mixed);
  if op == "status" || op == "run" {
    check_selected_services(state);
  }
  let source_live = combined.is_some();
  let live = source_live && state.cross_error.is_none();
  report_worker_loss(state, combined.is_some());
  if op == "run" {
    if !state.run_id.is_empty() {
      let same = state.run_id == run_id && state.revision == revision;
      return json!({"schema_version":1,"core":"eos","ok":same && live,"state":if live {combined.unwrap_or("failed")} else {"failed"},"run_id":state.run_id,"revision":state.revision,"error":if same && live {Value::Null} else {json!("run_conflict")}});
    }
    if state.input_slot.load(Ordering::Acquire) {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"retired_inference_pending"});
    }
    let Some(graph) = request.get("graph") else {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"missing_graph"});
    };
    let parsed = serde_json::to_string(graph)
      .ok()
      .and_then(|source| Profile::from_json_with_registry(&source, registry).ok());
    if let Some(profile) = parsed.as_ref() {
      if profile
        .all_nodes()
        .any(|node| node.node_type == "eos.hardware.status.pool@v0.2")
      {
        let mut proposed = State {
          mock_observer: profile
            .all_nodes()
            .find(|node| node.node_type == "eos.hardware.mock.arm_observer@v0.2")
            .map(|node| node.path().to_owned())
            .unwrap_or_default(),
          ..State::default()
        };
        if let Err(error) = configure_status_readers(&mut proposed, profile) {
          return json!({"schema_version":1,"core":"eos","ok":false,"error":error});
        }
      }
      match super::setup::execution_mode(profile, registry) {
        Ok(super::setup::ExecutionMode::Native) => {
          return run_native(request, registry, state, socket, profile, run_id, revision);
        }
        Ok(super::setup::ExecutionMode::Mixed) => {
          let demo = match super::setup::demo_projection(profile) {
            Ok(projection) => projection,
            Err(reason) => {
              return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_eos_graph","diagnostic":reason})
            }
          };
          let observer = demo
            .all_nodes()
            .find(|node| {
              matches!(
                node.node_type.as_str(),
                "eos.hardware.mock.arm_observer@v0.2"
              )
            })
            .map(|node| node.path().to_owned())
            .unwrap_or_default();
          let plan = match super::setup::route_plan(profile, registry) {
            Ok(plan) => plan,
            Err(reason) => {
              return json!({"schema_version":1,"core":"eos","ok":false,
              "error":"unsupported_execution","diagnostic":reason});
            }
          };
          if plan.links.iter().any(|link| {
            plan.workers.get(&link.source) == Some(&super::setup::WorkerKind::Demo)
              && plan.workers.get(&link.target) == Some(&super::setup::WorkerKind::Native)
              && (link.source != observer || link.output != "observation")
          }) {
            return json!({"schema_version":1,"core":"eos","ok":false,
              "error":"unsupported_execution","diagnostic":"unsupported_mock_cross_worker_source"});
          }
          state.processes.queue("mock-runtime");
          let native = run_native(request, registry, state, socket, profile, run_id, revision);
          if native["ok"] != true {
            return native;
          }
          let mut mock_state = State {
            processes: state.processes.clone(),
            admission_token: state.admission_token.clone(),
            ..State::default()
          };
          let result = run_demo(
            request,
            &mut mock_state,
            socket,
            &demo,
            run_id,
            revision,
            DemoWorkerPlan {
              worker_name: "eos-mock-run.sock",
              shared_dispatchers: &state.external_dispatchers.keys().cloned().collect(),
            },
          );
          if result["ok"] != true {
            return rollback_mixed_start_failure(state, &mut mock_state, result);
          }
          state.mock_child = mock_state.child.take();
          if state.admission_token.is_empty() {
            state.admission_token = mock_state.admission_token.clone();
          }
          state
            .external_dispatchers
            .extend(mock_state.external_dispatchers);
          state
            .external_part_owners
            .extend(mock_state.external_part_owners);
          state.external_ports.extend(mock_state.external_ports);
          state.external_types.extend(mock_state.external_types);
          state.external_joints.extend(mock_state.external_joints);
          state.external_limits.extend(mock_state.external_limits);
          state.part_conversions.extend(mock_state.part_conversions);
          state.demo_activation_enabled = mock_state.demo_activation_enabled;
          state.mock_socket = mock_state.worker_socket;
          state.mock_observer = observer;
          if let Err(error) = configure_status_readers(state, profile) {
            return json!({"schema_version":1,"core":"eos","ok":false,"error":error});
          }
          state.cross_links = plan
            .links
            .into_iter()
            .filter(|link| {
              plan.workers.get(&link.source) == Some(&super::setup::WorkerKind::Demo)
                && plan.workers.get(&link.target) == Some(&super::setup::WorkerKind::Native)
            })
            .map(|link| CrossLink {
              source: link.source,
              output: link.output,
              target: link.target,
              input: link.input,
              data_type: link.data_type,
            })
            .collect();
          state.mixed = true;
          if !state.cross_links.is_empty() || !state.status_readers.is_empty() {
            if let Err(error) = start_cross_sampler(state, registry) {
              return json!({"schema_version":1,"core":"eos","ok":false,"error":error});
            }
          }
          return json!({"schema_version":1,"core":"eos","ok":true,"state":"ready","run_id":run_id,"revision":revision,
            "worker_pid":state.child.as_ref().map(Child::id),"mock_worker_pid":state.mock_child.as_ref().map(Child::id),"error":null});
        }
        Ok(super::setup::ExecutionMode::Demo) => state.processes.queue("mock-runtime"),
        Err(reason) => {
          return json!({"schema_version":1,"core":"eos","ok":false,"error":"unsupported_execution","diagnostic":reason});
        }
      }
    }
    let Some(profile) = parsed.as_ref() else {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_eos_graph"});
    };
    let demo = match super::setup::demo_projection(profile) {
      Ok(demo) => demo,
      Err(reason) => {
        return json!({"schema_version":1,"core":"eos","ok":false,
        "error":"invalid_eos_graph","diagnostic":reason})
      }
    };
    let result = run_demo(
      request,
      state,
      socket,
      &demo,
      run_id,
      revision,
      DemoWorkerPlan {
        worker_name: "eos-run.sock",
        shared_dispatchers: &BTreeSet::new(),
      },
    );
    if result["ok"] == true {
      state.mock_observer = profile
        .all_nodes()
        .find(|node| node.node_type == "eos.hardware.mock.arm_observer@v0.2")
        .map(|node| node.path().to_owned())
        .unwrap_or_default();
      if let Err(error) = configure_status_readers(state, profile) {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":error});
      }
      if !state.status_readers.is_empty() {
        state.mock_socket = state.worker_socket.clone();
        if let Err(error) = start_cross_sampler(state, registry) {
          return json!({"schema_version":1,"core":"eos","ok":false,"error":error});
        }
      }
    }
    return result;
  }
  if state.run_id != run_id || state.revision != revision {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"stale_or_missing_run"});
  }
  // An actual admission receipt is immutable evidence from this generation.
  // Physical Stop or producer failure must not hide its completed outcome.
  if op == "observe" {
    let receipts = if request["port"] == "step_receipt" {
      &state.sdk_step_receipts
    } else {
      &state.sdk_receipts
    };
    if let Some(receipt) = request["node"].as_str().and_then(|node| receipts.get(node)) {
      return json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"outputs":[receipt]});
    }
  }
  if state.child.is_none() && op != "stop" {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"stale_or_missing_run"});
  }
  if op == "stop" {
    if let Some(bridge) = &state.cpu_bridge {
      bridge.control.fence();
    }
    state.stopping = true;
    state.input_admission.store(false, Ordering::Release);
    retire_cpu_outgoing(state);
    if let Some(stream) = state.input_reply_control.take() {
      let _ = stream.shutdown(std::net::Shutdown::Both);
    }
    state.input_replies.clear();
    state.pending_forward.take();
    signal_cross_sampler(state);
  }
  if state.stopping
    && matches!(
      op,
      "pool_read"
        | "pool_metrics"
        | "status_snapshot"
        | "vision_frame"
        | "vision_subscribe"
        | "debug-capabilities"
        | "debug-endpoint"
        | "debug-read"
        | "debug-pub"
        | "camera_control"
        | "latest_output"
        | "text-monitor"
        | "observe"
        | "activate"
        | "input"
        | "command"
    )
  {
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"pool_stopping"});
  }
  if op == "pool_read" || op == "pool_metrics" {
    if !source_live || !state.native {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"pool_unavailable"});
    }
    let mut forwarded = request.clone();
    if op == "pool_metrics" {
      forwarded["admission_token"] = json!(state.admission_token);
    }
    return match owner_bounded_exchange_with_limits(
      &state.worker_socket,
      &forwarded,
      state.native_reply_limit.max(MAX_REPLY),
      state.native_reply_scratch.max(100 * 1024 * 1024),
    ) {
      Ok(reply) => reply,
      Err(_) => json!({"schema_version":1,"core":"eos","ok":false,"error":"pool_unavailable"}),
    };
  }
  if op == "status_snapshot" {
    let node = request["node"].as_str().unwrap_or("");
    let port = request["port"].as_str().unwrap_or("");
    let Some(reader) = state.status_readers.get(node) else {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"status_route_unsupported"});
    };
    if port != "observation" || !source_live {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":if live {"status_route_unsupported"} else {"status_unavailable"}});
    }
    let max_age = match request.get("max_age_ms") {
      None => reader.max_age,
      Some(value) => match value.as_u64() {
        Some(ms) if ms > 0 && ms <= reader.max_age.as_millis() as u64 => Duration::from_millis(ms),
        _ => {
          return json!({"schema_version":1,"core":"eos","ok":false,"error":"status_max_age_invalid"});
        }
      },
    };
    let Some(sampler) = state.cross_sampler.as_ref() else {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"status_unavailable"});
    };
    let reply = match sampler
      .pools
      .latest(&reader.source_node, &reader.source_port, max_age)
    {
      Ok(sample) => sample["output"]["payload"].clone(),
      Err(error) => {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":if error.contains("Stale") {"status_stale"} else {"status_unavailable"}});
      }
    };
    let observation = &reply;
    if observation["state"] != "ready" {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"status_unavailable"});
    }
    return json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,
      "revision":revision,"node":node,"port":port,"observation":observation});
  }
  if op == "stop_dispatcher" {
    let Some(path) = request["dispatcher"].as_str() else {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"dispatcher_path_required"});
    };
    let Some(id) = path.strip_prefix("eos/dispatcher/parts/") else {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"dispatcher_path_invalid"});
    };
    let Some(dispatcher) = state.external_dispatchers.get(id) else {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"dispatcher_unavailable"});
    };
    let parts: Vec<_> = state
      .external_part_owners
      .iter()
      .filter(|(_, (owner, _))| owner == id)
      .map(|((node, _), _)| node.clone())
      .collect::<BTreeSet<_>>()
      .into_iter()
      .collect();
    if parts.is_empty() {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"dispatcher_parts_invalid"});
    }
    let admission_closed = dispatcher.close().is_ok();
    let (mock_parts, native_parts): (Vec<_>, Vec<_>) = parts
      .iter()
      .cloned()
      .partition(|part| part.starts_with("eos/hardware/mock/"));
    let stop_group = |socket: &Path, nodes: &[String]| {
      nodes.is_empty()
        || native_worker_exchange(
          socket,
          &json!({"op":"stop_parts","run_id":run_id,"revision":revision,
          "nodes":nodes,"admission_token":state.admission_token}),
        )
        .is_ok_and(|reply| {
          reply["ok"] == true && reply["run_id"] == run_id && reply["revision"] == revision
        })
    };
    let mock_socket = if state.mixed {
      &state.mock_socket
    } else {
      &state.worker_socket
    };
    let stopped =
      stop_group(mock_socket, &mock_parts) & stop_group(&state.worker_socket, &native_parts);
    return json!({"schema_version":1,"core":"eos","ok":admission_closed && stopped,
      "state":if admission_closed && stopped {"stopped"} else {"stop_uncertain"},
      "run_id":run_id,"revision":revision,"dispatcher":path,"stopped_parts":parts});
  }
  if op == "camera_control" {
    return camera::control(state, request, live);
  }
  if op == "vision_frame" {
    let transfer = request["transfer_path"].as_str().unwrap_or("");
    let source = request["source_path"].as_str().unwrap_or("");
    let source_port = state
      .vision_ports
      .get(transfer)
      .map(String::as_str)
      .unwrap_or("frame");
    if !state.native
      || !source_live
      || state.vision_transfers.get(transfer).map(String::as_str) != Some(source)
      || !state.native_observers.iter().any(|path| path == source)
    {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"vision_route_unavailable"});
    }
    let reply = match native_data_exchange(
      state,
      &json!({"op":"observe","run_id":run_id,"revision":revision,"node":source}),
    ) {
      Ok(reply) if reply["ok"] == true => reply,
      _ => {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"vision_source_failed"});
      }
    };
    let frames: Vec<_> = reply["outputs"]
      .as_array()
      .into_iter()
      .flatten()
      .filter(|entry| entry["node"] == source && entry["output"]["port"] == source_port)
      .collect();
    let Some(frame) = (frames.len() == 1).then(|| &frames[0]["output"]["payload"]) else {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"vision_frame_missing"});
    };
    if eos_profile::camera_flow::validate_frame_with_limit(
      frame,
      registry,
      admitted_output_limit(
        registry,
        &state.native_output_limits,
        source,
        source_port,
        "image_frame@v0.2",
      ),
    )
    .is_err()
    {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"vision_frame_invalid"});
    }
    return json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,
      "transfer_path":transfer,"source_path":source,"frame":frame});
  }
  if op == "vision_subscribe" {
    let transfer = request["transfer_path"].as_str().unwrap_or("");
    let source = request["source_path"].as_str().unwrap_or("");
    let source_port = state
      .vision_ports
      .get(transfer)
      .map(String::as_str)
      .unwrap_or("frame");
    if !state.native
      || !source_live
      || state.vision_transfers.get(transfer).map(String::as_str) != Some(source)
      || !state.native_observers.iter().any(|path| path == source)
      || state.vision_token.len() != 64
    {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"vision_route_unavailable"});
    }
    return json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,
      "transfer_path":transfer,"source_path":source,"worker_socket":state.worker_socket,
      "vision_token":state.vision_token,"source_port":source_port,"max_payload_bytes":admitted_output_limit(registry,&state.native_output_limits,source,source_port,"image_frame@v0.2")});
  }
  if op == "debug-capabilities" {
    let Some(node) = request["node"]
      .as_str()
      .filter(|n| !n.is_empty() && n.len() <= 196)
    else {
      return json!({"ok":false,"error":"invalid_debug_request"});
    };
    let mut operations = Vec::new();
    if source_live
      && state
        .robot_profile
        .as_ref()
        .is_some_and(|(path, _)| path == node)
    {
      operations
        .extend(["profile_raw", "profile_markdown"].map(|port| json!({"op":"echo","port":port})));
    }
    if source_live && state.native {
      operations.extend(
        state
          .native_outputs
          .keys()
          .filter(|(path, _)| path == node)
          .map(|(_, port)| json!({"op":"echo","port":port})),
      );
    }
    if source_live && state.cross_sampler.is_some() && state.mock_observer == node {
      let observer = json!({"op":"echo","port":"observation"});
      if !operations.contains(&observer) {
        operations.push(observer);
      }
    }
    if live && state.native {
      operations.extend(
        state
          .debug_inputs
          .keys()
          .filter(|(path, _)| path == node)
          .map(|(_, port)| json!({"op":"pub","port":port})),
      );
      for ((path, endpoint), input) in &state.debug_endpoints {
        if path == node
          && state
            .external_part_owners
            .contains_key(&(path.clone(), input.clone()))
        {
          operations.push(json!({"op":"call","port":endpoint}));
        }
      }
    }
    return json!({"ok":true,"schema_version":1,"core":"eos","run_id":run_id,"revision":revision,"operations":operations});
  }
  if op == "debug-endpoint" {
    let node = request["node"].as_str().unwrap_or("");
    let endpoint = request["port"].as_str().unwrap_or("");
    let id = request["id"].as_str().unwrap_or("");
    if request["operation"] != "call"
      || id.is_empty()
      || id.len() > 128
      || !request["deadline_ms"]
        .as_u64()
        .is_some_and(|ms| (1..=60000).contains(&ms))
      || serde_json::to_vec(&request["payload"]).map_or(true, |bytes| bytes.len() > 65536)
    {
      return json!({"ok":false,"error":"invalid_endpoint_request"});
    }
    let Some(deadline) = request["deadline_monotonic_ns"].as_u64() else {
      return json!({"ok":false,"error":"missing_endpoint_deadline"});
    };
    if island_foundation::time::monotonic_now_ns().map_or(true, |now| {
      deadline <= now
        || deadline.saturating_sub(now) > request["deadline_ms"].as_u64().unwrap_or(0) * 1_000_000
    }) {
      return json!({"ok":false,"error":"invalid_or_expired_deadline"});
    }
    let Some(input) = state.debug_endpoints.get(&(node.into(), endpoint.into())) else {
      return json!({"ok":false,"error":"endpoint_not_admitted"});
    };
    let Some((dispatcher_id, part)) = state
      .external_part_owners
      .get(&(node.into(), input.clone()))
    else {
      return json!({"ok":false,"error":"dispatcher_binding_required"});
    };
    let dispatcher = format!("eos/dispatcher/parts/{dispatcher_id}");
    let command = json!({"core":"eos","schema_version":1,"op":"command","node":node,
      "port":input,"payload":request["payload"],"command_id":id,"run_id":run_id,"revision":revision,
      "dispatcher":dispatcher,"part_port":part,"deadline_monotonic_ns":deadline});
    let admission = lifecycle("command", &command, registry, state, socket);
    let receipt = command_receipt("command_id", &command, &admission);
    return json!({"ok":true,"schema_version":1,"core":"eos","node":node,"port":endpoint,
      "run_id":run_id,"revision":revision,"id":id,"status":if receipt["ok"] == true {"succeeded"} else if receipt["outcome"] == "unknown" {"outcome_unknown"} else {"failed"},"result":receipt});
  }
  if op == "debug-read" {
    let node = request["node"].as_str().unwrap_or("");
    let port = request["port"].as_str().unwrap_or("");
    if !source_live || !request["payload"].is_null() {
      return json!({"ok":false,"error":"debug_output_unavailable"});
    }
    if let Some((_, profile)) = state
      .robot_profile
      .as_ref()
      .filter(|(path, _)| path == node && matches!(port, "profile_raw" | "profile_markdown"))
    {
      let sample = (request["after_sequence"].as_u64() == Some(0))
        .then(|| json!({"node":node,"sequence":1,"output":{"port":port,"payload":profile[port]}}));
      return json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,
        "revision":revision,"sample":sample,"dropped":null});
    }
    if state
      .native_outputs
      .contains_key(&(node.into(), port.into()))
      && state.native
    {
      let mut forwarded = request.clone();
      forwarded["op"] = json!("debug-read");
      return native_data_exchange(state, &forwarded)
        .unwrap_or_else(|_| json!({"ok":false,"error":"debug_output_unavailable"}));
    }
    if let Some(sampler) = &state.cross_sampler {
      let sample = sampler
        .pools
        .latest(node, port, Duration::from_secs(60))
        .ok()
        .filter(|sample| {
          sample["sequence"]
            .as_u64()
            .is_some_and(|seq| seq > request["after_sequence"].as_u64().unwrap_or(0))
        });
      if node == state.mock_observer && port == "observation" {
        return json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"sample":sample,"dropped":null});
      }
    }
    return json!({"ok":false,"error":"debug_output_unsupported"});
  }
  if op == "text-monitor" {
    use eos_builtin_nodes::hardware::speech::speak::{OUTPUT_PORT, OUTPUT_TYPE};

    const FIELDS: [&str; 6] = ["schema_version", "core", "op", "run_id", "revision", "node"];
    if request.as_object().is_none_or(|value| {
      value.len() != FIELDS.len() || FIELDS.iter().any(|key| !value.contains_key(*key))
    }) {
      return json!({"ok":false,"error":"invalid_text_monitor_request"});
    }
    let node = request["node"].as_str().unwrap_or("");
    if !state.native
      || !source_live
      || state
        .native_outputs
        .get(&(node.into(), OUTPUT_PORT.into()))
        .map(String::as_str)
        != Some(OUTPUT_TYPE)
    {
      return json!({"ok":false,"error":"text_monitor_unavailable"});
    }
    let Ok(reply) = native_data_exchange(
      state,
      &json!({"op":"latest_output","run_id":run_id,"revision":revision,
        "node":node,"port":OUTPUT_PORT,"after_sequence":0}),
    ) else {
      return json!({"ok":false,"error":"text_monitor_unavailable"});
    };
    if reply["ok"] != true || reply["run_id"] != run_id || reply["revision"] != revision {
      return json!({"ok":false,"error":"text_monitor_unavailable"});
    }
    let sample = &reply["sample"];
    let speech = if sample.is_null() {
      Value::Null
    } else {
      let output = &sample["output"];
      if sample["node"] != node
        || sample["sequence"].as_u64().is_none()
        || output["port"] != OUTPUT_PORT
        || registry
          .validate_data_payload(OUTPUT_TYPE, &output["payload"])
          .is_err()
      {
        return json!({"ok":false,"error":"invalid_text_monitor_payload"});
      }
      json!({"sequence":sample["sequence"],"text":output["payload"]})
    };
    return json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,
      "revision":revision,"node":node,"speech":speech});
  }
  if op == "latest_output" {
    let transfer = request["transfer_path"].as_str().unwrap_or("");
    let source = request["source_path"].as_str().unwrap_or("");
    let source_port = state
      .vision_ports
      .get(transfer)
      .map(String::as_str)
      .unwrap_or("frame");
    if !state.native
      || !source_live
      || state.vision_transfers.get(transfer).map(String::as_str) != Some(source)
      || !state.native_observers.iter().any(|path| path == source)
      || request["node"] != transfer
      || request["port"] != "frame"
    {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"vision_route_unavailable"});
    }
    let after = request["after_sequence"].as_u64().unwrap_or(0);
    let reply = match native_data_exchange(
      state,
      &json!({"op":"latest_output","run_id":run_id,"revision":revision,
        "node":source,"port":source_port,"after_sequence":after}),
    ) {
      Ok(reply)
        if reply["ok"] == true && reply["run_id"] == run_id && reply["revision"] == revision =>
      {
        reply
      }
      _ => {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"vision_source_failed"});
      }
    };
    let sample = &reply["sample"];
    if !sample.is_null()
      && (sample["node"] != source
        || sample["output"]["port"] != source_port
        || sample["sequence"].as_u64().is_none()
        || eos_profile::camera_flow::validate_frame_with_limit(
          &sample["output"]["payload"],
          registry,
          admitted_output_limit(
            registry,
            &state.native_output_limits,
            source,
            source_port,
            "image_frame@v0.2",
          ),
        )
        .is_err())
    {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"vision_frame_invalid"});
    }
    let transfer_sample = if sample.is_null() {
      Value::Null
    } else {
      json!({"node":transfer,"output":{"port":"frame","payload":sample["output"]["payload"]},"sequence":sample["sequence"]})
    };
    return json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,
      "transfer_path":transfer,"source_path":source,"sample":transfer_sample});
  }
  if op == "observe" && state.mixed && request["node"] == state.mock_observer {
    if !live {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"worker_unavailable"});
    }
    if let Some(sampler) = state.cross_sampler.as_ref() {
      if let Ok(sample) =
        sampler
          .pools
          .latest(&state.mock_observer, "observation", Duration::from_secs(60))
      {
        return json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"outputs":[{"node":state.mock_observer,"output":sample["output"]}]});
      }
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"observation_unavailable"});
    }
    return json!({"schema_version":1,"core":"eos","ok":false,"error":"observation_unavailable"});
  }
  if op == "input" || op == "command" || op == "observe" || op == "debug-pub" {
    let mock_command = op == "command"
      && state
        .external_types
        .get(request["node"].as_str().unwrap_or(""))
        .is_some_and(|kind| kind == "eos.hardware.mock.arm@v0.2");
    if (!state.native && !mock_command)
      || !live
      || (op != "observe" && request["payload"].is_null())
    {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"input_unavailable"});
    }
    if op == "observe"
      && !state
        .native_observers
        .iter()
        .any(|node| request["node"] == node.as_str())
    {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"observer_not_declared"});
    }
    if op == "debug-pub" {
      let key = (
        request["node"].as_str().unwrap_or("").to_owned(),
        request["port"].as_str().unwrap_or("").to_owned(),
      );
      let Some(data_type) = state.debug_inputs.get(&key) else {
        return json!({"ok":false,"error":"debug_input_not_admitted"});
      };
      if serde_json::to_vec(&request["payload"]).map_or(true, |bytes| bytes.len() > 65536)
        || registry
          .validate_data_payload(data_type, &request["payload"])
          .is_err()
      {
        return json!({"ok":false,"error":"invalid_debug_payload"});
      }
    }
    if op == "input" {
      let Some(link) = state.native_inputs.iter().find(|link| {
        request["source_node"] == link.source
          && request["source_port"] == link.output
          && request["node"] == link.target
          && request["port"] == link.input
      }) else {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"input_route_mismatch"});
      };
      if link.source.starts_with("eos/") {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"cross_worker_owner_only"});
      }
      if link.source.split('/').next() != Some(state.cpu_outgoing.peer_role())
        && !link.source.starts_with("isos/")
      {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"input_source_untrusted"});
      }
      if registry.data_type(&link.data_type).is_none()
        || registry
          .validate_data_payload(&link.data_type, &request["payload"])
          .is_err()
      {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_input_payload"});
      }
    }
    if op == "input" || op == "command" {
      let node = request["node"].as_str().unwrap_or("");
      let port = request["port"].as_str().unwrap_or("");
      if state
        .external_ports
        .contains_key(&(node.to_owned(), port.to_owned()))
      {
        let (dispatcher_id, prepared) =
          match prepare_external_command(state, registry, request, run_id, revision) {
            Ok(prepared) => prepared,
            Err(error) => return json!({"schema_version":1,"core":"eos","ok":false,"error":error}),
          };
        let Some(dispatcher) = state.external_dispatchers.get(&dispatcher_id) else {
          return json!({"schema_version":1,"core":"eos","ok":false,"error":"dispatcher_unavailable"});
        };
        let command_id = prepared["command_id"].as_str().unwrap_or("");
        let part_port = prepared["part_port"].as_str().unwrap_or("");
        let outcome = dispatcher.submit(
          command_id,
          node,
          port,
          part_port,
          &request["payload"],
          &prepared["body"],
        );
        return json!({"schema_version":1,"core":"eos","ok":outcome.outcome==super::external_dispatcher::ExternalOutcome::Completed,"run_id":run_id,"revision":revision,"dispatcher":if dispatcher_id=="default" {Value::Null} else {json!(format!("eos/dispatcher/parts/{dispatcher_id}"))},"part_port":state.external_part_owners.get(&(node.to_owned(), port.to_owned())).map(|(_, part)| part.as_str()),"command_id":command_id,"outcome":outcome.outcome,"error":outcome.reason});
      }
      if op == "command" {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"command_port_not_declared"});
      }
    }
    let Ok(mut worker) =
      island_foundation::bridge::connect_bounded(&state.worker_socket, Duration::from_secs(2))
    else {
      if op == "observe" {
        mark_native_observation_error(state, "worker_unavailable");
      }
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"worker_unavailable"});
    };
    let _ = worker.set_read_timeout(Some(Duration::from_secs(2)));
    let body = if op == "observe" {
      json!({"op":"observe","run_id":run_id,"revision":revision,"node":request["node"]})
    } else {
      json!({"op":"input","run_id":run_id,"revision":revision,"source_node":request["source_node"],"source_port":request["source_port"],"node":request["node"],"port":request["port"],"payload":request["payload"]})
    };
    let mut body = body;
    if op == "debug-pub" {
      body["source_node"] = json!("debug/cli");
      body["source_port"] = request["port"].clone();
    }
    if serde_json::to_writer(&mut worker, &body).is_err() {
      if op == "observe" {
        mark_native_observation_error(state, "input_failed");
      }
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"input_failed"});
    }
    let _ = worker.shutdown(std::net::Shutdown::Write);
    let mut bytes = Vec::new();
    if worker
      .take(state.native_reply_limit.max(MAX_REPLY) as u64 + 1)
      .read_to_end(&mut bytes)
      .is_err()
      || bytes.len() > state.native_reply_limit.max(MAX_REPLY)
    {
      if op == "observe" {
        mark_native_observation_error(state, "input_failed");
      }
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"input_failed"});
    }
    let Ok(mut reply) =
      decode_owner_reply(&bytes, state.native_reply_scratch.max(100 * 1024 * 1024))
    else {
      if op == "observe" {
        mark_native_observation_error(state, "input_failed");
      }
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"input_failed"});
    };
    if reply["ok"] != true {
      if op == "observe" {
        let reason = reply["error"].as_str().unwrap_or("observation_failed");
        if pool_observation_waiting(reason) {
          return json!({"schema_version":1,"core":"eos","ok":false,"run_id":run_id,"revision":revision,"error":reason});
        }
        mark_native_observation_error(state, reason);
      }
      return reply;
    }
    if let Err(error) = validate_sdk_dispatcher_batch(
      reply["outputs"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]),
      &state.sdk_dispatcher_grants,
      registry,
    ) {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":error});
    }
    let mut outputs = Vec::new();
    for emitted in reply["outputs"].as_array().into_iter().flatten() {
      if emitted.get("dispatcher_intent").is_none() {
        outputs.push(emitted.clone());
        continue;
      }
      let source = emitted["node"].as_str().unwrap_or("");
      let port = emitted["receipt_port"].as_str().unwrap_or("");
      let intent = &emitted["dispatcher_intent"];
      if intent["protocol"] == "robot_step/1" {
        if state
          .native_outputs
          .get(&(source.into(), "step_receipt".into()))
          .map(String::as_str)
          != Some(eos_builtin_nodes::contracts::STEP_RECEIPT_TYPE)
        {
          return json!({"ok":false,"error":"dispatcher_step_receipt_port_invalid"});
        }
        let receipt = execute_step(state, registry, intent, run_id, revision);
        let output = json!({"node":source,"output":{"port":"step_receipt","payload":receipt}});
        state
          .sdk_step_receipts
          .insert(source.into(), output.clone());
        outputs.push(output);
        continue;
      }
      if state
        .native_outputs
        .get(&(source.into(), port.into()))
        .map(String::as_str)
        != Some(RECEIPT_TYPE)
      {
        return json!({"ok":false,"error":"dispatcher_receipt_port_invalid"});
      }
      let operation = if intent["op"] == "stop" {
        "stop_dispatcher"
      } else {
        "command"
      };
      let command = owner_command(intent, operation, run_id, revision);
      let admission = match validate_sdk_command_type(intent, &state.external_ports) {
        Ok(()) => lifecycle(operation, &command, registry, state, socket),
        Err(error) => json!({"ok":false,"outcome":"rejected","error":error}),
      };
      let receipt = command_receipt("event_id", &command, &admission);
      let output = json!({"node":source,"output":{"port":port,"payload":receipt}});
      state.sdk_receipts.insert(source.into(), output.clone());
      outputs.push(output);
    }
    reply["outputs"] = json!(outputs);
    for emitted in reply["outputs"].as_array().into_iter().flatten() {
      let source = emitted["node"].as_str().unwrap_or("");
      let port = emitted["output"]["port"].as_str().unwrap_or("");
      let Some(data_id) = state
        .native_outputs
        .get(&(source.to_owned(), port.to_owned()))
      else {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"native_output_port_invalid"});
      };
      if registry.data_type(data_id).is_some()
        && registry
          .validate_data_payload_with_limit(
            data_id,
            &emitted["output"]["payload"],
            admitted_output_limit(registry, &state.native_output_limits, source, port, data_id),
          )
          .is_err()
      {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"native_output_payload_invalid"});
      }
      for link in state
        .immediate_ei_links()
        .filter(|link| link.source == source && link.output == port)
      {
        let Some(socket) = state.ei_socket.as_deref() else {
          return json!({"schema_version":1,"core":"eos","ok":false,"error":"ei_route_unavailable"});
        };
        if forward_ei_input(
          socket,
          run_id,
          revision,
          link,
          &emitted["output"]["payload"],
          (&state.cpu_outgoing, &state.input_admission),
        )
        .is_err()
        {
          return json!({"schema_version":1,"core":"eos","ok":false,"error":"ei_forward_failed"});
        }
      }
    }
    return json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"outputs":reply["outputs"]});
  }
  if op == "activate" {
    if !state.demo_activation_enabled {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"activation_path_incomplete"});
    }
    if !live {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"worker_unavailable"});
    }
    let event_id = request["event_id"].as_str().unwrap_or("");
    if event_id.is_empty()
      || event_id.len() > 64
      || !event_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
      || request["kind"] != "activate"
      || !request["source_node"]
        .as_str()
        .is_some_and(valid_button_source)
      || request.as_object().is_none_or(|fields| fields.len() != 8)
    {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_activation"});
    }
    let activation_socket = if state.mixed {
      &state.mock_socket
    } else {
      &state.worker_socket
    };
    if let Some(((arm_path, _), (dispatcher_id, part_port))) = state
      .external_part_owners
      .iter()
      .find(|((node, input), _)| node.starts_with("eos/hardware/mock/") && input == "command")
    {
      let mut prepare = request.clone();
      prepare["op"] = json!("prepare");
      prepare["admission_token"] = json!(state.admission_token);
      prepare["conversion"] = state
        .part_conversions
        .get(arm_path)
        .cloned()
        .unwrap_or(Value::Null);
      let Ok(prepared) = native_worker_exchange(activation_socket, &prepare) else {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"outcome_unknown"});
      };
      if prepared["ok"] != true {
        return prepared;
      }
      if prepared["already_terminal"] == true {
        return json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,
          "event_id":event_id,"command_id":format!("arm-{event_id}"),"status":"accepted",
          "dispatcher":format!("eos/dispatcher/parts/{dispatcher_id}"),"part_port":part_port});
      }
      let payload = &prepared["payload"];
      if registry
        .validate_data_payload("joint_position_command@v0.2", payload)
        .is_err()
      {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"command_invalid"});
      }
      let Some(dispatcher) = state.external_dispatchers.get(dispatcher_id) else {
        return json!({"schema_version":1,"core":"eos","ok":false,"error":"dispatcher_unavailable"});
      };
      let command_id = format!("arm-{event_id}");
      let body = json!({"op":"command","run_id":run_id,"revision":revision,
        "node":arm_path,"port":"command","event_id":event_id,"command_id":command_id,
        "payload":payload,"dispatcher":format!("eos/dispatcher/parts/{dispatcher_id}"),"part_port":part_port,"admission_token":state.admission_token});
      let outcome = dispatcher.submit(&command_id, arm_path, "command", part_port, payload, &body);
      return if outcome.outcome == super::external_dispatcher::ExternalOutcome::Completed {
        json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,
          "event_id":event_id,"command_id":command_id,"status":"accepted",
          "dispatcher":format!("eos/dispatcher/parts/{dispatcher_id}"),"part_port":part_port})
      } else {
        json!({"schema_version":1,"core":"eos","ok":false,
          "error":outcome.reason.unwrap_or("dispatcher_command_failed".into())})
      };
    }
    let Ok(mut worker) =
      island_foundation::bridge::connect_bounded(activation_socket, Duration::from_secs(3))
    else {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"worker_unavailable"});
    };
    let _ = worker.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = worker.set_write_timeout(Some(Duration::from_secs(3)));
    let Ok(bytes) = serde_json::to_vec(request) else {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_activation"});
    };
    if worker.write_all(&bytes).is_err() {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"outcome_unknown"});
    }
    let _ = worker.shutdown(std::net::Shutdown::Write);
    let mut reply = Vec::new();
    if worker.take(4096).read_to_end(&mut reply).is_err() {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"outcome_unknown"});
    }
    return serde_json::from_slice(&reply).unwrap_or_else(
      |_| json!({"schema_version":1,"core":"eos","ok":false,"error":"outcome_unknown"}),
    );
  }
  if op == "result" {
    if request.as_object().is_none_or(|fields| fields.len() != 6)
      || !request["event_id"].as_str().is_some_and(|event| {
        !event.is_empty()
          && event.len() <= 64
          && event
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
      })
    {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_result_request"});
    }
    if !live {
      return journal_result(state, request["event_id"].as_str().unwrap());
    }
    let result_socket = if state.mixed {
      &state.mock_socket
    } else {
      &state.worker_socket
    };
    let Ok(mut worker) =
      island_foundation::bridge::connect_bounded(result_socket, Duration::from_secs(2))
    else {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"worker_unavailable"});
    };
    let _ = worker.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = worker.set_write_timeout(Some(Duration::from_secs(2)));
    let Ok(body) = serde_json::to_vec(request) else {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_result_request"});
    };
    if worker.write_all(&body).is_err() {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"worker_unavailable"});
    }
    let _ = worker.shutdown(std::net::Shutdown::Write);
    let mut bytes = Vec::new();
    if worker.take(4096).read_to_end(&mut bytes).is_err() {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"worker_unavailable"});
    }
    let Ok(reply) = serde_json::from_slice::<Value>(&bytes) else {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"worker_unavailable"});
    };
    if reply["ok"] == true
      && (reply["run_id"] != run_id
        || reply["revision"] != revision
        || reply["event_id"] != request["event_id"])
    {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"worker_unavailable"});
    }
    return reply;
  }
  if op == "status" {
    let inhibited = state
      .external_dispatchers
      .values()
      .any(|dispatcher| dispatcher.uncertain());
    let dispatchers: BTreeMap<_, _> = state
      .external_dispatchers
      .iter()
      .map(|(id, dispatcher)| {
        (
          id.clone(),
          json!({"movement_inhibited":dispatcher.uncertain()}),
        )
      })
      .collect();
    return json!({"schema_version":1,"core":"eos","ok":true,"state":if !live {"failed"} else if inhibited && combined==Some("ready") {"degraded"} else {combined.unwrap_or("failed")},"run_id":run_id,"revision":revision,"worker_pid":state.child.as_ref().map(Child::id),"movement_inhibited":inhibited,"dispatchers":dispatchers,"observation_samples_skipped":state.skipped_mock_samples,"data_admission_open":!state.stopping && !state.run_id.is_empty(),"mock_hardware":if state.mixed {json!(mock_worker.unwrap_or("failed"))} else if state.native {Value::Null} else {json!(worker.unwrap_or("failed"))}});
  }
  if let Some(bridge) = &state.cpu_bridge {
    bridge.control.fence();
  }
  retire_cpu_outgoing(state);
  if state
    .external_dispatchers
    .values()
    .any(|dispatcher| dispatcher.close().is_err())
  {
    return json!({"schema_version":1,"core":"eos","ok":false,"state":"stop_uncertain","run_id":run_id,"revision":revision,"error":"dispatcher_admission_close_failed"});
  }
  signal_cross_sampler(state);
  if let Some(child) = state.mock_child.as_mut() {
    if let Err(error) = stop_child(child, &state.mock_socket) {
      return json!({"schema_version":1,"core":"eos","ok":false,"state":"stop_uncertain","run_id":run_id,"revision":revision,"error":error});
    }
    state.mock_child = None;
  }
  if let Some(child) = state.child.as_mut() {
    if let Err(error) = stop_child(child, &state.worker_socket) {
      return json!({"schema_version":1,"core":"eos","ok":false,"state":"stop_uncertain","run_id":run_id,"revision":revision,"error":error});
    }
    state.child = None;
  }
  stop_cross_sampler(state);
  if let Some(process) = state.package_child.as_mut() {
    // The native worker has already proved camera sampling quiesced. This
    // closure carries no actuator proof; actuator package nodes remain gated.
    if let Err(error) = process.stop_with_proof(|| Ok(())) {
      return json!({"schema_version":1,"core":"eos","ok":false,"state":"stop_uncertain","run_id":run_id,"revision":revision,"error":error});
    }
  }
  state.package_child = None;
  if !state.package_socket.as_os_str().is_empty() {
    let _ = fs::remove_file(&state.package_socket);
  }
  state.package_socket.clear();
  state.child = None;
  state.run_id.clear();
  state.session_id = None;
  state.revision.clear();
  state.worker_loss_reported = false;
  state.native = false;
  state.mixed = false;
  state.demo_activation_enabled = false;
  state.mock_child = None;
  state.mock_socket.clear();
  state.mock_observer.clear();
  state.sdk_receipts.clear();
  state.sdk_step_receipts.clear();
  state.sdk_dispatcher_grants.clear();
  state.cross_links.clear();
  state.status_readers.clear();
  state.last_mock_sequence = 0;
  state.skipped_mock_samples = 0;
  state.cross_error = None;
  state.service_endpoints.clear();
  state.service_probe = None;
  state.service_probe_index = 0;
  state.service_probe_after = None;
  state.ei_socket = None;
  state.ei_links.clear();
  state.event_outputs.clear();
  state.event_after_sequence = 0;
  state.event_poll_after = None;
  state.event_reply = None;
  state.native_inputs.clear();
  state.inference_nodes.clear();
  state.input_admission.store(false, Ordering::Release);
  state.native_outputs.clear();
  state.debug_inputs.clear();
  state.debug_endpoints.clear();
  state.native_output_limits.clear();
  state.native_reply_limit = 0;
  state.native_reply_scratch = 0;
  state.native_observers.clear();
  state.vision_transfers.clear();
  state.camera_controls.clear();
  state.camera_sessions.clear();
  state.vision_ports.clear();
  state.external_dispatchers.clear();
  state.external_part_owners.clear();
  state.external_ports.clear();
  state.external_types.clear();
  state.external_frames.clear();
  state.external_joints.clear();
  state.external_limits.clear();
  state.admission_token.clear();
  json!({"schema_version":1,"core":"eos","ok":true,"state":"stopped","run_id":run_id,"revision":revision})
}

struct OwnerInputSlot(Arc<AtomicBool>);
impl Drop for OwnerInputSlot {
  fn drop(&mut self) {
    self.0.store(false, Ordering::Release);
  }
}
struct DeferredExportReply {
  generation: Arc<AtomicBool>,
  _slot: OwnerInputSlot,
  run_id: String,
  revision: String,
  source: String,
  port: String,
  reply: Result<Value, String>,
}
struct DeferredEventReply {
  generation: Arc<AtomicBool>,
  slot: OwnerInputSlot,
  run_id: String,
  revision: String,
  reply: Result<Value, String>,
}

/// Drain the native worker's ordered publication lane. The worker retains
/// each selected event until every route has acknowledged its publication.
fn pump_events(state: &mut State) {
  if let Some(receiver) = state.event_reply.as_ref() {
    let completed = match receiver.try_recv() {
      Ok(completed) => Some(completed),
      Err(std::sync::mpsc::TryRecvError::Empty) => return,
      Err(std::sync::mpsc::TryRecvError::Disconnected) => None,
    };
    state.event_reply = None;
    if let Some(completed) = completed {
      if !completed.generation.load(Ordering::Acquire)
        || state.stopping
        || completed.run_id != state.run_id
        || completed.revision != state.revision
      {
        return;
      }
      let Ok(reply) = completed.reply else {
        return;
      };
      let Some(outputs) = reply["outputs"].as_array() else {
        return;
      };
      if reply["ok"] != true
        || reply["run_id"] != state.run_id
        || reply["revision"] != state.revision
        || outputs.is_empty()
      {
        return;
      }
      let Some(registry) = state.export_registry.as_ref() else {
        return;
      };
      let mut sequence = state.event_after_sequence;
      for emitted in outputs {
        let Some(next) = emitted["sequence"].as_u64() else {
          return;
        };
        let source = emitted["node"].as_str().unwrap_or_default();
        let port = emitted["output"]["port"].as_str().unwrap_or_default();
        let key = (source.to_owned(), port.to_owned());
        let Some(data_type) = state.native_outputs.get(&key) else {
          return;
        };
        if next <= sequence
          || !state.event_outputs.contains(&key)
          || registry
            .validate_data_payload_with_limit(
              data_type,
              &emitted["output"]["payload"],
              admitted_output_limit(
                registry,
                &state.native_output_limits,
                source,
                port,
                data_type,
              ),
            )
            .is_err()
        {
          let _ = super::eos_log::append_with_run(
            "error",
            "eos.aether_profile.owner",
            "invalid_owner_event_publication",
            Some(&state.run_id),
          );
          return;
        }
        sequence = next;
      }
      let links = state
        .ei_links
        .iter()
        .filter(|link| {
          state
            .event_outputs
            .contains(&(link.source.clone(), link.output.clone()))
        })
        .cloned()
        .collect();
      let mut delivery = PendingForward::new(
        json!({"ok":true,"run_id":state.run_id,"revision":state.revision,"outputs":outputs}),
        links,
        state.ei_socket.clone(),
        completed.generation,
        completed.slot,
        None,
        completed.run_id,
        completed.revision,
      );
      delivery.event_ack = Some(sequence);
      state.pending_forward = Some(delivery);
      return;
    }
  }
  if state.event_outputs.is_empty()
    || state.stopping
    || !state.native
    || !state.input_admission.load(Ordering::Acquire)
    || state
      .event_poll_after
      .is_some_and(|after| Instant::now() < after)
    || state
      .input_slot
      .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
      .is_err()
  {
    return;
  }
  let slot = OwnerInputSlot(Arc::clone(&state.input_slot));
  state.event_poll_after = Some(Instant::now() + Duration::from_millis(10));
  let socket = state.worker_socket.clone();
  let request = json!({"op":"drain_events","run_id":state.run_id,"revision":state.revision,"after_sequence":state.event_after_sequence});
  let reply_limit = state.native_reply_limit.max(MAX_REPLY);
  let scratch = state.native_reply_scratch.max(100 * 1024 * 1024);
  let mut completed = DeferredEventReply {
    generation: Arc::clone(&state.input_admission),
    slot,
    run_id: state.run_id.clone(),
    revision: state.revision.clone(),
    reply: Err("worker_unavailable".into()),
  };
  let (sender, receiver) = std::sync::mpsc::sync_channel(1);
  state.event_reply = Some(receiver);
  let _ = std::thread::Builder::new()
    .name("eos-owner-event-rpc".into())
    .spawn(move || {
      if completed.generation.load(Ordering::Acquire) {
        completed.reply =
          owner_bounded_exchange_with_limits(&socket, &request, reply_limit, scratch);
      }
      let _ = sender.send(completed);
    });
}

fn pump_exports(state: &mut State) {
  while let Some(completed) = state
    .export_completions
    .as_ref()
    .and_then(|rx| rx.try_recv().ok())
  {
    if !completed.generation.load(Ordering::Acquire)
      || state.stopping
      || completed.run_id != state.run_id
      || completed.revision != state.revision
    {
      continue;
    }
    let Ok(reply) = completed.reply else {
      continue;
    };
    if reply["ok"] != true || reply["run_id"] != state.run_id || reply["revision"] != state.revision
    {
      continue;
    }
    let sample = &reply["sample"];
    let Some(sequence) = sample["sequence"].as_u64() else {
      continue;
    };
    let key = (completed.source.clone(), completed.port.clone());
    if sample["node"] != completed.source
      || sample["output"]["port"] != completed.port
      || sequence <= state.export_sequences.get(&key).copied().unwrap_or(0)
    {
      continue;
    }
    let Some(registry) = state.export_registry.as_ref() else {
      continue;
    };
    let Some(data_type) = state.native_outputs.get(&key) else {
      continue;
    };
    if registry
      .validate_data_payload_with_limit(
        data_type,
        &sample["output"]["payload"],
        admitted_output_limit(
          registry,
          &state.native_output_limits,
          &completed.source,
          &completed.port,
          data_type,
        ),
      )
      .is_err()
    {
      continue;
    }
    // Main owner lane serializes this admission check and forwarding with Stop.
    state.export_sequences.insert(key, sequence);
    let output = json!({"node":completed.source,"sequence":sequence,"output":sample["output"]});
    let response = json!({"schema_version":1,"core":"eos","ok":true,"run_id":state.run_id,"revision":state.revision,"outputs":[output]});
    state.pending_forward = Some(PendingForward::new(
      response,
      state.ei_links.clone(),
      state.ei_socket.clone(),
      completed.generation,
      completed._slot,
      None,
      completed.run_id,
      completed.revision,
    ));
  }
  if state.stopping
    || !state.native
    || !state.input_admission.load(Ordering::Acquire)
    || state
      .export_poll_after
      .is_some_and(|after| Instant::now() < after)
  {
    return;
  }
  let routes: Vec<_> = state
    .ei_links
    .iter()
    .filter(|link| state.export_nodes.contains(&link.source))
    .map(|link| (link.source.clone(), link.output.clone()))
    .collect::<BTreeSet<_>>()
    .into_iter()
    .collect();
  if routes.is_empty()
    || state
      .input_slot
      .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
      .is_err()
  {
    return;
  }
  let slot = OwnerInputSlot(Arc::clone(&state.input_slot));
  let (source, port) = routes[state.export_next % routes.len()].clone();
  state.export_next = state.export_next.wrapping_add(1);
  state.export_poll_after = Some(Instant::now() + Duration::from_millis(10));
  if state.export_sender.is_none() {
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    state.export_sender = Some(sender);
    state.export_completions = Some(receiver);
  }
  let sender = state
    .export_sender
    .as_ref()
    .expect("initialized export lane")
    .clone();
  let after = state
    .export_sequences
    .get(&(source.clone(), port.clone()))
    .copied()
    .unwrap_or(0);
  let request = json!({"op":"latest_output","run_id":state.run_id,"revision":state.revision,
    "node":source,"port":port,"after_sequence":after});
  let socket = state.worker_socket.clone();
  let mut completion = DeferredExportReply {
    generation: Arc::clone(&state.input_admission),
    _slot: slot,
    run_id: state.run_id.clone(),
    revision: state.revision.clone(),
    source,
    port,
    reply: Err("worker_unavailable".into()),
  };
  let _ = std::thread::Builder::new()
    .name("eos-export-rpc".into())
    .stack_size(2 * 1024 * 1024)
    .spawn(move || {
      if completion.generation.load(Ordering::Acquire) {
        completion.reply = owner_bounded_exchange(&socket, &request);
      }
      let _ = sender.send(completion);
    });
}
fn owner_bounded_exchange(socket: &Path, request: &Value) -> Result<Value, String> {
  owner_bounded_exchange_with_limits(socket, request, MAX_REPLY, 100 * 1024 * 1024)
}
fn owner_bounded_exchange_with_limits(
  socket: &Path,
  request: &Value,
  reply_limit: usize,
  scratch: usize,
) -> Result<Value, String> {
  let mut worker = island_foundation::bridge::connect_bounded(socket, Duration::from_secs(2))
    .map_err(|_| "worker_unavailable")?;
  worker
    .set_read_timeout(Some(Duration::from_secs(2)))
    .map_err(|_| "input_failed")?;
  worker
    .set_write_timeout(Some(Duration::from_secs(2)))
    .map_err(|_| "input_failed")?;
  serde_json::to_writer(&mut worker, request).map_err(|_| "input_failed")?;
  worker
    .shutdown(std::net::Shutdown::Write)
    .map_err(|_| "input_failed")?;
  let mut bytes = Vec::new();
  worker
    .take(reply_limit as u64 + 1)
    .read_to_end(&mut bytes)
    .map_err(|_| "input_failed")?;
  if bytes.len() > reply_limit {
    return Err("input_failed".into());
  }
  decode_owner_reply(&bytes, scratch)
}
fn decode_owner_reply(bytes: &[u8], scratch: usize) -> Result<Value, String> {
  let peak = crate::pool_runtime::decoded_bound(bytes)?
    .checked_mul(2)
    .and_then(|n| n.checked_add(bytes.len().saturating_mul(2)))
    .and_then(|n| n.checked_add(4 * 1024 * 1024))
    .ok_or("input_reply_quota_exceeded")?;
  if peak > scratch {
    return Err("input_reply_quota_exceeded".into());
  }
  serde_json::from_slice(bytes).map_err(|_| "input_failed".into())
}
struct PendingForward {
  response: Value,
  links: Vec<(usize, EiLink)>,
  next: usize,
  socket: Option<std::path::PathBuf>,
  generation: Arc<AtomicBool>,
  slot: Arc<OwnerInputSlot>,
  client: Option<UnixStream>,
  run_id: String,
  revision: String,
  deadline: Instant,
  cpu_outgoing: Option<Arc<super::bridge::Outgoing>>,
  cpu_reply: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
  event_ack: Option<u64>,
  retry_after: Option<Instant>,
}
impl PendingForward {
  #[allow(clippy::too_many_arguments)]
  fn new(
    response: Value,
    links: Vec<EiLink>,
    socket: Option<std::path::PathBuf>,
    generation: Arc<AtomicBool>,
    slot: OwnerInputSlot,
    client: Option<UnixStream>,
    run_id: String,
    revision: String,
  ) -> Self {
    let links = if response["ok"] == true {
      response["outputs"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .flat_map(|(index, output)| {
          links
            .iter()
            .filter(move |link| {
              output["node"] == link.source && output["output"]["port"] == link.output
            })
            .cloned()
            .map(move |link| (index, link))
        })
        .collect()
    } else {
      Vec::new()
    };
    Self {
      response,
      links,
      next: 0,
      socket,
      generation,
      slot: Arc::new(slot),
      client,
      run_id,
      revision,
      deadline: Instant::now() + Duration::from_secs(2),
      cpu_outgoing: None,
      cpu_reply: None,
      event_ack: None,
      retry_after: None,
    }
  }
  fn advance(&mut self) -> Result<bool, String> {
    if self.next == self.links.len() {
      return Ok(true);
    }
    if self.retry_after.is_some_and(|after| Instant::now() < after) {
      return Ok(false);
    }
    self.retry_after = None;
    if Instant::now() >= self.deadline {
      return Err("ei_forward_timeout".into());
    }
    if let Some(reply) = &self.cpu_reply {
      match reply.try_recv() {
        Ok(result) => {
          result?;
          self.cpu_reply = None;
          self.next += 1;
          return Ok(self.next == self.links.len());
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => return Ok(false),
        Err(_) => return Err("ei_bridge_failed".into()),
      }
    }
    let (index, link) = &self.links[self.next];
    let socket = self.socket.clone().ok_or("ei_route_unavailable")?;
    let pool = Arc::clone(self.cpu_outgoing.as_ref().ok_or("ei_bridge_unavailable")?);
    let event = pool.input_envelope(
      json!({"schema_version":1,"core":"ei","op":"input","run_id":self.run_id,"revision":self.revision,"source_node":link.wire_source(),"source_port":link.output,"node":link.target,"port":link.input,"payload":self.response["outputs"][index]["output"]["payload"]}),
      self.response["outputs"][index]["sequence"].as_u64(),
    )?;
    let bytes = serde_json::to_vec(&event).map_err(|_| "ei_bridge_failed")?;
    if bytes.len() > super::bridge::INPUT_LIMIT {
      return Err("ei_input_quota_exceeded".into());
    }
    let run_id = self.run_id.clone();
    let revision = self.revision.clone();
    let generation = Arc::clone(&self.generation);
    let slot = Arc::clone(&self.slot);
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    std::thread::Builder::new()
      .name("eos-ei-data".into())
      .spawn(move || {
        let _slot = slot;
        let result = pool.request(&socket, &run_id, &revision, &bytes, &generation);
        let _ = sender.send(result);
      })
      .map_err(|_| "ei_bridge_failed")?;
    self.cpu_reply = Some(receiver);
    Ok(false)
  }
}
fn flush_forward(state: &mut State) {
  let Some(mut delivery) = state.pending_forward.take() else {
    return;
  };
  if delivery.cpu_outgoing.is_none() {
    delivery.cpu_outgoing = Some(Arc::clone(&state.cpu_outgoing));
  }
  if state.stopping
    || !delivery.generation.load(Ordering::Acquire)
    || delivery.run_id != state.run_id
    || delivery.revision != state.revision
  {
    return;
  }
  match delivery.advance() {
    Ok(false) => {
      state.pending_forward = Some(delivery);
      return;
    }
    Err(code) => {
      let _ = super::eos_log::append_with_run(
        "warn",
        "eos.aether_profile.owner",
        &code,
        Some(&state.run_id),
      );
      if delivery.event_ack.is_some() {
        // A peer's definitive rejection is a terminal route delivery
        // failure, while an uncertain transport failure can retry the same
        // publication sequence against the retained receiver receipt.
        if code == "owner_event_rejected" {
          delivery.next += 1;
        }
        delivery.cpu_reply = None;
        delivery.deadline = Instant::now() + Duration::from_secs(2);
        delivery.retry_after = Some(Instant::now() + Duration::from_millis(10));
        state.pending_forward = Some(delivery);
        return;
      }
      delivery.response = json!({"schema_version":1,"core":"eos","ok":false,"error":code});
    }
    Ok(true) => {
      if let Some(sequence) = delivery.event_ack {
        state.event_after_sequence = sequence;
      }
    }
  }
  state.input_reply_control.take();
  let Some(stream) = delivery.client else {
    return;
  };
  let Ok(body) = serde_json::to_vec(&delivery.response) else {
    return;
  };
  if body.len() > state.native_reply_limit.max(MAX_REPLY) || stream.set_nonblocking(true).is_err() {
    return;
  }
  let status = lifecycle_http_status("input", &delivery.response);
  let mut bytes=format!("HTTP/1.1 {status} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",if status==200 {"OK"} else {"Unprocessable Content"},body.len()).into_bytes();
  bytes.extend(body);
  state.input_replies.push(DeferredHttpReply {
    stream,
    generation: delivery.generation,
    _slot: delivery.slot,
    bytes,
    written: 0,
    deadline: Instant::now() + Duration::from_secs(2),
  });
}
struct DeferredInferenceReply {
  stream: UnixStream,
  generation: Arc<AtomicBool>,
  _slot: OwnerInputSlot,
  registry: NodeTypeRegistry,
  run_id: String,
  revision: String,
  native_outputs: BTreeMap<(String, String), String>,
  native_output_limits: BTreeMap<(String, String), u64>,
  ei_links: Vec<EiLink>,
  ei_socket: Option<std::path::PathBuf>,
  reply: Result<Value, String>,
}
struct DeferredHttpReply {
  stream: UnixStream,
  generation: Arc<AtomicBool>,
  _slot: Arc<OwnerInputSlot>,
  bytes: Vec<u8>,
  written: usize,
  deadline: Instant,
}
fn flush_deferred_inputs(state: &mut State) {
  while let Some(completed) = state
    .input_completions
    .as_ref()
    .and_then(|receiver| receiver.try_recv().ok())
  {
    if !completed.generation.load(Ordering::Acquire)
      || state.stopping
      || completed.run_id != state.run_id
      || completed.revision != state.revision
    {
      continue;
    }
    let reply = deferred_native_reply(&completed);
    state.pending_forward = Some(PendingForward::new(
      reply,
      completed.ei_links,
      completed.ei_socket,
      completed.generation,
      completed._slot,
      Some(completed.stream),
      completed.run_id,
      completed.revision,
    ));
  }
  state.input_replies.retain_mut(|reply| {
    if !reply.generation.load(Ordering::Acquire) || Instant::now() >= reply.deadline {
      return false;
    }
    let end = (reply.written + 65536).min(reply.bytes.len());
    match reply.stream.write(&reply.bytes[reply.written..end]) {
      Ok(0) => false,
      Ok(count) => {
        reply.written += count;
        reply.written < reply.bytes.len()
      }
      Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => true,
      Err(_) => false,
    }
  });
}
fn deferred_native_reply(completed: &DeferredInferenceReply) -> Value {
  let error = |code: &str| json!({"schema_version":1,"core":"eos","ok":false,"error":code});
  let Ok(reply) = completed.reply.as_ref() else {
    return error("input_failed");
  };
  if reply["ok"] != true {
    return reply.clone();
  }
  if reply
    .get("run_id")
    .is_some_and(|run| run != &completed.run_id)
    || reply
      .get("revision")
      .is_some_and(|revision| revision != &completed.revision)
  {
    return error("stale_native_reply");
  }
  for emitted in reply["outputs"].as_array().into_iter().flatten() {
    let source = emitted["node"].as_str().unwrap_or("");
    let port = emitted["output"]["port"].as_str().unwrap_or("");
    let Some(data_id) = completed.native_outputs.get(&(source.into(), port.into())) else {
      return error("native_output_port_invalid");
    };
    if completed.registry.data_type(data_id).is_some()
      && completed
        .registry
        .validate_data_payload_with_limit(
          data_id,
          &emitted["output"]["payload"],
          admitted_output_limit(
            &completed.registry,
            &completed.native_output_limits,
            source,
            port,
            data_id,
          ),
        )
        .is_err()
    {
      return error("native_output_payload_invalid");
    }
  }
  json!({"schema_version":1,"core":"eos","ok":true,"run_id":completed.run_id,"revision":completed.revision,"outputs":reply["outputs"]})
}
fn defer_inference_input(
  stream: &mut UnixStream,
  request: Value,
  registry: NodeTypeRegistry,
  state: &mut State,
) -> Result<(), Box<dyn Error>> {
  let reject = |stream: &mut UnixStream, code: &str| {
    write_json(
      stream,
      lifecycle_http_status("input", &json!({"ok":false,"error":code})),
      &json!({"schema_version":1,"core":"eos","ok":false,"error":code}),
    )
  };
  let run = request["run_id"].as_str().unwrap_or("");
  let revision = request["revision"].as_str().unwrap_or("");
  if run.is_empty()
    || run.len() > 128
    || !run
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    || revision.len() != 64
    || !revision.bytes().all(|byte| byte.is_ascii_hexdigit())
  {
    return reject(stream, "invalid_run_identity");
  }
  if run != state.run_id || revision != state.revision {
    return reject(stream, "stale_or_missing_run");
  }
  if state.stopping || !state.input_admission.load(Ordering::Acquire) {
    return reject(stream, "pool_stopping");
  }
  if !state.native
    || state.cross_error.is_some()
    || !state
      .child
      .as_mut()
      .is_some_and(|child| child.try_wait().ok().flatten().is_none())
  {
    return reject(stream, "input_unavailable");
  }
  let Some(link) = state.native_inputs.iter().find(|link| {
    request["source_node"] == link.source
      && request["source_port"] == link.output
      && request["node"] == link.target
      && request["port"] == link.input
  }) else {
    return reject(stream, "input_route_mismatch");
  };
  if link.source.starts_with("eos/") {
    return reject(stream, "cross_worker_owner_only");
  }
  if link.source.split('/').next() != Some(state.cpu_outgoing.peer_role())
    && !link.source.starts_with("isos/")
  {
    return reject(stream, "input_source_untrusted");
  }
  if registry.data_type(&link.data_type).is_none()
    || registry
      .validate_data_payload(&link.data_type, &request["payload"])
      .is_err()
  {
    return reject(stream, "invalid_input_payload");
  }
  if state
    .input_slot
    .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
    .is_err()
  {
    return reject(stream, "inference_busy");
  }
  let slot = OwnerInputSlot(Arc::clone(&state.input_slot));
  let response = stream.try_clone()?;
  state.input_reply_control = Some(stream.try_clone()?);
  if state.input_completions.is_none() {
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    state.input_sender = Some(sender);
    state.input_completions = Some(receiver);
  }
  let sender = state
    .input_sender
    .as_ref()
    .expect("initialized owner inference lane")
    .clone();
  let mut completion = DeferredInferenceReply {
    stream: response,
    generation: Arc::clone(&state.input_admission),
    _slot: slot,
    registry,
    run_id: run.into(),
    revision: revision.into(),
    native_outputs: state.native_outputs.clone(),
    native_output_limits: state.native_output_limits.clone(),
    ei_links: state.immediate_ei_links().cloned().collect(),
    ei_socket: state.ei_socket.clone(),
    reply: Err("input_failed".into()),
  };
  let socket = state.worker_socket.clone();
  let reply_limit = state.native_reply_limit.max(MAX_REPLY);
  let reply_scratch = state.native_reply_scratch.max(100 * 1024 * 1024);
  let spawned = std::thread::Builder::new()
    .name("eos-input-rpc".into())
    .stack_size(2 * 1024 * 1024)
    .spawn(move || {
      if completion.generation.load(Ordering::Acquire) {
        completion.reply =
          owner_bounded_exchange_with_limits(&socket, &request, reply_limit, reply_scratch);
      }
      let _ = sender.send(completion);
    });
  if spawned.is_err() {
    state.input_reply_control.take();
    return reject(stream, "inference_worker_unavailable");
  }
  Ok(())
}

fn write_json(stream: &mut UnixStream, status: u16, value: &Value) -> Result<(), Box<dyn Error>> {
  write_json_limited(stream, status, value, MAX_REPLY)
}
fn write_json_limited(
  stream: &mut UnixStream,
  status: u16,
  value: &Value,
  limit: usize,
) -> Result<(), Box<dyn Error>> {
  let body = serde_json::to_vec(value)?;
  if body.len() > limit {
    return write_json(stream, 500, &json!({"error":"response_too_large"}));
  }
  let reason = match status {
    200 => "OK",
    400 => "Bad Request",
    404 => "Not Found",
    405 => "Method Not Allowed",
    411 => "Length Required",
    413 => "Payload Too Large",
    422 => "Unprocessable Content",
    431 => "Request Header Fields Too Large",
    501 => "Not Implemented",
    _ => "Internal Server Error",
  };
  let header = format!(
    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
    body.len()
  );
  transport::write_reply(stream, &[header.as_bytes(), &body], Duration::from_secs(2))?;
  Ok(())
}

#[cfg(test)]
mod tests {
  use eos_builtin_nodes::hardware::translate_external_command;

  #[test]
  fn worker_stop_proof_requires_a_response_before_child_exit() {
    use std::{io::Read, os::unix::net::UnixListener};
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("no-proof.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let peer = std::thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      let mut request = [0u8; 5];
      stream.read_exact(&mut request).unwrap();
    });
    assert_eq!(
      super::worker_stop_proof(&path).unwrap_err(),
      "worker Stop proof missing"
    );
    peer.join().unwrap();
  }

  #[test]
  fn worker_stop_proof_accepts_delayed_fragments_and_rejects_negative_proof() {
    use std::{
      io::{Read, Write},
      os::unix::net::UnixListener,
      time::Duration,
    };
    let temp = tempfile::tempdir().unwrap();
    for accepted in [true, false] {
      let path = temp
        .path()
        .join(if accepted { "yes.sock" } else { "no.sock" });
      let listener = UnixListener::bind(&path).unwrap();
      let peer = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 5];
        stream.read_exact(&mut request).unwrap();
        assert_eq!(&request, b"stop\n");
        std::thread::sleep(Duration::from_millis(600));
        stream.write_all(b"{\"ok\":").unwrap();
        std::thread::sleep(Duration::from_millis(20));
        stream
          .write_all(if accepted { b"true}" } else { b"false}" })
          .unwrap();
      });
      let result = super::worker_stop_proof(&path);
      if accepted {
        assert!(result.is_ok());
      } else {
        assert_eq!(result.unwrap_err(), "worker Stop proof rejected");
      }
      peer.join().unwrap();
    }
  }

  #[test]
  fn explicit_part_exposes_only_its_selected_hardware_input() {
    use std::collections::BTreeMap;
    let node = "eos/hardware/manipulator/arm".to_owned();
    let mut ports = BTreeMap::from([
      (
        (node.clone(), "command".into()),
        "normalized_axes_command@v0.2".into(),
      ),
      (
        (node.clone(), "mode".into()),
        "control_mode_command@v0.2".into(),
      ),
    ]);
    let owners = BTreeMap::from([(
      (node.clone(), "command".into()),
      ("control".into(), "arm".into()),
    )]);
    assert!(super::retain_owned_command_ports(&mut ports, &owners));
    assert!(ports.contains_key(&(node.clone(), "command".into())));
    assert!(!ports.contains_key(&(node, "mode".into())));
    ports.insert(
      ("eos/hardware/base/drive".into(), "command".into()),
      "base_twist_command@v0.2".into(),
    );
    assert!(!super::retain_owned_command_ports(&mut ports, &owners));
  }

  #[test]
  fn fenced_requests_reuse_runs_admitted_package_catalog() {
    let fallback = eos_profile::NodeTypeRegistry::builtin();
    let mut selected = fallback.clone();
    let mut marker = selected.get("eos.hardware.mock.arm@v0.2").unwrap().clone();
    marker.id = "eos.hardware.mock.marker@v0.2".into();
    selected.register(marker).unwrap();
    let state = super::State {
      run_id: "run_1".into(),
      revision: "a".repeat(64),
      export_registry: Some(selected),
      ..Default::default()
    };
    let request = serde_json::json!({"run_id":"run_1","revision":"a".repeat(64)});
    assert!(
      super::request_registry("command", &request, &fallback, &state)
        .unwrap()
        .get("eos.hardware.mock.marker@v0.2")
        .is_some()
    );
    assert!(super::request_registry("run", &request, &fallback, &state)
      .unwrap()
      .get("eos.hardware.mock.marker@v0.2")
      .is_none());
    let stale = serde_json::json!({"run_id":"other","revision":"a".repeat(64)});
    assert!(
      super::request_registry("command", &stale, &fallback, &state)
        .unwrap()
        .get("eos.hardware.mock.marker@v0.2")
        .is_none()
    );
  }

  use super::*;
  #[test]
  fn stopped_runs_retire_outgoing_caches_for_new_endpoint_paths() {
    use island_foundation::bridge::{receive_frame_with_limit, send_frame, Frame, Kind, Payload};
    let directory = tempfile::tempdir().unwrap();
    let registry = NodeTypeRegistry::builtin();
    let revision = "a".repeat(64);
    let mut state = State::default();
    for index in 0..6 {
      let run_id = format!("run_{index}");
      let socket = directory.path().join(format!("ei-{index}.sock"));
      let listener =
        UnixListener::bind(directory.path().join(format!("ei-{index}.sock.bridge"))).unwrap();
      let peer_run = run_id.clone();
      let peer_revision = revision.clone();
      let peer = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
          .set_read_timeout(Some(Duration::from_secs(2)))
          .unwrap();
        let hello = receive_frame_with_limit(&mut stream, 1024 * 1024)
          .unwrap()
          .unwrap();
        assert_eq!(hello.kind, Kind::Hello);
        send_frame(
          &mut stream,
          &Frame {
            kind: Kind::Ack,
            sequence: 0,
            metadata: serde_json::to_vec(&island_foundation::session::hello_ack(
              "ei",
              &peer_run,
              &peer_revision,
            ))
            .unwrap(),
            payload: Payload::Inline(Vec::new()),
          },
        )
        .unwrap();
        let data = receive_frame_with_limit(&mut stream, 1024 * 1024)
          .unwrap()
          .unwrap();
        assert_eq!(data.kind, Kind::Data);
        send_frame(
          &mut stream,
          &Frame {
            kind: Kind::Ack,
            sequence: data.sequence,
            metadata: serde_json::to_vec(&json!({"status":200})).unwrap(),
            payload: Payload::Inline(
              serde_json::to_vec(&json!({"ok":true,"run_id":peer_run,"revision":peer_revision}))
                .unwrap(),
            ),
          },
        )
        .unwrap();
        assert!(receive_frame_with_limit(&mut stream, 1024 * 1024)
          .unwrap()
          .is_none());
      });
      state.run_id = run_id.clone();
      state.revision = revision.clone();
      state.stopping = false;
      state.input_admission = Arc::new(AtomicBool::new(true));
      state
        .cpu_outgoing
        .request(&socket, &run_id, &revision, b"{}", &state.input_admission)
        .unwrap();
      let retired = Arc::downgrade(&state.cpu_outgoing);
      let stopped = lifecycle(
        "stop",
        &json!({"run_id":run_id,"revision":revision}),
        &registry,
        &mut state,
        directory.path(),
      );
      assert_eq!(stopped["ok"], true, "{stopped}");
      assert!(
        retired.upgrade().is_none(),
        "completed run retained its outgoing cache"
      );
      peer.join().unwrap();
    }
  }

  #[test]
  fn generic_event_drain_preserves_order_and_retries_the_same_unacknowledged_publication() {
    use island_foundation::bridge::{receive_frame_with_limit, send_frame};
    use island_foundation::session::{OwnerEventSession, PeerPair};
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("anima.sock");
    let listener = UnixListener::bind(directory.path().join("anima.sock.bridge")).unwrap();
    let revision = "a".repeat(64);
    let pair = PeerPair::new(
      "id1_11111111111111111111111111111111",
      "id1_22222222222222222222222222222222",
    )
    .unwrap();
    let expected_pair = pair.clone();
    let peer = std::thread::spawn(move || {
      let mut sequences = Vec::new();
      for attempt in 0..2 {
        let (mut stream, _) = listener.accept().unwrap();
        stream
          .set_read_timeout(Some(Duration::from_secs(2)))
          .unwrap();
        let hello = receive_frame_with_limit(&mut stream, super::super::bridge::INPUT_LIMIT)
          .unwrap()
          .unwrap();
        let session = OwnerEventSession::from_hello(&hello, "anima").unwrap();
        assert_eq!(session.peer(), &expected_pair);
        send_frame(&mut stream, &session.hello_ack().unwrap()).unwrap();
        for frame_sequence in 1..=if attempt == 0 { 1 } else { 2 } {
          let data = receive_frame_with_limit(&mut stream, super::super::bridge::INPUT_LIMIT)
            .unwrap()
            .unwrap();
          let event = session.validate_event(&data, frame_sequence).unwrap();
          assert_eq!(event["source_node"], "eos/primary/hardware/browser/mcp");
          assert_eq!(event["node"], "anima/cognition/browser/context");
          sequences.push(event["event_sequence"].as_u64().unwrap());
          if attempt == 0 {
            break; // Receiver may have accepted the publication but ACK vanished.
          }
          send_frame(
            &mut stream,
            &session
              .reply(frame_sequence, 200, &json!({"ok":true}))
              .unwrap(),
          )
          .unwrap();
        }
      }
      sequences
    });
    let generation = Arc::new(AtomicBool::new(true));
    let slot = Arc::new(AtomicBool::new(true));
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let source = "eos/hardware/browser/mcp";
    let port = "result";
    let output = |sequence| json!({"node":source,"sequence":sequence,"output":{"port":port,"payload":format!("event-{sequence}")}});
    sender
      .send(DeferredEventReply {
        generation: generation.clone(),
        slot: OwnerInputSlot(slot.clone()),
        run_id: "run_1".into(),
        revision: revision.clone(),
        reply: Ok(
          json!({"ok":true,"run_id":"run_1","revision":revision,"outputs":[output(1),output(2)]}),
        ),
      })
      .unwrap();
    let key = (source.to_owned(), port.to_owned());
    let mut state = State {
      run_id: "run_1".into(),
      revision,
      native: true,
      cpu_outgoing: Arc::new(super::super::bridge::Outgoing::with_owner_peer(
        "anima".into(),
        pair,
      )),
      ei_socket: Some(socket),
      ei_links: vec![EiLink {
        source: source.into(),
        source_identity: Some("eos/primary/hardware/browser/mcp".into()),
        output: port.into(),
        target: "anima/cognition/browser/context".into(),
        input: "result".into(),
      }],
      event_outputs: BTreeSet::from([key.clone()]),
      native_outputs: BTreeMap::from([(key, "string@v0.1".into())]),
      export_registry: Some(NodeTypeRegistry::builtin()),
      input_admission: generation,
      input_slot: slot.clone(),
      event_reply: Some(receiver),
      ..State::default()
    };
    assert_eq!(state.immediate_ei_links().count(), 0);
    pump_events(&mut state);
    assert!(state.pending_forward.is_some());
    assert_eq!(state.event_after_sequence, 0);
    let deadline = Instant::now() + Duration::from_secs(4);
    while state.pending_forward.is_some() && Instant::now() < deadline {
      flush_forward(&mut state);
      std::thread::sleep(Duration::from_millis(1));
    }
    assert!(state.pending_forward.is_none());
    assert_eq!(state.event_after_sequence, 2);
    assert!(!slot.load(Ordering::Acquire));
    assert_eq!(peer.join().unwrap(), vec![1, 1, 2]);
  }

  #[test]
  fn cpu_pending_forward_delivers_shared_data_and_acknowledges() {
    use island_foundation::bridge::{receive_frame_with_limit, send_frame, Frame, Kind, Payload};
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("ei.sock");
    let listener = UnixListener::bind(directory.path().join("ei.sock.bridge")).unwrap();
    let revision = "a".repeat(64);
    let peer_revision = revision.clone();
    let payload = json!({"data":"x".repeat(70_000)});
    let expected = payload.clone();
    let peer = std::thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
      let hello = receive_frame_with_limit(&mut stream, 1024 * 1024)
        .unwrap()
        .unwrap();
      assert_eq!(hello.kind, Kind::Hello);
      send_frame(
        &mut stream,
        &Frame {
          kind: Kind::Ack,
          sequence: 0,
          metadata: serde_json::to_vec(&island_foundation::session::hello_ack(
            "ei",
            "run_1",
            &peer_revision,
          ))
          .unwrap(),
          payload: Payload::Inline(Vec::new()),
        },
      )
      .unwrap();
      let data = receive_frame_with_limit(&mut stream, 1024 * 1024)
        .unwrap()
        .unwrap();
      assert_eq!(data.kind, Kind::Data);
      assert_eq!(data.sequence, 1);
      assert!(matches!(&data.payload, Payload::Shared(_)));
      assert_eq!(
        serde_json::from_slice::<Value>(&data.metadata).unwrap(),
        json!({"run_id":"run_1","revision":peer_revision})
      );
      let request: Value = serde_json::from_slice(data.payload.as_bytes()).unwrap();
      assert_eq!(request["source_node"], "eos/pool/status/read");
      assert_eq!(request["source_port"], "data");
      assert_eq!(request["node"], "ei/observe/test");
      assert_eq!(request["port"], "value");
      assert_eq!(request["payload"], expected);
      drop(data);
      send_frame(
        &mut stream,
        &Frame {
          kind: Kind::Ack,
          sequence: 1,
          metadata: serde_json::to_vec(&json!({"status":200})).unwrap(),
          payload: Payload::Inline(
            serde_json::to_vec(&json!({"ok":true,"run_id":"run_1","revision":peer_revision}))
              .unwrap(),
          ),
        },
      )
      .unwrap();
    });
    let generation = Arc::new(AtomicBool::new(true));
    let slot = Arc::new(AtomicBool::new(true));
    let (client, mut reply) = UnixStream::pair().unwrap();
    reply
      .set_read_timeout(Some(Duration::from_secs(2)))
      .unwrap();
    let pending = PendingForward::new(
      json!({"ok":true,"outputs":[{"node":"eos/pool/status/read","output":{"port":"data","payload":payload}}]}),
      vec![EiLink {
        source: "eos/pool/status/read".into(),
        source_identity: None,
        output: "data".into(),
        target: "ei/observe/test".into(),
        input: "value".into(),
      }],
      Some(socket),
      generation.clone(),
      OwnerInputSlot(slot.clone()),
      Some(client),
      "run_1".into(),
      revision.clone(),
    );
    let mut state = State {
      run_id: "run_1".into(),
      revision,
      input_admission: generation,
      input_slot: Arc::clone(&slot),
      pending_forward: Some(pending),
      ..State::default()
    };
    let deadline = Instant::now() + Duration::from_secs(2);
    while (state.pending_forward.is_some() || !state.input_replies.is_empty())
      && Instant::now() < deadline
    {
      flush_forward(&mut state);
      flush_deferred_inputs(&mut state);
      std::thread::sleep(Duration::from_millis(1));
    }
    assert!(state.pending_forward.is_none());
    assert!(!slot.load(Ordering::Acquire));
    let mut response = String::new();
    reply.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    let (_, body) = response.split_once("\r\n\r\n").unwrap();
    assert_eq!(serde_json::from_str::<Value>(body).unwrap()["ok"], true);
    peer.join().unwrap();
  }

  #[test]
  fn stalled_cpu_ack_keeps_stop_responsive_and_retains_worker_slot() {
    use island_foundation::bridge::{receive_frame_with_limit, send_frame, Frame, Kind, Payload};
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("ei.sock");
    let legacy = UnixListener::bind(&socket).unwrap();
    legacy.set_nonblocking(true).unwrap();
    let listener = UnixListener::bind(directory.path().join("ei.sock.bridge")).unwrap();
    let revision = "a".repeat(64);
    let peer_revision = revision.clone();
    let (entered, waiting) = std::sync::mpsc::sync_channel(1);
    let peer = std::thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
      let hello = receive_frame_with_limit(&mut stream, 1024 * 1024)
        .unwrap()
        .unwrap();
      assert_eq!(hello.kind, Kind::Hello);
      send_frame(
        &mut stream,
        &Frame {
          kind: Kind::Ack,
          sequence: 0,
          metadata: serde_json::to_vec(&island_foundation::session::hello_ack(
            "ei",
            "run_1",
            &peer_revision,
          ))
          .unwrap(),
          payload: Payload::Inline(Vec::new()),
        },
      )
      .unwrap();
      let data = receive_frame_with_limit(&mut stream, 1024 * 1024)
        .unwrap()
        .unwrap();
      assert_eq!(data.kind, Kind::Data);
      drop(data);
      entered.send(()).unwrap();
      // Deliberately omit the ACK. Stop must cancel this established socket.
      assert!(receive_frame_with_limit(&mut stream, 1024 * 1024)
        .unwrap()
        .is_none());
    });
    let generation = Arc::new(AtomicBool::new(true));
    let slot = Arc::new(AtomicBool::new(true));
    let pending = PendingForward::new(
      json!({"ok":true,"outputs":[{"node":"eos/pool/status/read","output":{"port":"data","payload":{"sample":1}}}]}),
      vec![EiLink {
        source: "eos/pool/status/read".into(),
        source_identity: None,
        output: "data".into(),
        target: "ei/observe/test".into(),
        input: "value".into(),
      }],
      Some(socket),
      generation.clone(),
      OwnerInputSlot(slot.clone()),
      None,
      "run_1".into(),
      revision.clone(),
    );
    let guard = Arc::downgrade(&pending.slot);
    let mut state = State {
      run_id: "run_1".into(),
      revision: revision.clone(),
      input_admission: generation,
      input_slot: Arc::clone(&slot),
      pending_forward: Some(pending),
      ..State::default()
    };
    flush_forward(&mut state);
    waiting.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(
      guard.strong_count(),
      2,
      "background worker must retain the slot guard"
    );
    let started = Instant::now();
    let stopped = lifecycle(
      "stop",
      &json!({"run_id":"run_1","revision":revision}),
      &NodeTypeRegistry::builtin(),
      &mut state,
      directory.path(),
    );
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert!(started.elapsed() < Duration::from_millis(100));
    assert!(state.pending_forward.is_none());
    // The worker may already have exited. While its guard remains alive, its
    // reservation must remain closed to new work even though Stop dropped pending.
    if let Some(guard) = guard.upgrade() {
      assert!(state.input_slot.load(Ordering::Acquire));
      drop(guard);
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    while slot.load(Ordering::Acquire) && Instant::now() < deadline {
      std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!slot.load(Ordering::Acquire));
    assert!(guard.upgrade().is_none());
    assert!(
      matches!(legacy.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock),
      "failed DATA must not replay through legacy HTTP"
    );
    peer.join().unwrap();
  }

  #[test]
  fn stalled_ei_forward_keeps_owner_stop_responsive() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("ei.sock");
    let listener = UnixListener::bind(directory.path().join("ei.sock.bridge")).unwrap();
    let (entered, waiting) = std::sync::mpsc::channel();
    let peer = std::thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      let mut bytes = [0; 8192];
      assert!(stream.read(&mut bytes).unwrap() > 0);
      entered.send(()).unwrap();
      std::thread::sleep(Duration::from_millis(300));
    });
    let revision = "a".repeat(64);
    let generation = Arc::new(AtomicBool::new(true));
    let slot = Arc::new(AtomicBool::new(true));
    let response = json!({"ok":true,"outputs":[{"node":"eos/pool/status/read","output":{"port":"data","payload":{"sample":1}}}]});
    let pending = PendingForward::new(
      response,
      vec![EiLink {
        source: "eos/pool/status/read".into(),
        source_identity: None,
        output: "data".into(),
        target: "ei/observe/test".into(),
        input: "value".into(),
      }],
      Some(socket),
      generation.clone(),
      OwnerInputSlot(slot.clone()),
      None,
      "run_1".into(),
      revision.clone(),
    );
    let mut state = State {
      run_id: "run_1".into(),
      revision: revision.clone(),
      input_admission: generation,
      pending_forward: Some(pending),
      ..State::default()
    };
    let registry = NodeTypeRegistry::builtin();
    for _ in 0..3 {
      let start = Instant::now();
      flush_forward(&mut state);
      assert!(start.elapsed() < Duration::from_millis(50));
    }
    waiting.recv_timeout(Duration::from_secs(1)).unwrap();
    let start = Instant::now();
    let _ = lifecycle(
      "stop",
      &json!({"run_id":"run_1","revision":revision}),
      &registry,
      &mut state,
      directory.path(),
    );
    assert!(start.elapsed() < Duration::from_millis(100));
    assert!(state.pending_forward.is_none());
    peer.join().unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while slot.load(Ordering::Acquire) && Instant::now() < deadline {
      std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!slot.load(Ordering::Acquire));
  }
  fn accept_ei_input(listener: UnixListener, check: impl FnOnce(&Value)) {
    use island_foundation::bridge::{receive_frame_with_limit, send_frame, Frame, Kind, Payload};
    let (mut stream, _) = listener.accept().unwrap();
    stream
      .set_read_timeout(Some(Duration::from_secs(2)))
      .unwrap();
    let hello = receive_frame_with_limit(&mut stream, 1024 * 1024)
      .unwrap()
      .unwrap();
    let metadata: Value = serde_json::from_slice(&hello.metadata).unwrap();
    let revision = "a".repeat(64);
    assert_eq!(hello.kind, Kind::Hello);
    assert_eq!(
      metadata,
      island_foundation::session::hello("eos", "ei", "run_1", &revision)
    );
    send_frame(
      &mut stream,
      &Frame {
        kind: Kind::Ack,
        sequence: 0,
        metadata: serde_json::to_vec(&island_foundation::session::hello_ack(
          "ei", "run_1", &revision,
        ))
        .unwrap(),
        payload: Payload::Inline(Vec::new()),
      },
    )
    .unwrap();
    let data = receive_frame_with_limit(&mut stream, 1024 * 1024)
      .unwrap()
      .unwrap();
    assert_eq!(data.kind, Kind::Data);
    assert_eq!(data.sequence, 1);
    let request: Value = serde_json::from_slice(data.payload.as_bytes()).unwrap();
    assert_eq!(request["run_id"], "run_1");
    assert_eq!(request["revision"], revision);
    check(&request);
    send_frame(
      &mut stream,
      &Frame {
        kind: Kind::Ack,
        sequence: 1,
        metadata: serde_json::to_vec(&json!({"status":200})).unwrap(),
        payload: Payload::Inline(
          serde_json::to_vec(&json!({"ok":true,"run_id":"run_1","revision":revision})).unwrap(),
        ),
      },
    )
    .unwrap();
  }

  #[test]
  fn snapshot_delivery_uses_only_the_export_pump() {
    let source = "eos/pool/status/status";
    let link = |source: &str, output: &str, target: &str| EiLink {
      source: source.into(),
      source_identity: None,
      output: output.into(),
      target: target.into(),
      input: output.into(),
    };
    let state = State {
      export_nodes: BTreeSet::from([source.into()]),
      ei_links: vec![
        link(source, "snapshot", "ei/cognition/context/observations"),
        link(source, "snapshot", "ei/mission/command/execute"),
      ],
      ..State::default()
    };
    assert_eq!(state.immediate_ei_links().count(), 0);
  }
  #[test]
  fn automatic_pool_export_reaches_ei_with_run_fence_over_real_sockets() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("native.sock");
    let native = UnixListener::bind(&socket).unwrap();
    let ei_socket = directory.path().join("ei.sock");
    let ei = UnixListener::bind(directory.path().join("ei.sock.bridge")).unwrap();
    let revision = "a".repeat(64);
    let source = "eos/pool/custom/speech";
    let payload = json!({"sample":{"source_time_ns":1,"clock":"simulation","sequence":1,"frame_id":"microphone"},"request_id":"request-1","capability":"audio.asr","provider_id":"local","source_node":source,"run_id":"run_1","revision":revision,"result":{"text":"hello"}});
    let expected = payload.clone();
    let peer_revision = revision.clone();
    let producer = std::thread::spawn(move || {
      let (mut stream, _) = native.accept().unwrap();
      let mut bytes = Vec::new();
      stream.read_to_end(&mut bytes).unwrap();
      let request: Value = serde_json::from_slice(&bytes).unwrap();
      assert_eq!(request["op"], "latest_output");
      assert_eq!(request["node"], source);
      assert_eq!(request["port"], "data");
      assert_eq!(request["after_sequence"], 0);
      let reply = json!({"ok":true,"run_id":"run_1","revision":peer_revision,"sample":{"node":source,"sequence":7,"output":{"port":"data","payload":payload}}});
      stream.write_all(reply.to_string().as_bytes()).unwrap();
    });
    let consumer = std::thread::spawn(move || {
      accept_ei_input(ei, |request| {
        assert_eq!(request["source_node"], source);
        assert_eq!(request["source_port"], "data");
        assert_eq!(request["payload"], expected);
        assert_eq!(request["node"], "ei/cognition/test");
      });
    });
    let mut state = State {
      run_id: "run_1".into(),
      revision,
      native: true,
      worker_socket: socket,
      input_admission: Arc::new(AtomicBool::new(true)),
      export_nodes: BTreeSet::from([source.into()]),
      export_registry: Some(NodeTypeRegistry::builtin()),
      ei_socket: Some(ei_socket),
      ei_links: vec![EiLink {
        source: source.into(),
        source_identity: None,
        output: "data".into(),
        target: "ei/cognition/test".into(),
        input: "result".into(),
      }],
      native_outputs: BTreeMap::from([(
        (source.into(), "data".into()),
        "inference_asr_result@v0.2".into(),
      )]),
      ..State::default()
    };
    pump_exports(&mut state);
    state.export_poll_after = Some(Instant::now() + Duration::from_secs(30));
    let deadline = Instant::now() + Duration::from_secs(2);
    while state.input_slot.load(Ordering::Acquire) && Instant::now() < deadline {
      pump_exports(&mut state);
      flush_forward(&mut state);
      std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
      state.export_sequences.get(&(source.into(), "data".into())),
      Some(&7)
    );
    assert!(!state.input_slot.load(Ordering::Acquire));
    state.stopping = true;
    state.input_admission.store(false, Ordering::Release);
    state.export_poll_after = None;
    pump_exports(&mut state);
    assert!(!state.input_slot.load(Ordering::Acquire));
    producer.join().unwrap();
    consumer.join().unwrap();
  }
  #[test]
  fn deferred_inference_input_preserves_reply_and_stop_is_independent() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("native.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let revision = "a".repeat(64);
    let target = "eos/inference/audio/speech";
    let child = Command::new("sleep").arg("30").spawn().unwrap();
    let pid = child.id();
    let peer_revision = revision.clone();
    let (entered, waiting) = std::sync::mpsc::channel();
    let peer = std::thread::spawn(move || {
      let (mut first, _) = listener.accept().unwrap();
      let mut request = Vec::new();
      first.read_to_end(&mut request).unwrap();
      let request: Value = serde_json::from_slice(&request).unwrap();
      assert_eq!(request["op"], "input");
      entered.send(()).unwrap();
      let result = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        let output = json!({"ok":true,"outputs":[{"node":target,"output":{"port":"result","payload":{"sample":{"source_time_ns":1,"clock":"simulation","sequence":1,"frame_id":"microphone"},"request_id":"request-1","capability":"audio.asr","provider_id":"local","source_node":target,"run_id":"run_1","revision":peer_revision,"result":{"text":"hello"}}}}]});
        let _ = first.write_all(output.to_string().as_bytes());
      });
      let (mut status, _) = listener.accept().unwrap();
      let mut probe = [0; 7];
      status.read_exact(&mut probe).unwrap();
      assert_eq!(&probe, b"status\n");
      status
        .write_all(br#"{"ok":true,"run_id":"run_1","state":"ready"}"#)
        .unwrap();
      drop(status);
      let (mut stop, _) = listener.accept().unwrap();
      let mut request = [0; 5];
      stop.read_exact(&mut request).unwrap();
      assert_eq!(&request, b"stop\n");
      stop.write_all(br#"{"ok":true}"#).unwrap();
      unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGTERM);
      }
      result.join().unwrap();
    });
    let mut state = State {
      child: Some(child),
      native: true,
      worker_socket: socket,
      run_id: "run_1".into(),
      revision: revision.clone(),
      input_admission: Arc::new(AtomicBool::new(true)),
      inference_nodes: BTreeSet::from([target.into()]),
      native_inputs: vec![InputLink {
        source: "ei/interface/operator/request".into(),
        output: "request".into(),
        target: target.into(),
        input: "request".into(),
        data_type: "inference_asr_request@v0.2".into(),
      }],
      native_outputs: BTreeMap::from([(
        (target.into(), "result".into()),
        "inference_asr_result@v0.2".into(),
      )]),
      ..State::default()
    };
    let request = json!({"schema_version":1,"core":"eos","op":"input","run_id":"run_1","revision":revision,"source_node":"ei/interface/operator/request","source_port":"request","node":target,"port":"request","payload":{"sample":{"source_time_ns":1,"clock":"simulation","sequence":1,"frame_id":"microphone"},"request_id":"request-1","request":{"input":{"data_b64":"AAAA"}}}});
    let (mut server, mut client) = UnixStream::pair().unwrap();
    client
      .set_read_timeout(Some(Duration::from_secs(2)))
      .unwrap();
    let body = request.to_string();
    write!(
      client,
      "POST /v1/input HTTP/1.1\r\nHost: eos\r\nContent-Length: {}\r\n\r\n{body}",
      body.len()
    )
    .unwrap();
    client.shutdown(std::net::Shutdown::Write).unwrap();
    let registry = NodeTypeRegistry::builtin();
    let start = Instant::now();
    respond(&mut server, &registry, &mut state, directory.path(), false).unwrap();
    drop(server);
    assert!(start.elapsed() < Duration::from_millis(150));
    waiting.recv_timeout(Duration::from_secs(1)).unwrap();
    assert!(state.input_slot.load(Ordering::Acquire));
    let start = Instant::now();
    let stop = lifecycle(
      "stop",
      &json!({"schema_version":1,"core":"eos","op":"stop","run_id":"run_1","revision":revision}),
      &registry,
      &mut state,
      directory.path(),
    );
    assert_eq!(stop["ok"], true, "{stop}");
    assert!(start.elapsed() < Duration::from_millis(200));
    let mut discarded = Vec::new();
    client.read_to_end(&mut discarded).unwrap();
    assert!(discarded.is_empty());
    peer.join().unwrap();
    // Peer completion closes the transport, but the independent reply reader
    // still has to publish its completion and release the admission guard.
    let deadline = Instant::now() + Duration::from_secs(2);
    while state.input_slot.load(Ordering::Acquire) && Instant::now() < deadline {
      flush_deferred_inputs(&mut state);
      std::thread::sleep(Duration::from_millis(1));
    }
    flush_deferred_inputs(&mut state);
    assert!(!state.input_slot.load(Ordering::Acquire));
    assert!(state.input_replies.is_empty());
  }

  #[test]
  fn mock_pool_retained_generation_blocks_restart_until_owned_copy_released() {
    let ceiling = eos_profile::pool::mock_compatibility_reservation().unwrap() as usize;
    let domain = crate::pool::PoolDomain::new(ceiling);
    let source = "eos/hardware/mock/arm_observer";
    let revision = "a".repeat(64);
    let old = OutputPools::configured_in_domain(
      "run_1",
      &revision,
      &[(
        source.into(),
        "observation".into(),
        "arm_monitor_state@v0.2".into(),
        1024 * 1024,
      )],
      &json!({"pool_budget_bytes":ceiling}),
      Some(&domain),
    )
    .unwrap();
    old
      .publish(
        source,
        "observation",
        1,
        &json!({"payload":{"state":"ready","sequence":1}}),
      )
      .unwrap();
    let retained = old
      .broker
      .copy(
        "@host",
        "@output_0",
        crate::pool::ReadRequest::latest(Duration::from_secs(1)),
        &crate::pool::Cancellation::default(),
      )
      .unwrap();
    old.stop();
    drop(old);
    assert!(domain.reserved_bytes() > 0);
    let mut state = State {
      run_id: "run_2".into(),
      revision,
      mock_observer: source.into(),
      pool_domain: Some(domain.clone()),
      ..State::default()
    };
    assert!(start_cross_sampler(&mut state, &NodeTypeRegistry::builtin()).is_err());
    drop(retained);
    assert_eq!(domain.reserved_bytes(), 0);
    start_cross_sampler(&mut state, &NodeTypeRegistry::builtin()).unwrap();
    stop_cross_sampler(&mut state);
    assert_eq!(domain.reserved_bytes(), 0);
  }

  #[test]
  fn status_pool_read_is_fenced_and_expires_without_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let run_id = "run_1";
    let revision = "a".repeat(64);
    let node = "eos/hardware/status/arm";
    let source = "eos/hardware/mock/arm_observer";
    let snapshot = Arc::new(Mutex::new(CrossSnapshot {
      sequence: 1,
      ..CrossSnapshot::default()
    }));
    let pools = Arc::new(
      OutputPools::new(
        run_id,
        &revision,
        &[(
          source.into(),
          "observation".into(),
          "arm_observation".into(),
          1024 * 1024,
        )],
      )
      .unwrap(),
    );
    pools
      .publish(
        source,
        "observation",
        1,
        &json!({"port":"observation","payload":{"state":"ready","sequence":1}}),
      )
      .unwrap();
    let mut state = State {
      child: Some(Command::new("sleep").arg("30").spawn().unwrap()),
      run_id: run_id.into(),
      revision: revision.clone(),
      status_readers: BTreeMap::from([(
        node.into(),
        StatusReader {
          source_node: source.into(),
          source_port: "observation".into(),
          max_age: Duration::from_secs(1),
        },
      )]),
      cross_sampler: Some(CrossSampler {
        stop: Arc::new(AtomicBool::new(false)),
        snapshot: Arc::clone(&snapshot),
        pools,
        thread: None,
        delivery_thread: None,
      }),
      ..State::default()
    };
    let registry = NodeTypeRegistry::builtin();
    let request = json!({"schema_version":1,"core":"eos","op":"status_snapshot",
      "run_id":run_id,"revision":revision,"node":node,"port":"observation"});
    let success = lifecycle(
      "status_snapshot",
      &request,
      &registry,
      &mut state,
      dir.path(),
    );
    assert_eq!(success["observation"]["sequence"], 1, "{success}");
    state.stopping = true;
    assert_eq!(
      lifecycle(
        "status_snapshot",
        &request,
        &registry,
        &mut state,
        dir.path()
      )["error"],
      "pool_stopping"
    );
    state.stopping = false;
    state.input_admission = Arc::new(AtomicBool::new(true));
    let mut foreign = request.clone();
    foreign["run_id"] = json!("run_2");
    assert_eq!(
      lifecycle(
        "status_snapshot",
        &foreign,
        &registry,
        &mut state,
        dir.path()
      )["error"],
      "stale_or_missing_run"
    );
    state.status_readers.get_mut(node).unwrap().max_age = Duration::from_nanos(1);
    assert_eq!(
      lifecycle(
        "status_snapshot",
        &request,
        &registry,
        &mut state,
        dir.path()
      )["error"],
      "status_stale"
    );
    state.child.as_mut().unwrap().kill().unwrap();
    state.child.as_mut().unwrap().wait().unwrap();
    assert_eq!(
      lifecycle(
        "status_snapshot",
        &request,
        &registry,
        &mut state,
        dir.path()
      )["error"],
      "status_unavailable"
    );
  }
  #[test]
  fn explicit_part_identity_requires_matching_dispatcher_and_port() {
    let valid = json!({"dispatcher":"eos/dispatcher/parts/left", "part_port":"arm"});
    assert!(matches_dispatcher_part(&valid, "left", "arm"));
    assert!(!matches_dispatcher_part(
      &json!({"part_port":"arm"}),
      "left",
      "arm"
    ));
    assert!(!matches_dispatcher_part(
      &json!({"dispatcher":"eos/dispatcher/parts/right", "part_port":"arm"}),
      "left",
      "arm"
    ));
    assert!(!matches_dispatcher_part(
      &json!({"dispatcher":"eos/dispatcher/parts/left", "part_port":"base"}),
      "left",
      "arm"
    ));
  }

  #[test]
  fn owner_reply_can_wrap_the_maximum_registered_image_payload() {
    let (mut writer, mut reader) = UnixStream::pair().unwrap();
    let reading = std::thread::spawn(move || {
      let mut bytes = Vec::new();
      reader.read_to_end(&mut bytes).unwrap();
      bytes
    });
    let reply = json!({"ok":true,"frame":{"data":"a".repeat(20 * 1024 * 1024)}});
    write_json(&mut writer, 200, &reply).unwrap();
    drop(writer);
    let bytes = reading.join().unwrap();
    assert!(bytes.starts_with(b"HTTP/1.1 200 OK\r\n"));
    assert!(bytes.len() > 20 * 1024 * 1024);
  }

  #[test]
  fn mixed_status_requires_both_workers_and_preserves_degraded_state() {
    assert_eq!(
      aggregate_worker_state(Some("ready"), Some("ready"), true),
      Some("ready")
    );
    assert_eq!(
      aggregate_worker_state(Some("ready"), Some("degraded"), true),
      Some("degraded")
    );
    assert_eq!(aggregate_worker_state(Some("ready"), None, true), None);
    assert_eq!(aggregate_worker_state(None, Some("ready"), true), None);
  }

  #[test]
  fn mock_observation_crosses_only_the_declared_typed_link() {
    let dir = tempfile::tempdir().unwrap();
    let mock_socket = dir.path().join("mock.sock");
    let native_socket = dir.path().join("native.sock");
    let mock_listener = UnixListener::bind(&mock_socket).unwrap();
    let native_listener = UnixListener::bind(&native_socket).unwrap();
    let revision = "a".repeat(64);
    let source = "eos/hardware/mock/arm_observer";
    let target = "eos/skill/package/reader";
    let payload = json!({"run_id":"run_1","revision":revision,"source_node":"eos/hardware/mock/arm",
      "sequence":4,"sampled_at_monotonic_ns":1,"joint_names":["a","b","c","d","e","f"],
      "joint_positions_rad":[0.0,0.0,0.0,0.0,0.0,0.0],"state":"ready","reason_code":null});
    let mock_payload = payload.clone();
    let mock = std::thread::spawn(move || {
      for _ in 0..2 {
        let (mut stream, _) = mock_listener.accept().unwrap();
        let mut bytes = Vec::new();
        stream.read_to_end(&mut bytes).unwrap();
        let request: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(request["op"], "observe_output");
        assert_eq!(request["node"], source);
        stream.write_all(json!({"schema_version":1,"core":"eos","ok":true,"run_id":"run_1",
          "revision":mock_payload["revision"],"node":source,"port":"observation","payload":mock_payload}).to_string().as_bytes()).unwrap();
      }
    });
    let native = std::thread::spawn(move || {
      let (mut stream, _) = native_listener.accept().unwrap();
      let mut bytes = Vec::new();
      stream.read_to_end(&mut bytes).unwrap();
      let request: Value = serde_json::from_slice(&bytes).unwrap();
      assert_eq!(request["op"], "input");
      assert_eq!(request["node"], target);
      assert_eq!(request["source_node"], source);
      assert_eq!(request["source_port"], "observation");
      assert_eq!(request["payload"], payload);
      stream.write_all(br#"{"ok":true,"outputs":[]}"#).unwrap();
    });
    let mut state = State {
      run_id: "run_1".into(),
      revision,
      mock_socket,
      worker_socket: native_socket,
      mock_observer: source.into(),
      cross_links: vec![CrossLink {
        source: source.into(),
        output: "observation".into(),
        target: target.into(),
        input: "observation".into(),
        data_type: "arm_monitor_state@v0.2".into(),
      }],
      ..State::default()
    };
    let reply = route_mock_observation(&mut state, &NodeTypeRegistry::builtin()).unwrap();
    assert_eq!(reply["ok"], true);
    assert_eq!(reply["outputs"].as_array().unwrap().len(), 1);
    assert_eq!(state.last_mock_sequence, 4);
    assert_eq!(state.skipped_mock_samples, 3);
    assert_eq!(
      route_mock_observation(&mut state, &NodeTypeRegistry::builtin()).unwrap()["ok"],
      true
    );
    mock.join().unwrap();
    native.join().unwrap();
  }

  #[test]
  fn cross_sampler_does_not_block_owner_and_joins_before_worker_stop() {
    let dir = tempfile::tempdir().unwrap();
    let mock_socket = dir.path().join("mock.sock");
    let native_socket = dir.path().join("native.sock");
    let mock_listener = UnixListener::bind(&mock_socket).unwrap();
    let native_listener = UnixListener::bind(&native_socket).unwrap();
    let revision = "a".repeat(64);
    let source = "eos/hardware/mock/arm_observer";
    let target = "eos/skill/package/reader";
    let payload = json!({"run_id":"run_1","revision":revision,"source_node":"eos/hardware/mock/arm",
      "sequence":1,"sampled_at_monotonic_ns":1,"joint_names":["a","b","c","d","e","f"],
      "joint_positions_rad":[0.0,0.0,0.0,0.0,0.0,0.0],"state":"ready","reason_code":null});
    let mock_payload = payload.clone();
    let mock = std::thread::spawn(move || {
      let (mut stream, _) = mock_listener.accept().unwrap();
      let mut bytes = Vec::new();
      stream.read_to_end(&mut bytes).unwrap();
      assert_eq!(
        serde_json::from_slice::<Value>(&bytes).unwrap()["op"],
        "observe_output"
      );
      stream.write_all(json!({"schema_version":1,"core":"eos","ok":true,"run_id":"run_1",
        "revision":mock_payload["revision"],"node":source,"port":"observation","payload":mock_payload}).to_string().as_bytes()).unwrap();
    });
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let native = std::thread::spawn(move || {
      let (mut stream, _) = native_listener.accept().unwrap();
      let mut bytes = Vec::new();
      stream.read_to_end(&mut bytes).unwrap();
      let request: Value = serde_json::from_slice(&bytes).unwrap();
      assert_eq!(request["node"], target);
      assert_eq!(request["payload"], payload);
      entered_tx.send(()).unwrap();
      std::thread::sleep(Duration::from_millis(100));
      stream.write_all(br#"{"ok":true,"outputs":[]}"#).unwrap();
    });
    let mut state = State {
      run_id: "run_1".into(),
      revision,
      mock_socket,
      worker_socket: native_socket,
      mock_observer: source.into(),
      cross_links: vec![CrossLink {
        source: source.into(),
        output: "observation".into(),
        target: target.into(),
        input: "observation".into(),
        data_type: "arm_monitor_state@v0.2".into(),
      }],
      ..State::default()
    };
    start_cross_sampler(&mut state, &NodeTypeRegistry::builtin()).unwrap();
    entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    let started = Instant::now();
    sync_cross_sampler(&mut state);
    assert!(started.elapsed() < Duration::from_millis(50));
    stop_cross_sampler(&mut state);
    assert_eq!(state.last_mock_sequence, 1);
    assert!(state.cross_sampler.is_none());
    mock.join().unwrap();
    native.join().unwrap();
  }

  #[test]
  fn mixed_start_rollback_retains_children_when_stop_proof_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = State {
      child: Some(Command::new("sleep").arg("30").spawn().unwrap()),
      worker_socket: dir.path().join("native-missing.sock"),
      run_id: "run_1".into(),
      revision: "a".repeat(64),
      native: true,
      ..State::default()
    };
    let mut mock = State {
      child: Some(Command::new("sleep").arg("30").spawn().unwrap()),
      worker_socket: dir.path().join("mock-missing.sock"),
      ..State::default()
    };
    let reply = rollback_mixed_start_failure(
      &mut state,
      &mut mock,
      json!({"schema_version":1,"core":"eos","ok":false,"error":"startup_failed"}),
    );
    assert_eq!(reply["state"], "stop_uncertain");
    assert_eq!(reply["run_id"], "run_1");
    assert_eq!(state.run_id, "run_1");
    assert!(state.mixed);
    assert!(state.mock_child.is_some());
    assert!(state.child.is_some());
    for child in [&mut state.mock_child, &mut state.child] {
      let child = child.as_mut().unwrap();
      child.kill().unwrap();
      child.wait().unwrap();
    }
  }

  #[test]
  fn native_start_rollback_retains_run_when_worker_stop_is_unproven() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = State {
      child: Some(Command::new("sleep").arg("30").spawn().unwrap()),
      worker_socket: dir.path().join("native-missing.sock"),
      run_id: "run_1".into(),
      revision: "a".repeat(64),
      native: true,
      ..State::default()
    };
    assert!(!rollback_native_start(&mut state));
    assert_eq!(state.run_id, "run_1");
    assert_eq!(state.revision, "a".repeat(64));
    assert!(state.native);
    assert!(state.child.is_some());
    let child = state.child.as_mut().unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
  }

  #[test]
  fn stale_mock_observation_cannot_reach_native_worker() {
    let dir = tempfile::tempdir().unwrap();
    let mock_socket = dir.path().join("mock.sock");
    let listener = UnixListener::bind(&mock_socket).unwrap();
    let worker = std::thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      let mut bytes = Vec::new();
      stream.read_to_end(&mut bytes).unwrap();
      stream.write_all(br#"{"schema_version":1,"core":"eos","ok":true,"run_id":"old","revision":"old","node":"eos/hardware/mock/arm_observer","port":"observation","payload":{}}"#).unwrap();
    });
    let mut state = State {
      run_id: "run_1".into(),
      revision: "a".repeat(64),
      mock_socket,
      worker_socket: dir.path().join("missing-native.sock"),
      mock_observer: "eos/hardware/mock/arm_observer".into(),
      cross_links: vec![CrossLink {
        source: "eos/hardware/mock/arm_observer".into(),
        output: "observation".into(),
        target: "eos/skill/package/reader".into(),
        input: "observation".into(),
        data_type: "arm_monitor_state@v0.2".into(),
      }],
      ..State::default()
    };
    assert_eq!(
      route_mock_observation(&mut state, &NodeTypeRegistry::builtin()).unwrap_err(),
      "mock_observation_invalid"
    );
    worker.join().unwrap();
  }

  #[test]
  fn protobuf_adapter_contract_preserves_new_package_commands_without_name_branches() {
    let mut port: eos_profile::Port = serde_json::from_value(json!({
      "name":"command", "data_type":"vendor.robot.posture@v0.1", "required":false,
      "contract":{"owner":"isos", "id":"vendor.robot.posture@v0.1", "version":"1.1"}
    }))
    .unwrap();
    for payload in [
      json!({"posture":"stand"}),
      json!({"posture":"prone"}),
      json!({"gait":"trot"}),
    ] {
      let mapped =
        adapter_command_payload("eos.hardware.base.new_device@v0.2", &port, &payload).unwrap();
      assert!(matches!(mapped, Cow::Borrowed(value) if std::ptr::eq(value, &payload)));
    }
    // Selecting the new carrier is explicit; existing/unknown contracts never
    // gain a catch-all mapping merely because the payload is a JSON object.
    port.contract.as_mut().unwrap().version = "1.0".into();
    assert!(adapter_command_payload(
      "eos.hardware.base.new_device@v0.2",
      &port,
      &json!({"posture":"stand"})
    )
    .is_err());
  }

  #[test]
  fn standard_adapter_contract_preserves_typed_commands_and_legacy_mapping() {
    let cases = [
      (
        "eos.hardware.base.device@v0.2",
        "command",
        "base_twist_command@v0.2",
        json!({"vx_m_s":0.1,"vy_m_s":0.0,"yaw_rate_rad_s":0.2,"lease_ms":100,"frame_id":"base_link"}),
      ),
      (
        "eos.hardware.manipulator.device@v0.2",
        "command",
        "joint_position_command@v0.2",
        json!({"joint_names":["j1"],"position_rad":[0.2]}),
      ),
      (
        "eos.hardware.gripper.binary@v0.2",
        "command",
        "gripper_binary_command@v0.2",
        json!({"action":"close"}),
      ),
      (
        "eos.hardware.manipulator.normalized_cartesian@v0.2",
        "mode",
        "control_mode_command@v0.2",
        json!({"mode":"1"}),
      ),
    ];
    for (node_type, name, data_type, payload) in cases {
      NodeTypeRegistry::builtin()
        .validate_data_payload(data_type, &payload)
        .unwrap();
      let mut port: eos_profile::Port = serde_json::from_value(json!({
        "name":name,"data_type":data_type,"required":false,
        "contract":{"owner":"isos","id":data_type,"version":"1.0"}
      }))
      .unwrap();
      let standard = adapter_command_payload(node_type, &port, &payload).unwrap();
      assert!(matches!(standard, Cow::Borrowed(value) if std::ptr::eq(value, &payload)));
      let legacy = translate_external_command(node_type, name, &payload).unwrap();
      assert_ne!(legacy, payload);
      for contract in [
        Value::Null,
        json!({"owner":"eos","id":data_type,"version":"1.0"}),
        json!({"owner":"isos","id":"other@v0.2","version":"1.0"}),
        json!({"owner":"isos","id":data_type,"version":"2.0"}),
      ] {
        port.contract = serde_json::from_value(contract).unwrap();
        assert_eq!(
          adapter_command_payload(node_type, &port, &payload)
            .unwrap()
            .as_ref(),
          &legacy
        );
      }
    }
  }

  #[test]
  fn standard_adapter_contract_rejects_invalid_control_modes_and_axes() {
    let mode: eos_profile::Port = serde_json::from_value(json!({
      "name":"mode","data_type":"control_mode_command@v0.2","required":false,
      "contract":{"owner":"isos","id":"control_mode_command@v0.2","version":"1.0"}
    }))
    .unwrap();
    for payload in [json!({}), json!({"mode":1}), json!({"mode":"unknown"})] {
      assert!(adapter_command_payload(
        "eos.hardware.manipulator.normalized_cartesian@v0.2",
        &mode,
        &payload
      )
      .is_err());
    }
    let axes: eos_profile::Port = serde_json::from_value(json!({
      "name":"command","data_type":"normalized_axes_command@v0.2","required":false,
      "contract":{"owner":"isos","id":"normalized_axes_command@v0.2","version":"1.0"}
    }))
    .unwrap();
    for (node_type, axis_values) in [
      (
        "eos.hardware.base.normalized_axes@v0.2",
        json!({"x":0,"y":0,"yaw":0}),
      ),
      (
        "eos.hardware.manipulator.normalized_cartesian@v0.2",
        json!({"dx":0,"dy":0,"dz":0,"droll":0,"dpitch":0,"dyaw":0}),
      ),
      ("eos.hardware.torso.normalized_axes@v0.2", json!({"lift":0})),
      (
        "eos.hardware.gimbal.normalized_axes@v0.2",
        json!({"pan":0,"tilt":0}),
      ),
    ] {
      let payload = json!({"axes":axis_values,"lease_ms":50});
      let adapted = adapter_command_payload(node_type, &axes, &payload).unwrap();
      assert!(matches!(adapted, Cow::Borrowed(value) if std::ptr::eq(value, &payload)));
      let mut bad = payload.clone();
      let bad_axes = bad["axes"].as_object_mut().unwrap();
      let missing = bad_axes.keys().next().unwrap().clone();
      bad_axes.remove(&missing);
      bad_axes.insert("unknown".into(), json!(0));
      assert!(adapter_command_payload(node_type, &axes, &bad).is_err());
    }
  }

  #[test]
  fn external_command_mapping_rejects_unknown_axes_modes_and_ports() {
    let base = json!({"axes":{"x":0.2,"y":0.0,"yaw":-0.4},"lease_ms":50});
    assert_eq!(
      translate_external_command("eos.hardware.base.normalized_axes@v0.2", "command", &base)
        .unwrap()["axes"]["yaw"],
      -0.4
    );
    assert!(translate_external_command(
      "eos.hardware.base.normalized_axes@v0.2",
      "command",
      &json!({"axes":{"roll":0.1},"lease_ms":50})
    )
    .is_err());
    assert!(translate_external_command(
      "eos.hardware.manipulator.normalized_cartesian@v0.2",
      "mode",
      &json!({"mode":"undocumented"})
    )
    .is_err());
    assert!(translate_external_command(
      "eos.hardware.gripper.binary@v0.2",
      "mode",
      &json!({"action":"close"})
    )
    .is_err());
    let gimbal = json!({"axes":{"pan":0.2,"tilt":-0.3},"lease_ms":100});
    assert_eq!(
      translate_external_command(
        "eos.hardware.gimbal.normalized_axes@v0.2",
        "command",
        &gimbal
      )
      .unwrap(),
      gimbal
    );
    assert!(translate_external_command(
      "eos.hardware.gimbal.normalized_axes@v0.2",
      "command",
      &json!({"axes":{"roll":0.1},"lease_ms":100})
    )
    .is_err());
  }

  #[test]
  fn package_handoff_matches_exact_pin_and_rejects_authored_endpoint() {
    let source = fs::read_to_string(concat!(
      env!("CARGO_MANIFEST_DIR"),
      "/../../tests/fixtures/graph/demo-only.nodes.json"
    ))
    .unwrap();
    let registry = NodeTypeRegistry::builtin();
    let mut projection: Value = serde_json::from_str(&source).unwrap();
    let eos = projection["cores"]["eos"].clone();
    projection["cores"] = json!({"eos":eos});
    let profile = Profile::from_json_with_registry(&projection.to_string(), &registry).unwrap();
    let mut node = profile.all_nodes().next().unwrap().clone();
    node.adapter.package =
      Some(serde_json::from_value(json!({"id":"vendor/driver","version":"0.2.1"})).unwrap());
    node.adapter.settings.insert(
      "service_instance".into(),
      serde_json::from_value(json!("native")).unwrap(),
    );
    let endpoint = json!({"package":{"id":"vendor/driver","version":"0.2.1"},"service_instance":"native","socket_path":"/tmp/isos-native.sock","service_generation":"generation-1","config_digest":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"});
    let mut request = json!({"endpoints":{"package_services":{node.path():endpoint}}});
    assert!(service_handoff(&request, &node).unwrap().is_some());
    request["endpoints"]["package_services"][node.path()]["package"]["version"] = json!("0.2.0");
    assert_eq!(
      service_handoff(&request, &node).unwrap_err(),
      "service_handoff_mismatch"
    );
    node.adapter.settings.insert(
      "socket_path".into(),
      serde_json::from_value(json!("/tmp/author.sock")).unwrap(),
    );
    assert_eq!(
      service_handoff(&request, &node).unwrap_err(),
      "service_handoff_mismatch"
    );
  }

  fn exchange(request: &[u8]) -> String {
    exchange_with_state(request, State::default())
  }

  fn exchange_with_state(request: &[u8], mut state: State) -> String {
    let registry = NodeTypeRegistry::with_contribution_files(&[]).unwrap();
    let (mut client, mut server) = UnixStream::pair().unwrap();
    let worker = std::thread::spawn(move || {
      respond(
        &mut server,
        &registry,
        &mut state,
        Path::new("/tmp/eos-owner-test.sock"),
        false,
      )
      .unwrap()
    });
    client.write_all(request).unwrap();
    client.shutdown(std::net::Shutdown::Write).unwrap();
    let mut reply = String::new();
    client.read_to_string(&mut reply).unwrap();
    worker.join().unwrap();
    reply
  }

  #[test]
  fn http_data_rejects_requests_for_a_foreign_core_session() {
    let session = "id1_0123456789abcdef0123456789abcdef";
    let revision = "a".repeat(64);
    for supplied in [None, Some("id1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")] {
      let state = State {
        run_id: "run_test".into(),
        revision: revision.clone(),
        session_id: Some(session.into()),
        ..State::default()
      };
      let mut body = json!({"schema_version":1,"core":"eos","op":"command","run_id":"run_test","revision":revision});
      if let Some(id) = supplied {
        body["core_session_id"] = json!(id);
      }
      let body = body.to_string();
      let request = format!(
        "POST /v1/command HTTP/1.1\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
      );
      let reply = exchange_with_state(request.as_bytes(), state);
      assert!(reply.starts_with("HTTP/1.1 409"), "{reply}");
      assert!(reply.contains("core_session_mismatch"));
    }
  }

  #[test]
  fn lifecycle_rejects_unfenced_stop_on_a_session_bound_run() {
    let session = "id1_0123456789abcdef0123456789abcdef";
    let revision = "a".repeat(64);
    for supplied in [None, Some("id1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")] {
      let state = State {
        run_id: "run_test".into(),
        revision: revision.clone(),
        session_id: Some(session.into()),
        ..State::default()
      };
      let mut body = json!({"schema_version":1,"core":"eos","op":"stop","run_id":"run_test","revision":revision});
      if let Some(id) = supplied {
        body["session_id"] = json!(id);
      }
      let body = body.to_string();
      let request = format!(
        "POST /v1/stop HTTP/1.1\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
      );
      let reply = exchange_with_state(request.as_bytes(), state);
      assert!(reply.starts_with("HTTP/1.1 409"), "{reply}");
      assert!(reply.contains("core_session_mismatch"));
    }
  }

  #[test]
  fn full_backlog_preserves_owner_socket_and_bounds_stop_connect() {
    use std::os::fd::AsRawFd;
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("owner.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    assert_eq!(unsafe { libc::listen(listener.as_raw_fd(), 1) }, 0);
    let _clients: Vec<_> = (0..2)
      .map(|_| {
        island_foundation::bridge::connect_bounded(&socket, Duration::from_millis(40)).unwrap()
      })
      .collect();
    let started = Instant::now();
    assert!(worker_stop_proof(&socket).is_err());
    let registry = NodeTypeRegistry::with_contribution_files(&[]).unwrap();
    assert!(serve_with_loader(&socket, || {
      Ok((
        registry,
        super::super::package_runtime::PackageInputs::default(),
      ))
    })
    .is_err());
    assert!(started.elapsed() < Duration::from_millis(500));
    assert!(socket.exists());
  }

  #[test]
  fn fragmented_service_health_read_keeps_aggregate_deadline() {
    let (mut client, mut server) = UnixStream::pair().unwrap();
    let peer = std::thread::spawn(move || {
      for _ in 0..16 {
        if server.write_all(b"x").is_err() {
          break;
        }
        std::thread::sleep(Duration::from_millis(10));
      }
    });
    let started = Instant::now();
    assert!(service_read_exact(
      &mut client,
      &mut [0; 16],
      started + Duration::from_millis(40)
    )
    .is_err());
    assert!(started.elapsed() < Duration::from_millis(150));
    drop(client);
    peer.join().unwrap();
  }

  #[test]
  fn health_is_idle_and_invalid_lifecycle_fails_closed() {
    let health = exchange(b"GET /v1/health HTTP/1.1\r\nHost: owner\r\n\r\n");
    assert!(health.starts_with("HTTP/1.1 200"));
    assert!(health.contains("\"state\":\"idle\""));
    assert!(health.contains("\"run_id\":null"));
    assert!(health.contains("\"revision\":null"));
    let invalid_logs = exchange(b"GET /v1/logs?after=bad HTTP/1.1\r\nHost: owner\r\n\r\n");
    assert!(invalid_logs.starts_with("HTTP/1.1 400"));
    assert!(invalid_logs.contains("invalid_log_cursor"));
    let run = exchange(b"POST /v1/run HTTP/1.1\r\nHost: owner\r\nContent-Length: 0\r\n\r\n");
    assert!(run.starts_with("HTTP/1.1 400"));
    assert!(run.contains("invalid_json"));
  }

  #[test]
  fn worker_health_preserves_degraded_and_stale_states() {
    for expected in ["ready", "degraded", "stale", "stopped"] {
      let dir = tempfile::tempdir().unwrap();
      let socket = dir.path().join("worker.sock");
      let listener = UnixListener::bind(&socket).unwrap();
      let worker = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut command = [0u8; 7];
        stream.read_exact(&mut command).unwrap();
        assert_eq!(&command, b"status\n");
        stream
          .write_all(
            json!({"ok":true,"run_id":"run_1","state":expected})
              .to_string()
              .as_bytes(),
          )
          .unwrap();
      });
      assert_eq!(worker_state(&socket, "run_1"), Some(expected));
      worker.join().unwrap();
    }
  }

  #[test]
  fn owner_health_and_status_expose_live_degraded_worker() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("worker.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let worker = std::thread::spawn(move || {
      for _ in 0..2 {
        let (mut stream, _) = listener.accept().unwrap();
        let mut command = [0u8; 7];
        stream.read_exact(&mut command).unwrap();
        assert_eq!(&command, b"status\n");
        stream
          .write_all(br#"{"ok":true,"run_id":"run_1","state":"degraded"}"#)
          .unwrap();
      }
    });
    let child = Command::new("sleep").arg("5").spawn().unwrap();
    let mut state = State {
      run_id: "run_1".into(),
      revision: "a".repeat(64),
      worker_socket: socket,
      child: Some(child),
      skipped_mock_samples: 3,
      ..State::default()
    };
    let (mut client, mut server) = UnixStream::pair().unwrap();
    client
      .write_all(b"GET /v1/health HTTP/1.1\r\nHost: owner\r\n\r\n")
      .unwrap();
    respond(
      &mut server,
      &NodeTypeRegistry::builtin(),
      &mut state,
      Path::new("/tmp/eos-owner-test.sock"),
      false,
    )
    .unwrap();
    drop(server);
    let mut health = String::new();
    client.read_to_string(&mut health).unwrap();
    assert!(health.contains("\"state\":\"degraded\""), "{health}");
    assert!(health.contains("\"run_id\":\"run_1\""), "{health}");
    assert!(
      health.contains(&format!("\"revision\":\"{}\"", "a".repeat(64))),
      "{health}"
    );
    assert!(
      health.contains("\"observation_samples_skipped\":3"),
      "{health}"
    );
    let status = lifecycle(
      "status",
      &json!({"run_id":"run_1","revision":"a".repeat(64)}),
      &NodeTypeRegistry::builtin(),
      &mut state,
      Path::new("/tmp/eos-owner-test.sock"),
    );
    assert_eq!(status["state"], "degraded");
    assert_eq!(status["mock_hardware"], "degraded");
    assert_eq!(status["observation_samples_skipped"], 3);
    state.child.as_mut().unwrap().kill().unwrap();
    state.child.as_mut().unwrap().wait().unwrap();
    worker.join().unwrap();
  }

  #[test]
  fn actuator_bearing_run_request_is_rejected() {
    let body = serde_json::to_vec(&json!({
      "schema_version":1,"core":"eos","op":"run","run_id":"run_1",
      "revision":"a".repeat(64),
      "graph":{"version":"0.2.0","cores":{"isos":{"layers":{"eos_hardware":{"groups":{"joint":{"nodes":{"arm":{"movement":{}}}}}}}}}},
      "packages":[],"launch":{"args":["--run-id","run_1"]}
    })).unwrap();
    let header = format!(
      "POST /v1/run HTTP/1.1\r\nHost: owner\r\nContent-Length: {}\r\n\r\n",
      body.len()
    );
    let mut request = header.into_bytes();
    request.extend(body);
    let reply = exchange(&request);
    assert!(reply.starts_with("HTTP/1.1 422"));
    assert!(reply.contains("invalid_eos_graph"));
  }

  #[test]
  fn setup_route_validates_envelope_and_reuses_catalog() {
    let body = br#"{"schema_version":1,"core":"eos","op":"catalog"}"#;
    let request = format!(
      "POST /v1/catalog HTTP/1.1\r\nHost: owner\r\nContent-Length: {}\r\n\r\n",
      body.len()
    );
    let mut bytes = request.into_bytes();
    bytes.extend_from_slice(body);
    let reply = exchange(&bytes);
    assert!(reply.starts_with("HTTP/1.1 200"));
    assert!(reply.contains("\"schema_version\":3"));
    assert!(reply.contains("\"catalog\""));
    let identity_body = br#"{"schema_version":1,"core":"eos","op":"identity"}"#;
    let identity_request = format!(
      "POST /v1/identity HTTP/1.1\r\nHost: owner\r\nContent-Length: {}\r\n\r\n",
      identity_body.len()
    );
    let mut identity_bytes = identity_request.into_bytes();
    identity_bytes.extend_from_slice(identity_body);
    let identity_reply = exchange(&identity_bytes);
    assert!(identity_reply.starts_with("HTTP/1.1 200"));
    assert!(identity_reply.contains("\"identity\""));
    bytes.splice(
      bytes.len() - body.len()..,
      br#"{"schema_version":1,"core":"bad","op":"catalog"}"#
        .iter()
        .copied(),
    );
    let bad = exchange(&bytes);
    assert!(bad.starts_with("HTTP/1.1 400"));
  }

  #[test]
  fn uncertain_activation_uses_service_unavailable() {
    assert_eq!(
      lifecycle_http_status("activate", &json!({"ok":false,"error":"outcome_unknown"})),
      503
    );
    assert_eq!(
      lifecycle_http_status(
        "activate",
        &json!({"ok":false,"error":"worker_unavailable"})
      ),
      503
    );
    assert_eq!(
      lifecycle_http_status(
        "activate",
        &json!({"ok":false,"error":"invalid_activation"})
      ),
      422
    );
  }

  #[test]
  fn dead_worker_result_uses_journal_uncertainty() {
    let dir = tempfile::tempdir().unwrap();
    let revision = "a".repeat(64);
    let run_id = "run_1";
    let journal = dir.path().join("eos-commands-run_1.jsonl");
    let accepted = json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"event_id":"click-1","command_id":"arm-click-1","status":"accepted"});
    fs::write(
      &journal,
      format!(
        "{}\n",
        json!({"event_id":"click-1","source_node":"isos/ui/button/trigger","result":accepted})
      ),
    )
    .unwrap();
    let state = State {
      run_id: run_id.into(),
      revision: revision.clone(),
      worker_socket: dir.path().join("eos-run.sock"),
      ..State::default()
    };
    assert_eq!(
      journal_result(&state, "click-1")["status"],
      "outcome_unknown"
    );
    assert_eq!(
      journal_result(&state, "missing")["error"],
      "event_not_found"
    );
  }

  #[test]
  fn stale_status_and_stop_cannot_claim_a_run() {
    let registry = NodeTypeRegistry::builtin();
    let request =
      json!({"schema_version":1,"core":"eos","run_id":"run_1","revision":"a".repeat(64)});
    let mut state = State::default();
    for op in ["status", "stop"] {
      let reply = lifecycle(
        op,
        &request,
        &registry,
        &mut state,
        Path::new("/tmp/eos-owner-test.sock"),
      );
      assert_eq!(reply["ok"], false);
      assert_eq!(reply["error"], "stale_or_missing_run");
    }
  }

  #[test]
  fn expected_pool_waits_do_not_become_permanent_hardware_failures() {
    for reason in [
      "pool_snapshot_warming_up",
      "pool_Stale",
      "pool_Empty",
      "pool_NoNewSample",
    ] {
      assert!(pool_observation_waiting(reason));
    }
    for reason in [
      "pool_Stopped",
      "pool_InvalidFence",
      "pool_NodeDisabled",
      "worker_unavailable",
      "native_graph_input_failed",
    ] {
      assert!(!pool_observation_waiting(reason));
    }
  }

  #[test]
  fn forwards_native_output_to_ei_with_origin_and_run_fence() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("ei.sock");
    let listener = UnixListener::bind(directory.path().join("ei.sock.bridge")).unwrap();
    let peer = std::thread::spawn(move || {
      accept_ei_input(listener, |value| {
        assert_eq!(value["source_node"], "eos/left/skill/custom/source");
        assert_eq!(value["source_port"], "out");
        assert_eq!(value["node"], "ei/io/input/target");
        assert_eq!(value["port"], "in");
        assert_eq!(value["payload"]["value"], 1);
      });
    });
    let link = EiLink {
      source: "eos/skill/custom/source".into(),
      source_identity: Some("eos/left/skill/custom/source".into()),
      output: "out".into(),
      target: "ei/io/input/target".into(),
      input: "in".into(),
    };
    assert!(forward_ei_input(
      &socket,
      "run_1",
      &"a".repeat(64),
      &link,
      &json!({"value":1}),
      (
        &super::super::bridge::Outgoing::default(),
        &AtomicBool::new(true)
      ),
    )
    .is_ok());
    peer.join().unwrap();
    std::fs::remove_file(directory.path().join("ei.sock.bridge")).unwrap();
    let control = UnixListener::bind(&socket).unwrap();
    control.set_nonblocking(true).unwrap();
    assert_eq!(
      forward_ei_input(
        &socket,
        "run_1",
        &"a".repeat(64),
        &link,
        &json!({"value":1}),
        (
          &super::super::bridge::Outgoing::default(),
          &AtomicBool::new(true)
        ),
      ),
      Err("ei_bridge_unavailable".into())
    );
    assert!(
      matches!(control.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock)
    );
  }

  #[test]
  fn declared_capture_frequency_owns_default_and_override_over_legacy_adapter() {
    let mut registry = NodeTypeRegistry::builtin();
    let mut definition = registry
      .get("eos.hardware.mock.camera@v0.2")
      .unwrap()
      .clone();
    definition.id = "eos.hardware.mock.cadence@v0.2".into();
    definition.settings.push(
      serde_json::from_value(
        json!({"name":"capture_frequency_hz","data_type":"positive_integer","description":"Capture cadence in Hz.","required":false,"default":30}),
      )
      .unwrap(),
    );
    registry.register(definition).unwrap();
    let mut node: eos_profile::NodeProfile = serde_json::from_value(json!({"id":"camera","label":"Camera","node_type":"eos.hardware.mock.cadence@v0.2","adapter":{"settings":{"frequency_hz":3}}})).unwrap();
    assert_eq!(source_frequency(&node, &registry), Some(30.0));
    node.settings.insert(
      "capture_frequency_hz".into(),
      serde_json::from_value(json!(10)).unwrap(),
    );
    assert_eq!(source_frequency(&node, &registry), Some(10.0));
    node.node_type = "eos.hardware.mock.camera@v0.2".into();
    assert_eq!(source_frequency(&node, &registry), Some(3.0));
  }

  #[test]
  fn vision_subscription_ticket_requires_exact_run_and_route() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = State {
      child: Some(Command::new("sleep").arg("5").spawn().unwrap()),
      run_id: "run_1".into(),
      revision: "a".repeat(64),
      native: true,
      worker_socket: directory.path().join("eos-run.sock"),
      native_observers: vec!["eos/hardware/camera/front".into()],
      vision_transfers: BTreeMap::from([(
        "eos/hardware/camera/front".into(),
        "eos/hardware/camera/front".into(),
      )]),
      vision_token: "b".repeat(64),
      ..State::default()
    };
    let request = json!({"schema_version":1,"core":"eos","op":"vision_subscribe",
      "run_id":"run_1","revision":"a".repeat(64),
      "transfer_path":"eos/hardware/camera/front","source_path":"eos/hardware/camera/front"});
    let ticket = lifecycle(
      "vision_subscribe",
      &request,
      &NodeTypeRegistry::builtin(),
      &mut state,
      directory.path(),
    );
    assert_eq!(ticket["ok"], true, "{ticket}");
    assert_eq!(ticket["vision_token"], "b".repeat(64));
    let mut wrong = request.clone();
    wrong["source_path"] = json!("eos/hardware/camera/other");
    assert_eq!(
      lifecycle(
        "vision_subscribe",
        &wrong,
        &NodeTypeRegistry::builtin(),
        &mut state,
        directory.path()
      )["ok"],
      false
    );
    wrong = request.clone();
    wrong["run_id"] = json!("run_2");
    assert_eq!(
      lifecycle(
        "vision_subscribe",
        &wrong,
        &NodeTypeRegistry::builtin(),
        &mut state,
        directory.path()
      )["ok"],
      false
    );
    state.child.as_mut().unwrap().kill().unwrap();
    state.child.as_mut().unwrap().wait().unwrap();
  }

  #[test]
  fn latest_vision_output_reads_source_pool_and_labels_transfer() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("native.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let revision = "a".repeat(64);
    let peer_revision = revision.clone();
    let peer = std::thread::spawn(move || {
      let (mut sample, _) = listener.accept().unwrap();
      let mut body = Vec::new();
      sample.read_to_end(&mut body).unwrap();
      let request: Value = serde_json::from_slice(&body).unwrap();
      assert_eq!(request["op"], "latest_output");
      assert_eq!(request["node"], "eos/hardware/camera/front");
      assert_eq!(request["port"], "frame");
      assert_eq!(request["after_sequence"], 7);
      let reply = json!({"ok":true,"run_id":"run_1","revision":peer_revision,
        "sample":{"node":"eos/hardware/camera/front","sequence":8,
          "output":{"port":"frame","payload":{"sample":{"source_time_ns":1,"clock":"simulation",
            "sequence":73,"frame_id":"camera"},"width_px":1,"height_px":1,"encoding":"rgb8","data":"AAAA"}}}});
      sample.write_all(reply.to_string().as_bytes()).unwrap();
    });
    let child = Command::new("sleep").arg("5").spawn().unwrap();
    let mock_child = Command::new("sleep").arg("5").spawn().unwrap();
    let mut state = State {
      child: Some(child),
      mock_child: Some(mock_child),
      mixed: true,
      run_id: "run_1".into(),
      revision: revision.clone(),
      worker_socket: socket,
      native: true,
      native_observers: vec!["eos/hardware/camera/front".into()],
      vision_transfers: BTreeMap::from([(
        "eos/hardware/camera/front".into(),
        "eos/hardware/camera/front".into(),
      )]),
      ..State::default()
    };
    let reply = lifecycle(
      "latest_output",
      &json!({"schema_version":1,"core":"eos","op":"latest_output",
      "run_id":"run_1","revision":revision,"transfer_path":"eos/hardware/camera/front",
      "source_path":"eos/hardware/camera/front","node":"eos/hardware/camera/front","port":"frame",
      "after_sequence":7,"wait_ms":20}),
      &NodeTypeRegistry::builtin(),
      &mut state,
      directory.path(),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["sample"]["node"], "eos/hardware/camera/front");
    assert_eq!(reply["sample"]["sequence"], 8);
    state.child.as_mut().unwrap().kill().unwrap();
    state.child.as_mut().unwrap().wait().unwrap();
    state.mock_child.as_mut().unwrap().kill().unwrap();
    state.mock_child.as_mut().unwrap().wait().unwrap();
    peer.join().unwrap();
  }
  #[test]
  fn pooled_vision_data_port_remains_readable_with_other_consumer_failure() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("native.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let revision = "a".repeat(64);
    let peer_revision = revision.clone();
    let peer = std::thread::spawn(move || {
      let (mut sample, _) = listener.accept().unwrap();
      let mut body = Vec::new();
      sample.read_to_end(&mut body).unwrap();
      let request: Value = serde_json::from_slice(&body).unwrap();
      assert_eq!(request["op"], "latest_output");
      assert_eq!(request["node"], "eos/pool/vision/front");
      assert_eq!(request["port"], "data");
      assert_eq!(request["after_sequence"], 7);
      let reply = json!({"ok":true,"run_id":"run_1","revision":peer_revision,
        "sample":{"node":"eos/pool/vision/front","sequence":8,
          "output":{"port":"data","payload":{"sample":{"source_time_ns":1,"clock":"simulation",
            "sequence":73,"frame_id":"camera"},"width_px":1,"height_px":1,"encoding":"rgb8","data":"AAAA"}}}});
      sample.write_all(reply.to_string().as_bytes()).unwrap();
    });
    let child = Command::new("sleep").arg("5").spawn().unwrap();
    let mock_child = Command::new("sleep").arg("5").spawn().unwrap();
    let mut state = State {
      child: Some(child),
      mock_child: Some(mock_child),
      mixed: true,
      run_id: "run_1".into(),
      revision: revision.clone(),
      worker_socket: socket,
      native: true,
      cross_error: Some("other_consumer_failed".into()),
      vision_ports: BTreeMap::from([("eos/pool/vision/front".into(), "data".into())]),
      native_observers: vec!["eos/pool/vision/front".into()],
      vision_transfers: BTreeMap::from([(
        "eos/pool/vision/front".into(),
        "eos/pool/vision/front".into(),
      )]),
      ..State::default()
    };
    let reply = lifecycle(
      "latest_output",
      &json!({"schema_version":1,"core":"eos","op":"latest_output",
      "run_id":"run_1","revision":revision,"transfer_path":"eos/pool/vision/front",
      "source_path":"eos/pool/vision/front","node":"eos/pool/vision/front","port":"frame",
      "after_sequence":7,"wait_ms":20}),
      &NodeTypeRegistry::builtin(),
      &mut state,
      directory.path(),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["sample"]["node"], "eos/pool/vision/front");
    assert_eq!(reply["sample"]["sequence"], 8);
    assert_eq!(reply["sample"]["output"]["port"], "frame");
    state.child.as_mut().unwrap().kill().unwrap();
    state.child.as_mut().unwrap().wait().unwrap();
    state.mock_child.as_mut().unwrap().kill().unwrap();
    state.mock_child.as_mut().unwrap().wait().unwrap();
    peer.join().unwrap();
  }
  #[test]
  fn sdk_dispatcher_preflight_rejects_batch_replay_wrong_grant_and_malformed_intent() {
    let registry = NodeTypeRegistry::builtin();
    let source = "eos/interface/ingress/command";
    let grants = BTreeMap::from([(
      source.into(),
      DispatcherGrant {
        dispatcher: "eos/dispatcher/parts/control".into(),
        receipt: "receipt".into(),
      },
    )]);
    let good = json!({"node":source,"receipt_port":"receipt","dispatcher_intent":{"op":"stop","event_id":"stop-1","dispatcher":"eos/dispatcher/parts/control"}});
    assert!(validate_sdk_dispatcher_batch(std::slice::from_ref(&good), &grants, &registry).is_ok());
    assert_eq!(
      validate_sdk_dispatcher_batch(&[good.clone(), good.clone()], &grants, &registry),
      Err("sdk_dispatcher_batch_limit")
    );
    assert_eq!(
      validate_sdk_dispatcher_batch(std::slice::from_ref(&good), &BTreeMap::new(), &registry),
      Err("sdk_dispatcher_capability_required")
    );
    let mut bad = good.clone();
    bad["dispatcher_intent"]["dispatcher"] = json!("eos/dispatcher/parts/other");
    assert_eq!(
      validate_sdk_dispatcher_batch(&[bad], &grants, &registry),
      Err("sdk_dispatcher_grant_mismatch")
    );
    let mut bad = good;
    bad["dispatcher_intent"]["op"] = json!("execute_arbitrary");
    assert_eq!(
      validate_sdk_dispatcher_batch(&[bad], &grants, &registry),
      Err("invalid_command_payload")
    );
  }
  #[test]
  fn sdk_command_type_defaults_to_admitted_port_and_rejects_substitution() {
    let ports = BTreeMap::from([(
      ("eos/hardware/robot/torso".into(), "command".into()),
      "normalized_axes_command@v0.2".into(),
    )]);
    let mut intent = json!({"op":"command","node":"eos/hardware/robot/torso","port":"command"});
    assert_eq!(validate_sdk_command_type(&intent, &ports), Ok(()));
    intent["data_type"] = json!("normalized_axes_command@v0.2");
    assert_eq!(validate_sdk_command_type(&intent, &ports), Ok(()));
    intent["data_type"] = json!("binary_command@v0.2");
    assert_eq!(
      validate_sdk_command_type(&intent, &ports),
      Err("command_datatype_mismatch")
    );
    intent.as_object_mut().unwrap().remove("data_type");
    intent["node"] = json!("eos/hardware/robot/missing");
    assert_eq!(
      validate_sdk_command_type(&intent, &ports),
      Err("command_port_not_declared")
    );
    assert_eq!(
      validate_sdk_command_type(&json!({"op":"stop"}), &ports),
      Ok(())
    );
  }
  #[test]
  fn execute_reads_dispatcher_outcome_without_a_reverse_link() {
    exercise_execute_receipt_route("eos/interface/ingress/command", "command");
    exercise_execute_receipt_route("eos/dispatcher/parts/control", "request");
  }

  fn exercise_execute_receipt_route(target: &'static str, input_port: &'static str) {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("worker.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let source = "ei/mission/command/execute";
    let dispatcher = "eos/dispatcher/parts/control";
    let worker = std::thread::spawn(move || {
      for _ in 0..4 {
        let (mut stream, _) = listener.accept().unwrap();
        let mut command = [0u8; 7];
        stream.read_exact(&mut command).unwrap();
        assert_eq!(&command, b"status\n");
        stream
          .write_all(br#"{"ok":true,"run_id":"run_1","state":"ready"}"#)
          .unwrap();
      }
      let (stream, _) = listener.accept().unwrap();
      let input: Value = serde_json::from_reader(&stream).unwrap();
      assert_eq!(input["source_node"], source);
      assert_eq!(input["node"], target);
      assert_eq!(input["port"], input_port);
      serde_json::to_writer(
        &stream,
        &json!({"ok":true,"outputs":[{
          "node":dispatcher,"receipt_port":"receipt","dispatcher_intent":input["payload"]
        }]}),
      )
      .unwrap();
    });
    let revision = "a".repeat(64);
    let mut state = State {
      child: Some(Command::new("sleep").arg("10").spawn().unwrap()),
      native: true,
      worker_socket: socket,
      run_id: "run_1".into(),
      revision: revision.clone(),
      native_inputs: vec![InputLink {
        source: source.into(),
        output: "command".into(),
        target: target.into(),
        input: input_port.into(),
        data_type: eos_builtin_nodes::contracts::COMMAND_TYPE.into(),
      }],
      native_outputs: BTreeMap::from([(
        (dispatcher.into(), "receipt".into()),
        RECEIPT_TYPE.into(),
      )]),
      sdk_dispatcher_grants: BTreeMap::from([(
        dispatcher.into(),
        DispatcherGrant {
          dispatcher: dispatcher.into(),
          receipt: "receipt".into(),
        },
      )]),
      ..State::default()
    };
    let registry = NodeTypeRegistry::builtin();
    let observe = json!({"schema_version":1,"core":"eos","op":"observe",
      "run_id":"run_1","revision":revision,"node":dispatcher});
    let read =
      |state: &mut State| lifecycle("observe", &observe, &registry, state, directory.path());
    assert_eq!(read(&mut state)["error"], "observer_not_declared");
    // No hardware grant. A submitted intent must produce an actual rejection.
    let command = json!({"schema_version":1,"core":"eos","op":"input",
    "run_id":"run_1","revision":revision,"node":target,"port":input_port,
    "source_node":source,"source_port":"command","payload":{
      "op":"command","event_id":"move-1","dispatcher":dispatcher,"part_port":"torso",
      "node":"eos/hardware/robot/torso","port":"command","payload":{"lift":0.1}
    }});
    for (field, value) in [("run_id", "run_2".to_owned()), ("revision", "b".repeat(64))] {
      let mut stale = command.clone();
      stale[field] = json!(value);
      assert_eq!(
        lifecycle("input", &stale, &registry, &mut state, directory.path())["error"],
        "stale_or_missing_run"
      );
    }
    let reply = lifecycle("input", &command, &registry, &mut state, directory.path());
    assert_eq!(reply["ok"], true, "{reply}");
    worker.join().unwrap();
    let observed = read(&mut state);
    state.child.as_mut().unwrap().kill().unwrap();
    state.child.as_mut().unwrap().wait().unwrap();
    assert_eq!(observed["outputs"], reply["outputs"]);
    assert_eq!(
      observed["outputs"],
      json!([{"node":dispatcher,"output":{"port":"receipt","payload":{
        "event_id":"move-1","dispatcher":dispatcher,"ok":false,"outcome":"rejected",
        "error":"command_port_not_declared"
      }}}])
    );
  }
  #[test]
  fn cached_sdk_stop_receipt_survives_source_loss_but_retains_generation_fence() {
    let directory = tempfile::tempdir().unwrap();
    let path = "eos/dispatcher/parts/control";
    let revision = "a".repeat(64);
    let output = json!({"node":path,"output":{"port":"receipt","payload":{"event_id":"stop-1","ok":true,"outcome":"stopped","dispatcher":"eos/dispatcher/parts/control","error":null}}});
    let mut state = State {
      run_id: "run_1".into(),
      revision: revision.clone(),
      native: true,
      cross_error: Some("service_unavailable".into()),
      sdk_receipts: BTreeMap::from([(path.into(), output.clone())]),
      ..State::default()
    };
    assert!(state.child.is_none());
    let mut request = json!({"schema_version":1,"core":"eos","op":"observe","run_id":"run_1","revision":revision,"node":path});
    let reply = lifecycle(
      "observe",
      &request,
      &NodeTypeRegistry::builtin(),
      &mut state,
      directory.path(),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["outputs"], json!([output]));
    request["run_id"] = json!("run_2");
    assert_eq!(
      lifecycle(
        "observe",
        &request,
        &NodeTypeRegistry::builtin(),
        &mut state,
        directory.path()
      )["error"],
      "stale_or_missing_run"
    );
    request["run_id"] = json!("run_1");
    request["revision"] = json!("b".repeat(64));
    assert_eq!(
      lifecycle(
        "observe",
        &request,
        &NodeTypeRegistry::builtin(),
        &mut state,
        directory.path()
      )["error"],
      "stale_or_missing_run"
    );
    request["revision"] = json!(revision);
    state.sdk_receipts.clear();
    state.sdk_step_receipts.clear();
    assert_eq!(
      lifecycle(
        "observe",
        &request,
        &NodeTypeRegistry::builtin(),
        &mut state,
        directory.path()
      )["error"],
      "stale_or_missing_run"
    );
  }
  #[test]
  fn debug_publication_uses_normal_worker_input_and_fences_admission() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("worker.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let worker = std::thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      let mut bytes = Vec::new();
      stream.read_to_end(&mut bytes).unwrap();
      let request: Value = serde_json::from_slice(&bytes).unwrap();
      assert_eq!(request["op"], "input");
      assert_eq!(request["source_node"], "debug/cli");
      assert_eq!(request["payload"]["event_id"], "debug-1");
      stream.write_all(br#"{"ok":true,"outputs":[]}"#).unwrap();
    });
    let mut state = State {
      child: Some(Command::new("sleep").arg("10").spawn().unwrap()),
      run_id: "run_1".into(),
      revision: "a".repeat(64),
      native: true,
      worker_socket: path,
      debug_inputs: BTreeMap::from([(
        ("eos/interface/test/debug".into(), "activation".into()),
        "button_activation@v0.2".into(),
      )]),
      ..State::default()
    };
    let request = json!({"schema_version":1,"core":"eos","op":"debug-pub","run_id":"run_1","revision":"a".repeat(64),"node":"eos/interface/test/debug","port":"activation","after_sequence":0,"payload":{"event_id":"debug-1","kind":"activate"}});
    let registry = NodeTypeRegistry::builtin();
    let mut wrong = request.clone();
    wrong["port"] = json!("command");
    assert_eq!(
      lifecycle("debug-pub", &wrong, &registry, &mut state, directory.path())["error"],
      "debug_input_not_admitted"
    );
    wrong = request.clone();
    wrong["payload"] = json!({"bad":true});
    assert_eq!(
      lifecycle("debug-pub", &wrong, &registry, &mut state, directory.path())["error"],
      "invalid_debug_payload"
    );
    wrong = request.clone();
    wrong["revision"] = json!("b".repeat(64));
    assert_eq!(
      lifecycle("debug-pub", &wrong, &registry, &mut state, directory.path())["error"],
      "stale_or_missing_run"
    );
    let reply = lifecycle(
      "debug-pub",
      &request,
      &registry,
      &mut state,
      directory.path(),
    );
    assert_eq!(reply["ok"], true, "{reply}");
    worker.join().unwrap();
    state.stopping = true;
    assert_eq!(
      lifecycle(
        "debug-pub",
        &request,
        &registry,
        &mut state,
        directory.path()
      )["error"],
      "pool_stopping"
    );
    state.child.as_mut().unwrap().kill().unwrap();
    state.child.as_mut().unwrap().wait().unwrap();
  }
}
