use std::{
  any::Any,
  collections::{BTreeMap, VecDeque},
  sync::{
    Arc, Condvar, Mutex,
    atomic::{AtomicBool, Ordering},
  },
  time::{Duration, Instant},
};
use serde_json::Value;
use crate::{CompiledNode, Datatype, Node, Payload, Result, SdkError, Setup};

struct Queue {
  datatype: Datatype,
  count: usize,
  bytes_limit: usize,
  bytes: usize,
  values: VecDeque<(Value, usize)>,
}
struct State {
  open: bool,
  generation: u64,
  queues: BTreeMap<String, Queue>,
  routes: BTreeMap<String, Vec<String>>,
  sources: BTreeMap<String, Datatype>,
}
/// Trusted owner transport adapter. It receives a declared output source and a
/// schema-validated bounded value. The adapter must enforce its own callback
/// lane, generation, aggregate budgets and downstream admission restrictions.
pub type Emit = Arc<dyn Fn(&str, &Value) -> Result<()> + Send + Sync>;
struct Shared {
  state: Mutex<State>,
  changed: Condvar,
}
/// One local graph generation. Each destination has one FIFO shared by every
/// producer. Fan-out is sequential admission, not an atomic transaction.
#[derive(Clone)]
pub struct Router {
  shared: Arc<Shared>,
}
impl Router {
  pub fn new(generation: u64) -> Self {
    Self {
      shared: Arc::new(Shared {
        state: Mutex::new(State {
          open: true,
          generation,
          queues: BTreeMap::new(),
          routes: BTreeMap::new(),
          sources: BTreeMap::new(),
        }),
        changed: Condvar::new(),
      }),
    }
  }
  pub fn inbox(
    &self,
    name: &str,
    datatype: Datatype,
    count: usize,
    bytes_limit: usize,
  ) -> Result<Inbox> {
    datatype.validator()?;
    if count == 0 || bytes_limit == 0 {
      return Err(SdkError("FIFO bounds must be positive".into()));
    }
    let mut state = self
      .shared
      .state
      .lock()
      .map_err(|_| SdkError("router poisoned".into()))?;
    if !state.open || state.queues.contains_key(name) {
      return Err(SdkError("closed router or duplicate destination".into()));
    }
    state.queues.insert(
      name.into(),
      Queue {
        datatype,
        count,
        bytes_limit,
        bytes: 0,
        values: VecDeque::new(),
      },
    );
    Ok(Inbox {
      router: self.clone(),
      name: name.into(),
      generation: state.generation,
    })
  }
  pub fn publisher(&self, source: &str, datatype: Datatype) -> Result<Publisher> {
    let validator = datatype.validator()?;
    let mut state = self
      .shared
      .state
      .lock()
      .map_err(|_| SdkError("router poisoned".into()))?;
    if !state.open {
      return Err(SdkError("router stopped".into()));
    }
    if let Some(existing) = state.sources.get(source) {
      if existing != &datatype {
        return Err(SdkError("conflicting publication source datatype".into()));
      }
    }
    state.sources.insert(source.into(), datatype.clone());
    Ok(Publisher {
      router: self.clone(),
      source: source.into(),
      datatype,
      validator,
      generation: state.generation,
      cancelled: Arc::new(AtomicBool::new(false)),
      emit: None,
    })
  }
  pub fn connect(&self, publisher: &Publisher, inbox: &Inbox) -> Result<()> {
    if !Arc::ptr_eq(&self.shared, &publisher.router.shared)
      || !Arc::ptr_eq(&self.shared, &inbox.router.shared)
    {
      return Err(SdkError("route crosses routers".into()));
    }
    let mut state = self
      .shared
      .state
      .lock()
      .map_err(|_| SdkError("router poisoned".into()))?;
    if !state.open
      || state.generation != publisher.generation
      || state.generation != inbox.generation
    {
      return Err(SdkError("route generation closed".into()));
    }
    let queue = state
      .queues
      .get(&inbox.name)
      .ok_or_else(|| SdkError("missing destination".into()))?;
    if queue.datatype != publisher.datatype {
      return Err(SdkError("route datatype mismatch".into()));
    }
    let routes = state.routes.entry(publisher.source.clone()).or_default();
    if routes.contains(&inbox.name) {
      return Err(SdkError("duplicate route".into()));
    }
    routes.push(inbox.name.clone());
    Ok(())
  }
  /// Fence admission and discard queued work before owners release resources.
  pub fn stop(&self) {
    if let Ok(mut state) = self.shared.state.lock() {
      state.open = false;
      for queue in state.queues.values_mut() {
        queue.values.clear();
        queue.bytes = 0;
      }
      self.shared.changed.notify_all();
    }
  }
}
#[derive(Clone)]
pub struct Publisher {
  emit: Option<Emit>,
  router: Router,
  source: String,
  datatype: Datatype,
  validator: Arc<jsonschema::Validator>,
  generation: u64,
  cancelled: Arc<AtomicBool>,
}
impl Publisher {
  pub fn publish<P: Payload>(&self, payload: &P, timeout: Duration) -> Result<()> {
    if P::datatype() != self.datatype {
      return Err(SdkError("typed publication datatype mismatch".into()));
    }
    self.publish_value(serde_json::to_value(payload)?, timeout)
  }
  pub fn publish_value(&self, value: Value, timeout: Duration) -> Result<()> {
    self
      .validator
      .validate(&value)
      .map_err(|e| SdkError(format!("payload rejected: {e}")))?;
    let bytes = serde_json::to_vec(&value)?.len();
    if bytes > self.datatype.max_bytes {
      return Err(SdkError("payload exceeds datatype byte bound".into()));
    }
    if let Some(emit) = &self.emit {
      let state = self
        .router
        .shared
        .state
        .lock()
        .map_err(|_| SdkError("router poisoned".into()))?;
      if !state.open
        || state.generation != self.generation
        || self.cancelled.load(Ordering::Acquire)
      {
        return Err(SdkError("publication generation stopped".into()));
      }
      drop(state);
      return emit(&self.source, &value);
    }
    let deadline = Instant::now()
      .checked_add(timeout)
      .ok_or_else(|| SdkError("publication deadline overflow".into()))?;
    let mut state = self
      .router
      .shared
      .state
      .lock()
      .map_err(|_| SdkError("router poisoned".into()))?;
    let routes = state.routes.get(&self.source).cloned().unwrap_or_default();
    // Preflight impossible admissions before delivering to any consumer.
    for destination in &routes {
      if bytes > state.queues[destination].bytes_limit {
        return Err(SdkError("payload exceeds destination byte bound".into()));
      }
    }
    for destination in routes {
      loop {
        if !state.open
          || state.generation != self.generation
          || self.cancelled.load(Ordering::Acquire)
        {
          return Err(SdkError("publication generation stopped".into()));
        }
        let queue = state
          .queues
          .get_mut(&destination)
          .expect("bound destination");
        if queue.values.len() < queue.count
          && queue.bytes.saturating_add(bytes) <= queue.bytes_limit
        {
          queue.values.push_back((value.clone(), bytes));
          queue.bytes += bytes;
          self.router.shared.changed.notify_all();
          break;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
          return Err(SdkError("publication deadline exceeded".into()));
        }
        let (next, _) = self
          .router
          .shared
          .changed
          .wait_timeout(state, remaining)
          .map_err(|_| SdkError("router poisoned".into()))?;
        state = next;
      }
    }
    if !state.open || state.generation != self.generation || self.cancelled.load(Ordering::Acquire)
    {
      return Err(SdkError("publication generation stopped".into()));
    }
    Ok(())
  }
}
#[derive(Clone)]
pub struct Inbox {
  router: Router,
  name: String,
  generation: u64,
}
impl Inbox {
  pub fn receive(&self, timeout: Duration) -> Result<Option<Value>> {
    let deadline = Instant::now()
      .checked_add(timeout)
      .ok_or_else(|| SdkError("receive deadline overflow".into()))?;
    let mut state = self
      .router
      .shared
      .state
      .lock()
      .map_err(|_| SdkError("router poisoned".into()))?;
    loop {
      if !state.open || state.generation != self.generation {
        return Err(SdkError("receive generation stopped".into()));
      }
      let queue = state.queues.get_mut(&self.name).expect("bound destination");
      if let Some((value, bytes)) = queue.values.pop_front() {
        queue.bytes -= bytes;
        self.router.shared.changed.notify_all();
        return Ok(Some(value));
      }
      let remaining = deadline.saturating_duration_since(Instant::now());
      if remaining.is_zero() {
        return Ok(None);
      }
      let (next, _) = self
        .router
        .shared
        .changed
        .wait_timeout(state, remaining)
        .map_err(|_| SdkError("router poisoned".into()))?;
      state = next;
    }
  }
}
/// Deferred admission callback. Success only queues an intent; it never means execution completed.
pub type Dispatch = Arc<dyn Fn(serde_json::Value, &str) -> Result<()> + Send + Sync>;

/// Severity shared with the native ABI log callback.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum NodeLogLevel {
  Debug = 1,
  Info = 2,
  Warn = 3,
  Error = 4,
}
impl NodeLogLevel {
  pub const fn as_str(self) -> &'static str {
    match self {
      Self::Debug => "debug",
      Self::Info => "info",
      Self::Warn => "warn",
      Self::Error => "error",
    }
  }
}
/// A compact node diagnostic. The receiving owner attaches run and revision.
pub struct NodeLogRecord<'a> {
  pub instance: &'a str,
  pub level: NodeLogLevel,
  pub event: &'static str,
  pub message: &'a str,
  pub port: Option<&'a str>,
}
/// Trusted host sink. Keep delivery bounded and independent of node readiness.
pub type NodeLogSink = Arc<dyn Fn(&NodeLogRecord<'_>) + Send + Sync>;

#[derive(Clone)]
pub struct Runtime {
  instance: Arc<str>,
  dispatcher: Option<Dispatch>,
  logger: Option<NodeLogSink>,
  router: Router,
  outputs: Arc<BTreeMap<String, Publisher>>,
  cancelled: Arc<AtomicBool>,
  setup: Arc<Setup>,
  claimed: Arc<AtomicBool>,
  pools: BTreeMap<String, (crate::PoolRequirement, Arc<dyn Any + Send + Sync>)>,
}
impl Runtime {
  pub fn new(definition: &CompiledNode, router: Router, instance: &str) -> Result<Self> {
    let cancelled = Arc::new(AtomicBool::new(false));
    let mut outputs = BTreeMap::new();
    for port in definition.setup.outputs.values() {
      let mut publisher =
        router.publisher(&format!("{instance}/{}", port.name), port.datatype.clone())?;
      publisher.cancelled = Arc::clone(&cancelled);
      outputs.insert(port.name.clone(), publisher);
    }
    Ok(Self {
      instance: Arc::from(instance),
      dispatcher: None,
      logger: None,
      router,
      outputs: Arc::new(outputs),
      cancelled,
      setup: Arc::clone(&definition.setup),
      claimed: Arc::new(AtomicBool::new(false)),
      pools: BTreeMap::new(),
    })
  }
  /// Owner-assigned instance identity for validating node-local bindings.
  pub fn instance(&self) -> &str {
    &self.instance
  }
  /// Bind the owner's diagnostic sink before constructing the node.
  pub fn with_logger(mut self, logger: NodeLogSink) -> Self {
    self.logger = Some(logger);
    self
  }
  /// Record author-supplied operational context. Omit raw data and secrets.
  /// A cancelled generation or an unbound sink silently discards the message.
  pub fn log(&self, level: NodeLogLevel, message: &str) {
    if self.logger.is_some() && !self.cancelled() {
      let end = (0..=message.len().min(2048))
        .rev()
        .find(|index| message.is_char_boundary(*index))
        .expect("zero is a UTF-8 boundary");
      let message = island_foundation::logging::sanitize_text(&message[..end], 1024);
      self.diagnostic(level, "node_message", &message, None);
    }
  }
  pub(crate) fn diagnostic(
    &self,
    level: NodeLogLevel,
    event: &'static str,
    message: &str,
    port: Option<&str>,
  ) {
    if let Some(logger) = &self.logger {
      logger(&NodeLogRecord {
        instance: &self.instance,
        level,
        event,
        message,
        port,
      });
    }
  }
  /// Bind an owner-provided Dispatcher capability; declaration and generation remain mandatory.
  pub fn with_dispatcher(mut self, dispatch: Dispatch) -> Result<Self> {
    if self.setup.dispatcher_receipt.is_none() || self.dispatcher.is_some() {
      return Err(SdkError(
        "Dispatcher capability not declared or already bound".into(),
      ));
    }
    self.dispatcher = Some(dispatch);
    Ok(self)
  }
  /// Queue once for admission. Observe the declared receipt output for the actual outcome.
  pub fn dispatch(&self, request: serde_json::Value) -> Result<()> {
    if self.cancelled() {
      return Err(SdkError("Dispatcher capability generation stopped".into()));
    }
    let receipt = self
      .setup
      .dispatcher_receipt
      .as_deref()
      .ok_or_else(|| SdkError("Dispatcher capability not declared".into()))?;
    self
      .dispatcher
      .as_ref()
      .ok_or_else(|| SdkError("Dispatcher capability not bound".into()))?(request, receipt)
  }
  /// Inject an owner-validated capability, such as a Core pool client. The owner
  /// must enforce access, byte limits, identity, leases and physical Stop.
  pub fn with_pool<T: Any + Send + Sync>(
    mut self,
    name: &str,
    requirement: crate::PoolRequirement,
    capability: Arc<T>,
  ) -> Result<Self> {
    if self.setup.pools.get(name) != Some(&requirement) || self.pools.contains_key(name) {
      return Err(SdkError("pool binding does not match declaration".into()));
    }
    self.pools.insert(name.into(), (requirement, capability));
    Ok(self)
  }
  pub fn pool<T: Any + Send + Sync>(&self, name: &str) -> Result<Arc<T>> {
    if self.cancelled() {
      return Err(SdkError("pool capability generation stopped".into()));
    }
    self
      .pools
      .get(name)
      .ok_or_else(|| SdkError("pool capability not bound".into()))?
      .1
      .clone()
      .downcast::<T>()
      .map_err(|_| SdkError("pool capability type mismatch".into()))
  }
  pub(crate) fn validate(&self, setup: &Arc<Setup>) -> Result<()> {
    if !Arc::ptr_eq(&self.setup, setup)
      || self.cancelled()
      || setup
        .pools
        .keys()
        .any(|name| !self.pools.contains_key(name))
    {
      return Err(SdkError(
        "runtime declaration mismatch or unbound pool".into(),
      ));
    }
    if self
      .claimed
      .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
      .is_err()
    {
      return Err(SdkError("runtime is already owned by an instance".into()));
    }
    Ok(())
  }
  /// Replace the local FIFO carrier with a trusted owner emission adapter.
  /// The owner binds this before construction, and must reject publications
  /// outside its supported callback lane. This does not add FIFO guarantees to
  /// a carrier or bypass Dispatcher/pool admission owned by the injected sink.
  pub fn with_emitter(mut self, emit: Emit) -> Self {
    for publisher in Arc::make_mut(&mut self.outputs).values_mut() {
      publisher.emit = Some(emit.clone());
    }
    self
  }
  pub fn output(&self, name: &str) -> Result<Publisher> {
    self
      .outputs
      .get(name)
      .cloned()
      .ok_or_else(|| SdkError(format!("undeclared output: {name}")))
  }
  pub fn cancelled(&self) -> bool {
    self.cancelled.load(Ordering::Acquire)
      || self
        .router
        .shared
        .state
        .lock()
        .map_or(true, |state| !state.open)
  }
  pub fn stop(&self) {
    let _state = self.router.shared.state.lock();
    self.cancelled.store(true, Ordering::Release);
    self.router.shared.changed.notify_all();
  }
}
trait Instance: Send {
  fn endpoint(&mut self, name: &str, value: Value) -> Result<crate::EndpointTask>;
  fn start(&mut self) -> Result<()>;
  fn input(&mut self, port: &str, value: Value) -> Result<()>;
  fn poll(&mut self) -> Result<bool>;
  fn recover_input(&mut self, port: &str) -> bool;
  fn stop(&mut self) -> Result<()>;
}
impl<N: Node> Instance for N {
  fn endpoint(&mut self, name: &str, value: Value) -> Result<crate::EndpointTask> {
    Node::endpoint(self, name, value)
  }
  fn start(&mut self) -> Result<()> {
    Node::start(self)
  }
  fn input(&mut self, port: &str, value: Value) -> Result<()> {
    Node::input(self, port, value)
  }
  fn poll(&mut self) -> Result<bool> {
    Node::poll(self)
  }
  fn recover_input(&mut self, port: &str) -> bool {
    Node::recover_input(self, port)
  }
  fn stop(&mut self) -> Result<()> {
    Node::stop(self)
  }
}
struct CallbackFence(Runtime, bool);
impl Drop for CallbackFence {
  fn drop(&mut self) {
    if !self.1 {
      self.0.stop();
    }
  }
}
/// Serial caller-driven host. No unmanaged callback threads or implicit timers.
/// A failed cleanup remains unconfirmed and a later stop retries the hook.
pub struct Host {
  endpoints: crate::endpoint::Endpoints,
  node: Box<dyn Instance>,
  runtime: Runtime,
  inputs: BTreeMap<String, (Datatype, Arc<jsonschema::Validator>)>,
  ready: bool,
  started: bool,
  stopped: bool,
}
impl Host {
  pub(crate) fn new<N: Node>(node: N, runtime: Runtime, setup: Arc<Setup>) -> Self {
    let inputs = setup
      .inputs
      .iter()
      .map(|(name, p)| {
        (
          name.clone(),
          (
            p.datatype.clone(),
            p.datatype.validator().expect("compiled schema"),
          ),
        )
      })
      .collect();
    Self {
      endpoints: crate::endpoint::Endpoints::new(setup, runtime.clone()),
      node: Box::new(node),
      runtime,
      inputs,
      ready: false,
      started: false,
      stopped: false,
    }
  }
  pub fn begin_endpoint(
    &mut self,
    name: &str,
    role: crate::EndpointRole,
    id: &str,
    value: Value,
    deadline_ms: u64,
  ) -> Result<crate::EndpointReceipt> {
    if !self.ready() {
      return Err(SdkError("host is not ready".into()));
    }
    self
      .endpoints
      .begin(name, role, id, value, deadline_ms, |value| {
        let mut fence = CallbackFence(self.runtime.clone(), false);
        let task = self.node.endpoint(name, value);
        fence.1 = true;
        if task.is_err() {
          self.runtime.diagnostic(
            NodeLogLevel::Warn,
            "node_endpoint_rejected",
            "Endpoint callback rejected work",
            Some(name),
          );
        }
        task
      })
  }
  pub fn action_state(&self, name: &str, id: &str, cancel: bool) -> Result<Value> {
    if !self.ready() {
      return Err(SdkError("host is not ready".into()));
    }
    self.endpoints.action_state(name, id, cancel)
  }
  pub fn ready(&self) -> bool {
    self.ready && !self.runtime.cancelled()
  }
  pub fn start(&mut self) -> Result<()> {
    if self.started || self.runtime.cancelled() {
      return Err(SdkError("host already started or stopped".into()));
    }
    self.started = true;
    let mut fence = CallbackFence(self.runtime.clone(), false);
    match self.node.start() {
      Ok(()) => {
        self.ready = true;
        fence.1 = true;
        self
          .runtime
          .diagnostic(NodeLogLevel::Info, "node_ready", "Node started", None);
        Ok(())
      }
      Err(e) => {
        self.runtime.stop();
        self.runtime.diagnostic(
          NodeLogLevel::Error,
          "node_start_failed",
          "Node start callback failed",
          None,
        );
        Err(e)
      }
    }
  }
  pub fn input(&mut self, port: &str, value: Value) -> Result<()> {
    if !self.ready() {
      return Err(SdkError("host is not ready".into()));
    }
    let (datatype, validator) = self
      .inputs
      .get(port)
      .ok_or_else(|| SdkError(format!("undeclared input: {port}")))?;
    validator
      .validate(&value)
      .map_err(|e| SdkError(format!("input rejected: {e}")))?;
    if serde_json::to_vec(&value)?.len() > datatype.max_bytes {
      return Err(SdkError("input exceeds datatype byte bound".into()));
    }
    let mut fence = CallbackFence(self.runtime.clone(), false);
    match self.node.input(port, value) {
      Ok(()) => {
        fence.1 = true;
        Ok(())
      }
      Err(e) => {
        if !self.runtime.cancelled() && self.node.recover_input(port) && !self.runtime.cancelled() {
          fence.1 = true;
          self.runtime.diagnostic(
            NodeLogLevel::Warn,
            "node_input_recovered",
            "Input failed. Node remains available for new input",
            Some(port),
          );
        } else {
          self.ready = false;
          self.runtime.stop();
          self.runtime.diagnostic(
            NodeLogLevel::Error,
            "node_input_failed",
            "Input failed. Node admission closed",
            Some(port),
          );
        }
        Err(e)
      }
    }
  }
  pub fn poll(&mut self) -> Result<bool> {
    if !self.ready() {
      return Err(SdkError("host is not ready".into()));
    }
    let mut fence = CallbackFence(self.runtime.clone(), false);
    match self.node.poll() {
      Ok(pending) => {
        fence.1 = true;
        Ok(pending)
      }
      Err(error) => {
        self.ready = false;
        self.runtime.stop();
        self.runtime.diagnostic(
          NodeLogLevel::Error,
          "node_poll_failed",
          "Poll failed. Node admission closed",
          None,
        );
        Err(error)
      }
    }
  }
  pub fn stop(&mut self) -> Result<()> {
    self.ready = false;
    self.runtime.stop();
    if self.stopped {
      return Ok(());
    }
    if let Err(error) = self.endpoints.stop().and_then(|()| self.node.stop()) {
      self.runtime.diagnostic(
        NodeLogLevel::Error,
        "node_stop_unconfirmed",
        "Node Stop did not confirm cleanup",
        None,
      );
      return Err(error);
    }
    self.stopped = true;
    self.runtime.diagnostic(
      NodeLogLevel::Info,
      "node_stopped",
      "Node Stop confirmed",
      None,
    );
    Ok(())
  }
}
