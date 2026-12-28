//! Linux owner child for one verified native node instance.
use std::{
  cell::Cell,
  collections::{BTreeMap, BTreeSet, VecDeque},
  error::Error,
  ffi::{c_void, CString},
  fs,
  io::{Read, Write},
  mem,
  os::fd::AsRawFd,
  os::unix::{
    fs::PermissionsExt,
    net::{UnixListener, UnixStream},
  },
  path::{Path, PathBuf},
  ptr,
  time::{Duration, Instant},
};
use serde_json::{json, Value};
use base64::Engine;
use island_foundation::port_rate::{Policy as RatePolicy, PortRates};
use eos_profile::{DataTypeDescriptor, NodeTypeRegistry};
use crate::pool_runtime::{OutputPools, ResourceRead, SnapshotStamp};
use crate::pool::{Cursor, SharedSample};
use crate::node_diagnostics::{FlushOnExit, NodeDiagnostics};
use std::sync::{
  mpsc, Arc,
  atomic::{AtomicBool, Ordering},
};

#[repr(C)]
struct Host {
  abi_version: u32,
  struct_size: u32,
  context: *mut c_void,
  emit: extern "C" fn(*mut c_void, *const u8, usize) -> i32,
  log: extern "C" fn(*mut c_void, u32, *const u8, usize),
}

fn wait_for_request_or_capture(
  listener: &UnixListener,
  until_capture: Option<Duration>,
) -> std::io::Result<()> {
  let timeout_ms = until_capture
    .map(|duration| {
      duration
        .as_millis()
        .saturating_add(u128::from(duration.subsec_nanos() % 1_000_000 != 0))
    })
    .unwrap_or(1_000)
    .min(i32::MAX as u128) as i32;
  let mut socket = libc::pollfd {
    fd: listener.as_raw_fd(),
    events: libc::POLLIN,
    revents: 0,
  };
  let result = unsafe { libc::poll(&mut socket, 1, timeout_ms) };
  if result < 0 {
    let error = std::io::Error::last_os_error();
    if error.kind() != std::io::ErrorKind::Interrupted {
      return Err(error);
    }
  }
  Ok(())
}
const MAX_WORKER_CLIENTS: usize = 16;
const MAX_WORKER_REQUEST_BYTES: usize = 1024 * 1024;
const WORKER_REQUEST_DEADLINE: Duration = Duration::from_secs(2);

struct WorkerClient {
  stream: UnixStream,
  bytes: Vec<u8>,
  deadline: Instant,
}

fn next_worker_request(clients: &mut Vec<WorkerClient>) -> Option<(UnixStream, Vec<u8>)> {
  let now = Instant::now();
  let mut index = 0;
  while index < clients.len() {
    let client = &mut clients[index];
    let mut chunk = [0; 64 * 1024];
    let mut complete = false;
    let keep = if now >= client.deadline {
      false
    } else {
      match client.stream.read(&mut chunk) {
        Ok(0) => {
          complete = true;
          false
        }
        Ok(count) if client.bytes.len() + count <= MAX_WORKER_REQUEST_BYTES => {
          client.bytes.extend_from_slice(&chunk[..count]);
          complete = matches!(client.bytes.as_slice(), b"status\n" | b"stop\n");
          !complete
        }
        Err(error) => matches!(
          error.kind(),
          std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
        ),
        _ => false,
      }
    };
    if keep {
      index += 1;
    } else {
      let client = clients.swap_remove(index);
      if complete {
        return Some((client.stream, client.bytes));
      }
    }
  }
  None
}

#[repr(C)]
struct HostV2 {
  abi_version: u32,
  struct_size: u32,
  context: *mut c_void,
  emit: extern "C" fn(*mut c_void, *const u8, usize) -> i32,
  log: extern "C" fn(*mut c_void, u32, *const u8, usize),
  stop_proof: extern "C" fn(*mut c_void, *const u8, usize) -> i32,
}

struct GraphEdge {
  source: String,
  output: String,
  target: String,
  input: String,
  interval: Option<Duration>,
  last_delivery: Option<Instant>,
}
impl GraphEdge {
  fn admit(&mut self, now: Instant) -> bool {
    if self
      .interval
      .zip(self.last_delivery)
      .is_some_and(|(interval, last)| now.saturating_duration_since(last) < interval)
    {
      return false;
    }
    self.last_delivery = self.interval.map(|_| now);
    true
  }
}
struct GraphNode {
  path: String,
  node: GraphImplementation,
  diagnostics: Option<NodeDiagnostics>,
  unhealthy: bool,
  callback_failed: bool,
}
impl GraphNode {
  fn record(&self, level: &str, event: &str, message: &str) {
    if let Some(log) = &self.diagnostics {
      log.record(level, event, message, None);
    }
  }

  fn observe_callback(&mut self, failed: bool) {
    if self.callback_failed == failed {
      return;
    }
    self.callback_failed = failed;
    if failed {
      self.record("warn", "node_callback_failed", "EOS node callback failed");
    } else {
      self.record(
        "info",
        "node_callback_recovered",
        "EOS node callback recovered",
      );
    }
  }
}
#[derive(Debug)]
struct InferenceFailure(String);
#[derive(Debug)]
struct ResourceFailure(String);
impl std::fmt::Display for ResourceFailure {
  fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    self.0.fmt(formatter)
  }
}
impl Error for ResourceFailure {}
impl std::fmt::Display for InferenceFailure {
  fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    self.0.fmt(formatter)
  }
}
impl Error for InferenceFailure {}
struct InferenceJob {
  id: u64,
  envelope: Value,
  resource: Option<ResourceRead>,
}
struct InferenceCompletion {
  id: u64,
  result: Result<Vec<Value>, String>,
  resource: Option<ResourceRead>,
}
struct InferenceWorker {
  sender: Option<mpsc::SyncSender<InferenceJob>>,
  receiver: mpsc::Receiver<InferenceCompletion>,
  thread: Option<std::thread::JoinHandle<()>>,
  stopped: Arc<AtomicBool>,
  inflight: Option<u64>,
  next_id: u64,
}
impl InferenceWorker {
  fn new(
    mut node: eos_builtin_nodes::inference::Node,
    mut provider: crate::providers::Client,
  ) -> Result<Self, String> {
    let (sender, jobs) = mpsc::sync_channel::<InferenceJob>(1);
    let (completed, receiver) = mpsc::sync_channel(1);
    let stopped = Arc::new(AtomicBool::new(false));
    let cancelled = stopped.clone();
    let thread = std::thread::Builder::new()
      .name("eos-inference".into())
      .stack_size(eos_profile::pool::inference_thread_stack_bytes())
      .spawn(move || {
        while let Ok(mut job) = jobs.recv() {
          if cancelled.load(Ordering::Acquire) {
            break;
          }
          let admitted = job
            .resource
            .as_ref()
            .map_or(Ok(()), ResourceRead::validate_input_freshness);
          let result = admitted.and_then(|()| {
            if job.envelope.get("port").is_none() {
              job.envelope["port"] = job.envelope["target_port"].clone();
            }
            let deadline = Instant::now() + Duration::from_secs(2);
            provider.set_deadline(deadline);
            let result = node.input(&job.envelope, &mut provider);
            if Instant::now() >= deadline {
              Err("inference_task_deadline".into())
            } else {
              result
            }
          });
          if cancelled.load(Ordering::Acquire) {
            break;
          }
          if completed
            .try_send(InferenceCompletion {
              id: job.id,
              result,
              resource: job.resource,
            })
            .is_err()
          {
            break;
          }
        }
        node.stop();
      })
      .map_err(|_| "inference_worker_unavailable")?;
    Ok(Self {
      sender: Some(sender),
      receiver,
      thread: Some(thread),
      stopped,
      inflight: None,
      next_id: 1,
    })
  }
  fn submit(&mut self, envelope: Value, resource: Option<ResourceRead>) -> Result<u64, String> {
    if self.stopped.load(Ordering::Acquire) {
      return Err("inference_stopped".into());
    }
    if self.inflight.is_some() {
      return Err("inference_busy".into());
    }
    let id = self.next_id;
    self.next_id = self
      .next_id
      .checked_add(1)
      .ok_or("inference_sequence_exhausted")?;
    self
      .sender
      .as_ref()
      .ok_or("inference_stopped")?
      .try_send(InferenceJob {
        id,
        envelope,
        resource,
      })
      .map_err(|_| "inference_worker_unavailable")?;
    self.inflight = Some(id);
    Ok(id)
  }
  fn poll(&mut self) -> Option<InferenceCompletion> {
    let completed = self.receiver.try_recv().ok()?;
    self.inflight = None;
    Some(completed)
  }
  fn health(&self) -> i32 {
    i32::from(
      !self.stopped.load(Ordering::Acquire)
        && self
          .thread
          .as_ref()
          .is_some_and(|thread| !thread.is_finished()),
    )
  }
  fn stop(&mut self) -> bool {
    self.stopped.store(true, Ordering::Release);
    self.sender.take();
    if self.inflight.is_none()
      || self
        .thread
        .as_ref()
        .is_some_and(|thread| thread.is_finished())
    {
      return self
        .thread
        .take()
        .is_none_or(|thread| thread.join().is_ok());
    }
    true
  }
}
impl Drop for InferenceWorker {
  fn drop(&mut self) {
    self.stopped.store(true, Ordering::Release);
    self.sender.take();
  }
}
#[path = "native_media.rs"]
mod native_media;
/// Serial SDK callbacks share the worker's existing validated delivery path.
/// The synchronous emitter collects one bounded callback batch, not graph FIFOs.
#[derive(Default)]
struct SdkOutputBatch {
  values: Vec<Value>,
  bytes: usize,
}
struct SdkNode {
  host: Option<eos_node_interface::Host>,
  runtime: eos_node_interface::Runtime,
  router: eos_node_interface::Router,
  outputs: Arc<std::sync::Mutex<SdkOutputBatch>>,
  active: Arc<AtomicBool>,
  deferred_inputs: BTreeSet<String>,
  poll_enabled: bool,
  poll_pending: bool,
}
impl SdkNode {
  #[cfg(test)]
  fn open(
    definition: &eos_node_interface::CompiledNode,
    settings: Value,
    path: &str,
    output_budget: usize,
  ) -> Result<Self, Box<dyn Error>> {
    Self::open_logged(definition, settings, path, output_budget, None)
  }

  fn open_logged(
    definition: &eos_node_interface::CompiledNode,
    settings: Value,
    path: &str,
    output_budget: usize,
    diagnostics: Option<NodeDiagnostics>,
  ) -> Result<Self, Box<dyn Error>> {
    if !definition.executable() {
      return Err("sdk_factory_unavailable".into());
    }
    if !definition.pool_requirements().is_empty() {
      return Err("sdk_pool_runtime_unavailable".into());
    }
    let router = eos_node_interface::Router::new(1);
    if output_budget == 0 {
      return Err("sdk_output_budget_missing".into());
    }
    let outputs = Arc::new(std::sync::Mutex::new(SdkOutputBatch::default()));
    let batch = outputs.clone();
    let active = Arc::new(AtomicBool::new(false));
    let emitting = active.clone();
    let owner_thread = std::thread::current().id();
    let runtime = eos_node_interface::Runtime::new(definition, router.clone(), path)?.with_emitter(
      Arc::new(move |source, payload| {
        if std::thread::current().id() != owner_thread || !emitting.load(Ordering::Acquire) {
          return Err(eos_node_interface::SdkError(
            "sdk_emission_requires_synchronous_callback".into(),
          ));
        }
        let port = source
          .rsplit('/')
          .next()
          .ok_or_else(|| eos_node_interface::SdkError("sdk_output_port_missing".into()))?;
        let value = json!({"port":port,"payload":payload});
        let bytes = serde_json::to_vec(&value)?.len();
        let mut batch = batch
          .lock()
          .map_err(|_| eos_node_interface::SdkError("sdk_output_batch_poisoned".into()))?;
        if batch.values.len() >= 64
          || batch
            .bytes
            .checked_add(bytes)
            .is_none_or(|sum| sum > output_budget)
        {
          return Err(eos_node_interface::SdkError(
            "sdk_callback_output_budget_exceeded".into(),
          ));
        }
        batch.bytes += bytes;
        batch.values.push(value);
        Ok(())
      }),
    );
    let runtime = if let Some(log) = diagnostics {
      runtime.with_logger(Arc::new(move |record| {
        log.record(
          record.level.as_str(),
          record.event,
          record.message,
          record.port,
        );
      }))
    } else {
      runtime
    };
    let runtime = if definition.dispatcher_receipt().is_some() {
      let batch = outputs.clone();
      let emitting = active.clone();
      runtime.with_dispatcher(Arc::new(move |request, receipt| {
        if std::thread::current().id() != owner_thread || !emitting.load(Ordering::Acquire) {
          return Err(eos_node_interface::SdkError(
            "sdk_dispatch_requires_synchronous_callback".into(),
          ));
        }
        let mut batch = batch
          .lock()
          .map_err(|_| eos_node_interface::SdkError("sdk_output_batch_poisoned".into()))?;
        if batch
          .values
          .iter()
          .any(|value| value.get("dispatcher_intent").is_some())
          || serde_json::to_vec(&request)?.len() > 32768
        {
          return Err(eos_node_interface::SdkError(
            "sdk_dispatch_batch_limit".into(),
          ));
        }
        batch
          .values
          .push(json!({"dispatcher_intent":request,"receipt_port":receipt}));
        Ok(())
      }))?
    } else {
      runtime
    };
    let host = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
      definition.instantiate(settings, runtime.clone())
    })) {
      Ok(result) => result?,
      Err(_) => {
        runtime.stop();
        router.stop();
        return Err("sdk_create_panicked".into());
      }
    };
    let mut node = Self {
      host: Some(host),
      runtime,
      router,
      outputs,
      active,
      deferred_inputs: definition.deferred_inputs().clone(),
      poll_enabled: definition.metadata()["capabilities"]
        .as_array()
        .is_some_and(|values| values.iter().any(|value| value == "eos_sdk_poll_v1")),
      poll_pending: false,
    };
    if let Err(error) = node.call(eos_node_interface::Host::start) {
      let _ = node.stop();
      return Err(error);
    }
    // NativeGraph constructs nodes before edges and pool admission. Until its
    // startup publication phase exists, rejecting avoids silent data loss.
    if !node.drain()?.is_empty() {
      let _ = node.stop();
      return Err("sdk_startup_output_unsupported".into());
    }
    node.poll_pending = node.poll_enabled;
    Ok(node)
  }
  fn call<T>(
    &mut self,
    action: impl FnOnce(&mut eos_node_interface::Host) -> eos_node_interface::Result<T>,
  ) -> Result<T, Box<dyn Error>> {
    self.active.store(true, Ordering::Release);
    let called = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
      action(self.host.as_mut().expect("live SDK host"))
    }));
    self.active.store(false, Ordering::Release);
    match called {
      Ok(Ok(value)) => Ok(value),
      other => {
        if let Ok(mut batch) = self.outputs.lock() {
          *batch = SdkOutputBatch::default();
        }
        match other {
          Ok(Err(error)) => Err(error.into()),
          Err(_) => {
            self.runtime.stop();
            Err("sdk_callback_panicked".into())
          }
          Ok(Ok(_)) => unreachable!(),
        }
      }
    }
  }
  fn drain(&self) -> Result<Vec<Value>, Box<dyn Error>> {
    let mut batch = self
      .outputs
      .lock()
      .map_err(|_| "sdk_output_batch_poisoned")?;
    batch.bytes = 0;
    Ok(std::mem::take(&mut batch.values))
  }
  fn input(&mut self, envelope: &Value) -> Result<Vec<Value>, Box<dyn Error>> {
    let port = envelope["target_port"]
      .as_str()
      .or_else(|| envelope["port"].as_str())
      .ok_or("sdk_input_port_missing")?;
    let payload = envelope.get("payload").ok_or("sdk_input_payload_missing")?;
    self.call(|host| host.input(port, payload.clone()))?;
    let outputs = self.drain()?;
    if self.deferred_inputs.contains(port) && !outputs.is_empty() {
      self.poll_pending = false;
      self.runtime.stop();
      return Err("sdk_deferred_input_output_unsupported".into());
    }
    self.poll_pending = self.poll_enabled;
    Ok(outputs)
  }
  fn poll(&mut self) -> Option<Result<Vec<Value>, Box<dyn Error>>> {
    if !self.poll_pending {
      return None;
    }
    Some((|| {
      self.poll_pending = false;
      let pending = self.call(eos_node_interface::Host::poll)?;
      let outputs = self.drain()?;
      // Poll completions travel through the local publication lane. Unlike a
      // command's owner request, this lane cannot return Dispatcher intents for
      // admission by the EOS owner.
      if outputs
        .iter()
        .any(|output| output.get("dispatcher_intent").is_some())
      {
        self.runtime.stop();
        return Err("sdk_poll_dispatch_unsupported".into());
      }
      self.poll_pending = pending;
      Ok(outputs)
    })())
  }
  fn stop(&mut self) -> bool {
    // Fence publishers even when cleanup fails; later Stop retries the hook.
    self.runtime.stop();
    self.poll_pending = false;
    let proven = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
      self.host.as_mut().expect("live SDK host").stop()
    }))
    .is_ok_and(|result| result.is_ok());
    self.router.stop();
    proven
  }
}
impl Drop for SdkNode {
  fn drop(&mut self) {
    if !self.stop() {
      // Cleanup did not prove resource release. Retain the instance (including
      // its Runtime/router references) until the supervising worker exits.
      // Dropping it here could release memory still held by live work.
      if let Some(host) = self.host.take() {
        std::mem::forget(host);
      }
    }
  }
}
struct SnapshotExport {
  settings: Value,
  published: Option<SnapshotStamp>,
}

enum GraphImplementation {
  Sdk(Box<SdkNode>),
  Media(native_media::Lane),
  Native(NativeNode),
  PoolExport {
    stopped: bool,
    snapshot: Option<SnapshotExport>,
    output_port: &'static str,
  },
  PoolIngest {
    stopped: bool,
  },
  Inference {
    worker: InferenceWorker,
  },
}
impl GraphImplementation {
  fn input(&mut self, envelope: &Value) -> Result<Vec<Value>, Box<dyn Error>> {
    match self {
      Self::Native(node) => node.input(envelope),
      Self::Sdk(node) => node.input(envelope),
      Self::Media(_) => Err("media_requires_scheduling".into()),
      Self::PoolIngest { stopped } => {
        if *stopped {
          return Err("pool_ingest_stopped".into());
        }
        if envelope["target_port"]
          .as_str()
          .or_else(|| envelope["port"].as_str())
          != Some("data")
          || envelope.get("payload").is_none()
        {
          return Err("pool_ingest_input_invalid".into());
        }
        Ok(vec![json!({"port":"data","payload":envelope["payload"]})])
      }
      Self::PoolExport {
        stopped,
        output_port,
        ..
      } => {
        if *stopped {
          return Err("pool_export_stopped".into());
        }
        if envelope["combined_snapshot"].is_object() {
          Ok(vec![
            json!({"port":"snapshot","payload":envelope["combined_snapshot"]}),
          ])
        } else {
          let mut outputs = eos_builtin_nodes::pool::export_outputs(envelope);
          for output in &mut outputs {
            output["port"] = json!(output_port);
          }
          Ok(outputs)
        }
      }
      Self::Inference { .. } => Err("inference_requires_scheduling".into()),
    }
  }
  fn health(&self) -> i32 {
    match self {
      Self::Native(node) => node.health(),
      Self::Sdk(node) => i32::from(
        node
          .host
          .as_ref()
          .is_some_and(eos_node_interface::Host::ready),
      ),
      Self::Media(node) => node.health(),
      Self::PoolExport { stopped, .. } | Self::PoolIngest { stopped } => i32::from(!*stopped),
      Self::Inference { worker } => worker.health(),
    }
  }
  fn stop(&mut self) -> bool {
    match self {
      Self::Native(node) => node.stop(),
      Self::Sdk(node) => node.stop(),
      Self::Media(node) => node.stop(),
      Self::PoolExport { stopped, .. } | Self::PoolIngest { stopped } => {
        *stopped = true;
        true
      }
      Self::Inference { worker } => worker.stop(),
    }
  }
  #[cfg(test)]
  fn stopped(&self) -> bool {
    match self {
      Self::Native(node) => node.stopped,
      Self::Sdk(node) => !node
        .host
        .as_ref()
        .is_some_and(eos_node_interface::Host::ready),
      Self::Media(node) => node.health() == 0,
      Self::PoolExport { stopped, .. } | Self::PoolIngest { stopped } => *stopped,
      Self::Inference { worker } => worker.stopped.load(Ordering::Acquire),
    }
  }
  fn is_actuator(&self) -> bool {
    matches!(self, Self::Native(node) if !node.api_v2.is_null() && node.actuator.is_some())
  }
}
impl eos_builtin_nodes::inference::Provider for crate::providers::Client {
  fn call(&mut self, capability: &str, request: &Value) -> Result<Value, String> {
    crate::providers::Client::call(self, capability, request)
  }
}
struct NativeGraph {
  rates: PortRates,
  nodes: Vec<GraphNode>,
  indices: BTreeMap<String, usize>,
  edges: Vec<GraphEdge>,
  output_types: BTreeMap<(String, String), String>,
  output_limits: BTreeMap<(String, String), u64>,
  frame_encodings: BTreeMap<String, &'static str>,
  delivery_budget: usize,
  registry: NodeTypeRegistry,
  pools: OutputPools,
  resource_cursors: BTreeMap<(String, String), crate::pool::Cursor>,
  sequence: u64,
  sources: Vec<SourceClock>,
  capture_failed: bool,
  failed_sources: BTreeSet<String>,
  inference_failed: BTreeSet<String>,
  direct_submission: Option<(usize, u64)>,
  direct_jobs: BTreeSet<(usize, u64)>,
  direct_completions: BTreeMap<(usize, u64), Value>,
  event_drain: OrderedEvents,
}

/// Applied event outputs are collected independently of the latest-sample
/// pools and the synchronous response to an input. Retain a publication until
/// the owner acknowledges delivery, so an interrupted drain request can retry
/// the same ordered prefix.
#[derive(Default)]
struct OrderedEvents {
  selected: BTreeSet<(String, String)>,
  publications: VecDeque<(u64, usize, Value)>,
  sequence: u64,
  acknowledged: u64,
  offered: u64,
  closed: bool,
}

impl OrderedEvents {
  fn configured(
    config: &Value,
    output_types: &BTreeMap<(String, String), String>,
  ) -> Result<Self, Box<dyn Error>> {
    let mut events = Self::default();
    if let Some(selected) = config.get("event_outputs") {
      for output in selected.as_array().ok_or("invalid event outputs")? {
        let key = (
          output["node"]
            .as_str()
            .ok_or("event output node missing")?
            .to_owned(),
          output["port"]
            .as_str()
            .ok_or("event output port missing")?
            .to_owned(),
        );
        if !output_types.contains_key(&key) || !events.selected.insert(key) {
          return Err("invalid event output declaration".into());
        }
      }
    }
    Ok(events)
  }

  fn publish(&mut self, source: &str, port: &str, payload: &Value) -> Result<(), Box<dyn Error>> {
    if self.closed || !self.selected.contains(&(source.into(), port.into())) {
      return Ok(());
    }
    let sequence = self
      .sequence
      .checked_add(1)
      .ok_or("event sequence exhausted")?;
    let value = json!({"node":source,"sequence":sequence,"output":{"port":port,"payload":payload}});
    let bytes = serde_json::to_vec(&value)?.len();
    self.publications.push_back((sequence, bytes, value));
    self.sequence = sequence;
    Ok(())
  }

  fn drain(
    &mut self,
    after: u64,
    run_id: &str,
    revision: &str,
    reply_limit: usize,
  ) -> Result<Value, Box<dyn Error>> {
    if self.closed {
      return Err("event drain stopped".into());
    }
    if after < self.acknowledged || after > self.offered {
      return Err("invalid event acknowledgment".into());
    }
    self.acknowledged = after;
    while self
      .publications
      .front()
      .is_some_and(|(sequence, _, _)| *sequence <= after)
    {
      self.publications.pop_front();
    }
    let mut reply = json!({"ok":true,"run_id":run_id,"revision":revision,"outputs":[]});
    let mut bytes = json_size_with_limit(&reply, reply_limit)?;
    let outputs = reply["outputs"].as_array_mut().expect("event output list");
    for (sequence, event_bytes, event) in &self.publications {
      let added = event_bytes
        .checked_add(usize::from(!outputs.is_empty()))
        .ok_or("event reply size overflow")?;
      if bytes
        .checked_add(added)
        .is_none_or(|total| total > reply_limit)
      {
        if outputs.is_empty() {
          return Err("event exceeds native reply budget".into());
        }
        break;
      }
      bytes += added;
      outputs.push(event.clone());
      self.offered = self.offered.max(*sequence);
    }
    Ok(reply)
  }

  fn stop(&mut self) {
    self.closed = true;
    self.publications.clear();
  }
}
struct SourceClock {
  node: String,
  interval: Duration,
  next: Instant,
  retry_delay: Duration,
}
impl SourceClock {
  fn observation_result(&mut self, now: Instant, failed: bool) {
    if failed {
      self.retry_delay = (2 * self.retry_delay)
        .max(Duration::from_millis(100))
        .min(Duration::from_secs(2));
      self.next = self.next.max(now + self.retry_delay);
    } else {
      self.retry_delay = Duration::ZERO;
    }
  }
}
const MAX_GRAPH_DELIVERY_BYTES: usize = 24 * 1024 * 1024;
const MAX_VISION_SUBSCRIBERS: usize = 4;
const VISION_WRITE_BUDGET: usize = 1024 * 1024;
const VISION_PACKET_DEADLINE: Duration = Duration::from_secs(2);
fn vision_frame_limit(admitted_payload_bytes: usize) -> usize {
  // Base64 uses four encoded bytes per three frame bytes. Wire lengths use u32.
  (admitted_payload_bytes / 4)
    .saturating_mul(3)
    .min(u32::MAX as usize)
}

struct VisionSubscriber {
  stream: UnixStream,
  source: String,
  port: String,
  sequence: u64,
  cursor: Option<Cursor>,
  pending: Vec<u8>,
  written: usize,
  pending_since: Instant,
}

#[cfg(test)]
fn vision_packet(
  sample: &Value,
  run_id: &str,
  revision: &str,
  source: &str,
  admitted_payload_bytes: usize,
) -> Option<Vec<u8>> {
  vision_packet_from_json(
    &sample["output"]["payload"],
    sample["sequence"].as_u64()?,
    run_id,
    revision,
    source,
    admitted_payload_bytes,
  )
}

fn vision_packet_from_json(
  frame: &Value,
  sequence: u64,
  run_id: &str,
  revision: &str,
  source: &str,
  admitted_payload_bytes: usize,
) -> Option<Vec<u8>> {
  let encoded = frame["data"].as_str()?;
  if encoded.len() > admitted_payload_bytes {
    return None;
  }
  let bytes = base64::engine::general_purpose::STANDARD
    .decode(encoded)
    .ok()?;
  eos_builtin_nodes::hardware::camera_frame::validate_frame_bytes(frame, &bytes).ok()?;
  vision_packet_from_bytes(
    frame,
    sequence,
    run_id,
    revision,
    source,
    &bytes,
    admitted_payload_bytes,
  )
}

fn vision_packet_from_bytes(
  frame: &Value,
  sequence: u64,
  run_id: &str,
  revision: &str,
  source: &str,
  bytes: &[u8],
  admitted_payload_bytes: usize,
) -> Option<Vec<u8>> {
  if bytes.len() > vision_frame_limit(admitted_payload_bytes) {
    return None;
  }
  let header = serde_json::to_vec(&json!({"run_id":run_id,"revision":revision,
    "source_path":source,"output_sequence":sequence,"sample":frame["sample"],
    "width_px":frame["width_px"],"height_px":frame["height_px"],"encoding":frame["encoding"]}))
  .ok()?;
  if header.len() > 4096 {
    return None;
  }
  let packet_len = 8usize.checked_add(header.len())?.checked_add(bytes.len())?;
  let mut packet = Vec::with_capacity(packet_len);
  packet.extend_from_slice(&(header.len() as u32).to_be_bytes());
  packet.extend_from_slice(&header);
  packet.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
  packet.extend_from_slice(bytes);
  Some(packet)
}

fn publish_vision(
  subscribers: &mut Vec<VisionSubscriber>,
  graph: &mut NativeGraph,
  run_id: &str,
  revision: &str,
) {
  subscribers.retain_mut(|subscriber| {
    if graph.failed_sources.contains(&subscriber.source) {
      return false;
    }
    if subscriber.pending.is_empty() || subscriber.written == 0 {
      let next = graph.next_vision_packet(subscriber, run_id, revision);
      match next {
        Ok(Some((sequence, packet))) => {
          subscriber.sequence = sequence;
          subscriber.pending = packet;
          subscriber.written = 0;
          subscriber.pending_since = Instant::now();
        }
        Ok(None) => {}
        Err(_) => return false,
      }
    }
    if !subscriber.pending.is_empty() {
      if subscriber.pending_since.elapsed() >= VISION_PACKET_DEADLINE {
        return false;
      }
      let end = (subscriber.written + VISION_WRITE_BUDGET).min(subscriber.pending.len());
      while subscriber.written < end {
        match subscriber
          .stream
          .write(&subscriber.pending[subscriber.written..end])
        {
          Ok(0) => return false,
          Ok(count) => subscriber.written += count,
          Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
          Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
          Err(_) => return false,
        }
      }
      if subscriber.written == subscriber.pending.len() {
        subscriber.pending.clear();
        subscriber.written = 0;
      }
    }
    true
  });
}

#[cfg(test)]
fn account_delivery_bytes(total: &mut usize, bytes: usize) -> Result<(), &'static str> {
  account_bounded_delivery_bytes(total, bytes, MAX_GRAPH_DELIVERY_BYTES)
}
fn account_bounded_delivery_bytes(
  total: &mut usize,
  bytes: usize,
  limit: usize,
) -> Result<(), &'static str> {
  *total = total
    .checked_add(bytes)
    .filter(|sum| *sum <= limit)
    .ok_or("native graph delivery bytes exceeded")?;
  Ok(())
}
impl NativeGraph {
  fn open(config: &Value) -> Result<Self, Box<dyn Error>> {
    let definitions = config["nodes"]
      .as_array()
      .ok_or("native graph requires nodes")?;
    if definitions.is_empty() || definitions.len() > 64 {
      return Err("native graph node count out of bounds".into());
    }
    let mut nodes: Vec<GraphNode> = Vec::new();
    let mut indices = BTreeMap::new();
    for (index, definition) in definitions.iter().enumerate() {
      let path = definition["path"]
        .as_str()
        .ok_or("native node path missing")?;
      let builtin = definition["builtin"] == "sdk"
        || definition["builtin"] == "inference"
        || definition["builtin"] == "pool_export"
        || definition["builtin"] == "pool_ingest";
      if (!builtin && definition["library"].as_str().is_none_or(str::is_empty))
        || indices.insert(path.to_owned(), index).is_some()
      {
        return Err("duplicate path or missing library".into());
      }
    }
    let mut registry = NodeTypeRegistry::builtin();
    for descriptor in config["data_types"]
      .as_array()
      .ok_or("native graph requires data types")?
    {
      let descriptor: DataTypeDescriptor = serde_json::from_value(descriptor.clone())?;
      registry.register_data_type(descriptor)?;
    }
    let mut output_types = BTreeMap::new();
    let mut output_limits = BTreeMap::new();
    for output in config["output_types"]
      .as_array()
      .ok_or("native graph requires output types")?
    {
      let node = output["node"].as_str().ok_or("output node missing")?;
      let port = output["port"].as_str().ok_or("output port missing")?;
      let data_type = output["data_type"]
        .as_str()
        .ok_or("output data type missing")?;
      let limit = output["max_sample_bytes"].as_u64().unwrap_or_else(|| {
        registry
          .data_type(data_type)
          .map_or(0, |descriptor| descriptor.max_payload_bytes)
      });
      if limit == 0 || usize::try_from(limit).is_err() || limit > isize::MAX as u64 {
        return Err("invalid output payload bound".into());
      }
      output_limits.insert((node.to_owned(), port.to_owned()), limit);
      let external = config["external_sources"]
        .as_array()
        .is_some_and(|sources| {
          sources
            .iter()
            .any(|source| source["node"] == node && source["port"] == port)
        });
      if (!indices.contains_key(node) && !external)
        || port.is_empty()
        || port == "command_result"
        || registry.data_type(data_type).is_none()
        || output_types
          .insert((node.to_owned(), port.to_owned()), data_type.to_owned())
          .is_some()
      {
        return Err("invalid native graph output declaration".into());
      }
    }
    let event_drain = OrderedEvents::configured(config, &output_types)?;
    let mut frame_encodings = BTreeMap::new();
    for definition in definitions {
      let path = definition["path"]
        .as_str()
        .ok_or("native node path missing")?;
      let node_config = json!({"run_id":config["run_id"],"revision":config["revision"],"eos_instance":config["eos_instance"],"instance":definition});
      if let Some(encoding) = definition
        .pointer("/node/settings/frame_encoding")
        .filter(|_| {
          output_types
            .get(&(path.to_owned(), "frame".to_owned()))
            .is_some_and(|id| id == "image_frame@v0.2")
        })
      {
        let encoding = match encoding.as_str() {
          Some("jpeg") => "jpeg",
          Some("rgb8") => "rgb8",
          _ => return Err("invalid camera frame_encoding setting".into()),
        };
        frame_encodings.insert(path.to_owned(), encoding);
      }
      let diagnostics = NodeDiagnostics::from_config(&node_config);
      let opened = if definition["builtin"] == "sdk" {
        (|| -> Result<GraphImplementation, Box<dyn Error>> {
          let type_id = definition["node"]["node_type"]
            .as_str()
            .ok_or("sdk_node_type_missing")?;
          let compiled = eos_builtin_nodes::declarations::registry()
            .get(type_id)
            .ok_or("sdk_node_type_unknown")?;
          SdkNode::open_logged(
            compiled,
            definition["node"]["settings"].clone(),
            path,
            definition["max_output_bytes"]
              .as_u64()
              .and_then(|bytes| usize::try_from(bytes).ok())
              .unwrap_or(MAX_GRAPH_DELIVERY_BYTES),
            diagnostics.clone(),
          )
          .map(Box::new)
          .map(GraphImplementation::Sdk)
        })()
      } else if definition["builtin"] == "pool_ingest" {
        Ok(GraphImplementation::PoolIngest { stopped: false })
      } else if definition["builtin"] == "pool_export" {
        Ok(GraphImplementation::PoolExport {
          stopped: false,
          output_port: if definition["node"]["node_type"] == "eos.pool.vision.image_snapshot@v0.2" {
            "frame"
          } else {
            "data"
          },
          snapshot: (definition["node"]["node_type"] == "eos.pool.status.status_snapshot@v0.2")
            .then(|| SnapshotExport {
              settings: definition["node"]["settings"].clone(),
              published: None,
            }),
        })
      } else if definition["builtin"] == "inference" {
        (|| -> Result<GraphImplementation, Box<dyn Error>> {
          let type_id = definition["node"]["node_type"]
            .as_str()
            .ok_or("inference node type missing")?;
          let node = eos_builtin_nodes::inference::Node::new(
            type_id,
            &definition["node"]["settings"],
            path,
            config["run_id"].as_str().ok_or("run missing")?,
            config["revision"].as_str().ok_or("revision missing")?,
          )?;
          let provider = serde_json::from_value(definition["provider"].clone())?;
          let capability = eos_builtin_nodes::inference::definition(type_id)
            .ok_or("inference type unknown")?
            .capability;
          let provider = crate::providers::Client::new(provider, capability, node.timeout_ms())?;
          Ok(GraphImplementation::Inference {
            worker: InferenceWorker::new(node, provider)?,
          })
        })()
      } else {
        let library = definition["library"]
          .as_str()
          .ok_or("native node library missing")?;
        if probe(Path::new(library))? == "isos_node_v3" {
          if definition["node"]["inputs"]
            .as_object()
            .is_some_and(|inputs| !inputs.is_empty())
            || !definition["node"]["movement"].is_null()
          {
            return Err("native_media_requires_observation_resources".into());
          }
          native_media::Lane::open(
            PathBuf::from(library),
            serde_json::to_vec(&node_config)?,
            definition["max_output_bytes"]
              .as_u64()
              .and_then(|n| usize::try_from(n).ok())
              .unwrap_or(MAX_GRAPH_DELIVERY_BYTES),
          )
          .map(GraphImplementation::Media)
          .map_err(Into::into)
        } else {
          NativeNode::open(Path::new(library), &serde_json::to_vec(&node_config)?)
            .map(GraphImplementation::Native)
        }
      };
      let node = match opened {
        Ok(node) => node,
        Err(error) => {
          if let Some(log) = &diagnostics {
            log.record(
              "error",
              "node_start_failed",
              "EOS node could not start",
              None,
            );
          }
          for previous in nodes.iter_mut().rev() {
            let _ = previous.node.stop();
          }
          return Err(error);
        }
      };
      if let Some(log) = &diagnostics {
        log.record("info", "node_started", "EOS node started", None);
      }
      nodes.push(GraphNode {
        path: path.into(),
        node,
        diagnostics,
        unhealthy: false,
        callback_failed: false,
      });
    }
    let parsed_edges = (|| -> Result<Vec<GraphEdge>, Box<dyn Error>> {
      let mut edges = Vec::new();
      for edge in config["edges"]
        .as_array()
        .ok_or("native graph requires edges")?
      {
        let source = edge["source"].as_str().ok_or("edge source missing")?;
        let output = edge["output"].as_str().ok_or("edge output missing")?;
        let target = edge["target"].as_str().ok_or("edge target missing")?;
        let input = edge["input"].as_str().ok_or("edge input missing")?;
        if (!indices.contains_key(source)
          && !output_types.contains_key(&(source.into(), output.into())))
          || !indices.contains_key(target)
          || output.is_empty()
          || output == "command_result"
          || input.is_empty()
        {
          return Err("invalid native graph edge".into());
        }
        if matches!(nodes[indices[target]].node, GraphImplementation::Media(_)) {
          return Err("media_input_requires_pool_resource".into());
        }
        if indices
          .get(source)
          .is_some_and(|index| matches!(nodes[*index].node, GraphImplementation::Media(_)))
          && !matches!(
            nodes[indices[target]].node,
            GraphImplementation::PoolIngest { .. }
          )
        {
          return Err("media_output_requires_pool_writer".into());
        }
        edges.push(GraphEdge {
          interval: None,
          last_delivery: None,
          source: source.into(),
          output: output.into(),
          target: target.into(),
          input: input.into(),
        });
      }
      Ok(edges)
    })();
    let mut edges = match parsed_edges {
      Ok(edges) => edges,
      Err(error) => {
        for previous in nodes.iter_mut().rev() {
          let _ = previous.node.stop();
        }
        return Err(error);
      }
    };
    for node in &nodes {
      if !matches!(node.node, GraphImplementation::PoolIngest { .. }) {
        continue;
      }
      let incoming: Vec<_> = edges
        .iter()
        .filter(|edge| edge.target == node.path)
        .collect();
      if incoming.len() != 1
        || incoming[0].input != "data"
        || output_types.get(&(node.path.clone(), "data".into()))
          != output_types.get(&(incoming[0].source.clone(), incoming[0].output.clone()))
      {
        return Err("pool_ingest_route_invalid".into());
      }
      let mut seen = BTreeSet::new();
      let mut current = node.path.as_str();
      loop {
        if !seen.insert(current) {
          return Err("pool_ingest_cycle".into());
        }
        let Some(index) = indices.get(current) else {
          break;
        };
        if !matches!(nodes[*index].node, GraphImplementation::PoolIngest { .. }) {
          break;
        }
        current = edges
          .iter()
          .find(|edge| edge.target == current)
          .ok_or("pool_ingest_source_missing")?
          .source
          .as_str();
      }
    }
    // Resource bindings are host scheduling dependencies, not graph subscriptions.
    // Each delivery is reacquired from the broker under the consumer's grant.
    for definition in definitions {
      if let Some(resources) = definition["node"]["resources"].as_object() {
        for (name, binding) in resources {
          let pool_id = binding["pool"].as_str().ok_or("resource pool missing")?;
          let pool = &config["pools"][pool_id];
          let source = pool["source_node"]
            .as_str()
            .ok_or("resource source missing")?;
          let output = pool["source_port"]
            .as_str()
            .ok_or("resource port missing")?;
          if !indices.contains_key(source)
            && !output_types.contains_key(&(source.into(), output.into()))
          {
            return Err("resource source not in native worker".into());
          }
          edges.push(GraphEdge {
            source: source.into(),
            output: output.into(),
            target: definition["path"]
              .as_str()
              .ok_or("resource target missing")?
              .into(),
            input: name.clone(),
            interval: binding["max_rate_hz"]
              .as_f64()
              .map(|hz| Duration::from_secs_f64(1.0 / hz)),
            last_delivery: None,
          });
        }
      }
    }
    let now = Instant::now();
    let mut sources = Vec::new();
    for (definition, node) in definitions.iter().zip(&nodes) {
      let frequency = if let Some(rate) = definition.get("periodic_observation_hz") {
        if !matches!(&node.node, GraphImplementation::Native(native) if !native.api_v2.is_null()) {
          return Err("periodic observation requires a native v2 node".into());
        }
        rate
      } else if let Some(rate) = definition.pointer("/node/adapter/settings/frequency_hz") {
        if edges.iter().any(|edge| edge.target == node.path) {
          return Err("frequency_hz is only valid on a source node".into());
        }
        rate
      } else {
        continue;
      };
      let hz = frequency
        .as_f64()
        .ok_or("source frequency_hz must be numeric")?;
      if !hz.is_finite() || hz <= 0.0 || hz > 1000.0 {
        return Err("source frequency_hz out of bounds".into());
      }
      let interval = Duration::try_from_secs_f64(1.0 / hz)
        .ok()
        .filter(|interval| now.checked_add(*interval).is_some())
        .ok_or("source frequency_hz out of bounds")?;
      sources.push(SourceClock {
        node: node.path.clone(),
        interval,
        next: now,
        retry_delay: Duration::ZERO,
      });
    }
    let pool_outputs = output_types
      .iter()
      .map(|((node, port), type_id)| {
        let max = output_limits[&(node.clone(), port.clone())] as usize;
        (node.clone(), port.clone(), type_id.clone(), max)
      })
      .collect::<Vec<_>>();
    let pools = OutputPools::configured(
      config["run_id"].as_str().ok_or("run missing")?,
      config["revision"].as_str().ok_or("revision missing")?,
      &pool_outputs,
      config,
    )?;
    let reply_limit = usize::try_from(eos_profile::pool::owner_reply_plan(&output_limits)?.0)
      .map_err(|_| "native reply bound exceeds platform range")?;
    let delivery_budget = config["pool_budget_bytes"]
      .as_u64()
      .and_then(|bytes| usize::try_from(bytes).ok())
      .unwrap_or(reply_limit)
      .min(reply_limit);
    let mut rates = PortRates::new(RatePolicy::from_env()?, Instant::now());
    for (node, port) in output_types.keys() {
      rates.register(node, "output", port);
    }
    for definition in definitions {
      if let (Some(path), Some(node_type)) = (
        definition["path"].as_str(),
        definition["node"]["node_type"]
          .as_str()
          .and_then(|id| registry.get(id)),
      ) {
        for port in &node_type.inputs {
          rates.register(path, "input", &port.name);
        }
      }
    }
    for edge in &edges {
      rates.register(&edge.target, "input", &edge.input);
    }
    for source in config["vision_sources"].as_array().into_iter().flatten() {
      if let Some(transfer) = source["transfer"].as_str() {
        rates.register(transfer, "input", "frame");
        rates.register(transfer, "output", "frame");
      }
    }
    Ok(Self {
      rates,
      nodes,
      indices,
      edges,
      output_types,
      output_limits,
      frame_encodings,
      delivery_budget,
      registry,
      pools,
      resource_cursors: BTreeMap::new(),
      sequence: 0,
      sources,
      capture_failed: false,
      failed_sources: BTreeSet::new(),
      inference_failed: BTreeSet::new(),
      direct_submission: None,
      direct_jobs: BTreeSet::new(),
      direct_completions: BTreeMap::new(),
      event_drain,
    })
  }
  fn validate_frame_encoding_setting(
    &self,
    node: &str,
    port: &str,
    payload: &Value,
  ) -> Result<(), &'static str> {
    if port == "frame"
      && self
        .frame_encodings
        .get(node)
        .is_some_and(|encoding| payload["encoding"] != *encoding)
    {
      return Err("camera frame encoding does not match frame_encoding setting");
    }
    Ok(())
  }

  fn log_rates(&mut self, run_id: &str, revision: &str, instance: &str) {
    self.rates.flush(Instant::now(), |sample| {
      let Some(log) = NodeDiagnostics::new(sample.node, run_id, revision, instance) else {
        return;
      };
      log.record_fields("info", "port_rate_sample", "Measured port rate", json!({
        "port": sample.port, "direction": sample.direction, "rate_hz": sample.rate_hz,
        "count": sample.count, "window_seconds": sample.window_seconds, "stability": sample.stability,
        "log_kind": "measurement",
      }));
    });
  }

  fn is_media_source(&self, source: &str, seen: &mut BTreeSet<String>) -> bool {
    if !seen.insert(source.into()) || seen.len() > 64 {
      return false;
    }
    let Some(&index) = self.indices.get(source) else {
      return false;
    };
    match self.nodes[index].node {
      GraphImplementation::Media(_) => true,
      GraphImplementation::PoolIngest { .. } | GraphImplementation::PoolExport { .. } => self
        .edges
        .iter()
        .filter(|edge| edge.target == source)
        .any(|edge| self.is_media_source(&edge.source, seen)),
      _ => false,
    }
  }
  fn inspect_nodes(&mut self) {
    for node in &mut self.nodes {
      // Native v1/v2 health invokes package code on the actor. Observe its
      // most recent status probe here without adding callback work to the tick.
      let status = match &node.node {
        GraphImplementation::Native(native) => native.last_health.get(),
        implementation => implementation.health(),
      };
      let unhealthy = status != 1
        || node.callback_failed
        || self.failed_sources.contains(&node.path)
        || self.inference_failed.contains(&node.path);
      if unhealthy == node.unhealthy {
        continue;
      }
      node.unhealthy = unhealthy;
      if unhealthy {
        node.record("warn", "node_health_degraded", "EOS node health degraded");
      } else {
        node.record("info", "node_health_recovered", "EOS node health recovered");
      }
    }
  }

  fn poll_media(&mut self, run_id: &str, revision: &str) {
    for index in 0..self.nodes.len() {
      let completion = match &mut self.nodes[index].node {
        GraphImplementation::Media(lane) => lane.poll(),
        _ => None,
      };
      let Some(completion) = completion else {
        continue;
      };
      let source = self.nodes[index].path.clone();
      let result = completion
        .resource
        .as_ref()
        .map_or(Ok(()), ResourceRead::validate_input_freshness)
        .and(completion.result);
      self.nodes[index].observe_callback(result.is_err());
      if let Some(clock) = self.sources.iter_mut().find(|clock| clock.node == source) {
        clock.observation_result(Instant::now(), result.is_err());
      }
      match result {
        Ok(packets) => {
          self.inference_failed.remove(&source);
          for (packet, received) in packets {
            if self
              .publish_media(&source, packet, received, run_id, revision)
              .is_err()
            {
              self.invalidate_source(&source);
            }
          }
        }
        Err(_) => {
          self.inference_failed.insert(source.clone());
          self.invalidate_source(&source);
        }
      }
    }
    // Consumers pull the newest available generation only when their exclusive lane is idle.
    // No pending frame queue is kept for a busy consumer.
    for edge_index in 0..self.edges.len() {
      let (source, output, target, input) = {
        let edge = &self.edges[edge_index];
        (
          edge.source.clone(),
          edge.output.clone(),
          edge.target.clone(),
          edge.input.clone(),
        )
      };
      let Some(&target_index) = self.indices.get(&target) else {
        continue;
      };
      let media = matches!(self.nodes[target_index].node, GraphImplementation::Media(_));
      let export = matches!(
        self.nodes[target_index].node,
        GraphImplementation::PoolExport { .. }
      );
      if !media && !self.is_media_source(&source, &mut BTreeSet::new()) {
        continue;
      }
      if self.edges[edge_index]
        .interval
        .zip(self.edges[edge_index].last_delivery)
        .is_some_and(|(interval, last)| Instant::now().saturating_duration_since(last) < interval)
      {
        continue;
      }
      if matches!(&self.nodes[target_index].node,GraphImplementation::Inference{worker} if worker.inflight.is_some())
      {
        continue;
      }
      if matches!(&self.nodes[target_index].node,GraphImplementation::Media(lane) if lane.busy) {
        continue;
      }
      if self.pools.binding(&target, &input).is_none() {
        continue;
      }
      let previous = self
        .resource_cursors
        .get(&(target.clone(), input.clone()))
        .cloned();
      let read =
        match self
          .pools
          .acquire_media_binding(&target, &input, previous.clone(), run_id, !export)
        {
          Ok(read) => read,
          Err(error) => {
            if [
              "Stale",
              "ProducerUnavailable",
              "InvalidSample",
              "SourceChanged",
              "FreshnessUnknown",
              "NodeDisabled",
              "Stopped",
            ]
            .iter()
            .any(|reason| error.contains(reason))
            {
              self.invalidate_source(&target);
            }
            continue;
          }
        };
      let Ok(Some(view)) = read.media_view() else {
        continue;
      };
      let cursor = read.cursor();
      if cursor.is_some() && cursor == previous {
        continue;
      }
      if !self.edges[edge_index].admit(Instant::now()) {
        continue;
      }
      let payload = view.metadata["payload"].clone();
      if export {
        let export_port = match self.nodes[target_index].node {
          GraphImplementation::PoolExport { output_port, .. } => output_port,
          _ => unreachable!(),
        };
        if read.validate_input_freshness().is_err() {
          self.invalidate_source(&target);
          continue;
        }
        let (shared, publication) = if let Some(sample) = read.shared_sample() {
          self
            .pools
            .publish_forwarded(&target, export_port, &sample, false)
        } else {
          let Some(packet) = read.encoded_payload() else {
            continue;
          };
          let Some(sequence) = self.sequence.checked_add(1) else {
            self.invalidate_source(&target);
            continue;
          };
          self.sequence = sequence;
          self.pools.publish_media_cached(
            &target,
            export_port,
            sequence,
            &payload,
            packet.to_vec(),
            read.received(),
          )
        };
        if publication.is_ok() {
          self.rates.count(&target, "output", export_port);
          self.failed_sources.remove(&target);
          if let Some(sample) = shared {
            self.forward_media_alias(&target, export_port, sample);
          }
        } else {
          self.invalidate_source(&target);
          continue;
        }
      } else if media {
        let envelope = json!({"run_id":run_id,"revision":revision,"source_node":source,"source_port":output,"target_node":target,"target_port":input,"port":input,"payload":payload});
        if let GraphImplementation::Media(lane) = &mut self.nodes[target_index].node {
          if lane.submit(envelope, Some(read)).is_err() {
            continue;
          }
        }
      } else {
        let Ok(Some(payload)) = crate::media::to_json(read.encoded_payload().unwrap_or_default())
        else {
          continue;
        };
        let envelope = json!({"run_id":run_id,"revision":revision,"source_node":source,"source_port":output,"target_node":target,"target_port":input,"port":input,"payload":payload});
        if let GraphImplementation::Inference { worker } = &mut self.nodes[target_index].node {
          if worker.submit(envelope, Some(read)).is_err() {
            continue;
          }
        } else {
          let result = read.validate_input_freshness().and_then(|()| {
            self.nodes[target_index]
              .node
              .input(&envelope)
              .map_err(|e| e.to_string())
          });
          if read.validate_input_freshness().is_err() {
            self.invalidate_source(&target);
            continue;
          }
          match result {
            Ok(outputs) => {
              let _ = self.input_mode(
                &json!({"node":target}),
                run_id,
                revision,
                Some(outputs),
                false,
              );
            }
            Err(_) => {
              self.invalidate_source(&target);
              continue;
            }
          }
        }
      }
      self.rates.count(&target, "input", &input);
      if let Some(cursor) = cursor {
        self.resource_cursors.insert((target, input), cursor);
      }
    }
  }
  fn forward_media_alias(&mut self, source: &str, port: &str, sample: SharedSample) {
    let mut pending = VecDeque::from([(source.to_owned(), port.to_owned(), sample)]);
    let mut count = 0;
    while let Some((source, port, sample)) = pending.pop_front() {
      count += 1;
      if count > 256 {
        break;
      }
      let targets: Vec<_> = self
        .edges
        .iter()
        .enumerate()
        .filter(|(_, e)| e.source == source && e.output == port)
        .filter_map(|(i, e)| {
          self
            .indices
            .get(&e.target)
            .filter(|index| {
              matches!(
                self.nodes[**index].node,
                GraphImplementation::PoolIngest { stopped: false }
              )
            })
            .map(|_| (i, e.target.clone(), e.input.clone()))
        })
        .collect();
      for (edge_index, target, input) in targets {
        if !self.edges[edge_index].admit(Instant::now()) {
          continue;
        }
        let Some(&index) = self.indices.get(&target) else {
          continue;
        };
        if matches!(
          self.nodes[index].node,
          GraphImplementation::PoolIngest { stopped: false }
        ) && input == "data"
        {
          let (alias, result) = self
            .pools
            .publish_forwarded(&target, "data", &sample, false);
          if result.is_ok() {
            self.rates.count(&target, "input", &input);
            self.rates.count(&target, "output", "data");
            if let Some(alias) = alias {
              pending.push_back((target, "data".into(), alias));
            }
          }
        }
      }
    }
  }
  fn publish_media(
    &mut self,
    source: &str,
    packet: Vec<u8>,
    received: Instant,
    _run_id: &str,
    _revision: &str,
  ) -> Result<(), String> {
    let view = crate::media::decode(&packet)?.ok_or("media_packet_invalid")?;
    let port = view.metadata["port"]
      .as_str()
      .ok_or("media_port_missing")?
      .to_owned();
    let key = (source.to_owned(), port.clone());
    let data_type = self
      .output_types
      .get(&key)
      .ok_or("media_output_undeclared")?;
    if !matches!(
      data_type.as_str(),
      "image_frame@v0.2" | "eos.vision.image@v0.2"
    ) {
      return Err("media_output_type_invalid".into());
    }
    if packet.len() as u64 > self.output_limits[&key] {
      return Err("media_output_limit".into());
    }
    let metadata = view.metadata["payload"].clone();
    self.validate_frame_encoding_setting(source, &port, &metadata)?;
    self.sequence = self
      .sequence
      .checked_add(1)
      .ok_or("media_sequence_exhausted")?;
    let (shared, result) =
      self
        .pools
        .publish_media_cached(source, &port, self.sequence, &metadata, packet, received);
    result?;
    self.rates.count(source, "output", &port);
    self.failed_sources.remove(source);
    if let Some(sample) = shared {
      self.forward_media_alias(source, &port, sample);
    }
    Ok(())
  }
  fn apply_pool_recovery(&mut self) {
    for action in self.pools.broker.take_recovery_actions() {
      if let crate::pool::RecoveryAction::CancelNode { node } = action {
        if let Some(index) = self.indices.get(&node).copied() {
          let _ = self.nodes[index].node.stop();
        }
      }
      // Native graphs admit no supervised raw mappings. Qualified mapped workers
      // are contained by PoolBroker::spawn_isolated and its supervisor instead.
    }
  }
  fn capture_due(&mut self, run_id: &str, revision: &str) {
    let now = Instant::now();
    // Service owner requests between captures even when several sources
    // become due together. Keep the other clocks due so slow sources share turns.
    let Some(clock) = self
      .sources
      .iter_mut()
      .filter(|source| source.next <= now)
      .min_by_key(|source| source.next)
    else {
      self.capture_failed = !self.failed_sources.is_empty();
      return;
    };
    let node = clock.node.clone();
    let index = self.indices.get(&node).copied();
    if let Some(index) = index {
      if let GraphImplementation::Media(lane) = &mut self.nodes[index].node {
        let skipped =
          now.saturating_duration_since(clock.next).as_nanos() / clock.interval.as_nanos().max(1);
        let ticks = skipped.saturating_add(1).min(u32::MAX as u128) as u32;
        clock.next += clock.interval * ticks;
        if !lane.busy && lane.submit(json!({"op":"observe"}), None).is_err() {
          self.nodes[index].observe_callback(true);
          clock.observation_result(Instant::now(), true);
          self.invalidate_source(&node);
        }
        self.capture_failed = !self.failed_sources.is_empty();
        return;
      }
    }
    clock.next = now + clock.interval;
    let result = self.input_mode(
      &json!({"op":"observe","node":node}),
      run_id,
      revision,
      None,
      false,
    );
    let failed = result.as_ref().is_err_and(|error| {
      error.downcast_ref::<InferenceFailure>().is_none()
        && error.downcast_ref::<ResourceFailure>().is_none()
    });
    if let Some(clock) = self.sources.iter_mut().find(|clock| clock.node == node) {
      clock.observation_result(Instant::now(), failed);
    }
    if failed {
      self.invalidate_source(&node);
    } else {
      self.failed_sources.remove(&node);
    }
    self.capture_failed = !self.failed_sources.is_empty();
  }
  fn poll_inference(&mut self, run_id: &str, revision: &str) {
    for index in 0..self.nodes.len() {
      let completion = match &mut self.nodes[index].node {
        GraphImplementation::Inference { worker } => worker.poll(),
        _ => None,
      };
      let Some(completion) = completion else {
        continue;
      };
      let key = (index, completion.id);
      let source = self.nodes[index].path.clone();
      let result = completion
        .resource
        .as_ref()
        .map_or(Ok(()), ResourceRead::accept_result)
        .and(completion.result);
      let reply = match result {
        Ok(outputs) => {
          self.nodes[index].observe_callback(false);
          if self.inference_failed.remove(&source) {
            self.nodes[index].record(
              "info",
              "inference_call_recovered",
              "EOS inference request recovered",
            );
          }
          match self.input_mode(
            &json!({"node":source}),
            run_id,
            revision,
            Some(outputs),
            false,
          ) {
            Ok(outputs) => json!({"ok":true,"outputs":outputs}),
            Err(_) => {
              json!({"ok":false,"error":"native_graph_input_failed"})
            }
          }
        }
        Err(_) => {
          if self.inference_failed.insert(source.clone()) {
            self.nodes[index].record(
              "error",
              "inference_call_failed",
              "EOS inference request failed",
            );
          }
          json!({"ok":false,"error":"native_graph_input_failed"})
        }
      };
      if self.direct_jobs.remove(&key) {
        self.direct_completions.insert(key, reply);
      }
    }
  }
  fn sdk_poll_pending(&self) -> bool {
    self
      .nodes
      .iter()
      .any(|node| matches!(&node.node, GraphImplementation::Sdk(sdk) if sdk.poll_pending))
  }
  fn poll_sdk(&mut self, run_id: &str, revision: &str) {
    for index in 0..self.nodes.len() {
      let completion = match &mut self.nodes[index].node {
        GraphImplementation::Sdk(node) => node.poll(),
        _ => None,
      };
      let Some(completion) = completion else {
        continue;
      };
      let source = self.nodes[index].path.clone();
      let delivered = completion.and_then(|outputs| {
        if outputs.is_empty() {
          return Ok(());
        }
        let result = self.input_mode(
          &json!({"node":source}),
          run_id,
          revision,
          Some(outputs),
          false,
        )?;
        if result
          .iter()
          .any(|output| output.get("dispatcher_intent").is_some())
        {
          return Err("sdk_poll_dispatch_unsupported".into());
        }
        Ok(())
      });
      self.nodes[index].observe_callback(delivered.is_err());
      if delivered.is_err() {
        self.invalidate_source(&source);
      }
    }
  }
  fn next_vision_packet(
    &self,
    subscriber: &mut VisionSubscriber,
    run_id: &str,
    revision: &str,
  ) -> Result<Option<(u64, Vec<u8>)>, String> {
    let source = &subscriber.source;
    let port = &subscriber.port;
    let limit = self
      .output_limits
      .get(&(source.clone(), port.clone()))
      .copied()
      .and_then(|limit| usize::try_from(limit).ok())
      .ok_or("vision_output_limit_missing")?;
    if self.indices.get(source).is_some_and(|index| {
      matches!(
        &self.nodes[*index].node,
        GraphImplementation::PoolExport {
          output_port: "frame",
          ..
        }
      )
    }) {
      let Ok(read) =
        self
          .pools
          .acquire_media_binding(source, "data", subscriber.cursor.clone(), run_id, true)
      else {
        return Ok(None);
      };
      if read.validate_input_freshness().is_err() {
        return Ok(None);
      }
      let cursor = read.cursor().ok_or("vision_sequence_missing")?;
      let view = read.media_view()?.ok_or("vision_frame_missing")?;
      eos_builtin_nodes::hardware::camera_frame::validate_frame_bytes(
        &view.metadata["payload"],
        view.bytes,
      )?;
      let packet = vision_packet_from_bytes(
        &view.metadata["payload"],
        cursor.sequence,
        run_id,
        revision,
        source,
        view.bytes,
        limit,
      )
      .ok_or("vision_packet_invalid")?;
      let sequence = cursor.sequence;
      subscriber.cursor = Some(cursor);
      return Ok(Some((sequence, packet)));
    }
    let mut sample = match self.pools.latest_encoded(
      source,
      port,
      Duration::from_secs(60),
      subscriber.cursor.as_ref(),
    ) {
      Ok(sample) => sample,
      Err(crate::pool::PoolError::Empty | crate::pool::PoolError::Stale) => return Ok(None),
      Err(error) => return Err(error.to_string()),
    };
    let cursor = sample.info().cursor.clone();
    let sequence = cursor.sequence;
    let packet = if let Some(view) = crate::media::decode(sample.as_bytes())? {
      // ABI3 bytes were validated before immutable pool publication. Do not
      // materialize JSON/base64 or re-encode the retained image for Vision.
      vision_packet_from_bytes(
        &view.metadata["payload"],
        sequence,
        run_id,
        revision,
        source,
        view.bytes,
        limit,
      )
    } else {
      let workspace = sample
        .as_bytes()
        .len()
        .checked_mul(3)
        .ok_or("vision_workspace_overflow")?;
      sample
        .account_additional_bytes(workspace)
        .map_err(|error| error.to_string())?;
      let frame: Value =
        serde_json::from_slice(sample.as_bytes()).map_err(|error| error.to_string())?;
      vision_packet_from_json(&frame, sequence, run_id, revision, source, limit)
    }
    .ok_or("vision_packet_invalid")?;
    subscriber.cursor = Some(cursor);
    Ok(Some((sequence, packet)))
  }

  fn latest_output(&self, node: &str, port: &str) -> Option<Value> {
    if self.failed_sources.contains(node) {
      return None;
    }
    if self.nodes.iter().any(|entry| {
      entry.path == node
        && matches!(
          &entry.node,
          GraphImplementation::PoolExport {
            output_port: "frame",
            stopped: false,
            ..
          }
        )
    }) {
      let read = self.pools.read_resource(node, "data", None, true).ok()?;
      read.validate_input_freshness().ok()?;
      // Copy into a packet-owned value; no resource lease survives the transport read.
      return Some(
        json!({"node":node,"sequence":read.value["cursor"]["sequence"],
        "output":{"port":port,"payload":read.value["payload"]}}),
      );
    }
    let max_age = if self
      .output_types
      .get(&(node.into(), port.into()))
      .map(String::as_str)
      == Some(eos_builtin_nodes::hardware::speech::OUTPUT_TYPE)
      && port == eos_builtin_nodes::hardware::speech::OUTPUT_PORT
    {
      Duration::MAX
    } else {
      Duration::from_secs(60)
    };
    self.pools.latest(node, port, max_age).ok()
  }
  fn latest_after(&self, node: &str, port: &str, after: u64) -> Option<Value> {
    let mut sample = self.latest_output(node, port)?;
    if sample["sequence"].as_u64()? <= after {
      return None;
    }
    if let Some(GraphImplementation::PoolExport {
      snapshot: Some(export),
      ..
    }) = self.indices.get(node).map(|index| &self.nodes[*index].node)
    {
      // Preserve the exact published vector, even if a faster producer has
      // already advanced behind a rate-limited resource binding.
      export
        .published
        .as_ref()?
        .refresh_ages(&mut sample["output"]["payload"], Instant::now())?;
    }
    Some(sample)
  }
  fn health(&self) -> i32 {
    if !self.capture_failed
      && self.failed_sources.is_empty()
      && self.inference_failed.is_empty()
      && self
        .nodes
        .iter()
        .all(|node| !node.callback_failed && node.node.health() == 1)
    {
      1
    } else {
      0
    }
  }
  fn stop(&mut self) -> bool {
    self.event_drain.stop();
    self.pools.stop();
    for node in &mut self.nodes {
      if let GraphImplementation::Media(lane) = &mut node.node {
        lane.cancel();
      }
    }
    let mut proven = true;
    for node in self.nodes.iter_mut().rev() {
      if node.node.stop() {
        node.record("info", "node_stopped", "EOS node stopped");
      } else {
        node.record(
          "error",
          "node_stop_unconfirmed",
          "EOS node Stop remains unconfirmed",
        );
        proven = false;
      }
    }
    proven
  }
  fn stop_parts(&mut self, paths: &[String]) -> bool {
    if paths.is_empty() || paths.len() > 64 {
      return false;
    }
    let mut unique = BTreeSet::new();
    let mut indices = Vec::new();
    for path in paths {
      if !unique.insert(path) {
        return false;
      }
      let Some(index) = self.indices.get(path) else {
        return false;
      };
      if !self.nodes[*index].node.is_actuator() {
        return false;
      }
      indices.push(*index);
    }
    let mut proven = true;
    for index in indices {
      proven = self.nodes[index].node.stop() && proven;
    }
    proven
  }
  fn invalidate_source(&mut self, source: &str) {
    let mut pending = vec![source.to_owned()];
    let mut seen = BTreeSet::new();
    while let Some(source) = pending.pop() {
      if !seen.insert(source.clone()) {
        continue;
      }
      self.pools.unavailable(&source);
      self.failed_sources.insert(source.clone());
      for edge in self.edges.iter().filter(|edge| edge.source == source) {
        if self.indices.get(&edge.target).is_some_and(|index| {
          matches!(
            self.nodes[*index].node,
            GraphImplementation::PoolIngest { .. } | GraphImplementation::PoolExport { .. }
          )
        }) {
          pending.push(edge.target.clone());
        }
      }
    }
  }
  fn publish_external(
    &mut self,
    request: &Value,
    run_id: &str,
    revision: &str,
  ) -> Result<Vec<Value>, Box<dyn Error>> {
    let received = Instant::now();
    let source = request["source_node"]
      .as_str()
      .ok_or("pool_source_missing")?;
    let port = request["source_port"].as_str().ok_or("pool_port_missing")?;
    if self.indices.contains_key(source) {
      return Err("pool_source_not_external".into());
    }
    let type_id = self
      .output_types
      .get(&(source.into(), port.into()))
      .ok_or("pool_source_undeclared")?;
    let validated = self.registry.validate_and_encode_data_payload(
      type_id,
      &request["payload"],
      self.output_limits[&(source.into(), port.into())],
    )?;
    if type_id == "image_frame@v0.2" {
      eos_builtin_nodes::hardware::camera_frame::validate_frame_encoding(&request["payload"])?;
    }
    self.sequence = self
      .sequence
      .checked_add(1)
      .ok_or("pool_sequence_exhausted")?;
    self.failed_sources.remove(source);
    let source_sequence = self.sequence;
    let (sample, publication) =
      self
        .pools
        .publish_validated(source, port, source_sequence, validated, received);
    if publication.is_ok() {
      self.rates.count(source, "output", port);
      self
        .event_drain
        .publish(source, port, &request["payload"])?;
    }
    let mut failure = publication.err();
    let deliveries: Vec<_> = self.edges.iter_mut().filter(|edge| edge.source == source && edge.output == port).filter_map(|edge| edge.admit(Instant::now()).then(|| json!({"op":"input","run_id":run_id,"revision":revision,"node":edge.target,"port":edge.input,"source_node":source,"source_port":port,"payload":request["payload"]}))).collect();
    let mut outputs = Vec::new();
    for delivery in deliveries {
      match self.input_mode_at(
        &delivery,
        run_id,
        revision,
        None,
        false,
        (received, Some(source_sequence), sample.clone()),
      ) {
        Ok(delivered) => outputs.extend(delivered),
        Err(error) => {
          failure.get_or_insert_with(|| error.to_string());
        }
      }
    }
    if let Some(error) = failure {
      return Err(Box::new(ResourceFailure(error)));
    }
    Ok(outputs)
  }

  fn input(
    &mut self,
    request: &Value,
    run_id: &str,
    revision: &str,
  ) -> Result<Vec<Value>, Box<dyn Error>> {
    let result = self.input_mode(request, run_id, revision, None, true);
    if request["op"] == "observe"
      && result.as_ref().is_err_and(|error| {
        error.downcast_ref::<InferenceFailure>().is_none()
          && error.downcast_ref::<ResourceFailure>().is_none()
      })
    {
      if let Some(source) = request["node"].as_str() {
        self.invalidate_source(source);
      }
    }
    result
  }
  fn input_mode(
    &mut self,
    request: &Value,
    run_id: &str,
    revision: &str,
    seeded_outputs: Option<Vec<Value>>,
    direct: bool,
  ) -> Result<Vec<Value>, Box<dyn Error>> {
    self.input_mode_at(
      request,
      run_id,
      revision,
      seeded_outputs,
      direct,
      (Instant::now(), None, None),
    )
  }
  fn input_mode_at(
    &mut self,
    request: &Value,
    run_id: &str,
    revision: &str,
    mut seeded_outputs: Option<Vec<Value>>,
    direct: bool,
    origin: (Instant, Option<u64>, Option<SharedSample>),
  ) -> Result<Vec<Value>, Box<dyn Error>> {
    let (received, source_sequence, inherited_sample) = origin;
    if request["op"] == "command" {
      let target = request["node"].as_str().ok_or("command target required")?;
      let index = *self.indices.get(target).ok_or("unknown command target")?;
      let node = &mut self.nodes[index].node;
      if !node.is_actuator() {
        return Err("native command target is not a v2 actuator".into());
      }
      let outputs = node.input(request);
      self.nodes[index].observe_callback(outputs.is_err());
      let outputs = outputs?;
      if outputs.len() != 1
        || outputs[0]["port"] != "command_result"
        || outputs[0]["payload"]["accepted"].as_bool().is_none()
      {
        return Err("invalid native command result".into());
      }
      // This private Dispatcher result is never a graph output or routed edge.
      return Ok(vec![json!({"node":target,"output":outputs[0]})]);
    }
    let target = request["node"]
      .as_str()
      .or_else(|| (self.nodes.len() == 1).then_some(self.nodes[0].path.as_str()))
      .ok_or("input target required")?
      .to_owned();
    let index = *self.indices.get(&target).ok_or("unknown input target")?;
    let deadline = self
      .nodes
      .iter()
      .any(|node| matches!(node.node, GraphImplementation::Inference { .. }))
      .then(|| Instant::now() + Duration::from_millis(1000));
    if direct
      && matches!(
        self.nodes[index].node,
        GraphImplementation::PoolIngest { .. }
      )
    {
      return Err("pool_ingest_requires_graph_delivery".into());
    }
    let mut pending = VecDeque::from([(
      index,
      request.clone(),
      received,
      source_sequence,
      None::<Arc<Value>>,
      inherited_sample,
    )]);
    let retain_outputs = direct || request["op"] != "observe";
    let mut result = Vec::new();
    let mut deliveries = 0;
    let mut queued_bytes = 0;
    let mut output_bytes = 0;
    let mut inference_error = None;
    while let Some((index, envelope, received, source_sequence, routed_payload, inherited_sample)) =
      pending.pop_front()
    {
      self.apply_pool_recovery();
      deliveries += 1;
      if deliveries > 256 {
        return Err("native graph delivery limit exceeded".into());
      }
      if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
        return Err(Box::new(InferenceFailure(
          "inference graph delivery deadline expired".into(),
        )));
      }
      let source = self.nodes[index].path.clone();
      let resource = envelope["target_port"]
        .as_str()
        .or_else(|| envelope["port"].as_str())
        .or_else(|| {
          matches!(
            self.nodes[index].node,
            GraphImplementation::PoolExport { .. }
          )
          .then_some("data")
        });
      let asynchronous = matches!(
        self.nodes[index].node,
        GraphImplementation::Inference { .. }
      ) && seeded_outputs.is_none();
      if asynchronous
        && matches!(&self.nodes[index].node,GraphImplementation::Inference{worker} if worker.inflight.is_some())
      {
        if direct && source == target {
          return Err(Box::new(InferenceFailure("inference_busy".into())));
        }
        continue;
      }
      let mut resource_read = None;
      let mut snapshot_stamp = None;
      let delivered = if let GraphImplementation::PoolExport {
        snapshot: Some(export),
        ..
      } = &self.nodes[index].node
      {
        match self.pools.status_snapshot(&source, &export.settings) {
          Ok((snapshot, stamp)) => {
            snapshot_stamp = Some(stamp);
            json!({"combined_snapshot":snapshot})
          }
          Err(error) => {
            inference_error = Some(Box::new(ResourceFailure(error)) as Box<dyn Error>);
            continue;
          }
        }
      } else if seeded_outputs.is_some() {
        Value::Null
      } else if let Some(resource) =
        resource.filter(|resource| self.pools.binding(&source, resource).is_some())
      {
        let copy = !matches!(
          self.nodes[index].node,
          GraphImplementation::PoolExport { .. }
        );
        let acquisition = if matches!(self.nodes[index].node, GraphImplementation::Native(_)) {
          self.pools.acquire_encoded_binding(
            &source,
            resource,
            self
              .resource_cursors
              .get(&(source.clone(), resource.into()))
              .cloned(),
            run_id,
          )
        } else {
          self.pools.acquire_binding(
            &source,
            resource,
            self
              .resource_cursors
              .get(&(source.clone(), resource.into()))
              .cloned(),
            run_id,
            copy,
          )
        };
        resource_read = match acquisition {
          Ok(read) => Some(read),
          Err(error) => {
            if matches!(
              self.nodes[index].node,
              GraphImplementation::PoolExport { .. }
            ) && [
              "Stale",
              "ProducerUnavailable",
              "InvalidSample",
              "SourceChanged",
              "FreshnessUnknown",
              "NodeDisabled",
              "Stopped",
            ]
            .iter()
            .any(|reason| error.contains(reason))
            {
              self.invalidate_source(&source);
            }
            inference_error = Some(Box::new(ResourceFailure(error)) as Box<dyn Error>);
            continue;
          }
        };
        if let Some(cursor) = resource_read.as_ref().and_then(|read| read.cursor()) {
          self
            .resource_cursors
            .insert((source.clone(), resource.into()), cursor);
        }
        let acquired = &resource_read.as_ref().expect("resource acquired").value;
        json!({"run_id":run_id,"revision":revision,"source_node":acquired["source_node"],"source_port":acquired["source_port"],"target_node":source,"target_port":resource,"port":resource,"payload":acquired["payload"],"pool_samples":acquired["samples"]})
      } else if envelope["op"] == "observe" {
        json!({"op":"observe"})
      } else if matches!(
        self.nodes[index].node,
        GraphImplementation::PoolIngest { .. }
      ) {
        Value::Null
      } else {
        let mut delivered = envelope.clone();
        if !matches!(self.nodes[index].node, GraphImplementation::Native(_)) {
          if let Some(payload) = &routed_payload {
            delivered["payload"] = payload.as_ref().clone();
          }
        }
        delivered
      };
      if asynchronous {
        if let GraphImplementation::Inference { worker } = &mut self.nodes[index].node {
          let id = worker
            .submit(delivered, resource_read.take())
            .map_err(|error| Box::new(InferenceFailure(error)) as Box<dyn Error>)?;
          if direct && source == target {
            self.direct_submission = Some((index, id));
            self.direct_jobs.insert((index, id));
          }
        }
        continue;
      }
      let ingest = matches!(
        self.nodes[index].node,
        GraphImplementation::PoolIngest { .. }
      );
      if ingest && self.nodes[index].node.health() != 1 {
        return Err("pool_ingest_stopped".into());
      }
      let outputs = match if ingest {
        Ok(vec![])
      } else {
        seeded_outputs.take().map_or_else(
          || match &mut self.nodes[index].node {
            GraphImplementation::Native(node)
              if resource_read
                .as_ref()
                .and_then(|read| read.media_view().ok().flatten())
                .is_some() =>
            {
              let read = resource_read.as_ref().unwrap();
              let mut legacy = delivered.clone();
              legacy["payload"] = crate::media::to_json(read.encoded_payload().unwrap())?
                .ok_or("media_payload_missing")?;
              node.input(&legacy)
            }
            GraphImplementation::Native(node)
              if resource_read
                .as_ref()
                .and_then(|read| read.encoded_payload())
                .is_some() =>
            {
              node.input_raw(
                &delivered,
                resource_read.as_ref().unwrap().encoded_payload().unwrap(),
              )
            }
            GraphImplementation::Native(node) if routed_payload.is_some() => {
              node.input_routed(&delivered, routed_payload.as_ref().unwrap())
            }
            implementation => implementation.input(&delivered),
          },
          Ok,
        )
      } {
        Ok(outputs) => {
          self.nodes[index].observe_callback(false);
          if self.inference_failed.remove(&source) {
            self.nodes[index].record(
              "info",
              "inference_call_recovered",
              "EOS inference request recovered",
            );
          }
          outputs
        }
        Err(error) if error.downcast_ref::<InferenceFailure>().is_some() => {
          if self.inference_failed.insert(source.clone()) {
            self.nodes[index].record(
              "error",
              "inference_call_failed",
              "EOS inference request failed",
            );
          }
          inference_error = Some(error);
          continue;
        }
        Err(error) if source != target => {
          self.nodes[index].observe_callback(true);
          inference_error = Some(Box::new(ResourceFailure(error.to_string())) as Box<dyn Error>);
          continue;
        }
        Err(error) => {
          self.nodes[index].observe_callback(true);
          return Err(error);
        }
      };
      if let Some(read) = resource_read.as_ref() {
        if let Err(error) = read.accept_result() {
          if matches!(
            self.nodes[index].node,
            GraphImplementation::PoolExport { .. }
          ) {
            self.invalidate_source(&source);
          }
          inference_error = Some(Box::new(ResourceFailure(error)) as Box<dyn Error>);
          continue;
        }
      }
      if let Some(port) = envelope["target_port"]
        .as_str()
        .or_else(|| envelope["port"].as_str())
      {
        self.rates.count(&source, "input", port);
      }
      let mut ordinary_outputs = Vec::new();
      for output in outputs {
        if output.get("dispatcher_intent").is_some() {
          if !matches!(self.nodes[index].node, GraphImplementation::Sdk(_)) {
            return Err("dispatcher_capability_required".into());
          }
          result.push(json!({"node":source,"dispatcher_intent":output["dispatcher_intent"],"receipt_port":output["receipt_port"]}));
        } else {
          ordinary_outputs.push(output);
        }
      }
      let outputs = ordinary_outputs;
      let outputs: Vec<(String, Arc<Value>)> = if ingest {
        vec![(
          "data".into(),
          routed_payload.unwrap_or_else(|| Arc::new(envelope["payload"].clone())),
        )]
      } else {
        outputs
          .into_iter()
          .map(|mut output| {
            let port = output["port"]
              .as_str()
              .ok_or("native output port invalid")?
              .to_owned();
            let payload = output
              .as_object_mut()
              .and_then(|output| output.remove("payload"))
              .ok_or("native output payload missing")?;
            Ok((port, Arc::new(payload)))
          })
          .collect::<Result<_, Box<dyn Error>>>()?
      };
      for (port, payload) in outputs {
        let port = port.as_str();
        let output_received = if matches!(
          self.nodes[index].node,
          GraphImplementation::PoolIngest { .. }
        ) {
          received
        } else {
          Instant::now()
        };
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
          return Err(Box::new(InferenceFailure(
            "inference graph delivery deadline expired".into(),
          )));
        }
        if port == "command_result" {
          return Err("native command result requires Dispatcher admission".into());
        }
        let data_type = self
          .output_types
          .get(&(source.clone(), port.to_owned()))
          .ok_or("native output port undeclared")?;
        let export_sample = if matches!(
          self.nodes[index].node,
          GraphImplementation::PoolExport { .. }
        ) {
          resource_read.as_ref().and_then(ResourceRead::shared_sample)
        } else {
          None
        };
        enum Publication<'a> {
          Forward(&'a SharedSample),
          Validated(eos_profile::ValidatedPayload<'a>),
        }
        let forwarded = export_sample
          .as_ref()
          .or_else(|| inherited_sample.as_ref().filter(|_| ingest));
        let publication = if let Some(sample) = forwarded {
          Publication::Forward(sample)
        } else {
          let validated = self.registry.validate_and_encode_data_payload(
            data_type,
            &payload,
            self.output_limits[&(source.clone(), port.to_owned())],
          )?;
          if data_type == "image_frame@v0.2" {
            self.validate_frame_encoding_setting(&source, port, &payload)?;
            eos_builtin_nodes::hardware::camera_frame::validate_frame_encoding(&payload)?;
          }
          Publication::Validated(validated)
        };
        // Several resource notifications or explicit reads can describe the same
        // vector. Preserve the cached generation even as receive ages advance.
        let snapshot = match &mut self.nodes[index].node {
          GraphImplementation::PoolExport {
            snapshot: Some(export),
            ..
          } => Some(export),
          _ => None,
        };
        let unchanged = snapshot.as_ref().is_some_and(|export| {
          !self.failed_sources.contains(&source)
            && export
              .published
              .as_ref()
              .is_some_and(|stamp| stamp.id == payload["snapshot_id"])
        });
        if unchanged && !(direct && deliveries == 1) {
          continue;
        }
        self.failed_sources.remove(&source);
        self.sequence = self.sequence.wrapping_add(1);
        let source_sequence = if ingest {
          source_sequence.unwrap_or(self.sequence)
        } else {
          self.sequence
        };
        let (shared, publication) = if unchanged {
          // A direct observation still returns current ages to the caller.
          (None, Ok(()))
        } else {
          match publication {
            Publication::Forward(sample) => {
              self.pools.publish_forwarded(&source, port, sample, false)
            }
            Publication::Validated(validated) => self.pools.publish_validated(
              &source,
              port,
              source_sequence,
              validated,
              output_received,
            ),
          }
        };
        if publication.is_ok() && !unchanged {
          self.rates.count(&source, "output", port);
          self.event_drain.publish(&source, port, payload.as_ref())?;
        }
        if let Err(error) = publication {
          inference_error = Some(Box::new(ResourceFailure(error)) as Box<dyn Error>);
        } else if let Some(export) = snapshot.filter(|_| !unchanged) {
          export.published = snapshot_stamp.take();
        }
        for edge in self
          .edges
          .iter_mut()
          .filter(|edge| !unchanged && edge.source == source && edge.output == port)
        {
          if !edge.admit(Instant::now()) {
            continue;
          }
          let next = *self
            .indices
            .get(&edge.target)
            .ok_or("native target disappeared")?;
          let envelope = json!({"run_id":run_id,"revision":revision,"source_node":source,"source_port":port,"target_node":edge.target,"target_port":edge.input});
          account_bounded_delivery_bytes(
            &mut queued_bytes,
            serde_json::to_vec(&envelope)?.len(),
            self.delivery_budget,
          )?;
          pending.push_back((
            next,
            envelope,
            output_received,
            Some(source_sequence),
            Some(payload.clone()),
            shared.clone(),
          ));
        }
        if retain_outputs {
          let metadata = json!({"node":source,"output":{"port":port,"payload":null}});
          let metadata_len = serde_json::to_vec(&metadata)?
            .len()
            .checked_sub(4)
            .ok_or("native output envelope invalid")?;
          let remaining = self
            .delivery_budget
            .saturating_sub(65536)
            .saturating_sub(output_bytes)
            .saturating_sub(metadata_len);
          let payload_len = if let Some(sample) = shared.as_ref() {
            sample.as_bytes().len()
          } else {
            json_size_with_limit(&payload, remaining)?
          };
          let emitted_len = metadata_len
            .checked_add(payload_len)
            .ok_or("native graph delivery bytes exceeded")?;
          account_bounded_delivery_bytes(
            &mut output_bytes,
            emitted_len,
            self.delivery_budget.saturating_sub(65536),
          )?;
          result.push(json!({"node":source,"output":{"port":port,"payload":payload.as_ref()}}));
        }
      }
    }
    if let Some(error) = inference_error {
      return Err(error);
    }
    Ok(result)
  }
}

struct PendingInferenceReply {
  key: (usize, u64),
  stream: UnixStream,
  bytes: Option<Vec<u8>>,
  written: usize,
  deadline: Instant,
}
fn json_size_with_limit(value: &Value, limit: usize) -> std::io::Result<usize> {
  struct Counter {
    size: usize,
    limit: usize,
  }
  impl Write for Counter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
      self.size = self
        .size
        .checked_add(bytes.len())
        .filter(|size| *size <= self.limit)
        .ok_or_else(|| std::io::Error::other("native graph delivery bytes exceeded"))?;
      Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
      Ok(())
    }
  }
  let mut counter = Counter { size: 0, limit };
  serde_json::to_writer(&mut counter, value).map_err(std::io::Error::other)?;
  Ok(counter.size)
}
fn flush_inference_replies(pending: &mut Vec<PendingInferenceReply>, graph: &mut NativeGraph) {
  pending.retain_mut(|reply| {
    if Instant::now() >= reply.deadline {
      graph.direct_jobs.remove(&reply.key);
      graph.direct_completions.remove(&reply.key);
      return false;
    }
    if reply.bytes.is_none() {
      if let Some(value) = graph.direct_completions.remove(&reply.key) {
        if json_size_with_limit(&value, graph.delivery_budget).is_err() {
          return false;
        }
        let Ok(bytes) = serde_json::to_vec(&value) else {
          return false;
        };
        reply.bytes = Some(bytes);
      }
    }
    let Some(bytes) = reply.bytes.as_ref() else {
      return true;
    };
    let end = (reply.written + 65536).min(bytes.len());
    match reply.stream.write(&bytes[reply.written..end]) {
      Ok(0) => false,
      Ok(count) => {
        reply.written += count;
        reply.written < bytes.len()
      }
      Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => true,
      Err(_) => false,
    }
  });
}
fn write_graph_reply(
  stream: &mut UnixStream,
  reply: &Value,
  limit: usize,
) -> Result<(), Box<dyn Error>> {
  stream.set_write_timeout(Some(Duration::from_secs(2)))?;
  let bytes = if json_size_with_limit(reply, limit).is_err() {
    b"{\"ok\":false,\"error\":\"native_reply_batch_budget_exceeded\"}".to_vec()
  } else {
    serde_json::to_vec(reply)?
  };
  stream.set_nonblocking(true)?;
  let deadline = Instant::now() + Duration::from_secs(2);
  let mut written = 0;
  while written < bytes.len() {
    if Instant::now() >= deadline {
      return Err(
        std::io::Error::new(
          std::io::ErrorKind::TimedOut,
          "native reply write deadline exceeded",
        )
        .into(),
      );
    }
    match stream.write(&bytes[written..]) {
      Ok(0) => {
        return Err(
          std::io::Error::new(std::io::ErrorKind::WriteZero, "native reply peer closed").into(),
        );
      }
      Ok(count) => written += count,
      Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
        let mut socket = libc::pollfd {
          fd: stream.as_raw_fd(),
          events: libc::POLLOUT,
          revents: 0,
        };
        let wait = deadline
          .saturating_duration_since(Instant::now())
          .as_millis()
          .min(10) as i32;
        if unsafe { libc::poll(&mut socket, 1, wait) } < 0 {
          let error = std::io::Error::last_os_error();
          if error.kind() != std::io::ErrorKind::Interrupted {
            return Err(error.into());
          }
        }
      }
      Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
      Err(error) => return Err(error.into()),
    }
  }
  Ok(())
}

pub fn serve_graph(
  socket: &Path,
  run_id: &str,
  revision: &str,
  config: &Value,
) -> Result<(), Box<dyn Error>> {
  let _flush = FlushOnExit;
  let mut graph = NativeGraph::open(config)?;
  let admission_token = config["admission_token"].as_str().unwrap_or("");
  let vision_token = config["vision_token"].as_str().unwrap_or("");
  let vision_sources = config["vision_sources"]
    .as_array()
    .cloned()
    .unwrap_or_default();
  let listener = UnixListener::bind(socket)?;
  fs::set_permissions(socket, fs::Permissions::from_mode(0o600))?;
  struct Guard(PathBuf);
  impl Drop for Guard {
    fn drop(&mut self) {
      let _ = fs::remove_file(&self.0);
    }
  }
  let _guard = Guard(socket.to_owned());
  listener.set_nonblocking(true)?;
  let mut stop = false;
  let mut vision_subscribers = Vec::new();
  let mut pending_inference_replies = Vec::<PendingInferenceReply>::new();
  let mut clients = Vec::new();
  let mut next_node_check = Instant::now();
  let inference = graph.nodes.iter().any(|node| {
    matches!(
      node.node,
      GraphImplementation::Inference { .. } | GraphImplementation::Media(_)
    )
  });
  while !stop {
    graph.poll_media(run_id, revision);
    graph.poll_inference(run_id, revision);
    graph.poll_sdk(run_id, revision);
    flush_inference_replies(&mut pending_inference_replies, &mut graph);
    graph.apply_pool_recovery();
    if Instant::now() >= next_node_check {
      graph.inspect_nodes();
      next_node_check = Instant::now() + Duration::from_secs(1);
    }
    if !inference {
      graph.capture_due(run_id, revision);
    }
    graph.log_rates(
      run_id,
      revision,
      config["eos_instance"].as_str().unwrap_or("eos"),
    );
    publish_vision(&mut vision_subscribers, &mut graph, run_id, revision);
    match listener.accept() {
      Ok((stream, _)) => {
        if clients.len() < MAX_WORKER_CLIENTS && stream.set_nonblocking(true).is_ok() {
          clients.push(WorkerClient {
            stream,
            bytes: Vec::new(),
            deadline: Instant::now() + WORKER_REQUEST_DEADLINE,
          });
        }
      }
      Err(error)
        if matches!(
          error.kind(),
          std::io::ErrorKind::WouldBlock
            | std::io::ErrorKind::Interrupted
            | std::io::ErrorKind::ConnectionAborted
        ) => {}
      Err(error) => return Err(error.into()),
    }
    match next_worker_request(&mut clients) {
      Some((mut stream, bytes)) => {
        if let Ok(value) = serde_json::from_slice::<Value>(&bytes) {
          if value["op"] == "vision_subscribe" {
            let source = value["node"].as_str().unwrap_or("");
            let source_port = value["source_port"].as_str().unwrap_or("frame");
            let valid = vision_token.len() == 64
              && value["vision_token"] == vision_token
              && value["run_id"] == run_id
              && value["revision"] == revision
              && vision_sources.iter().any(|allowed| {
                (allowed == source && source_port == "frame")
                  || (allowed["node"] == source && allowed["port"] == source_port)
              })
              && graph
                .output_types
                .get(&(source.to_owned(), source_port.to_owned()))
                .map(String::as_str)
                == Some("image_frame@v0.2")
              && !graph.failed_sources.contains(source)
              && vision_subscribers.len() < MAX_VISION_SUBSCRIBERS;
            if valid {
              vision_subscribers.push(VisionSubscriber {
                stream,
                source: source.to_owned(),
                port: source_port.into(),
                sequence: 0,
                cursor: None,
                pending: Vec::new(),
                written: 0,
                pending_since: Instant::now(),
              });
            } else {
              let _ =
                stream.write_all(b"{\"ok\":false,\"error\":\"vision_subscription_rejected\"}");
            }
            continue;
          }
        }
        let mut resource_reply = None;
        let reply = if bytes == b"status\n" {
          json!({"ok":true,"core":"eos","run_id":run_id,"state":if graph.health()==1 {"ready"} else {"degraded"}})
        } else if bytes == b"stop\n" {
          let proof = graph.stop();
          stop = proof;
          json!({"ok":proof,"core":"eos","run_id":run_id,"state":if proof {"stopping"} else {"stop_failed"}})
        } else if let Ok(value) = serde_json::from_slice::<Value>(&bytes) {
          if value["run_id"] != run_id || value["revision"] != revision {
            json!({"ok":false,"error":"stale_run"})
          } else if value["op"] != "input"
            && value["op"] != "observe"
            && value["op"] != "command"
            && value["op"] != "stop_parts"
            && value["op"] != "debug-read"
            && value["op"] != "latest_output"
            && value["op"] != "drain_events"
            && value["op"] != "pool_read"
            && value["op"] != "pool_metrics"
            && value["op"] != "pool_publish"
            && value["op"] != "pool_source_unavailable"
          {
            json!({"ok":false,"error":"invalid_operation"})
          } else if value["op"] == "stop_parts" {
            if value["admission_token"] != admission_token {
              json!({"ok":false,"error":"dispatcher_admission_required"})
            } else if let Some(paths) = value["nodes"].as_array().and_then(|nodes| {
              nodes
                .iter()
                .map(|node| node.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
            }) {
              let proof = graph.stop_parts(&paths);
              json!({"ok":proof,"run_id":run_id,"revision":revision,"stopped_nodes":paths})
            } else {
              json!({"ok":false,"error":"invalid_stop_parts"})
            }
          } else if value["op"] == "pool_source_unavailable" {
            let source = value["source_node"].as_str().unwrap_or("");
            let port = value["source_port"].as_str().unwrap_or("");
            if admission_token.len() != 64 || value["admission_token"] != admission_token {
              json!({"ok":false,"error":"pool_producer_admission_required"})
            } else if graph.indices.contains_key(source)
              || !graph
                .output_types
                .contains_key(&(source.into(), port.into()))
            {
              json!({"ok":false,"error":"pool_source_undeclared"})
            } else {
              graph.invalidate_source(source);
              json!({"ok":true,"run_id":run_id,"revision":revision})
            }
          } else if value["op"] == "pool_publish" {
            if admission_token.len() != 64 || value["admission_token"] != admission_token {
              json!({"ok":false,"error":"pool_producer_admission_required"})
            } else {
              match graph.publish_external(&value, run_id, revision) {
                Ok(outputs) => {
                  json!({"ok":true,"run_id":run_id,"revision":revision,"outputs":outputs})
                }
                Err(error) => json!({"ok":false,"error":error.to_string()}),
              }
            }
          } else if value["op"] == "pool_metrics" {
            if admission_token.len() != 64 || value["admission_token"] != admission_token {
              json!({"ok":false,"error":"pool_producer_admission_required"})
            } else {
              json!({"ok":true,"run_id":run_id,"revision":revision,"metrics":graph.pools.broker.metrics()})
            }
          } else if value["op"] == "pool_read" {
            match graph.pools.request_resource(&value) {
              Ok(sample) => {
                resource_reply = Some(sample);
                json!({"ok":true,"run_id":run_id,"revision":revision,"sample":resource_reply.as_ref().expect("resource retained").value})
              }
              Err(error) => json!({"ok":false,"error":error}),
            }
          } else if value["op"] == "debug-read" {
            match (value["node"].as_str(), value["port"].as_str()) {
              (Some(node), Some(port))
                if graph.output_types.contains_key(&(node.into(), port.into())) =>
              {
                if graph.failed_sources.contains(node) {
                  json!({"ok":false,"error":"source_failed"})
                } else {
                  let sample = graph
                    .latest_output(node, port)
                    .filter(|sample| {
                      sample["sequence"]
                        .as_u64()
                        .is_some_and(|seq| seq > value["after_sequence"].as_u64().unwrap_or(0))
                    })
                    .map(|mut sample| {
                      let data_type = &graph.output_types[&(node.into(), port.into())];
                      let bytes = serde_json::to_vec(&sample["output"]["payload"])
                        .map_or(0, |bytes| bytes.len());
                      if bytes > 65536
                        || data_type.contains("image")
                        || data_type.contains("audio")
                        || data_type.contains("video")
                      {
                        sample["output"]["payload"] = json!({"summary":true,"encoded_bytes":bytes});
                      }
                      sample
                    });
                  {
                    let after = value["after_sequence"].as_u64().unwrap_or(0);
                    let dropped = sample
                      .as_ref()
                      .and_then(|sample| sample["sequence"].as_u64())
                      .map_or(0, |seq| {
                        if after == 0 {
                          0
                        } else {
                          seq.saturating_sub(after).saturating_sub(1)
                        }
                      });
                    json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"sample":sample,"dropped":dropped})
                  }
                }
              }
              _ => json!({"ok":false,"error":"unknown_output"}),
            }
          } else if value["op"] == "drain_events" {
            match value["after_sequence"].as_u64() {
              Some(after) => graph
                .event_drain
                .drain(after, run_id, revision, graph.delivery_budget)
                .unwrap_or_else(|error| json!({"ok":false,"error":error.to_string()})),
              None => json!({"ok":false,"error":"event acknowledgment required"}),
            }
          } else if value["op"] == "latest_output" {
            match (value["node"].as_str(), value["port"].as_str()) {
              (Some(node), Some(port))
                if graph.output_types.contains_key(&(node.into(), port.into())) =>
              {
                let after = value["after_sequence"].as_u64().unwrap_or(0);
                if graph.failed_sources.contains(node) {
                  json!({"ok":false,"error":"source_failed"})
                } else {
                  let sample = graph.latest_after(node, port, after);
                  json!({"ok":true,"run_id":run_id,"revision":revision,"sample":sample})
                }
              }
              _ => json!({"ok":false,"error":"unknown_output"}),
            }
          } else if value["op"] == "command"
            && (admission_token.len() != 64 || value["admission_token"] != admission_token)
          {
            json!({"ok":false,"error":"dispatcher_admission_required"})
          } else if value["node"]
            .as_str()
            .and_then(|node| graph.indices.get(node))
            .is_some_and(|index| {
              pending_inference_replies
                .iter()
                .any(|pending| pending.key.0 == *index)
            })
          {
            json!({"ok":false,"error":"inference_busy"})
          } else {
            match graph.input(&value, run_id, revision) {
              Ok(outputs) => json!({"ok":true,"outputs":outputs}),
              // Empty or warming resources are availability outcomes, not a failed
              // hardware callback. Preserve the code so the owner can avoid
              // permanently inhibiting a healthy run during bounded warm-up.
              Err(error) if error.downcast_ref::<ResourceFailure>().is_some() => {
                json!({"ok":false,"error":error.to_string(),"run_id":run_id,"revision":revision})
              }
              Err(_) => json!({"ok":false,"error":"native_graph_input_failed"}),
            }
          }
        } else {
          json!({"ok":false,"error":"invalid_request"})
        };
        if let Some(key) = graph.direct_submission.take() {
          pending_inference_replies.push(PendingInferenceReply {
            key,
            stream,
            bytes: None,
            written: 0,
            deadline: Instant::now() + Duration::from_secs(2),
          });
          continue;
        }
        let _ = write_graph_reply(&mut stream, &reply, graph.delivery_budget);
        drop(resource_reply);
      }
      None => {
        if inference {
          graph.capture_due(run_id, revision);
          publish_vision(&mut vision_subscribers, &mut graph, run_id, revision);
        }
        let now = Instant::now();
        let until_capture = graph
          .sources
          .iter()
          .map(|source| source.next.saturating_duration_since(now))
          .chain([next_node_check.saturating_duration_since(now)])
          .min();
        wait_for_request_or_capture(
          &listener,
          if clients.is_empty() && vision_subscribers.is_empty() && pending_inference_replies.is_empty() && !graph.sdk_poll_pending() && !graph.nodes.iter().any(|node| matches!(&node.node,GraphImplementation::Media(lane) if lane.busy) || matches!(&node.node,GraphImplementation::Inference{worker} if worker.inflight.is_some())) {
            until_capture
          } else {
            Some(
              until_capture
                .unwrap_or(Duration::from_millis(2))
                .min(Duration::from_millis(2)),
            )
          },
        )?;
      }
    }
  }
  Ok(())
}
#[repr(C)]
struct Api {
  abi_version: u32,
  struct_size: u32,
  create: Option<unsafe extern "C" fn(*const u8, usize, *const Host, *mut *mut c_void) -> i32>,
  start: Option<unsafe extern "C" fn(*mut c_void) -> i32>,
  input: Option<unsafe extern "C" fn(*mut c_void, *const u8, usize) -> i32>,
  health: Option<unsafe extern "C" fn(*mut c_void) -> i32>,
  stop: Option<unsafe extern "C" fn(*mut c_void) -> i32>,
  destroy: Option<unsafe extern "C" fn(*mut c_void)>,
}
#[repr(C)]
struct ApiV2 {
  abi_version: u32,
  struct_size: u32,
  create: Option<unsafe extern "C" fn(*const u8, usize, *const HostV2, *mut *mut c_void) -> i32>,
  start: Option<unsafe extern "C" fn(*mut c_void) -> i32>,
  observe: Option<unsafe extern "C" fn(*mut c_void, *const u8, usize) -> i32>,
  command: Option<unsafe extern "C" fn(*mut c_void, *const u8, usize) -> i32>,
  health: Option<unsafe extern "C" fn(*mut c_void) -> i32>,
  stop: Option<unsafe extern "C" fn(*mut c_void, *const u8, usize) -> i32>,
  destroy: Option<unsafe extern "C" fn(*mut c_void)>,
}
/// Inspect the exported ABI in a short-lived process before admitting a release.
pub(super) fn probe(library: &Path) -> Result<&'static str, Box<dyn Error>> {
  if !library.is_absolute() || library.extension().is_none_or(|ext| ext != "so") {
    return Err("native adapter requires an absolute .so".into());
  }
  let name = CString::new(library.as_os_str().as_encoded_bytes())?;
  let module = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
  if module.is_null() {
    return Err("native adapter library load failed".into());
  }
  let result = (|| {
    let v3_symbol = unsafe { libc::dlsym(module, c"isos_node_v3".as_ptr()) };
    if !v3_symbol.is_null() {
      let entry: unsafe extern "C" fn() -> *const crate::media::ApiV3 =
        unsafe { mem::transmute(v3_symbol) };
      let api = unsafe { entry().as_ref() }.ok_or("native v3 API missing")?;
      if api.abi_version != 3
        || api.struct_size < mem::size_of::<crate::media::ApiV3>() as u32
        || api.create.is_none()
        || api.start.is_none()
        || api.observe.is_none()
        || api.input.is_none()
        || api.health.is_none()
        || api.stop.is_none()
        || api.destroy.is_none()
      {
        return Err("native v3 ABI invalid");
      }
      return Ok("isos_node_v3");
    }
    let v2_symbol = unsafe { libc::dlsym(module, c"isos_node_v2".as_ptr()) };
    if !v2_symbol.is_null() {
      let entry: unsafe extern "C" fn() -> *const ApiV2 = unsafe { mem::transmute(v2_symbol) };
      let api = unsafe { entry() };
      if api.is_null()
        || unsafe { (*api).abi_version != 2 || (*api).struct_size < mem::size_of::<ApiV2>() as u32 }
      {
        return Err("native v2 ABI version or table size mismatch");
      }
      if unsafe {
        (*api).create.is_none()
          || (*api).start.is_none()
          || (*api).observe.is_none()
          || (*api).command.is_none()
          || (*api).health.is_none()
          || (*api).stop.is_none()
          || (*api).destroy.is_none()
      } {
        return Err("native v2 ABI callback missing");
      }
      return Ok("isos_node_v2");
    }
    let symbol = unsafe { libc::dlsym(module, c"isos_node_v1".as_ptr()) };
    if symbol.is_null() {
      return Err("native ABI symbol missing");
    }
    let entry: unsafe extern "C" fn() -> *const Api = unsafe { mem::transmute(symbol) };
    let api = unsafe { entry() };
    if api.is_null()
      || unsafe { (*api).abi_version != 1 || (*api).struct_size < mem::size_of::<Api>() as u32 }
    {
      return Err("native ABI version or table size mismatch");
    }
    if unsafe {
      (*api).create.is_none()
        || (*api).start.is_none()
        || (*api).input.is_none()
        || (*api).health.is_none()
        || (*api).stop.is_none()
        || (*api).destroy.is_none()
    } {
      return Err("native ABI callback missing");
    }
    Ok("isos_node_v1")
  })();
  unsafe { libc::dlclose(module) };
  result.map_err(Into::into)
}
extern "C" fn emit(context: *mut c_void, bytes: *const u8, len: usize) -> i32 {
  if context.is_null() || bytes.is_null() {
    return -1;
  }
  let outputs = unsafe { &mut *(context as *mut OutputState) };
  if len > outputs.limit
    || outputs.values.len() >= 256
    || outputs.bytes.saturating_add(len) > outputs.limit
  {
    return -1;
  }
  let payload = unsafe { std::slice::from_raw_parts(bytes, len) };
  let Ok(decoded) = crate::pool_runtime::decoded_bound(payload) else {
    return -1;
  };
  let Some(decoded_total) = outputs.decoded_bytes.checked_add(decoded) else {
    return -1;
  };
  if decoded_total > outputs.workspace_limit {
    return -1;
  }
  let Ok(value) = serde_json::from_slice::<Value>(payload) else {
    return -1;
  };
  outputs.decoded_bytes = decoded_total;
  outputs.bytes += len;
  outputs.values.push(value);
  0
}
extern "C" fn log(context: *mut c_void, severity: u32, bytes: *const u8, len: usize) {
  if context.is_null() || bytes.is_null() || len > 4096 {
    return;
  }
  let diagnostics = unsafe { &(*context.cast::<OutputState>()).diagnostics };
  if let Some(log) = diagnostics {
    log.native(severity, unsafe { std::slice::from_raw_parts(bytes, len) });
  }
}

struct OutputState {
  diagnostics: Option<NodeDiagnostics>,
  limit: usize,
  workspace_limit: usize,
  decoded_bytes: usize,
  values: Vec<Value>,
  bytes: usize,
  stop_proof: Option<Value>,
}

extern "C" fn stop_proof(context: *mut c_void, bytes: *const u8, len: usize) -> i32 {
  if context.is_null() || bytes.is_null() || len > 16 * 1024 {
    return -1;
  }
  let Some(proof) =
    serde_json::from_slice::<Value>(unsafe { std::slice::from_raw_parts(bytes, len) }).ok()
  else {
    return -1;
  };
  let state = unsafe { &mut *(context as *mut OutputState) };
  if state.stop_proof.is_some() {
    return -1;
  }
  state.stop_proof = Some(proof);
  0
}

pub(super) struct NativeNode {
  library: *mut c_void,
  api: *const Api,
  api_v2: *const ApiV2,
  handle: *mut c_void,
  outputs: mem::ManuallyDrop<Box<OutputState>>,
  input_limit: usize,
  _host: mem::ManuallyDrop<Box<Host>>,
  _host_v2: mem::ManuallyDrop<Option<Box<HostV2>>>,
  run_id: String,
  revision: String,
  actuator: Option<String>,
  stopped: bool,
  last_health: Cell<i32>,
}
impl NativeNode {
  pub(super) fn open(library: &Path, config: &[u8]) -> Result<Self, Box<dyn Error>> {
    if !library.is_absolute()
      || library.extension().is_none_or(|ext| ext != "so")
      || config.len() > 64 * 1024
    {
      return Err("invalid native node input".into());
    }
    let config_value: Value = serde_json::from_slice(config)?;
    let limits = &config_value;
    let output_limit = limits["instance"]["max_output_bytes"]
      .as_u64()
      .and_then(|bytes| usize::try_from(bytes).ok())
      .unwrap_or(MAX_GRAPH_DELIVERY_BYTES);
    let input_limit = limits["instance"]["max_input_bytes"]
      .as_u64()
      .and_then(|bytes| usize::try_from(bytes).ok())
      .unwrap_or(MAX_GRAPH_DELIVERY_BYTES);
    if output_limit > isize::MAX as usize || input_limit > isize::MAX as usize {
      return Err("native node bounds invalid".into());
    }
    let workspace_limit = output_limit
      .checked_mul(4)
      .and_then(|bytes| bytes.checked_add(65536))
      .filter(|bytes| *bytes <= isize::MAX as usize)
      .ok_or("native output workspace bound invalid")?;
    let name = CString::new(library.as_os_str().as_encoded_bytes())?;
    let module = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if module.is_null() {
      return Err("native library load failed".into());
    }
    let v2 =
      config_value["instance"]["node"]["adapter"]["settings"]["service_instance"].is_string();
    let symbol = unsafe {
      libc::dlsym(
        module,
        if v2 {
          c"isos_node_v2".as_ptr()
        } else {
          c"isos_node_v1".as_ptr()
        },
      )
    };
    if symbol.is_null() {
      unsafe {
        libc::dlclose(module);
      }
      return Err("native ABI symbol missing".into());
    }
    let entry: unsafe extern "C" fn() -> *const c_void = unsafe { mem::transmute(symbol) };
    let table = unsafe { entry() };
    let api = if v2 { ptr::null() } else { table.cast::<Api>() };
    let api_v2 = if v2 {
      table.cast::<ApiV2>()
    } else {
      ptr::null()
    };
    if table.is_null()
      || (!v2
        && unsafe { (*api).abi_version != 1 || (*api).struct_size < mem::size_of::<Api>() as u32 })
      || (v2
        && unsafe {
          (*api_v2).abi_version != 2 || (*api_v2).struct_size < mem::size_of::<ApiV2>() as u32
        })
    {
      unsafe {
        libc::dlclose(module);
      }
      return Err("native ABI version or table size mismatch".into());
    }
    if !v2
      && unsafe {
        (*api).create.is_none()
          || (*api).start.is_none()
          || (*api).input.is_none()
          || (*api).health.is_none()
          || (*api).stop.is_none()
          || (*api).destroy.is_none()
      }
      || v2
        && unsafe {
          (*api_v2).create.is_none()
            || (*api_v2).start.is_none()
            || (*api_v2).observe.is_none()
            || (*api_v2).command.is_none()
            || (*api_v2).health.is_none()
            || (*api_v2).stop.is_none()
            || (*api_v2).destroy.is_none()
        }
    {
      unsafe {
        libc::dlclose(module);
      }
      return Err("native ABI callback missing".into());
    }
    let mut outputs = Box::new(OutputState {
      diagnostics: NodeDiagnostics::from_config(&config_value),
      limit: output_limit,
      workspace_limit,
      decoded_bytes: 0,
      values: Vec::new(),
      bytes: 0,
      stop_proof: None,
    });
    let host = Box::new(Host {
      abi_version: 1,
      struct_size: mem::size_of::<Host>() as u32,
      context: (&mut *outputs as *mut OutputState).cast(),
      emit,
      log,
    });
    let host_v2 = v2.then(|| {
      Box::new(HostV2 {
        abi_version: 2,
        struct_size: mem::size_of::<HostV2>() as u32,
        context: (&mut *outputs as *mut OutputState).cast(),
        emit,
        log,
        stop_proof,
      })
    });
    let mut handle = ptr::null_mut();
    let created = if v2 {
      unsafe {
        ((*api_v2).create.unwrap())(
          config.as_ptr(),
          config.len(),
          &**host_v2.as_ref().unwrap(),
          &mut handle,
        )
      }
    } else {
      unsafe { ((*api).create.unwrap())(config.as_ptr(), config.len(), &*host, &mut handle) }
    };
    if handle.is_null() {
      unsafe {
        libc::dlclose(module);
      }
      return Err("native node create failed".into());
    }
    let node = Self {
      library: module,
      api,
      api_v2,
      handle,
      outputs: mem::ManuallyDrop::new(outputs),
      input_limit,
      _host: mem::ManuallyDrop::new(host),
      _host_v2: mem::ManuallyDrop::new(host_v2),
      run_id: config_value["run_id"].as_str().unwrap_or("").into(),
      revision: config_value["revision"].as_str().unwrap_or("").into(),
      actuator: match config_value["instance"]["node"]["node_type"]
        .as_str()
        .unwrap_or("")
      {
        id if id.starts_with("eos.hardware.base.") => Some("base".into()),
        id if id.starts_with("eos.hardware.manipulator.") => Some("manipulator".into()),
        id if id.starts_with("eos.hardware.gripper.") => Some("gripper".into()),
        id if id.starts_with("eos.hardware.torso.") => Some("torso".into()),
        id if id.starts_with("eos.hardware.gimbal.") => Some("gimbal".into()),
        _ => None,
      },
      stopped: false,
      last_health: Cell::new(1),
    };
    // Even a failed create can return a live partial instance. Its host context
    // and code remain borrowed until the same Stop boundary proves release.
    if created != 0 {
      return Err(node.open_failure("native node create failed"));
    }
    let started = if v2 {
      unsafe { ((*api_v2).start.unwrap())(handle) }
    } else {
      unsafe { ((*api).start.unwrap())(handle) }
    };
    if started != 0 {
      return Err(node.open_failure("native node start failed"));
    }
    Ok(node)
  }
  fn open_failure(mut self, reason: &'static str) -> Box<dyn Error> {
    if self.stop() {
      // Drop destroys the instance and unloads only after confirmed Stop.
      reason.into()
    } else {
      // The owner will contain the failed worker process. Keep every borrowed
      // host object and the library mapped until that process actually exits.
      mem::forget(self);
      format!("{reason}: stop unconfirmed").into()
    }
  }
  pub(super) fn health(&self) -> i32 {
    let status = if self.api_v2.is_null() {
      unsafe { ((*self.api).health.unwrap())(self.handle) }
    } else {
      unsafe { ((*self.api_v2).health.unwrap())(self.handle) }
    };
    self.last_health.set(status);
    status
  }
  fn input_routed(&mut self, value: &Value, payload: &Value) -> Result<Vec<Value>, Box<dyn Error>> {
    let mut metadata = value.clone();
    metadata
      .as_object_mut()
      .ok_or("native input envelope invalid")?
      .remove("payload");
    let mut bytes = serde_json::to_vec(&metadata)?;
    if bytes.pop() != Some(b'}') {
      return Err("native input envelope invalid".into());
    }
    if bytes.len() > 1 {
      bytes.push(b',');
    }
    bytes.extend_from_slice(b"\"payload\":");
    serde_json::to_writer(&mut bytes, payload)?;
    bytes.push(b'}');
    self.input_bytes(value, &bytes)
  }
  fn input_raw(&mut self, value: &Value, payload: &[u8]) -> Result<Vec<Value>, Box<dyn Error>> {
    let mut metadata = value.clone();
    metadata
      .as_object_mut()
      .ok_or("native input envelope invalid")?
      .remove("payload");
    let mut bytes = serde_json::to_vec(&metadata)?;
    if bytes.pop() != Some(b'}') {
      return Err("native input envelope invalid".into());
    }
    if bytes.len() > 1 {
      bytes.push(b',');
    }
    bytes.extend_from_slice(b"\"payload\":");
    bytes.extend_from_slice(payload);
    bytes.push(b'}');
    self.input_bytes(value, &bytes)
  }
  pub(super) fn input(&mut self, value: &Value) -> Result<Vec<Value>, Box<dyn Error>> {
    let bytes = serde_json::to_vec(value)?;
    self.input_bytes(value, &bytes)
  }
  fn input_bytes(&mut self, value: &Value, bytes: &[u8]) -> Result<Vec<Value>, Box<dyn Error>> {
    if bytes.len() > self.input_limit {
      return Err("native input too large".into());
    }
    self.outputs.values.clear();
    self.outputs.bytes = 0;
    self.outputs.decoded_bytes = 0;
    let status = if self.api_v2.is_null() {
      unsafe { ((*self.api).input.unwrap())(self.handle, bytes.as_ptr(), bytes.len()) }
    } else if value["op"] == "observe" {
      unsafe { ((*self.api_v2).observe.unwrap())(self.handle, bytes.as_ptr(), bytes.len()) }
    } else if value["op"] == "command" && self.actuator.is_some() {
      unsafe { ((*self.api_v2).command.unwrap())(self.handle, bytes.as_ptr(), bytes.len()) }
    } else {
      return Err("v2 command requires an EOS Dispatcher reservation".into());
    };
    if status != 0 {
      return Err("native input failed".into());
    }
    Ok(mem::take(&mut self.outputs.values))
  }
  pub(super) fn stop(&mut self) -> bool {
    if self.stopped {
      return true;
    }
    self.stopped = if self.api_v2.is_null() {
      (unsafe { ((*self.api).stop.unwrap())(self.handle) }) == 0
    } else {
      self.outputs.stop_proof = None;
      let request = json!({"run_id":self.run_id,"revision":self.revision,"stop_epoch":1});
      let Ok(bytes) = serde_json::to_vec(&request) else {
        return false;
      };
      let status =
        unsafe { ((*self.api_v2).stop.unwrap())(self.handle, bytes.as_ptr(), bytes.len()) };
      status == 0
        && self.outputs.stop_proof.as_ref().is_some_and(|proof| {
          proof["run_id"] == self.run_id
            && proof["revision"] == self.revision
            && proof["outcome"] == "stopped"
            && self
              .actuator
              .as_ref()
              .is_none_or(|actuator| proof["actuators"][actuator] == "stopped")
        })
    };
    self.stopped
  }
}
impl Drop for NativeNode {
  fn drop(&mut self) {
    if self.stopped {
      unsafe {
        if self.api_v2.is_null() {
          ((*self.api).destroy.unwrap())(self.handle);
        } else {
          ((*self.api_v2).destroy.unwrap())(self.handle);
        }
        libc::dlclose(self.library);
        mem::ManuallyDrop::drop(&mut self._host_v2);
        mem::ManuallyDrop::drop(&mut self._host);
        mem::ManuallyDrop::drop(&mut self.outputs);
      }
    }
    // An unconfirmed instance may still call through its borrowed host table.
    // ManuallyDrop retains the contexts alongside the raw module/handle until
    // process containment; skipping destroy alone would still free the boxes.
  }
}
#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn capture_backoff_is_bounded_and_clears_on_recovery() {
    let now = Instant::now();
    let mut clock = SourceClock {
      node: "eos/hardware/camera/input".into(),
      interval: Duration::from_millis(10),
      next: now,
      retry_delay: Duration::ZERO,
    };
    clock.observation_result(now, true);
    assert_eq!(clock.next, now + Duration::from_millis(100));
    for _ in 0..20 {
      clock.observation_result(now, true);
    }
    assert_eq!(clock.next, now + Duration::from_secs(2));
    clock.observation_result(now, false);
    assert_eq!(clock.retry_delay, Duration::ZERO);
  }

  #[test]
  fn native_failed_start_create_and_stop_retain_code_and_host_until_proven_cleanup() {
    for (case, create_failure, start_failure, stop_failure, null_handle) in [
      ("start_unconfirmed", false, true, true, false),
      ("create_unconfirmed", true, false, true, false),
      ("drop_unconfirmed", false, false, true, false),
      ("start_confirmed", false, true, false, false),
      ("create_confirmed", true, false, false, false),
      ("drop_confirmed", false, false, false, false),
      ("create_null", true, false, false, true),
    ] {
      let directory = tempfile::tempdir().unwrap();
      let source = directory.path().join("lifecycle.c");
      let library = directory.path().join("lifecycle.so");
      let destroyed = directory.path().join("destroyed");
      let unloaded = directory.path().join("unloaded");
      let stopped = directory.path().join("stopped");
      fs::write(&source, format!(r#"
#include "isos_node_v1.h"
#include <stdlib.h>
#include <stdio.h>
struct isos_node_handle {{ const isos_node_host_v1 *host; }};
static isos_node_handle *saved;
static void mark(const char *path) {{ FILE *file=fopen(path,"a"); if(file){{fputs("called",file);fclose(file);}} }}
static int32_t create(const uint8_t *c,size_t z,const isos_node_host_v1 *h,isos_node_handle **o) {{
  (void)c;(void)z;
  if({null_handle}){{*o=NULL;return -1;}}
  saved=calloc(1,sizeof(*saved)); saved->host=h; *o=saved; return {create_failure} ? -1 : 0;
}}
static int32_t start(isos_node_handle *n) {{(void)n;return {start_failure} ? -1 : 0;}}
static int32_t input(isos_node_handle *n,const uint8_t *b,size_t z) {{(void)n;(void)b;(void)z;return 0;}}
static int32_t health(isos_node_handle *n) {{return n ? 1 : 0;}}
static int32_t stop(isos_node_handle *n) {{(void)n;mark("{stop_path}");return {stop_failure} ? -1 : 0;}}
static void destroy(isos_node_handle *n) {{mark("{destroy_path}");free(n);saved=NULL;}}
__attribute__((destructor)) static void unload(void) {{mark("{unload_path}");}}
static const isos_node_api_v1 api={{1,sizeof(isos_node_api_v1),create,start,input,health,stop,destroy}};
const isos_node_api_v1 *isos_node_v1(void) {{return &api;}}
int retained_emit(void) {{
  const uint8_t output[]="{{\"port\":\"status\",\"payload\":{{\"alive\":true}}}}";
  if(!saved || !saved->host || saved->host->abi_version!=1) return -1;
  return saved->host->emit(saved->host->context,output,sizeof(output)-1);
}}
"#,
        null_handle=u8::from(null_handle), create_failure=u8::from(create_failure),
        start_failure=u8::from(start_failure), stop_failure=u8::from(stop_failure),
        stop_path=stopped.display(), destroy_path=destroyed.display(), unload_path=unloaded.display(),
      )).unwrap();
      let header = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/node");
      let build = std::process::Command::new("cc")
        .args(["-shared", "-fPIC", "-I"])
        .arg(header)
        .arg(&source)
        .arg("-o")
        .arg(&library)
        .output()
        .unwrap();
      assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
      );
      let result = NativeNode::open(&library, br#"{"run_id":"run","revision":"revision"}"#);
      if create_failure || start_failure {
        let error = result.err().unwrap().to_string();
        let expected = if create_failure {
          "native node create failed"
        } else {
          "native node start failed"
        };
        if stop_failure {
          assert_eq!(error, format!("{expected}: stop unconfirmed"), "{case}");
        } else {
          assert_eq!(error, expected, "{case}");
        }
      } else {
        let mut node = result.unwrap();
        assert_eq!(node.stop(), !stop_failure, "{case}");
        drop(node);
      }
      let retained = stop_failure && !null_handle;
      assert_eq!(stopped.exists(), !null_handle, "{case}");
      assert_eq!(destroyed.exists(), !retained && !null_handle, "{case}");
      assert_eq!(unloaded.exists(), !retained, "{case}");
      let name = CString::new(library.as_os_str().as_encoded_bytes()).unwrap();
      let module = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_NOLOAD) };
      assert_eq!(!module.is_null(), retained, "{case}");
      if retained {
        let symbol = unsafe { libc::dlsym(module, c"retained_emit".as_ptr()) };
        assert!(!symbol.is_null());
        let callback: unsafe extern "C" fn() -> i32 = unsafe { mem::transmute(symbol) };
        assert_eq!(
          unsafe { callback() },
          0,
          "borrowed host/context must remain live: {case}"
        );
        // Balance only RTLD_NOLOAD's temporary reference. The original module
        // and live handle intentionally remain until this test process exits.
        unsafe {
          libc::dlclose(module);
        }
        assert!(!unloaded.exists(), "{case}");
      }
    }
  }

  #[derive(serde::Deserialize)]
  struct SdkSettings {
    mode: String,
  }
  impl eos_node_interface::Settings for SdkSettings {
    fn schema() -> Value {
      json!({"type":"object","additionalProperties":false,"required":["mode"],
        "properties":{"mode":{"type":"string","enum":["emit","fail","startup","start_fail","overflow","stop_retry","create_panic","start_panic","input_panic","stop_panic","background","batch","poll"]}}})
    }
  }
  #[derive(serde::Serialize, serde::Deserialize)]
  struct SdkPayload {
    value: i32,
  }
  impl eos_node_interface::Payload for SdkPayload {
    fn datatype() -> eos_node_interface::Datatype {
      eos_node_interface::Datatype::local(
        "vendor.fixture.state@v0.2",
        json!({"type":"object","additionalProperties":false,"required":["value"],"properties":{"value":{"type":"integer"}}}),
        128,
      )
    }
  }
  struct SdkFixture {
    mode: String,
    output: eos_node_interface::Publisher,
    stop_attempts: usize,
    pending: Option<SdkPayload>,
  }
  impl eos_node_interface::Node for SdkFixture {
    type Settings = SdkSettings;
    fn metadata() -> Value {
      json!({"id":"eos.fixture.sdk.transform@v0.2","capabilities":["eos_sdk_poll_v1"]})
    }
    fn declare(setup: &mut eos_node_interface::Setup) -> eos_node_interface::Result<()> {
      setup.input::<SdkPayload>("data")?;
      setup.deferred_input::<SdkPayload>("deferred")?;
      setup.output::<SdkPayload>("data")
    }
    fn create(
      settings: SdkSettings,
      runtime: eos_node_interface::Runtime,
    ) -> eos_node_interface::Result<Self> {
      if settings.mode == "create_panic" {
        panic!("fixture create panic");
      }
      Ok(Self {
        mode: settings.mode,
        output: runtime.output("data")?,
        stop_attempts: 0,
        pending: None,
      })
    }
    fn start(&mut self) -> eos_node_interface::Result<()> {
      if self.mode == "start_panic" {
        panic!("fixture start panic");
      }
      if self.mode == "start_fail" {
        return Err(eos_node_interface::SdkError("fixture_start_failure".into()));
      }
      if self.mode == "startup" {
        self
          .output
          .publish(&SdkPayload { value: 1 }, Duration::ZERO)?;
      }
      Ok(())
    }
    fn input(&mut self, _: &str, payload: Value) -> eos_node_interface::Result<()> {
      if self.mode == "input_panic" {
        panic!("fixture input panic");
      }
      if self.mode == "fail" {
        return Err(eos_node_interface::SdkError(
          "fixture_callback_failure".into(),
        ));
      }
      if self.mode == "background" {
        let publisher = self.output.clone();
        return std::thread::spawn(move || {
          publisher.publish(&SdkPayload { value: 1 }, Duration::ZERO)
        })
        .join()
        .unwrap();
      }
      let payload: SdkPayload = serde_json::from_value(payload)?;
      if self.mode == "poll" {
        self.pending = Some(payload);
        return Ok(());
      }
      for _ in 0..match self.mode.as_str() {
        "overflow" => 65,
        "batch" => 2,
        _ => 1,
      } {
        self.output.publish(
          &SdkPayload {
            value: payload.value * 2,
          },
          Duration::ZERO,
        )?;
      }
      Ok(())
    }
    fn poll(&mut self) -> eos_node_interface::Result<bool> {
      if let Some(payload) = self.pending.take() {
        self.output.publish(
          &SdkPayload {
            value: payload.value * 2,
          },
          Duration::ZERO,
        )?;
      }
      Ok(false)
    }
    fn stop(&mut self) -> eos_node_interface::Result<()> {
      self.pending = None;
      self.stop_attempts += 1;
      if self.mode == "stop_panic" {
        panic!("fixture stop panic");
      }
      if self.mode == "stop_retry" && self.stop_attempts == 1 {
        return Err(eos_node_interface::SdkError(
          "fixture_stop_unconfirmed".into(),
        ));
      }
      Ok(())
    }
  }
  fn sdk_fixture(mode: &str) -> Result<SdkNode, Box<dyn Error>> {
    let compiled = eos_node_interface::CompiledNode::compile::<SdkFixture>()?;
    SdkNode::open(
      &compiled,
      json!({"mode":mode}),
      "eos/fixture/sdk/transform",
      65536,
    )
  }
  #[test]
  fn sdk_owner_host_validates_delivers_and_fences_failure_and_stop() {
    let mut node = GraphImplementation::Sdk(Box::new(sdk_fixture("emit").unwrap()));
    assert_eq!(node.health(), 1);
    assert!(node
      .input(&json!({"port":"unknown","payload":{"value":2}}))
      .is_err());
    assert!(node
      .input(&json!({"port":"data","payload":{"value":"wrong"}}))
      .is_err());
    assert_eq!(node.health(), 1);
    assert_eq!(
      node
        .input(&json!({"target_port":"data","payload":{"value":7}}))
        .unwrap(),
      vec![json!({"port":"data","payload":{"value":14}})]
    );
    assert!(node.stop());
    assert_eq!(node.health(), 0);
    assert!(node
      .input(&json!({"port":"data","payload":{"value":7}}))
      .is_err());
    for mode in ["fail", "overflow", "input_panic", "background"] {
      let mut node = GraphImplementation::Sdk(Box::new(sdk_fixture(mode).unwrap()));
      assert!(node
        .input(&json!({"port":"data","payload":{"value":7}}))
        .is_err());
      assert_eq!(node.health(), 0);
      assert!(node.stop());
    }
    assert!(sdk_fixture("startup")
      .err()
      .unwrap()
      .to_string()
      .contains("sdk_startup_output_unsupported"));
    assert!(sdk_fixture("start_fail")
      .err()
      .unwrap()
      .to_string()
      .contains("fixture_start_failure"));
    for mode in ["create_panic", "start_panic"] {
      assert!(sdk_fixture(mode)
        .err()
        .unwrap()
        .to_string()
        .contains("panicked"));
    }
    let mut panic_stop = sdk_fixture("stop_panic").unwrap();
    assert!(!panic_stop.stop());
    assert!(!panic_stop.host.as_ref().unwrap().ready());
    drop(panic_stop);
    let definition = eos_node_interface::CompiledNode::compile::<SdkFixture>().unwrap();
    let mut tiny = SdkNode::open(&definition, json!({"mode":"emit"}), "tiny", 1).unwrap();
    assert!(tiny
      .input(&json!({"port":"data","payload":{"value":7}}))
      .is_err());
    assert!(!tiny.host.as_ref().unwrap().ready());
    let metadata_only = eos_node_interface::CompiledNode::declaration(
      json!({"id":"eos.fixture.sdk.unavailable@v0.2"}),
    )
    .unwrap();
    assert!(SdkNode::open(&metadata_only, json!({}), "unavailable", 65536).is_err());
    let mut batch = sdk_fixture("batch").unwrap();
    assert_eq!(
      batch
        .input(&json!({"port":"data","payload":{"value":7}}))
        .unwrap()
        .len(),
      2
    );
    let mut retry = sdk_fixture("stop_retry").unwrap();
    assert!(!retry.stop());
    assert!(!retry.host.as_ref().unwrap().ready());
    assert!(retry.stop());
  }
  #[test]
  fn sdk_deferred_input_only_publishes_during_poll() {
    let input = json!({"port":"deferred","payload":{"value":7}});
    let mut deferred = sdk_fixture("poll").unwrap();
    assert!(deferred.input(&input).unwrap().is_empty());
    assert_eq!(
      deferred.poll().unwrap().unwrap(),
      vec![json!({"port":"data","payload":{"value":14}})]
    );
    assert!(deferred.poll().is_none());
    let mut synchronous = sdk_fixture("emit").unwrap();
    assert_eq!(
      synchronous.input(&input).unwrap_err().to_string(),
      "sdk_deferred_input_output_unsupported"
    );
    assert!(synchronous.poll().is_none());
    assert!(synchronous.drain().unwrap().is_empty());
  }
  struct SdkPoolFixture;
  impl eos_node_interface::Node for SdkPoolFixture {
    type Settings = SdkSettings;
    fn metadata() -> Value {
      json!({"id":"eos.fixture.sdk.pool@v0.2"})
    }
    fn declare(setup: &mut eos_node_interface::Setup) -> eos_node_interface::Result<()> {
      setup.pool(
        "sample",
        eos_node_interface::PoolRequirement {
          type_id: "image_frame@v0.2".into(),
          max_sample_bytes: 128,
          access: eos_node_interface::PoolAccess::Read,
        },
      )
    }
    fn create(_: SdkSettings, _: eos_node_interface::Runtime) -> eos_node_interface::Result<Self> {
      panic!("unbound owner pool requirements must reject before construction")
    }
    fn input(&mut self, _: &str, _: Value) -> eos_node_interface::Result<()> {
      Ok(())
    }
  }
  #[test]
  fn sdk_owner_rejects_pool_dependencies_before_factory_construction() {
    let definition = eos_node_interface::CompiledNode::compile::<SdkPoolFixture>().unwrap();
    let error = SdkNode::open(&definition, json!({"mode":"emit"}), "pool", 65536)
      .err()
      .unwrap();
    assert!(error.to_string().contains("sdk_pool_runtime_unavailable"));
  }
  struct StopSentinel {
    allow_stop: AtomicBool,
    dropped: AtomicBool,
  }
  static SDK_STOP_SENTINEL: std::sync::Mutex<Option<Arc<StopSentinel>>> =
    std::sync::Mutex::new(None);
  struct RetainedSdk(Arc<StopSentinel>);
  impl Drop for RetainedSdk {
    fn drop(&mut self) {
      self.0.dropped.store(true, Ordering::Release);
    }
  }
  impl eos_node_interface::Node for RetainedSdk {
    type Settings = SdkSettings;
    fn metadata() -> Value {
      json!({"id":"eos.fixture.sdk.retained@v0.2"})
    }
    fn declare(_: &mut eos_node_interface::Setup) -> eos_node_interface::Result<()> {
      Ok(())
    }
    fn create(_: SdkSettings, _: eos_node_interface::Runtime) -> eos_node_interface::Result<Self> {
      Ok(Self(SDK_STOP_SENTINEL.lock().unwrap().take().unwrap()))
    }
    fn input(&mut self, _: &str, _: Value) -> eos_node_interface::Result<()> {
      Ok(())
    }
    fn stop(&mut self) -> eos_node_interface::Result<()> {
      if self.0.allow_stop.load(Ordering::Acquire) {
        Ok(())
      } else {
        Err(eos_node_interface::SdkError(
          "resource_stop_unconfirmed".into(),
        ))
      }
    }
  }
  #[test]
  fn sdk_unconfirmed_stop_retains_live_resource_until_process_containment() {
    let definition = eos_node_interface::CompiledNode::compile::<RetainedSdk>().unwrap();
    let make = || {
      let sentinel = Arc::new(StopSentinel {
        allow_stop: AtomicBool::new(false),
        dropped: AtomicBool::new(false),
      });
      *SDK_STOP_SENTINEL.lock().unwrap() = Some(sentinel.clone());
      let node = SdkNode::open(&definition, json!({"mode":"emit"}), "retained", 65536).unwrap();
      (sentinel, node)
    };
    let (retained, mut node) = make();
    assert!(!node.stop());
    drop(node);
    assert!(
      !retained.dropped.load(Ordering::Acquire),
      "failed cleanup must retain live resources"
    );
    let (released, mut node) = make();
    assert!(!node.stop());
    released.allow_stop.store(true, Ordering::Release);
    assert!(node.stop());
    assert!(!released.dropped.load(Ordering::Acquire));
    drop(node);
    assert!(released.dropped.load(Ordering::Acquire));
  }
  #[test]
  fn sdk_callback_outputs_follow_existing_writer_pool_and_stop_boundary() {
    let config = ingest_config();
    let mut graph = NativeGraph::open(&config).unwrap();
    graph.nodes[0].node = GraphImplementation::Sdk(Box::new(sdk_fixture("emit").unwrap()));
    let request = json!({"source_node":"eos/hardware/custom/source","source_port":"status","payload":{"value":7}});
    graph
      .publish_external(&request, "run_1", &"a".repeat(64))
      .unwrap();
    let sample = graph
      .pools
      .latest("eos/pool/ingest/second", "data", Duration::from_secs(1))
      .unwrap();
    assert_eq!(sample["output"]["payload"], json!({"value":14}));
    assert!(graph.stop());
    assert!(graph
      .latest_output("eos/pool/ingest/second", "data")
      .is_none());
    assert_eq!(graph.health(), 0);
  }
  #[test]
  fn sdk_poll_completions_follow_existing_graph_routes_and_rearm_on_input() {
    let config = ingest_config();
    let mut graph = NativeGraph::open(&config).unwrap();
    graph.nodes[0].node = GraphImplementation::Sdk(Box::new(sdk_fixture("poll").unwrap()));
    let revision = "a".repeat(64);
    assert!(graph.sdk_poll_pending());
    graph.poll_sdk("run_1", &revision);
    assert!(!graph.sdk_poll_pending());
    for value in [7, 9] {
      let request = json!({"source_node":"eos/hardware/custom/source","source_port":"status","payload":{"value":value}});
      assert!(graph
        .publish_external(&request, "run_1", &revision)
        .unwrap()
        .is_empty());
      assert!(graph.sdk_poll_pending());
      graph.poll_sdk("run_1", &revision);
      assert!(!graph.sdk_poll_pending());
      let sample = graph
        .pools
        .latest("eos/pool/ingest/second", "data", Duration::from_secs(1))
        .unwrap();
      assert_eq!(sample["output"]["payload"], json!({"value":value * 2}));
    }
    let request = json!({"source_node":"eos/hardware/custom/source","source_port":"status","payload":{"value":11}});
    graph
      .publish_external(&request, "run_1", &revision)
      .unwrap();
    assert!(graph.sdk_poll_pending());
    assert!(graph.stop());
    assert!(!graph.sdk_poll_pending());
    graph.poll_sdk("run_1", &revision);
    assert!(graph
      .latest_output("eos/pool/ingest/second", "data")
      .is_none());
  }
  #[test]
  fn ordered_event_drain_keeps_sync_and_poll_publications_until_acknowledged() {
    let mut config = ingest_config();
    config["event_outputs"] = json!([{"node":"eos/pool/ingest/first","port":"data"},
      {"node":"eos/pool/ingest/second","port":"data"}]);
    let mut graph = NativeGraph::open(&config).unwrap();
    let revision = "a".repeat(64);
    let input = |value| json!({"source_node":"eos/hardware/custom/source","source_port":"status","payload":{"value":value}});
    let first = graph
      .publish_external(&input(7), "run_1", &revision)
      .unwrap();
    assert_eq!(first.len(), 2);
    assert!(graph
      .event_drain
      .drain(1, "run_1", &revision, graph.delivery_budget)
      .is_err());
    let drain = graph
      .event_drain
      .drain(0, "run_1", &revision, graph.delivery_budget)
      .unwrap();
    let outputs = drain["outputs"].as_array().unwrap();
    assert_eq!(outputs.len(), 2);
    assert_eq!(outputs[0]["node"], "eos/pool/ingest/first");
    assert_eq!(outputs[1]["node"], "eos/pool/ingest/second");
    assert_eq!(outputs[1]["sequence"], 2);
    assert_eq!(
      graph
        .event_drain
        .drain(0, "run_1", &revision, graph.delivery_budget)
        .unwrap(),
      drain
    );

    assert!(graph.nodes[0].node.stop());
    graph.nodes[0].node = GraphImplementation::Sdk(Box::new(sdk_fixture("poll").unwrap()));
    assert!(graph
      .publish_external(&input(9), "run_1", &revision)
      .unwrap()
      .is_empty());
    graph.poll_sdk("run_1", &revision);
    let combined = graph
      .event_drain
      .drain(1, "run_1", &revision, graph.delivery_budget)
      .unwrap();
    let outputs = combined["outputs"].as_array().unwrap();
    assert_eq!(outputs.len(), 3);
    assert_eq!(
      outputs
        .iter()
        .map(|value| value["sequence"].as_u64().unwrap())
        .collect::<Vec<_>>(),
      vec![2, 3, 4]
    );
    assert_eq!(outputs[0]["output"]["payload"], json!({"value":7}));
    assert_eq!(outputs[1]["output"]["payload"], json!({"value":18}));
    assert_eq!(outputs[2]["output"]["payload"], json!({"value":18}));
    assert!(graph
      .event_drain
      .drain(4, "run_1", &revision, graph.delivery_budget)
      .unwrap()["outputs"]
      .as_array()
      .unwrap()
      .is_empty());
    assert!(graph.stop());
    assert!(graph
      .event_drain
      .drain(4, "run_1", &revision, graph.delivery_budget)
      .is_err());
  }
  fn ingest_config() -> Value {
    json!({"run_id":"run_1","revision":"a".repeat(64),
      "nodes":[{"path":"eos/pool/ingest/first","builtin":"pool_ingest","node":{}},{"path":"eos/pool/ingest/second","builtin":"pool_ingest","node":{}}],
      "external_sources":[{"node":"eos/hardware/custom/source","port":"status"}],
      "edges":[{"source":"eos/hardware/custom/source","output":"status","target":"eos/pool/ingest/first","input":"data"},{"source":"eos/pool/ingest/first","output":"data","target":"eos/pool/ingest/second","input":"data"}],
      "pools":{"state":{"kind":"status","source_node":"eos/pool/ingest/second","source_port":"data","type_id":"vendor.fixture.state@v0.2","max_sample_bytes":128,"capacity_bytes":512}},
      "output_types":[{"node":"eos/hardware/custom/source","port":"status","data_type":"vendor.fixture.state@v0.2"},{"node":"eos/pool/ingest/first","port":"data","data_type":"vendor.fixture.state@v0.2"},{"node":"eos/pool/ingest/second","port":"data","data_type":"vendor.fixture.state@v0.2"}],
      "data_types":[{"id":"vendor.fixture.state@v0.2","version":"0.2","purpose":"test status","media_type":"application/json","codec":"json_v1","schema":{"type":"object","additionalProperties":false,"required":["value"],"properties":{"value":{"type":"integer"}}},"max_payload_bytes":128}]})
  }
  #[test]
  fn ingest_forwards_exact_data_fences_direct_input_and_invalidates_descendants() {
    let config = ingest_config();
    let mut graph = NativeGraph::open(&config).unwrap();
    let request = json!({"source_node":"eos/hardware/custom/source","source_port":"status","payload":{"value":7}});
    let output = graph
      .publish_external(&request, "run_1", &"a".repeat(64))
      .unwrap();
    assert_eq!(output.len(), 2);
    let published = graph
      .pools
      .latest(
        "eos/hardware/custom/source",
        "status",
        Duration::from_secs(1),
      )
      .unwrap();
    let received = graph
      .pools
      .latest("eos/pool/ingest/second", "data", Duration::from_secs(1))
      .unwrap();
    assert_eq!(received["output"]["payload"], request["payload"]);
    assert_eq!(received["origin"], published["origin"]);
    assert_eq!(received["origin"]["node"], "eos/hardware/custom/source");
    assert!(received["origin"]["source_time_ns"].is_null());
    assert!(graph
      .input(
        &json!({"node":"eos/pool/ingest/first","port":"data","payload":{"value":8}}),
        "run_1",
        &"a".repeat(64)
      )
      .unwrap_err()
      .to_string()
      .contains("requires_graph"));
    graph.invalidate_source("eos/hardware/custom/source");
    assert!(graph
      .pools
      .latest("eos/pool/ingest/second", "data", Duration::from_secs(1))
      .is_err());
    assert!(graph.failed_sources.contains("eos/pool/ingest/second"));
    graph
      .publish_external(&request, "run_1", &"a".repeat(64))
      .unwrap();
    assert!(!graph.failed_sources.contains("eos/pool/ingest/second"));
    graph.nodes[0].node.stop();
    assert!(graph
      .publish_external(&request, "run_1", &"a".repeat(64))
      .is_err());
  }
  #[test]
  fn snapshot_worker_warmup_is_fenced_availability_and_recovers() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("snapshot.sock");
    let worker_socket = socket.clone();
    let mut config = ingest_config();
    let reader = "eos/pool/status/body";
    config["admission_token"] = json!("c".repeat(64));
    config["nodes"].as_array_mut().unwrap().push(json!({"path":reader,"builtin":"pool_export","node":{"node_type":"eos.pool.status.status_snapshot@v0.2","settings":{},"resources":{"body":{"pool":"state","access":"copy","max_borrowed_bytes":128,"max_copy_bytes":262144,"max_age_ms":1000}}}}));
    config["output_types"]
      .as_array_mut()
      .unwrap()
      .push(json!({"node":reader,"port":"snapshot","data_type":"robot_snapshot@v0.1"}));
    let worker = std::thread::spawn(move || {
      serve_graph(&worker_socket, "run_1", &"a".repeat(64), &config).unwrap()
    });
    for _ in 0..500 {
      if socket.exists() {
        break;
      }
      std::thread::sleep(Duration::from_millis(10));
    }
    let exchange = |mut request: Value| -> Value {
      request["run_id"] = json!("run_1");
      request["revision"] = json!("a".repeat(64));
      let mut stream = UnixStream::connect(&socket).unwrap();
      stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
      stream.write_all(request.to_string().as_bytes()).unwrap();
      stream.shutdown(std::net::Shutdown::Write).unwrap();
      let mut bytes = Vec::new();
      stream.read_to_end(&mut bytes).unwrap();
      serde_json::from_slice(&bytes).unwrap()
    };
    let warming = exchange(json!({"op":"observe","node":reader}));
    assert_eq!(warming["error"], "pool_snapshot_warming_up");
    assert_eq!(warming["run_id"], "run_1");
    let published = exchange(
      json!({"op":"pool_publish","admission_token":"c".repeat(64),"source_node":"eos/hardware/custom/source","source_port":"status","payload":{"value":7}}),
    );
    assert_eq!(published["ok"], true);
    let latest = |after: u64| {
      exchange(json!({"op":"latest_output","node":reader,"port":"snapshot","after_sequence":after}))
    };
    // Discovery is driven by ingest without waiting for an observe/start event.
    let initial = latest(0);
    let first = initial["sample"]["sequence"].as_u64().unwrap();
    let identity = &initial["sample"]["output"]["payload"]["snapshot_id"];
    assert!(identity.is_string());
    let ready = exchange(json!({"op":"observe","node":reader}));
    assert_eq!(ready["ok"], true);
    assert_eq!(
      ready["outputs"][0]["output"]["payload"]["members"][0]["payload"],
      json!({"value":7})
    );
    assert_eq!(
      &ready["outputs"][0]["output"]["payload"]["snapshot_id"],
      identity
    );
    assert!(latest(first)["sample"].is_null());
    assert_eq!(latest(0)["sample"]["sequence"], first);
    // Even identical sensor values carry fresh evidence when the cursor advances.
    let next = exchange(
      json!({"op":"pool_publish","admission_token":"c".repeat(64),"source_node":"eos/hardware/custom/source","source_port":"status","payload":{"value":7}}),
    );
    assert_eq!(next["ok"], true);
    let changed = latest(first);
    assert!(changed["sample"]["sequence"].as_u64().unwrap() > first);
    assert_ne!(
      &changed["sample"]["output"]["payload"]["snapshot_id"],
      identity
    );
    let mut stop = UnixStream::connect(&socket).unwrap();
    stop.write_all(b"stop\n").unwrap();
    stop.shutdown(std::net::Shutdown::Write).unwrap();
    let mut reply = Vec::new();
    stop.read_to_end(&mut reply).unwrap();
    worker.join().unwrap();
  }
  #[test]
  fn image_snapshot_bridges_cached_frame_without_capture() {
    let source = "eos/hardware/camera/front";
    let export = "eos/pool/vision/image";
    let config = json!({"run_id":"run_1","revision":"a".repeat(64),"nodes":[{"path":export,"builtin":"pool_export","node":{"node_type":"eos.pool.vision.image_snapshot@v0.2","resources":{"data":{"pool":"camera","access":"copy","max_age_ms":1000,"max_borrowed_bytes":2048,"max_copy_bytes":262144}}}}],"edges":[],"data_types":[],"external_sources":[{"node":source,"port":"frame"}],"output_types":[{"node":source,"port":"frame","data_type":"image_frame@v0.2"},{"node":export,"port":"frame","data_type":"image_frame@v0.2"}],"pools":{"camera":{"type_id":"image_frame@v0.2","source_node":source,"source_port":"frame","max_sample_bytes":2048,"capacity_bytes":4096,"max_age_ms":1000}}});
    let mut graph = NativeGraph::open(&config).unwrap();
    let payload = json!({"sample":{"source_time_ns":1,"clock":"simulation","sequence":1,"frame_id":"front"},"width_px":1,"height_px":1,"encoding":"rgb8","data":"AAEC"});
    graph
      .publish_external(
        &json!({"source_node":source,"source_port":"frame","payload":payload}),
        "run_1",
        &"a".repeat(64),
      )
      .unwrap();
    // A frame may pass the JSON schema but fail codec validation. It must
    // never replace the last good sample with the already encoded bytes.
    let mut bad = payload.clone();
    bad["sample"]["sequence"] = json!(2);
    bad["data"] = json!("AA==");
    let error = graph
      .publish_external(
        &json!({"source_node":source,"source_port":"frame","payload":bad}),
        "run_1",
        &"a".repeat(64),
      )
      .unwrap_err();
    assert!(error.to_string().contains("RGB frame dimensions mismatch"));
    let outputs = graph
      .input(
        &json!({"op":"observe","node":export}),
        "run_1",
        &"a".repeat(64),
      )
      .unwrap();
    assert_eq!(
      outputs[0]["output"],
      json!({"port":"frame","payload":payload})
    );
    assert!(graph.stop());
  }
  #[test]
  fn status_snapshot_combines_registered_pool_and_observes_without_capture() {
    let mut config = ingest_config();
    let reader = "eos/pool/status/body";
    config["nodes"].as_array_mut().unwrap().push(json!({"path":reader,"builtin":"pool_export","node":{"node_type":"eos.pool.status.status_snapshot@v0.2","settings":{"capabilities":{"controls":[]}},"resources":{"body":{"pool":"state","access":"copy","max_borrowed_bytes":128,"max_copy_bytes":262144,"max_age_ms":1000}}}}));
    config["output_types"]
      .as_array_mut()
      .unwrap()
      .push(json!({"node":reader,"port":"snapshot","data_type":"robot_snapshot@v0.1"}));
    let mut graph = NativeGraph::open(&config).unwrap();
    graph.publish_external(&json!({"source_node":"eos/hardware/custom/source","source_port":"status","payload":{"value":7}}),"run_1",&"a".repeat(64)).unwrap();
    let output = graph
      .input(
        &json!({"op":"observe","node":reader}),
        "run_1",
        &"a".repeat(64),
      )
      .unwrap();
    let snapshot = output.iter().find(|value| value["node"] == reader).unwrap();
    assert_eq!(snapshot["output"]["port"], "snapshot");
    assert_eq!(
      snapshot["output"]["payload"]["members"][0]["payload"],
      json!({"value":7})
    );
    assert_eq!(
      snapshot["output"]["payload"]["members"][0]["type_id"],
      "vendor.fixture.state@v0.2"
    );
    // A rate-limited export remains readable if the upstream source advances
    // ahead of its next scheduled delivery. Do not mix a new measurement into
    // the already published identity.
    graph
      .pools
      .publish(
        "eos/pool/ingest/second",
        "data",
        100,
        &json!({"payload":{"value":8}}),
      )
      .unwrap();
    let cached = graph.latest_after(reader, "snapshot", 0).unwrap();
    assert_eq!(
      cached["output"]["payload"]["members"][0]["payload"],
      json!({"value":7})
    );
    assert!(graph.stop());
    assert!(graph
      .input(
        &json!({"op":"observe","node":reader}),
        "run_1",
        &"a".repeat(64)
      )
      .is_err());
  }
  #[test]
  fn ingest_source_loss_invalidates_resource_export_cache_until_fresh_recovery() {
    let mut config = ingest_config();
    let export = "eos/pool/custom/export";
    config["nodes"].as_array_mut().unwrap().push(json!({"path":export,"builtin":"pool_export","node":{"resources":{"data":{"pool":"state","max_borrowed_bytes":128,"max_copy_bytes":65536,"max_age_ms":1000,"lease_ms":10000}}}}));
    config["output_types"]
      .as_array_mut()
      .unwrap()
      .push(json!({"node":export,"port":"data","data_type":"vendor.fixture.state@v0.2"}));
    let mut graph = NativeGraph::open(&config).unwrap();
    let request = json!({"source_node":"eos/hardware/custom/source","source_port":"status","payload":{"value":7}});
    assert_eq!(
      graph
        .publish_external(&request, "run_1", &"a".repeat(64))
        .unwrap()
        .len(),
      3
    );
    assert!(graph
      .pools
      .latest(export, "data", Duration::from_secs(1))
      .is_ok());
    let stale = json!({"node":"eos/pool/ingest/first","port":"data","payload":{"value":8}});
    assert!(graph
      .input_mode_at(
        &stale,
        "run_1",
        &"a".repeat(64),
        None,
        false,
        (Instant::now() - Duration::from_secs(2), None, None)
      )
      .is_err());
    assert!(graph.failed_sources.contains(export));
    assert!(graph
      .pools
      .latest(export, "data", Duration::from_secs(1))
      .is_err());
    graph
      .publish_external(&request, "run_1", &"a".repeat(64))
      .unwrap();
    graph.invalidate_source("eos/hardware/custom/source");
    assert!(graph.failed_sources.contains(export));
    assert!(graph
      .pools
      .latest(export, "data", Duration::from_secs(1))
      .is_err());
    graph
      .publish_external(&request, "run_1", &"a".repeat(64))
      .unwrap();
    assert!(!graph.failed_sources.contains(export));
    assert!(graph
      .pools
      .latest(export, "data", Duration::from_secs(1))
      .is_ok());
  }

  #[test]
  fn ingest_preserves_unknown_clock_receipt_age_through_chain_and_rejects_bad_routes() {
    let config = ingest_config();
    let mut graph = NativeGraph::open(&config).unwrap();
    let request = json!({"node":"eos/pool/ingest/first","port":"data","payload":{"value":7}});
    graph
      .input_mode_at(
        &request,
        "run_1",
        &"a".repeat(64),
        None,
        false,
        (Instant::now() - Duration::from_secs(61), None, None),
      )
      .unwrap();
    assert!(graph
      .pools
      .latest("eos/pool/ingest/second", "data", Duration::from_secs(60))
      .unwrap_err()
      .contains("Stale"));
    let mut invalid = config.clone();
    invalid["edges"][0]["source"] = json!("eos/pool/ingest/second");
    invalid["edges"][0]["output"] = json!("data");
    assert!(NativeGraph::open(&invalid).is_err());
    let mut invalid = config;
    invalid["edges"][0]["input"] = json!("wrong");
    assert!(NativeGraph::open(&invalid).is_err());
  }

  #[test]
  fn vision_frame_byte_limit_follows_admitted_payload_and_wire_range() {
    assert_eq!(vision_frame_limit(32 * 1024 * 1024), 24 * 1024 * 1024);
    assert!(vision_frame_limit(32 * 1024 * 1024) > 20 * 1024 * 1024);
    assert_eq!(vision_frame_limit(usize::MAX), u32::MAX as usize);
    let mut sample = json!({"sequence":1,"output":{"payload":{
      "width_px":2,"height_px":1,"encoding":"rgb8","data":"AQIDBAUG"}}});
    assert!(vision_packet(&sample, "run", "rev", "camera", 4).is_none());
    let packet = vision_packet(&sample, "run", "rev", "camera", 8).unwrap();
    assert_eq!(&packet[packet.len() - 6..], &[1, 2, 3, 4, 5, 6]);
    sample["output"]["payload"]["encoding"] = json!("jpeg");
    assert!(vision_packet(&sample, "run", "rev", "camera", 8).is_none());
  }

  #[test]
  fn emit_preflights_dense_json_and_cumulative_workspace() {
    let limit = 64 * 1024;
    let mut state = OutputState {
      diagnostics: None,
      limit,
      workspace_limit: 4 * limit + 65536,
      decoded_bytes: 0,
      values: Vec::new(),
      bytes: 0,
      stop_proof: None,
    };
    let context = (&mut state as *mut OutputState).cast();
    let dense = format!("[{}0]", "0,".repeat(4096));
    assert_eq!(emit(context, dense.as_ptr(), dense.len()), -1);
    assert!(state.values.is_empty());
    assert_eq!(state.decoded_bytes, 0);
    let image = serde_json::to_vec(&json!({"data":"A".repeat(16 * 1024)})).unwrap();
    assert_eq!(emit(context, image.as_ptr(), image.len()), 0);
    let prior_bytes = state.bytes;
    state.workspace_limit = state.decoded_bytes;
    assert_eq!(emit(context, b"{}".as_ptr(), 2), -1);
    assert_eq!(state.bytes, prior_bytes);
    assert_eq!(state.values.len(), 1);
  }

  #[test]
  fn deferred_graph_reply_uses_admitted_budget_above_legacy_media_limit() {
    let mut config = ingest_config();
    config["pool_budget_bytes"] = json!(1024 * 1024 * 1024u64);
    config["data_types"][0]["max_payload_bytes"] = json!(32 * 1024 * 1024);
    for output in config["output_types"].as_array_mut().unwrap() {
      output["max_sample_bytes"] = json!(32 * 1024 * 1024);
    }
    let mut graph = NativeGraph::open(&config).unwrap();
    let key = (0, 1);
    graph
      .direct_completions
      .insert(key, json!({"ok":true,"payload":"x".repeat(25*1024*1024)}));
    let (stream, _reader) = UnixStream::pair().unwrap();
    stream.set_nonblocking(true).unwrap();
    let mut pending = vec![PendingInferenceReply {
      key,
      stream,
      bytes: None,
      written: 0,
      deadline: Instant::now() + Duration::from_secs(10),
    }];
    flush_inference_replies(&mut pending, &mut graph);
    assert_eq!(pending.len(), 1);
    assert!(pending[0].bytes.as_ref().unwrap().len() > MAX_GRAPH_DELIVERY_BYTES);
    assert!(pending[0].written > 0);
  }

  #[test]
  fn graph_reply_batch_budget_matches_owner_plan_and_preflights_encoded_size() {
    let mut config = ingest_config();
    config["pool_budget_bytes"] = json!(128 * 1024 * 1024);
    let graph = NativeGraph::open(&config).unwrap();
    assert_eq!(
      graph.delivery_budget,
      eos_profile::pool::owner_reply_plan(&graph.output_limits)
        .unwrap()
        .0 as usize
    );
    let value = json!({"payload":"a\"b"});
    let encoded = serde_json::to_vec(&value).unwrap();
    assert_eq!(
      json_size_with_limit(&value, encoded.len()).unwrap(),
      encoded.len()
    );
    assert!(json_size_with_limit(&value, encoded.len() - 1).is_err());
  }

  #[test]
  fn graph_rpc_reply_rejects_oversized_batch_and_bounds_stalled_writer() {
    let (mut stream, mut reader) = UnixStream::pair().unwrap();
    let reply = json!({"payload":"x".repeat(4*1024*1024)});
    write_graph_reply(&mut stream, &reply, 1024).unwrap();
    let mut error = [0u8; 128];
    let count = reader.read(&mut error).unwrap();
    assert!(std::str::from_utf8(&error[..count])
      .unwrap()
      .contains("native_reply_batch_budget_exceeded"));
    let started = Instant::now();
    assert!(write_graph_reply(&mut stream, &reply, 8 * 1024 * 1024).is_err());
    assert!(started.elapsed() < Duration::from_secs(4));
  }

  #[test]
  fn pending_worker_request_wakes_before_next_capture_deadline() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("native.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let peer = std::thread::spawn(move || {
      std::thread::sleep(Duration::from_millis(20));
      std::os::unix::net::UnixStream::connect(socket).unwrap()
    });
    let started = Instant::now();
    wait_for_request_or_capture(&listener, Some(Duration::from_millis(500))).unwrap();
    assert!(started.elapsed() < Duration::from_millis(200));
    let _ = listener.accept().unwrap();
    peer.join().unwrap();
  }

  #[test]
  fn native_graph_delivery_budget_rejects_first_byte_over_limit() {
    let mut total = 0;
    assert!(account_delivery_bytes(&mut total, MAX_GRAPH_DELIVERY_BYTES).is_ok());
    assert_eq!(total, MAX_GRAPH_DELIVERY_BYTES);
    assert_eq!(
      account_delivery_bytes(&mut total, 1).unwrap_err(),
      "native graph delivery bytes exceeded"
    );
    assert_eq!(total, MAX_GRAPH_DELIVERY_BYTES);
  }
  #[test]
  fn v2_schedules_read_only_observations_and_requires_stop_proof() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("node.c");
    let library = directory.path().join("node.so");
    fs::write(&source, r#"
#include "isos_node.h"
#include <stdio.h>
#include <stdlib.h>
struct isos_node_v2_handle { const isos_node_host_v2 *host; unsigned sequence; };
static int32_t create(const uint8_t *c,size_t l,const isos_node_host_v2 *h,isos_node_v2_handle **o){(void)c;(void)l;*o=calloc(1,sizeof(**o));(*o)->host=h;return 0;}
static int32_t start(isos_node_v2_handle *n){return n?0:-1;}
static int32_t observe(isos_node_v2_handle *n,const uint8_t *b,size_t l){
  (void)b;(void)l;
  unsigned seq = ++n->sequence;
  char output[512];
  int count = snprintf(output,sizeof(output),
    "{\"port\":\"observation\",\"payload\":{\"sample\":{\"source_time_ns\":%u,\"clock\":\"simulation\","
    "\"sequence\":%u,\"frame_id\":\"arm\"},\"joint_names\":[\"joint\"],\"position_rad\":[0.9092974268256817],"
    "\"velocity_rad_s\":[0]}}",seq,seq);
  if (count < 0 || (size_t)count >= sizeof(output)) return -1;
  return n->host->emit(n->host->context,(const uint8_t *)output,(size_t)count);
}
static int32_t command(isos_node_v2_handle *n,const uint8_t *b,size_t l){(void)n;(void)b;(void)l;return 0;}
static int32_t health(isos_node_v2_handle *n){return n?1:-1;}
static int32_t stop(isos_node_v2_handle *n,const uint8_t *b,size_t l){(void)b;(void)l;const uint8_t p[]="{\"run_id\":\"run_1\",\"revision\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\",\"outcome\":\"stopped\"}";return n->host->stop_proof(n->host->context,p,sizeof(p)-1);}
static void destroy(isos_node_v2_handle *n){free(n);}
static const isos_node_api_v2 api={2,sizeof(isos_node_api_v2),create,start,observe,command,health,stop,destroy};
const isos_node_api_v2 *isos_node_v2(void){return &api;}
"#).unwrap();
    let header = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/node");
    let output = std::process::Command::new("cc")
      .args(["-shared", "-fPIC", "-I"])
      .arg(header)
      .arg(&source)
      .arg("-o")
      .arg(&library)
      .output()
      .unwrap();
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    probe(&library).unwrap();
    let config = json!({"run_id":"run_1","revision":"a".repeat(64),
      "instance":{"node":{"adapter":{"settings":{"service_instance":"native"}}}}});
    let mut node = NativeNode::open(&library, config.to_string().as_bytes()).unwrap();
    assert_eq!(node.health(), 1);
    let observed = node.input(&json!({"op":"observe"})).unwrap();
    assert_eq!(observed[0]["payload"]["sample"]["sequence"], 1);
    assert!(node
      .input(&json!({"op":"command","admission":{"dispatcher":true}}))
      .is_err());
    assert!(node.stop());

    let source = "eos/hardware/manipulator/arm";
    let export = "eos/pool/status/joints";
    let revision = "a".repeat(64);
    let config = json!({
      "run_id":"run_1","revision":revision,
      "nodes":[
        {"path":source,"library":library,"periodic_observation_hz":10.0,
          "node":{"adapter":{"settings":{"service_instance":"native"}}}},
        {"path":export,"builtin":"pool_export","node":{
          "node_type":"eos.pool.status.joint_export@v0.2","resources":{"data":{
            "pool":"joints","selection":"newer","access":"copy","max_age_ms":1000,
            "max_borrowed_bytes":4096,"max_copy_bytes":262144
          }}
        }}
      ],
      "edges":[],"data_types":[],
      "output_types":[
        {"node":source,"port":"observation","data_type":"joint_state@v0.2"},
        {"node":export,"port":"data","data_type":"joint_state@v0.2"}
      ],
      "pools":{"joints":{"kind":"status","type_id":"joint_state@v0.2","source_node":source,
        "source_port":"observation","max_sample_bytes":4096,"capacity_bytes":8192,"max_age_ms":1000}}
    });
    let mut graph = NativeGraph::open(&config).unwrap();
    assert_eq!(graph.sources.len(), 1);
    assert_eq!(graph.sources[0].interval, Duration::from_millis(100));
    for sequence in 1..=2 {
      graph.sources[0].next = Instant::now();
      graph.capture_due("run_1", &revision);
      let published = graph.latest_output(export, "data").unwrap();
      let payload = &published["output"]["payload"];
      assert_eq!(payload["sample"]["sequence"], sequence);
      assert_eq!(
        payload["position_rad"][0].as_f64().unwrap().to_bits(),
        0.909_297_426_825_681_7_f64.to_bits()
      );
      assert_eq!(graph.health(), 1);
    }
    assert!(graph.stop());
    assert!(graph.latest_output(export, "data").is_none());
  }
  #[test]
  fn dispatcher_command_result_is_private_and_exactly_one() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("node.c");
    let library = directory.path().join("node.so");
    fs::write(&source, r#"
#include "isos_node.h"
#include <stdlib.h>
#include <string.h>
struct isos_node_v2_handle { const isos_node_host_v2 *host; };
static int32_t create(const uint8_t *c,size_t l,const isos_node_host_v2 *h,isos_node_v2_handle **o){(void)c;(void)l;*o=malloc(sizeof(**o));(*o)->host=h;return 0;}
static int32_t start(isos_node_v2_handle *n){return n?0:-1;}
static int32_t observe(isos_node_v2_handle *n,const uint8_t *b,size_t l){(void)b;(void)l;const char *o="{\"port\":\"command_result\",\"payload\":{\"accepted\":true}}";return n->host->emit(n->host->context,(const uint8_t *)o,strlen(o));}
static int32_t command(isos_node_v2_handle *n,const uint8_t *b,size_t l){
  char *v=malloc(l+1);memcpy(v,b,l);v[l]=0;
  const char *o=strstr(v,"bad_port") ? "{\"port\":\"state\",\"payload\":{\"accepted\":true}}" :
    strstr(v,"bad_payload") ? "{\"port\":\"command_result\",\"payload\":{\"accepted\":\"yes\"}}" :
    "{\"port\":\"command_result\",\"payload\":{\"accepted\":true}}";
  int32_t result=n->host->emit(n->host->context,(const uint8_t *)o,strlen(o));
  if(strstr(v,"duplicate")) result=n->host->emit(n->host->context,(const uint8_t *)o,strlen(o));
  free(v);return result;
}
static int32_t health(isos_node_v2_handle *n){return n?1:-1;}
static int32_t stop(isos_node_v2_handle *n,const uint8_t *b,size_t l){(void)b;(void)l;const char *p="{\"run_id\":\"run_1\",\"revision\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\",\"outcome\":\"stopped\",\"actuators\":{\"manipulator\":\"stopped\"}}";return n->host->stop_proof(n->host->context,(const uint8_t *)p,strlen(p));}
static void destroy(isos_node_v2_handle *n){free(n);}
static const isos_node_api_v2 api={2,sizeof(isos_node_api_v2),create,start,observe,command,health,stop,destroy};
const isos_node_api_v2 *isos_node_v2(void){return &api;}
"#).unwrap();
    let header = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/node");
    let build = std::process::Command::new("cc")
      .args(["-shared", "-fPIC", "-I"])
      .arg(header)
      .arg(&source)
      .arg("-o")
      .arg(&library)
      .output()
      .unwrap();
    assert!(
      build.status.success(),
      "{}",
      String::from_utf8_lossy(&build.stderr)
    );
    let path = "eos/hardware/manipulator/native";
    let other_path = "eos/hardware/manipulator/other";
    let config = json!({"run_id":"run_1","revision":"a".repeat(64),"nodes":[
      {"path":path,"library":library,"node":{"node_type":"eos.hardware.manipulator.native@v0.2","adapter":{"settings":{"service_instance":"native"}}}},
      {"path":other_path,"library":library,"node":{"node_type":"eos.hardware.manipulator.native@v0.2","adapter":{"settings":{"service_instance":"other"}}}}
    ],"edges":[],"output_types":[],"data_types":[]});
    let mut graph = NativeGraph::open(&config).unwrap();
    let command = |payload: &str| json!({"op":"command","node":path,"payload":payload});
    let outputs = graph
      .input(&command("good"), "run_1", &"a".repeat(64))
      .unwrap();
    assert_eq!(
      outputs,
      vec![json!({"node":path,"output":{"port":"command_result","payload":{"accepted":true}}})]
    );
    for value in ["bad_port", "bad_payload", "duplicate"] {
      assert!(graph
        .input(&command(value), "run_1", &"a".repeat(64))
        .is_err());
    }
    assert!(graph
      .input(
        &json!({"op":"observe","node":path}),
        "run_1",
        &"a".repeat(64)
      )
      .is_err());
    assert!(graph
      .input(&json!({"op":"input","node":path}), "run_1", &"a".repeat(64))
      .is_err());
    assert!(!graph.stop_parts(&[]));
    assert!(!graph.stop_parts(&["eos/hardware/manipulator/missing".into()]));
    assert!(!graph.stop_parts(&[path.into(), path.into()]));
    assert!(graph.stop_parts(&[path.into()]));
    assert!(graph.nodes[0].node.stopped());
    assert!(!graph.nodes[1].node.stopped());
    assert!(graph.stop());
    let mut reserved_output = config.clone();
    reserved_output["output_types"] =
      json!([{"node":path,"port":"command_result","data_type":"camera_frame"}]);
    assert!(NativeGraph::open(&reserved_output).is_err());
    let mut reserved_edge = config.clone();
    reserved_edge["edges"] =
      json!([{"source":path,"output":"command_result","target":path,"input":"in"}]);
    assert!(NativeGraph::open(&reserved_edge).is_err());
    let socket = directory.path().join("worker.sock");
    let mut served_config = config;
    served_config["admission_token"] = json!("b".repeat(64));
    let worker_socket = socket.clone();
    let worker = std::thread::spawn(move || {
      serve_graph(&worker_socket, "run_1", &"a".repeat(64), &served_config).unwrap();
    });
    let exchange = |request: Value| -> Value {
      let deadline = Instant::now() + Duration::from_secs(1);
      let mut stream = loop {
        match std::os::unix::net::UnixStream::connect(&socket) {
          Ok(stream) => break stream,
          Err(error)
            if matches!(
              error.kind(),
              std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
            ) && Instant::now() < deadline =>
          {
            std::thread::sleep(Duration::from_millis(10));
          }
          Err(error) => panic!("could not connect to the native test worker: {error}"),
        }
      };
      stream.write_all(request.to_string().as_bytes()).unwrap();
      stream.shutdown(std::net::Shutdown::Write).unwrap();
      let mut reply = Vec::new();
      stream.read_to_end(&mut reply).unwrap();
      serde_json::from_slice(&reply).unwrap()
    };
    let request = json!({"op":"command","node":path,"run_id":"run_1","revision":"a".repeat(64),"payload":"good"});
    assert_eq!(
      exchange(request.clone())["error"],
      "dispatcher_admission_required"
    );
    let mut admitted = request;
    admitted["admission_token"] = json!("b".repeat(64));
    assert_eq!(
      exchange(admitted.clone())["outputs"][0]["output"]["payload"]["accepted"],
      true
    );
    admitted["revision"] = json!("c".repeat(64));
    assert_eq!(exchange(admitted)["error"], "stale_run");
    let stop_parts =
      json!({"op":"stop_parts","nodes":[path],"run_id":"run_1","revision":"a".repeat(64)});
    assert_eq!(
      exchange(stop_parts.clone())["error"],
      "dispatcher_admission_required"
    );
    let mut admitted_stop = stop_parts;
    admitted_stop["admission_token"] = json!("b".repeat(64));
    assert_eq!(exchange(admitted_stop)["ok"], true);
    let mut stream = std::os::unix::net::UnixStream::connect(&socket).unwrap();
    stream.write_all(b"stop\n").unwrap();
    stream.shutdown(std::net::Shutdown::Write).unwrap();
    let mut reply = Vec::new();
    stream.read_to_end(&mut reply).unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&reply).unwrap()["ok"], true);
    worker.join().unwrap();
  }
  #[test]
  fn vision_worker_streams_typed_pool_export_data_port() {
    check_vision_worker_pool_export("eos.pool.vision.export@v0.2", "data", "jpeg");
  }

  #[test]
  fn vision_worker_streams_rgb_from_external_snapshot_frame() {
    check_vision_worker_pool_export("eos.pool.vision.image_snapshot@v0.2", "frame", "rgb8");
  }

  fn check_vision_worker_pool_export(node_type: &str, port: &str, encoding: &str) {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("vision-pool.sock");
    let worker_socket = socket.clone();
    let source = "eos/hardware/camera/front";
    let export = "eos/pool/vision/export";
    let revision = "a".repeat(64);
    let token = "c".repeat(64);
    let config = json!({"run_id":"run_1","revision":revision,"admission_token":token,"vision_token":token,
      "vision_sources":[{"node":export,"port":port}],
      "nodes":[{"path":export,"builtin":"pool_export","node":{"node_type":node_type,"resources":{"data":{
        "pool":"camera","access":"borrow","max_age_ms":1000,"lease_ms":1000,
        "max_borrowed_bytes":2048,"max_copy_bytes":262144
      }}}}],"edges":[],"data_types":[],"external_sources":[{"node":source,"port":"frame"}],
      "output_types":[{"node":source,"port":"frame","data_type":"image_frame@v0.2"},{"node":export,"port":port,"data_type":"image_frame@v0.2"}],
      "pools":{"camera":{"type_id":"image_frame@v0.2","source_node":source,"source_port":"frame","max_sample_bytes":2048,"capacity_bytes":6144,"max_age_ms":1000}}});
    let worker = std::thread::spawn(move || {
      serve_graph(&worker_socket, "run_1", &"a".repeat(64), &config).unwrap()
    });
    for _ in 0..500 {
      if socket.exists() {
        break;
      }
      std::thread::sleep(Duration::from_millis(10));
    }
    let expected = if encoding == "jpeg" {
      std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/media/camera.jpg"),
      )
      .unwrap()
    } else {
      vec![0, 1, 2, 3, 4, 5]
    };
    let mut publish = UnixStream::connect(&socket).unwrap();
    let request = json!({"op":"pool_publish","run_id":"run_1","revision":revision,"admission_token":token,"source_node":source,"source_port":"frame","payload":{"sample":{"source_time_ns":1,"clock":"simulation","sequence":1,"frame_id":"front"},"width_px":2,"height_px":1,"encoding":encoding,"data":base64::engine::general_purpose::STANDARD.encode(&expected)}});
    publish.write_all(request.to_string().as_bytes()).unwrap();
    publish.shutdown(std::net::Shutdown::Write).unwrap();
    let mut reply = String::new();
    publish.read_to_string(&mut reply).unwrap();
    assert_eq!(
      serde_json::from_str::<Value>(&reply).unwrap()["ok"],
      true,
      "{reply}"
    );
    let mut subscriber = UnixStream::connect(&socket).unwrap();
    subscriber
      .set_read_timeout(Some(Duration::from_secs(2)))
      .unwrap();
    let request = json!({"op":"vision_subscribe","run_id":"run_1","revision":revision,"vision_token":token,"node":export,"source_port":port});
    subscriber
      .write_all(request.to_string().as_bytes())
      .unwrap();
    subscriber.shutdown(std::net::Shutdown::Write).unwrap();
    let mut size = [0; 4];
    subscriber.read_exact(&mut size).unwrap();
    let mut header = vec![0; u32::from_be_bytes(size) as usize];
    subscriber.read_exact(&mut header).unwrap();
    let header: Value = serde_json::from_slice(&header).unwrap();
    assert_eq!(header["source_path"], export);
    assert_eq!(header["encoding"], encoding);
    assert_eq!(header["sample"]["sequence"], 1);
    subscriber.read_exact(&mut size).unwrap();
    let mut pixels = vec![0; u32::from_be_bytes(size) as usize];
    subscriber.read_exact(&mut pixels).unwrap();
    assert_eq!(pixels, expected);
    drop(subscriber);
    let mut stop = UnixStream::connect(&socket).unwrap();
    stop.write_all(b"stop\n").unwrap();
    stop.shutdown(std::net::Shutdown::Write).unwrap();
    let mut reply = String::new();
    stop.read_to_string(&mut reply).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&reply).unwrap()["ok"], true);
    worker.join().unwrap();
  }

  #[test]
  fn image_snapshot_streams_full_resolution_cached_jpeg() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("vision-pool.sock");
    let worker_socket = socket.clone();
    let source = "eos/hardware/camera/front";
    let export = "eos/pool/vision/agent";
    let revision = "a".repeat(64);
    let token = "c".repeat(64);
    let config = json!({"run_id":"run_1","revision":revision,"admission_token":token,"vision_token":token,
      "vision_sources":[{"node":export,"port":"frame"}],
      "nodes":[{"path":export,"builtin":"pool_export","node":{"node_type":"eos.pool.vision.image_snapshot@v0.2","resources":{"data":{
        "pool":"camera","access":"copy","max_age_ms":1000,"lease_ms":1000,
        "max_borrowed_bytes":4194304,"max_copy_bytes":16777216
      }}}}],"edges":[],"data_types":[],"external_sources":[{"node":source,"port":"frame"}],
      "output_types":[{"node":source,"port":"frame","data_type":"image_frame@v0.2","max_sample_bytes":4194304},{"node":export,"port":"frame","data_type":"image_frame@v0.2","max_sample_bytes":4194304}],
      "pools":{"camera":{"type_id":"image_frame@v0.2","source_node":source,"source_port":"frame","max_sample_bytes":4194304,"capacity_bytes":8388608,"max_age_ms":1000}}});
    let worker = std::thread::spawn(move || {
      serve_graph(&worker_socket, "run_1", &"a".repeat(64), &config).unwrap()
    });
    for _ in 0..500 {
      if socket.exists() {
        break;
      }
      std::thread::sleep(Duration::from_millis(10));
    }
    let jpeg = std::fs::read(
      Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/ei/fixtures/media/camera-1280x720.jpg"),
    )
    .unwrap();
    let mut publish = UnixStream::connect(&socket).unwrap();
    let request = json!({"op":"pool_publish","run_id":"run_1","revision":revision,"admission_token":token,"source_node":source,"source_port":"frame","payload":{"sample":{"source_time_ns":1,"clock":"simulation","sequence":1,"frame_id":"front"},"width_px":1280,"height_px":720,"encoding":"jpeg","data":base64::engine::general_purpose::STANDARD.encode(&jpeg)}});
    publish.write_all(request.to_string().as_bytes()).unwrap();
    publish.shutdown(std::net::Shutdown::Write).unwrap();
    let mut reply = String::new();
    publish.read_to_string(&mut reply).unwrap();
    assert_eq!(
      serde_json::from_str::<Value>(&reply).unwrap()["ok"],
      true,
      "{reply}"
    );
    let mut subscriber = UnixStream::connect(&socket).unwrap();
    subscriber
      .set_read_timeout(Some(Duration::from_secs(2)))
      .unwrap();
    let request = json!({"op":"vision_subscribe","run_id":"run_1","revision":revision,"vision_token":token,"node":export,"source_port":"frame"});
    subscriber
      .write_all(request.to_string().as_bytes())
      .unwrap();
    subscriber.shutdown(std::net::Shutdown::Write).unwrap();
    let mut size = [0; 4];
    subscriber.read_exact(&mut size).unwrap();
    let mut header = vec![0; u32::from_be_bytes(size) as usize];
    subscriber.read_exact(&mut header).unwrap();
    let header: Value = serde_json::from_slice(&header).unwrap();
    assert_eq!(header["source_path"], export);
    assert_eq!(header["sample"]["sequence"], 1);
    subscriber.read_exact(&mut size).unwrap();
    let mut pixels = vec![0; u32::from_be_bytes(size) as usize];
    subscriber.read_exact(&mut pixels).unwrap();
    assert!(pixels.len() > 32768);
    assert_eq!(header["width_px"], 1280);
    assert_eq!(header["height_px"], 720);
    assert_eq!(pixels, jpeg);
    drop(subscriber);
    std::thread::sleep(Duration::from_millis(1100));
    let mut stale = UnixStream::connect(&socket).unwrap();
    stale
      .set_read_timeout(Some(Duration::from_millis(100)))
      .unwrap();
    stale.write_all(request.to_string().as_bytes()).unwrap();
    stale.shutdown(std::net::Shutdown::Write).unwrap();
    assert!(
      stale.read_exact(&mut size).is_err(),
      "stale pool frame must not be sent"
    );
    drop(stale);
    let mut stop = UnixStream::connect(&socket).unwrap();
    stop.write_all(b"stop\n").unwrap();
    stop.shutdown(std::net::Shutdown::Write).unwrap();
    let mut reply = String::new();
    stop.read_to_string(&mut reply).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&reply).unwrap()["ok"], true);
    worker.join().unwrap();
  }

  #[test]
  fn rejected_sibling_pool_does_not_block_healthy_external_resource_delivery() {
    let source = "eos/hardware/lidar/front";
    let export = "eos/pool/point_cloud/healthy";
    let revision = "a".repeat(64);
    let config = json!({"run_id":"run_1","revision":revision,
    "nodes":[{"path":export,"builtin":"pool_export","node":{"resources":{"data":{
      "pool":"b_healthy","access":"copy","max_age_ms":1000,"lease_ms":1000,
      "max_handles":1,"max_borrowed_bytes":1024,"max_copy_bytes":262144,"max_copy_handles":1
    }}}}],"edges":[],"data_types":[],"external_sources":[{"node":source,"port":"points"}],
    "output_types":[{"node":source,"port":"points","data_type":"point_cloud@v0.2"},{"node":export,"port":"data","data_type":"point_cloud@v0.2"}],
    "pools":{
      "a_narrow":{"type_id":"point_cloud@v0.2","source_node":source,"source_port":"points","max_sample_bytes":32,"capacity_bytes":64,"max_age_ms":1000},
      "b_healthy":{"type_id":"point_cloud@v0.2","source_node":source,"source_port":"points","max_sample_bytes":1024,"capacity_bytes":2048,"max_age_ms":1000}
    }});
    let mut graph = NativeGraph::open(&config).unwrap();
    let payload = json!({"frame_id":"front","clock":"simulation","source_time_ns":1,"sequence":1,"points":[[1,2,3]]});
    let error = graph
      .publish_external(
        &json!({"source_node":source,"source_port":"points","payload":payload}),
        "run_1",
        &revision,
      )
      .unwrap_err();
    assert!(error.downcast_ref::<ResourceFailure>().is_some());
    assert_eq!(
      graph.latest_output(export, "data").unwrap()["output"]["payload"],
      payload
    );
    assert!(!graph.capture_failed);
    assert!(graph.stop());
  }

  #[test]
  fn automatic_history_export_drains_once_and_newer_does_not_repeat() {
    let source = "eos/hardware/lidar/front";
    let export = "eos/pool/point_cloud/export";
    let revision = "a".repeat(64);
    let mut config = json!({"run_id":"run_1","revision":revision,
      "nodes":[{"path":export,"builtin":"pool_export","node":{"resources":{"data":{
        "pool":"cloud","selection":"history","access":"borrow","max_age_ms":1000,"lease_ms":1000,
        "max_handles":3,"max_borrowed_bytes":3072,"max_copy_bytes":262144,"max_copy_handles":4
      }}}}],"edges":[],"data_types":[],"external_sources":[{"node":source,"port":"points"}],
      "output_types":[{"node":source,"port":"points","data_type":"point_cloud@v0.2"},{"node":export,"port":"data","data_type":"point_cloud@v0.2"}],
      "pools":{"cloud":{"type_id":"point_cloud@v0.2","source_node":source,"source_port":"points","max_sample_bytes":1024,"capacity_bytes":8192,"max_age_ms":1000,"history":{"max_samples":3,"max_bytes":3072,"max_age_ms":1000}}}});
    let sample = |sequence| json!({"port":"points","payload":{"frame_id":"front","clock":"simulation","source_time_ns":sequence,"sequence":sequence,"points":[[1,2,3]]}});
    let observe = json!({"op":"observe","node":export});
    let mut graph = NativeGraph::open(&config).unwrap();
    for sequence in 1..=3 {
      graph
        .pools
        .publish(source, "points", sequence, &sample(sequence))
        .unwrap();
    }
    let outputs = graph.input(&observe, "run_1", &revision).unwrap();
    assert_eq!(
      outputs
        .iter()
        .map(|output| output["output"]["payload"]["sequence"].as_u64().unwrap())
        .collect::<Vec<_>>(),
      vec![1, 2, 3]
    );
    assert!(graph.input(&observe, "run_1", &revision).is_err());
    graph
      .pools
      .publish(source, "points", 4, &sample(4))
      .unwrap();
    assert_eq!(graph.input(&observe, "run_1", &revision).unwrap().len(), 1);
    assert!(graph.stop());
    config["nodes"][0]["node"]["resources"]["data"]["selection"] = json!("newer");
    let mut graph = NativeGraph::open(&config).unwrap();
    graph
      .pools
      .publish(source, "points", 1, &sample(1))
      .unwrap();
    assert_eq!(graph.input(&observe, "run_1", &revision).unwrap().len(), 1);
    assert!(graph.input(&observe, "run_1", &revision).is_err());
    assert!(graph.stop());
    config["nodes"][0]["node"]["resources"]["data"]["lease_ms"] = json!(1);
    let mut graph = NativeGraph::open(&config).unwrap();
    graph
      .pools
      .publish(source, "points", 1, &sample(1))
      .unwrap();
    let lease = graph
      .pools
      .broker
      .borrow(
        export,
        "cloud",
        crate::pool::ReadRequest::latest(Duration::from_secs(1)),
        &crate::pool::Cancellation::default(),
      )
      .unwrap();
    let original = lease.as_bytes().to_vec();
    std::thread::sleep(Duration::from_millis(10));
    graph.apply_pool_recovery();
    assert!(graph.nodes[0].node.stopped());
    assert_eq!(graph.health(), 0);
    assert_eq!(lease.as_bytes(), original);
    assert!(graph.pools.broker.metrics().quarantined_bytes > 0);
    graph
      .pools
      .publish(source, "points", 2, &sample(2))
      .unwrap();
    drop(lease);
    assert_eq!(graph.pools.broker.metrics().quarantined_bytes, 0);
    assert!(graph.stop());
  }

  #[test]
  fn pool_worker_exports_history_rejects_bad_grants_and_stops() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("pool.sock");
    let worker_socket = socket.clone();
    let source = "eos/hardware/lidar/front";
    let export = "eos/pool/point_cloud/export";
    let revision = "a".repeat(64);
    let token = "c".repeat(64);
    let config = json!({"run_id":"run_1","revision":revision,"admission_token":token,
      "nodes":[{"path":export,"builtin":"pool_export","node":{"node_type":"eos.pool.point_cloud.export@v0.2","resources":{"data":{
        "pool":"cloud","access":"borrow","max_age_ms":1000,"lease_ms":1000,"max_handles":1,
        "max_borrowed_bytes":1024,"max_copy_bytes":262144,"max_copy_handles":4
      }}}}],"edges":[],"data_types":[],
      "external_sources":[{"node":source,"port":"points"}],
      "output_types":[{"node":source,"port":"points","data_type":"point_cloud@v0.2"},{"node":export,"port":"data","data_type":"point_cloud@v0.2"}],
      "pools":{"cloud":{"type_id":"point_cloud@v0.2","source_node":source,"source_port":"points","max_sample_bytes":1024,"capacity_bytes":6144,"max_age_ms":1000,"history":{"max_samples":3,"max_bytes":3072,"max_age_ms":1000}}}});
    let worker = std::thread::spawn(move || {
      serve_graph(&worker_socket, "run_1", &"a".repeat(64), &config).unwrap()
    });
    for _ in 0..500 {
      if socket.exists() {
        break;
      }
      std::thread::sleep(Duration::from_millis(10));
    }
    let exchange = |request: Value| -> Value {
      let mut stream = UnixStream::connect(&socket).unwrap();
      stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
      stream.write_all(request.to_string().as_bytes()).unwrap();
      stream.shutdown(std::net::Shutdown::Write).unwrap();
      let mut reply = Vec::new();
      stream.read_to_end(&mut reply).unwrap();
      serde_json::from_slice(&reply).unwrap()
    };
    let read = |method: &str| json!({"op":"pool_read","run_id":"run_1","revision":revision,"node":export,"resource":"data","method":method});
    assert_eq!(exchange(read("latest"))["error"], "pool_Empty");
    let publish = |sequence| json!({"op":"pool_publish","run_id":"run_1","revision":revision,"admission_token":token,"source_node":source,"source_port":"points","payload":{"frame_id":"lidar","clock":"simulation","source_time_ns":sequence,"sequence":sequence,"points":[[1,2,3]]}});
    let mut denied = publish(1);
    denied["admission_token"] = json!("bad");
    assert_eq!(
      exchange(denied)["error"],
      "pool_producer_admission_required"
    );
    let mut invalid = publish(1);
    invalid["payload"]["points"] = json!([[1, 2]]);
    assert_eq!(exchange(invalid)["ok"], false);
    assert_eq!(
      exchange(publish(1))["outputs"][0]["output"]["payload"]["sequence"],
      1
    );
    let first = exchange(read("latest"));
    assert_eq!(first["sample"]["payload"]["sequence"], 1, "{first}");
    assert_eq!(first["sample"]["origin"]["node"], source);
    assert_eq!(first["sample"]["origin"]["port"], "points");
    assert_eq!(first["sample"]["origin"]["source_clock"], "simulation");
    assert_eq!(first["sample"]["origin"]["source_time_ns"], 1);
    let mut newer = read("newer");
    newer["after"] = first["sample"]["cursor"].clone();
    let before = Instant::now();
    assert_eq!(exchange(newer.clone())["error"], "pool_NoNewSample");
    assert!(before.elapsed() < Duration::from_millis(100));
    for sequence in [2, 3] {
      assert_eq!(exchange(publish(sequence))["ok"], true);
    }
    assert_eq!(exchange(newer)["sample"]["payload"]["sequence"], 3);
    let mut history = read("history");
    history["after"] = first["sample"]["cursor"].clone();
    history["max_samples"] = json!(2);
    history["max_bytes"] = json!(2048);
    let history = exchange(history);
    assert_eq!(
      history["sample"]["samples"].as_array().unwrap().len(),
      2,
      "{history}"
    );
    assert_eq!(history["sample"]["samples"][0]["origin"]["sequence"], 2);
    assert_eq!(history["sample"]["samples"][1]["origin"]["sequence"], 3);
    let mut unauthorized = read("latest");
    unauthorized["node"] = json!("other");
    assert_eq!(
      exchange(unauthorized)["error"],
      "pool_resource_unauthorized"
    );
    let mut stale = read("latest");
    stale["run_id"] = json!("run_2");
    assert_eq!(exchange(stale)["error"], "stale_run");
    let mut stream = UnixStream::connect(&socket).unwrap();
    stream.write_all(b"stop\n").unwrap();
    stream.shutdown(std::net::Shutdown::Write).unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&reply).unwrap()["ok"], true);
    worker.join().unwrap();
  }

  #[test]
  fn native_abi_lifecycle_and_input() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("node.c");
    let library = directory.path().join("node.so");
    fs::write(&source, r#"
#include "isos_node_v1.h"
#include <stdlib.h>
struct isos_node_handle { const isos_node_host_v1 *host; };
static int32_t create(const uint8_t *config, size_t length, const isos_node_host_v1 *host, isos_node_handle **out) { (void)config; (void)length; *out=malloc(sizeof(**out)); (*out)->host=host; return 0; }
static int32_t start(isos_node_handle *node) { return node ? 0 : -1; }
static int32_t input(isos_node_handle *node, const uint8_t *bytes, size_t length) { (void)bytes; (void)length; const uint8_t out[]="{\"port\":\"out\",\"payload\":{\"value\":1}}"; return node->host->emit(node->host->context,out,sizeof(out)-1); }
static int32_t health(isos_node_handle *node) { return node ? 1 : -1; }
static int32_t stop(isos_node_handle *node) { return node ? 0 : -1; }
static void destroy(isos_node_handle *node) { free(node); }
static const isos_node_api_v1 api={1,sizeof(isos_node_api_v1),create,start,input,health,stop,destroy};
const isos_node_api_v1 *isos_node_v1(void) { return &api; }
"#).unwrap();
    let header = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/node");
    let output = std::process::Command::new("cc")
      .args(["-shared", "-fPIC", "-I"])
      .arg(&header)
      .arg(&source)
      .arg("-o")
      .arg(&library)
      .output()
      .unwrap();
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    assert!(probe(&library).is_ok());
    assert!(probe(&source).is_err());
    let mut node = NativeNode::open(&library, br#"{}"#).unwrap();
    assert_eq!(node.health(), 1);
    assert_eq!(
      node.input(&json!({"op":"input"})).unwrap(),
      vec![json!({"port":"out","payload":{"value":1}})]
    );
    assert!(node.stop());
    drop(node);
    let socket = directory.path().join("worker.sock");
    let worker_socket = socket.clone();
    let worker_library = library.clone();
    let worker = std::thread::spawn(move || {
      let config = json!({"run_id":"run_1","revision":"a".repeat(64),"nodes":[
        {"path":"eos/skill/custom/first","library":worker_library,"node":{"adapter":{"settings":{"frequency_hz":20.0}}}}
      ],"edges":[],"output_types":[{"node":"eos/skill/custom/first","port":"out","data_type":"vendor.custom.state@v0.2"}],
      "data_types":[{"id":"vendor.custom.state@v0.2","version":"0.2","purpose":"Test output","media_type":"application/json","codec":"json_v1","schema":{"type":"object","required":["value"],"properties":{"value":{"type":"integer"}}},"max_payload_bytes":1024}]});
      serve_graph(&worker_socket, "run_1", &"a".repeat(64), &config).unwrap();
    });
    for _ in 0..100 {
      if socket.exists() {
        break;
      }
      std::thread::sleep(Duration::from_millis(10));
    }
    let exchange = |request: &[u8]| -> Value {
      let mut stream = std::os::unix::net::UnixStream::connect(&socket).unwrap();
      stream.write_all(request).unwrap();
      stream.shutdown(std::net::Shutdown::Write).unwrap();
      let mut reply = Vec::new();
      stream.read_to_end(&mut reply).unwrap();
      serde_json::from_slice(&reply).unwrap()
    };
    assert_eq!(exchange(b"status\n")["state"], "ready");
    let latest = exchange(
      json!({"op":"latest_output","run_id":"run_1","revision":"a".repeat(64),
      "node":"eos/skill/custom/first","port":"out","wait_ms":200})
      .to_string()
      .as_bytes(),
    );
    assert_eq!(latest["sample"]["output"]["payload"]["value"], 1);
    let debug = exchange(json!({"op":"debug-read","run_id":"run_1","revision":"a".repeat(64),"node":"eos/skill/custom/first","port":"out","after_sequence":0}).to_string().as_bytes());
    assert_eq!(debug["sample"]["output"]["payload"]["value"], 1);
    assert_eq!(debug["dropped"], 0);
    assert_eq!(exchange(json!({"op":"debug-read","run_id":"old","revision":"a".repeat(64),"node":"eos/skill/custom/first","port":"out"}).to_string().as_bytes())["error"], "stale_run");
    assert_eq!(exchange(json!({"op":"debug-read","run_id":"run_1","revision":"a".repeat(64),"node":"eos/skill/custom/first","port":"missing"}).to_string().as_bytes())["error"], "unknown_output");
    let sequence = latest["sample"]["sequence"].as_u64().unwrap();
    let start = Instant::now();
    let unchanged = exchange(
      json!({"op":"latest_output","run_id":"run_1","revision":"a".repeat(64),
      "node":"eos/skill/custom/first","port":"out","after_sequence":u64::MAX,"wait_ms":200})
      .to_string()
      .as_bytes(),
    );
    assert!(unchanged["sample"].is_null());
    assert!(start.elapsed() < Duration::from_millis(150));
    std::thread::sleep(Duration::from_millis(60));
    let newer = exchange(
      json!({"op":"latest_output","run_id":"run_1","revision":"a".repeat(64),
      "node":"eos/skill/custom/first","port":"out","after_sequence":sequence})
      .to_string()
      .as_bytes(),
    );
    assert!(newer["sample"]["sequence"].as_u64().unwrap() > sequence);
    assert_eq!(
      exchange(
        json!({"op":"input","run_id":"run_1","revision":"b".repeat(64),"payload":{}})
          .to_string()
          .as_bytes()
      )["error"],
      "stale_run"
    );
    assert_eq!(
      exchange(
        json!({"op":"input","run_id":"run_1","revision":"a".repeat(64),"payload":{}})
          .to_string()
          .as_bytes()
      )["outputs"][0]["output"]["payload"]["value"],
      1
    );
    assert_eq!(
      exchange(
        json!({"op":"observe","run_id":"run_1","revision":"a".repeat(64),
        "node":"eos/skill/custom/first"})
        .to_string()
        .as_bytes()
      )["outputs"][0]["output"]["payload"]["value"],
      1
    );
    assert_eq!(exchange(b"stop\n")["ok"], true);
    worker.join().unwrap();
    let config = json!({"run_id":"run_1","revision":"a".repeat(64),"nodes":[
      {"path":"eos/skill/custom/first","library":library,"node":{}},
      {"path":"eos/skill/custom/second","library":library,"node":{}}
    ],"edges":[{"source":"eos/skill/custom/first","output":"out","target":"eos/skill/custom/second","input":"in"}],
    "output_types":[
      {"node":"eos/skill/custom/first","port":"out","data_type":"vendor.custom.state@v0.2"},
      {"node":"eos/skill/custom/second","port":"out","data_type":"vendor.custom.state@v0.2"}
    ],"data_types":[{"id":"vendor.custom.state@v0.2","version":"0.2","purpose":"Test output","media_type":"application/json","codec":"json_v1","schema":{"type":"object","required":["value"],"properties":{"value":{"type":"integer"}}},"max_payload_bytes":1024}]});
    let mut graph = NativeGraph::open(&config).unwrap();
    assert_eq!(graph.health(), 1);
    let outputs = graph
      .input(
        &json!({"op":"input","node":"eos/skill/custom/first","payload":{}}),
        "run_1",
        &"a".repeat(64),
      )
      .unwrap();
    assert_eq!(outputs.len(), 2);
    assert_eq!(outputs[0]["node"], "eos/skill/custom/first");
    assert_eq!(outputs[1]["node"], "eos/skill/custom/second");
    assert!(!graph.stop_parts(&["eos/skill/custom/first".into()]));
    assert!(!graph.nodes[0].node.stopped());
    assert!(graph.stop());
  }
  #[test]
  fn invalid_native_output_never_reaches_downstream_plugin() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("reject.c");
    let library = directory.path().join("reject.so");
    let marker = directory.path().join("downstream_called");
    fs::write(&source, format!(r#"
#include "isos_node_v1.h"
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
struct isos_node_handle {{ const isos_node_host_v1 *host; int downstream; }};
static int32_t create(const uint8_t *config,size_t length,const isos_node_host_v1 *host,isos_node_handle **out) {{
  *out=malloc(sizeof(**out)); (*out)->host=host;
  char *text=malloc(length+1); memcpy(text,config,length); text[length]=0;
  (*out)->downstream=strstr(text,"custom/second")!=NULL; free(text);
  return 0;
}}
static int32_t start(isos_node_handle *node) {{return node?0:-1;}}
static int32_t input(isos_node_handle *node,const uint8_t *bytes,size_t length) {{
  if(node->downstream) {{FILE *f=fopen("{}","w"); if(f) fclose(f); return 0;}}
  char *text=malloc(length+1); memcpy(text,bytes,length); text[length]=0;
  int bad_port=strstr(text,"bad_port")!=NULL; free(text);
  const char *out=bad_port
    ? "{{\"port\":\"unknown\",\"payload\":{{\"value\":1}}}}"
    : "{{\"port\":\"out\",\"payload\":{{\"value\":\"wrong\"}}}}";
  return node->host->emit(node->host->context,(const uint8_t *)out,strlen(out));
}}
static int32_t health(isos_node_handle *node) {{return node?1:-1;}}
static int32_t stop(isos_node_handle *node) {{return node?0:-1;}}
static void destroy(isos_node_handle *node) {{free(node);}}
static const isos_node_api_v1 api={{1,sizeof(isos_node_api_v1),create,start,input,health,stop,destroy}};
const isos_node_api_v1 *isos_node_v1(void) {{return &api;}}
"#, marker.display())).unwrap();
    let header = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/node");
    let build = std::process::Command::new("cc")
      .args(["-shared", "-fPIC", "-I"])
      .arg(header)
      .arg(&source)
      .arg("-o")
      .arg(&library)
      .output()
      .unwrap();
    assert!(
      build.status.success(),
      "{}",
      String::from_utf8_lossy(&build.stderr)
    );
    let config = json!({"run_id":"run_1","revision":"a".repeat(64),"nodes":[
      {"path":"eos/skill/custom/first","library":library,"node":{}},
      {"path":"eos/skill/custom/second","library":library,"node":{}}
    ],"edges":[{"source":"eos/skill/custom/first","output":"out","target":"eos/skill/custom/second","input":"in"}],
    "output_types":[{"node":"eos/skill/custom/first","port":"out","data_type":"vendor.custom.state@v0.2"}],
    "data_types":[{"id":"vendor.custom.state@v0.2","version":"0.2","purpose":"Test output","media_type":"application/json","codec":"json_v1","schema":{"type":"object","required":["value"],"properties":{"value":{"type":"integer"}}},"max_payload_bytes":1024}]});
    let mut graph = NativeGraph::open(&config).unwrap();
    for payload in ["bad_port", "bad_payload"] {
      assert!(graph
        .input(
          &json!({"op":"input","node":"eos/skill/custom/first","payload":payload}),
          "run_1",
          &"a".repeat(64)
        )
        .is_err());
      assert!(!marker.exists());
    }
    assert!(graph.stop());
  }
  #[test]
  fn vision_push_is_bounded_and_source_failure_closes_subscriber() {
    let (server, mut client) = UnixStream::pair().unwrap();
    server.set_nonblocking(true).unwrap();
    client
      .set_read_timeout(Some(Duration::from_secs(1)))
      .unwrap();
    let source = "eos/hardware/camera/front";
    let mut graph = NativeGraph {
      rates: PortRates::new(RatePolicy::default(), Instant::now()),
      nodes: Vec::new(),
      indices: BTreeMap::new(),
      edges: Vec::new(),
      output_types: BTreeMap::new(),
      frame_encodings: BTreeMap::from([(source.to_owned(), "jpeg")]),
      output_limits: BTreeMap::from([
        ((source.into(), "frame".into()), 24 * 1024 * 1024),
        (
          ("eos/hardware/camera/other".into(), "frame".into()),
          24 * 1024 * 1024,
        ),
      ]),
      delivery_budget: MAX_GRAPH_DELIVERY_BYTES,
      registry: NodeTypeRegistry::builtin(),
      pools: OutputPools::new(
        "run_1",
        &"a".repeat(64),
        &[
          (
            source.into(),
            "frame".into(),
            "eos.vision.image@v0.2".into(),
            24 * 1024 * 1024,
          ),
          (
            "eos/hardware/camera/other".into(),
            "frame".into(),
            "eos.vision.image@v0.2".into(),
            24 * 1024 * 1024,
          ),
        ],
      )
      .unwrap(),
      resource_cursors: BTreeMap::new(),
      sequence: 1,
      sources: Vec::new(),
      capture_failed: false,
      failed_sources: BTreeSet::new(),
      inference_failed: BTreeSet::new(),
      direct_submission: None,
      direct_jobs: BTreeSet::new(),
      direct_completions: BTreeMap::new(),
      event_drain: OrderedEvents::default(),
    };
    assert!(graph
      .validate_frame_encoding_setting(source, "frame", &json!({"encoding":"rgb8"}))
      .is_err());
    assert!(graph
      .validate_frame_encoding_setting(source, "frame", &json!({"encoding":"jpeg"}))
      .is_ok());
    let jpeg = [0xff, 0xd8, 0xff, 0xc0, 0, 7, 8, 0, 1, 0, 2, 0xff, 0xd9];
    graph
      .pools
      .publish(
        source,
        "frame",
        1,
        &json!({"port":"frame","payload":{"sample":{"source_time_ns":1,"clock":"simulation",
        "sequence":1,"frame_id":"front-1"},"width_px":2,"height_px":1,
        "encoding":"jpeg","data":base64::engine::general_purpose::STANDARD.encode(jpeg)}}),
      )
      .unwrap();
    let mut subscribers = vec![VisionSubscriber {
      stream: server,
      source: source.into(),
      port: "frame".into(),
      sequence: 0,
      cursor: None,
      pending: Vec::new(),
      written: 0,
      pending_since: Instant::now(),
    }];
    publish_vision(&mut subscribers, &mut graph, "run_1", &"a".repeat(64));
    let mut length = [0u8; 4];
    client.read_exact(&mut length).unwrap();
    let header_len = u32::from_be_bytes(length) as usize;
    assert!(header_len <= 4096);
    let mut header = vec![0; header_len];
    client.read_exact(&mut header).unwrap();
    let header: Value = serde_json::from_slice(&header).unwrap();
    assert_eq!(header["output_sequence"], 1);
    client.read_exact(&mut length).unwrap();
    assert_eq!(u32::from_be_bytes(length) as usize, jpeg.len());
    let mut received = vec![0; jpeg.len()];
    client.read_exact(&mut received).unwrap();
    assert_eq!(received, jpeg);
    publish_vision(&mut subscribers, &mut graph, "run_1", &"a".repeat(64));
    graph.capture_failed = true;
    graph.failed_sources.insert(source.into());
    publish_vision(&mut subscribers, &mut graph, "run_1", &"a".repeat(64));
    assert!(subscribers.is_empty());
    assert_eq!(client.read(&mut received).unwrap(), 0);
    let other = "eos/hardware/camera/other";
    let rgb = [1, 2, 3, 4, 5, 6];
    let metadata = json!({"port":"frame","payload":{"sample":{"source_time_ns":2,
      "clock":"simulation","sequence":2,"frame_id":"other-2"},
      "width_px":2,"height_px":1,"encoding":"rgb8"}});
    let packet = crate::media::encode(&serde_json::to_vec(&metadata).unwrap(), &rgb, 1024).unwrap();
    graph
      .pools
      .publish_media_cached(
        other,
        "frame",
        2,
        &metadata["payload"],
        packet,
        Instant::now(),
      )
      .1
      .unwrap();
    let (server, mut client) = UnixStream::pair().unwrap();
    server.set_nonblocking(true).unwrap();
    client
      .set_read_timeout(Some(Duration::from_secs(1)))
      .unwrap();
    subscribers.push(VisionSubscriber {
      stream: server,
      source: other.into(),
      port: "frame".into(),
      sequence: 0,
      cursor: None,
      pending: Vec::new(),
      written: 0,
      pending_since: Instant::now(),
    });
    publish_vision(&mut subscribers, &mut graph, "run_1", &"a".repeat(64));
    assert_eq!(subscribers.len(), 1);
    client.read_exact(&mut length).unwrap();
    let mut header = vec![0; u32::from_be_bytes(length) as usize];
    client.read_exact(&mut header).unwrap();
    assert_eq!(
      serde_json::from_slice::<Value>(&header).unwrap()["encoding"],
      "rgb8"
    );
    client.read_exact(&mut length).unwrap();
    assert_eq!(u32::from_be_bytes(length) as usize, rgb.len());
    let mut received = [0; 6];
    client.read_exact(&mut received).unwrap();
    assert_eq!(received, rgb);

    assert!(graph.latest_output(other, "frame").is_some());
    assert!(graph.latest_output(source, "frame").is_none());
    assert_eq!(graph.health(), 0);
  }

  #[test]
  fn inference_provider_failure_keeps_camera_vision_live_and_recovers() {
    use std::net::TcpListener;
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("camera.c");
    let library = directory.path().join("camera.so");
    fs::write(&source, "\n#include \"isos_node_v1.h\"\n#include <stdlib.h>\n#include <stdio.h>\nstruct isos_node_handle {const isos_node_host_v1 *host;unsigned sequence;};\nstatic int32_t create(const uint8_t *c,size_t z,const isos_node_host_v1 *h,isos_node_handle **o){(void)c;(void)z;*o=calloc(1,sizeof(**o));(*o)->host=h;return 0;}\nstatic int32_t start(isos_node_handle *n){return n?0:-1;}\nstatic int32_t input(isos_node_handle *n,const uint8_t *b,size_t z){(void)b;(void)z;char out[4096];int count=snprintf(out,sizeof(out),\"{\\\"port\\\":\\\"frame\\\",\\\"payload\\\":{\\\"sample\\\":{\\\"source_time_ns\\\":1,\\\"clock\\\":\\\"simulation\\\",\\\"sequence\\\":%u,\\\"frame_id\\\":\\\"front\\\"},\\\"width_px\\\":2,\\\"height_px\\\":1,\\\"encoding\\\":\\\"jpeg\\\",\\\"data\\\":\\\"/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAgGBgcGBQgHBwcJCQgKDBQNDAsLDBkSEw8UHRofHh0aHBwgJC4nICIsIxwcKDcpLDAxNDQ0Hyc5PTgyPC4zNDL/2wBDAQkJCQwLDBgNDRgyIRwhMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjL/wAARCAABAAIDASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9oADAMBAAIRAxEAPwD5/ooooA//2Q==\\\"}}\",++n->sequence);return n->host->emit(n->host->context,(uint8_t*)out,count);}\nstatic int32_t health(isos_node_handle *n){return n?1:0;}\nstatic int32_t stop(isos_node_handle *n){return n?0:-1;}\nstatic void destroy(isos_node_handle *n){free(n);}\nstatic const isos_node_api_v1 api={1,sizeof(isos_node_api_v1),create,start,input,health,stop,destroy};\nconst isos_node_api_v1 *isos_node_v1(void){return &api;}\n").unwrap();
    let output = std::process::Command::new("cc")
      .args(["-shared", "-fPIC", "-I"])
      .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/node"))
      .arg(&source)
      .arg("-o")
      .arg(&library)
      .output()
      .unwrap();
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}/call", listener.local_addr().unwrap());
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let entered = calls.clone();
    let server = std::thread::spawn(move || {
      for index in 0..7 {
        let (mut stream, _) = listener.accept().unwrap();
        let mut bytes = [0; 4096];
        let _ = stream.read(&mut bytes);
        entered.store(index + 1, Ordering::Release);
        std::thread::spawn(move || {
          if index >= 5 {
            std::thread::sleep(Duration::from_millis(500));
          }
          if index == 4 {
            std::thread::sleep(Duration::from_millis(200));
          }
          if index == 2 {
            std::thread::sleep(Duration::from_millis(100));
          }
          let status = if index == 0 { "500 Error" } else { "200 OK" };
          let body = if index == 1 {
            r#"{"unexpected":true}"#
          } else {
            r#"{"objects":[],"object_count":0}"#
          };
          let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
          );
        });
      }
    });
    let camera = "eos/hardware/camera/front";
    let inference = "eos/inference/vision/objects";
    let revision = "a".repeat(64);
    let config = json!({"run_id":"run","revision":revision,"nodes":[
      {"path":camera,"library":library,"node":{"adapter":{"settings":{"frequency_hz":30.0}}}},
      {"path":inference,"builtin":"inference","node":{"node_type":"eos.inference.vision.objects@v0.2","resources":{"frame":{"pool":"camera","access":"copy","max_age_ms":1000,"max_copy_bytes":262144,"max_borrowed_bytes":2048}},"settings":{"provider_id":"local","timeout_ms":30}},
       "provider":{"transport":"http","endpoint":endpoint,"capabilities":["vision.object_detection"]}}
    ],"edges":[],"pools":{"camera":{"type_id":"image_frame@v0.2","source_node":camera,"source_port":"frame","max_sample_bytes":2048,"capacity_bytes":4096,"max_age_ms":1000}},
    "data_types":[],"output_types":[{"node":camera,"port":"frame","data_type":"image_frame@v0.2"},
      {"node":inference,"port":"result","data_type":"inference_objects_result@v0.2"}]});
    let mut graph = NativeGraph::open(&config).unwrap();
    for sequence in 1..=4 {
      graph.sources[0].next = Instant::now();
      graph.capture_due("run", &revision);
      let deadline = Instant::now() + Duration::from_secs(2);
      while matches!(&graph.nodes[1].node,GraphImplementation::Inference{worker} if worker.inflight.is_some())
      {
        assert!(Instant::now() < deadline);
        graph.poll_inference("run", &revision);
        std::thread::sleep(Duration::from_millis(1));
      }
      assert!(!graph.capture_failed);
      assert_eq!(graph.health(), i32::from(sequence == 4));
      let sample = graph.latest_output(camera, "frame").unwrap();
      assert_eq!(sample["output"]["payload"]["sample"]["sequence"], sequence);
      assert!(vision_packet(&sample, "run", &revision, camera, 2048).is_some());
      if sequence < 4 {
        assert!(graph.latest_output(inference, "result").is_none());
      }
    }
    assert_eq!(
      graph.latest_output(inference, "result").unwrap()["output"]["payload"]["sample"]["sequence"],
      4
    );
    assert!(graph.inference_failed.is_empty());
    assert!(graph.stop());
    let mut exhausted = config.clone();
    exhausted["nodes"][1]["node"]["resources"]["frame"]["max_copy_bytes"] = json!(1);
    let mut graph = NativeGraph::open(&exhausted).unwrap();
    graph.sources[0].next = Instant::now();
    graph.capture_due("run", &revision);
    assert!(!graph.capture_failed);
    let sample = graph.latest_output(camera, "frame").unwrap();
    assert!(vision_packet(&sample, "run", &revision, camera, 2048).is_some());
    assert_eq!(graph.health(), 1);
    assert!(graph.stop());
    // A slow model consumer cannot hold up publication or accumulate old frames.
    let mut slow = config.clone();
    slow["nodes"][1]["node"]["settings"]["timeout_ms"] = json!(500);
    let mut graph = NativeGraph::open(&slow).unwrap();
    graph.sources[0].next = Instant::now();
    graph.capture_due("run", &revision);
    let entered_deadline = Instant::now() + Duration::from_secs(2);
    while calls.load(Ordering::Acquire) < 5 {
      assert!(Instant::now() < entered_deadline);
      std::thread::sleep(Duration::from_millis(1));
    }
    let publishing = Instant::now();
    for _ in 0..50 {
      graph.sources[0].next = Instant::now();
      graph.capture_due("run", &revision);
    }
    assert!(publishing.elapsed() < Duration::from_millis(150));
    assert_eq!(calls.load(Ordering::Acquire), 5);
    assert_eq!(
      graph.latest_output(camera, "frame").unwrap()["output"]["payload"]["sample"]["sequence"],
      51
    );
    assert!(graph.pools.broker.metrics().copy_bytes > 0);
    assert_eq!(graph.health(), 1);
    assert!(!graph.capture_failed);
    let stopping = Instant::now();
    assert!(graph.stop());
    assert!(stopping.elapsed() < Duration::from_millis(100));
    assert!(graph.latest_output(camera, "frame").is_none());
    let release_deadline = Instant::now() + Duration::from_secs(2);
    while graph.pools.broker.metrics().copy_bytes > 0 {
      assert!(Instant::now() < release_deadline);
      std::thread::sleep(Duration::from_millis(2));
    }
    graph.poll_inference("run", &revision);
    assert!(graph.latest_output(inference, "result").is_none());
    let socket = directory.path().join("async.sock");
    let worker_socket = socket.clone();
    let config = slow.clone();
    let worker_revision = revision.clone();
    let worker = std::thread::spawn(move || {
      serve_graph(&worker_socket, "run", &worker_revision, &config).unwrap()
    });
    let started = Instant::now();
    while calls.load(Ordering::Acquire) < 6 {
      assert!(started.elapsed() < Duration::from_secs(3));
      std::thread::sleep(Duration::from_millis(2));
    }
    let exchange = |request: Vec<u8>| -> Value {
      let mut stream = UnixStream::connect(&socket).unwrap();
      stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
      stream.write_all(&request).unwrap();
      stream.shutdown(std::net::Shutdown::Write).unwrap();
      let mut reply = Vec::new();
      stream.read_to_end(&mut reply).unwrap();
      serde_json::from_slice(&reply).unwrap()
    };
    let control = Instant::now();
    assert_eq!(exchange(b"status\n".to_vec())["state"], "ready");
    assert!(control.elapsed() < Duration::from_millis(200));
    std::thread::sleep(Duration::from_millis(80));
    let latest = exchange(
      json!({"op":"latest_output","run_id":"run","revision":revision,"node":camera,"port":"frame"})
        .to_string()
        .into_bytes(),
    );
    assert!(
      latest["sample"]["output"]["payload"]["sample"]["sequence"]
        .as_u64()
        .unwrap()
        >= 2
    );
    assert_eq!(calls.load(Ordering::Acquire), 6);
    let stopped = Instant::now();
    assert_eq!(exchange(b"stop\n".to_vec())["ok"], true);
    assert!(stopped.elapsed() < Duration::from_millis(200));
    worker.join().unwrap();
    // A direct RPC keeps its synchronous response contract without occupying the control lane.
    let socket = directory.path().join("direct.sock");
    let worker_socket = socket.clone();
    let asr = "eos/inference/audio/asr";
    let config = json!({"run_id":"run","revision":revision,"nodes":[{"path":asr,"builtin":"inference","node":{"node_type":"eos.inference.audio.asr@v0.2","settings":{"provider_id":"local","timeout_ms":1000}},"provider":{"transport":"http","endpoint":endpoint,"capabilities":["audio.asr"]}}],"edges":[],"data_types":[],"output_types":[{"node":asr,"port":"result","data_type":"inference_asr_result@v0.2"}]});
    let worker_revision = revision.clone();
    let worker = std::thread::spawn(move || {
      serve_graph(&worker_socket, "run", &worker_revision, &config).unwrap()
    });
    let deadline = Instant::now() + Duration::from_secs(2);
    while !socket.exists() {
      assert!(Instant::now() < deadline);
      std::thread::sleep(Duration::from_millis(2));
    }
    let mut direct = UnixStream::connect(&socket).unwrap();
    direct
      .set_read_timeout(Some(Duration::from_secs(2)))
      .unwrap();
    direct.write_all(json!({"op":"input","run_id":"run","revision":revision,"node":asr,"port":"request","payload":{"sample":{"source_time_ns":1,"clock":"simulation","sequence":1,"frame_id":"mic"},"request_id":"r","request":{"input":{"data_b64":"AAAA"}}}}).to_string().as_bytes()).unwrap();
    direct.shutdown(std::net::Shutdown::Write).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while calls.load(Ordering::Acquire) < 7 {
      assert!(Instant::now() < deadline);
      std::thread::sleep(Duration::from_millis(2));
    }
    let exchange = |request: &[u8]| -> Value {
      let mut stream = UnixStream::connect(&socket).unwrap();
      stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
      stream.write_all(request).unwrap();
      stream.shutdown(std::net::Shutdown::Write).unwrap();
      let mut reply = Vec::new();
      stream.read_to_end(&mut reply).unwrap();
      serde_json::from_slice(&reply).unwrap()
    };
    let status = Instant::now();
    assert_eq!(exchange(b"status\n")["state"], "ready");
    assert!(status.elapsed() < Duration::from_millis(200));
    let stop = Instant::now();
    assert_eq!(exchange(b"stop\n")["ok"], true);
    assert!(stop.elapsed() < Duration::from_millis(200));
    worker.join().unwrap();
    let mut cancelled = Vec::new();
    let _ = direct.read_to_end(&mut cancelled);
    assert!(cancelled.is_empty());
    server.join().unwrap();
  }
  #[test]
  fn inference_frame_delivery_cap_drops_intermediate_samples_without_backlog() {
    let start = Instant::now();
    let mut edge = GraphEdge {
      source: "camera".into(),
      output: "frame".into(),
      target: "inference".into(),
      input: "frame".into(),
      interval: Some(Duration::from_millis(200)),
      last_delivery: None,
    };
    assert!(edge.admit(start));
    assert!(!edge.admit(start + Duration::from_millis(199)));
    assert!(edge.admit(start + Duration::from_millis(200)));
    assert!(!edge.admit(start + Duration::from_millis(201)));
    assert!(edge.admit(start + Duration::from_secs(1)));
  }
  #[test]
  fn eos_speech_graph_exposes_latest_output() {
    use eos_builtin_nodes::hardware::speech::{OUTPUT_PORT, OUTPUT_TYPE};
    const TYPE_ID: &str = "eos.hardware.speech.speak@v0.2";

    let speaker = "eos/hardware/speech/voice";
    let revision = "a".repeat(64);
    let config = json!({"run_id":"run_1","revision":revision,
      "nodes":[{"path":speaker,"builtin":"sdk","node":{
        "node_type":TYPE_ID,"settings":{"retained_messages":2}
      }}],
      "edges":[],"data_types":[],
      "output_types":[
        {"node":speaker,"port":OUTPUT_PORT,"data_type":OUTPUT_TYPE}
      ]
    });
    let mut graph = NativeGraph::open(&config).unwrap();
    assert!(graph.latest_output(speaker, OUTPUT_PORT).is_none());
    let request = json!({"node":speaker,"port":"text","payload":{
      "message_id":"goal-1","source_id":"ei/cognition/model/openai",
      "source_time":"2026-12-15T00:00:00Z","sequence":0,"text":"Ready."
    }});
    let outputs = graph.input(&request, "run_1", &revision).unwrap();
    assert!(outputs
      .iter()
      .any(|output| output["output"]["port"] == "speak_text"
        && output["output"]["payload"] == "Ready."));
    let snapshot = graph.latest_output(speaker, OUTPUT_PORT).unwrap();
    assert_eq!(snapshot["output"]["payload"], "Ready.");
    assert!(graph.stop());
    assert!(graph.latest_output(speaker, OUTPUT_PORT).is_none());
  }
  #[test]
  fn direct_sdk_request_preserves_dispatcher_target_stop_and_byte_bound() {
    use eos_builtin_nodes::contracts::RECEIPT_TYPE;
    let dispatcher = "eos/dispatcher/parts/control";
    let revision = "a".repeat(64);
    let config = json!({"run_id":"run_1","revision":revision,
      "nodes":[{"path":dispatcher,"builtin":"sdk","node":{
        "node_type":"eos.dispatcher.parts.control_remote@v0.2",
        "settings":{"max_command_bytes":256,"parts":[{"port":"torso",
          "hardware_node":"eos/hardware/torso/lift","hardware_input":"command"}]}
      }}],
      "edges":[],"data_types":[],
      "output_types":[{"node":dispatcher,"port":"receipt","data_type":RECEIPT_TYPE}]
    });
    let request = json!({"node":dispatcher,"port":"request","payload":{
      "op":"stop","event_id":"stop-once","dispatcher":dispatcher
    }});
    let mut graph = NativeGraph::open(&config).unwrap();
    let mut invalid = request.clone();
    invalid["payload"]["dispatcher"] = json!("eos/dispatcher/parts/other");
    assert!(graph.input(&invalid, "run_1", &revision).is_err());
    assert!(graph.stop());
    let mut graph = NativeGraph::open(&config).unwrap();
    invalid["payload"] = json!({"op":"command","event_id":"oversize","dispatcher":dispatcher,
      "part_port":"torso","node":"eos/hardware/torso/lift","port":"command",
      "payload":{"value":"x".repeat(300)}});
    let error = graph.input(&invalid, "run_1", &revision).unwrap_err();
    assert!(error.to_string().contains("command_byte_limit"), "{error}");
    assert!(graph.stop());
    let mut graph = NativeGraph::open(&config).unwrap();
    let outputs = graph.input(&request, "run_1", &revision).unwrap();
    assert_eq!(outputs.len(), 1);
    assert_eq!(outputs[0]["node"], dispatcher);
    assert_eq!(outputs[0]["receipt_port"], "receipt");
    assert_eq!(outputs[0]["dispatcher_intent"], request["payload"]);
    assert!(graph.stop());
    assert!(graph.input(&request, "run_1", &revision).is_err());
  }
}
