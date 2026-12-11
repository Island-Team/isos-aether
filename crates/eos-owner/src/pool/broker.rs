use super::*;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
pub struct Cancellation(pub(super) Arc<AtomicBool>);
impl Cancellation {
  pub fn cancel(&self) {
    self.0.store(true, Ordering::Release);
  }
  pub fn is_cancelled(&self) -> bool {
    self.0.load(Ordering::Acquire)
  }
}
/// One EOS process retains this domain across run generations. Retired leases and
/// owned copies keep their generation reservation charged until actual destruction.
#[derive(Clone)]
pub struct PoolDomain {
  state: Arc<DomainState>,
}
struct DomainState {
  quota: Mutex<DomainQuota>,
}
struct DomainQuota {
  used: usize,
  ceiling: usize,
}
struct DomainReservation {
  state: Arc<DomainState>,
  bytes: usize,
}
impl Drop for DomainReservation {
  fn drop(&mut self) {
    self.state.quota.lock().unwrap().used -= self.bytes;
  }
}
impl PoolDomain {
  pub fn new(ceiling: usize) -> Self {
    Self {
      state: Arc::new(DomainState {
        quota: Mutex::new(DomainQuota { used: 0, ceiling }),
      }),
    }
  }
  pub fn reserved_bytes(&self) -> usize {
    self.state.quota.lock().unwrap().used
  }
  /// Apply may tighten the owner limit only when old generations already fit it.
  pub fn set_ceiling(&self, ceiling: usize) -> Result<()> {
    let mut quota = self.state.quota.lock().unwrap();
    if quota.used > ceiling {
      return Err(PoolError::ResourceExhausted);
    }
    quota.ceiling = ceiling;
    Ok(())
  }
}

#[derive(Clone)]
pub struct PoolBroker {
  pub(super) inner: Arc<Inner>,
}
pub(super) struct Inner {
  identity: RunIdentity,
  generation: isos_foundation::identity::Id,
  pub(super) state: Mutex<State>,
  metadata: usize,
  storage: Mutex<Vec<Weak<Storage>>>,
  staging_bytes: AtomicUsize,
  storage_allocations: AtomicUsize,
  aliased_publications: AtomicUsize,
  domain: Arc<DomainReservation>,
  changed: Condvar,
}
pub(super) struct State {
  stopped: bool,
  pools: BTreeMap<String, PoolState>,
  pub(super) nodes: BTreeMap<String, NodeState>,
  leases: BTreeMap<u64, Lease>,
  next_id: u64,
  task_records: BTreeMap<u64, TaskRecord>,
  actions: VecDeque<RecoveryAction>,
  metrics: Metrics,
}
struct PoolState {
  config: PoolConfig,
  epoch: u64,
  sequence: u64,
  available: bool,
  invalid: bool,
  samples: VecDeque<Arc<Block>>,
  allocation: Arc<Allocation>,
}
struct Allocation {
  used: AtomicUsize,
  ceiling: usize,
  block_bytes: usize,
  _domain: Arc<DomainReservation>,
}
pub(super) struct Block {
  info: SampleInfo,
  pub(super) bytes: Arc<Storage>,
  allocation: Arc<Allocation>,
}
pub(super) enum Storage {
  Host(Vec<u8>),
  Shared(SharedMapping),
}
impl Block {
  fn bytes(&self) -> &[u8] {
    match self.bytes.as_ref() {
      Storage::Host(b) => b,
      Storage::Shared(b) => b.as_bytes(),
    }
  }
}
impl Drop for Block {
  fn drop(&mut self) {
    drop(std::mem::replace(
      &mut self.bytes,
      Arc::new(Storage::Host(Vec::new())),
    ));
    self
      .allocation
      .used
      .fetch_sub(self.allocation.block_bytes, Ordering::AcqRel);
  }
}
pub(super) struct NodeState {
  pub(super) config: NodeConfig,
  epoch: u64,
  disabled: bool,
  handles: usize,
  pinned: usize,
  copies: Arc<CopyBudget>,
  tasks: usize,
  waiters: usize,
}
struct CopyBudget {
  _domain: Arc<DomainReservation>,
  used: AtomicUsize,
  handles: AtomicUsize,
  ceiling: usize,
  cached: Mutex<Option<Vec<u8>>>,
  enabled: AtomicBool,
}
impl CopyBudget {
  fn reserve_bytes(&self, bytes: usize) -> Result<()> {
    let mut cache = self.cached.lock().unwrap();
    let cached = cache.as_ref().map_or(0, Vec::capacity);
    if self
      .used
      .load(Ordering::Acquire)
      .checked_add(bytes)
      .and_then(|n| n.checked_add(cached))
      .is_none_or(|n| n > self.ceiling)
    {
      cache.take();
    }
    reserve(&self.used, bytes, self.ceiling)
  }
}
struct Lease {
  node: String,
  node_epoch: u64,
  bytes: usize,
  expires: Instant,
  grace: Instant,
  expired: bool,
  escalated: bool,
}

struct TaskRecord {
  node: String,
  epoch: u64,
  deadline: Instant,
  grace: Instant,
  expired: bool,
  escalated: bool,
}

/// A reserved private staging block; partial writes are never visible to readers.
pub struct Publication {
  broker: PoolBroker,
  producer: ProducerHandle,
  bytes: Option<Vec<u8>>,
  allocation: Option<Arc<Allocation>>,
}
impl Publication {
  pub fn as_mut_bytes(&mut self) -> &mut [u8] {
    self.bytes.as_mut().unwrap()
  }
  pub fn commit(mut self, source: SampleMeta) -> Result<Cursor> {
    if !source.valid || !valid_id(&source.clock) {
      let _ = self.broker.invalidate(&self.producer);
      return Err(PoolError::InvalidSample);
    }
    let bytes = self.bytes.take().unwrap();
    self
      .broker
      .inner
      .staging_bytes
      .fetch_sub(bytes.capacity(), Ordering::AcqRel);
    let storage = Storage::Host(bytes);
    self.broker.commit_storage(
      &self.producer,
      source,
      storage,
      self.allocation.take().unwrap(),
      Instant::now(),
    )
  }
}
impl Drop for Publication {
  fn drop(&mut self) {
    if let Some(bytes) = self.bytes.take() {
      self
        .broker
        .inner
        .staging_bytes
        .fetch_sub(bytes.capacity(), Ordering::AcqRel);
      drop(bytes);
    }
    if let Some(a) = self.allocation.take() {
      a.used.fetch_sub(a.block_bytes, Ordering::AcqRel);
    }
  }
}

/// Only the owner obtains producer capabilities; node settings never construct these fields.
#[derive(Clone)]
pub struct ProducerHandle {
  broker: Weak<Inner>,
  pool: String,
  epoch: u64,
}

/// Trusted host capability for immutable forwarding within one broker generation.
/// No serialized payload or plugin callback can manufacture this capability.
#[derive(Clone)]
pub(crate) struct SharedSample {
  broker: Weak<Inner>,
  block: Arc<Block>,
}
impl SharedSample {
  pub(crate) fn info(&self) -> &SampleInfo {
    &self.block.info
  }
  pub(crate) fn as_bytes(&self) -> &[u8] {
    self.block.bytes()
  }
}

/// A tracked, immutable guard. Rust references cannot outlive this guard.
/// Trusted host use only: passing raw pointers to unqualified FFI is forbidden.
pub struct BorrowedSample {
  broker: Weak<Inner>,
  id: u64,
  pub(super) block: Arc<Block>,
}
impl BorrowedSample {
  pub(crate) fn shared_sample(&self) -> Result<SharedSample> {
    let inner = self.broker.upgrade().ok_or(PoolError::Stopped)?;
    let mut state = inner.state.lock().unwrap();
    expire(&mut state, Instant::now());
    if state.stopped {
      return Err(PoolError::Stopped);
    }
    if state.leases.get(&self.id).is_none_or(|lease| lease.expired) {
      return Err(PoolError::LeaseExpired);
    }
    check_selected(&state, &self.block)?;
    Ok(SharedSample {
      broker: self.broker.clone(),
      block: self.block.clone(),
    })
  }
  pub fn info(&self) -> &SampleInfo {
    &self.block.info
  }
  pub fn as_bytes(&self) -> &[u8] {
    self.block.bytes()
  }
  pub fn is_expired(&self) -> bool {
    let Some(inner) = self.broker.upgrade() else {
      return true;
    };
    let mut s = inner.state.lock().unwrap();
    expire(&mut s, Instant::now());
    s.stopped || s.leases.get(&self.id).is_none_or(|l| l.expired)
  }
  /// The caller keeps its original borrow if reservation/allocation fails.
  pub fn try_into_owned(self) -> std::result::Result<OwnedSample, (Self, PoolError)> {
    match self.to_owned() {
      Ok(copy) => Ok(copy),
      Err(error) => Err((self, error)),
    }
  }
  pub fn to_owned(&self) -> Result<OwnedSample> {
    let inner = self.broker.upgrade().ok_or(PoolError::Stopped)?;
    let (copies, node) = {
      let mut s = inner.state.lock().unwrap();
      expire(&mut s, Instant::now());
      if s.stopped {
        return Err(PoolError::Stopped);
      }
      let lease = s.leases.get(&self.id).ok_or(PoolError::InvalidFence)?;
      if lease.expired {
        return Err(PoolError::LeaseExpired);
      }
      (
        reserve_copy(&s, &lease.node, self.block.bytes().len(), 1)?,
        lease.node.clone(),
      )
    };
    make_copy(&inner, &self.block, copies, &node, None)
  }
}
impl Drop for BorrowedSample {
  fn drop(&mut self) {
    if let Some(inner) = self.broker.upgrade() {
      let mut s = inner.state.lock().unwrap();
      // Check monotonic time even when release wins against a delayed watchdog wake.
      expire(&mut s, Instant::now());
      release(&mut s, self.id);
      inner.changed.notify_all();
    }
  }
}

pub struct OwnedSample {
  info: SampleInfo,
  bytes: Vec<u8>,
  charged_bytes: usize,
  reusable: bool,
  reservation: Arc<CopyBudget>,
}

pub struct CopyReservation {
  bytes: usize,
  reservation: Arc<CopyBudget>,
}
impl Drop for CopyReservation {
  fn drop(&mut self) {
    self
      .reservation
      .used
      .fetch_sub(self.bytes, Ordering::AcqRel);
    self.reservation.handles.fetch_sub(1, Ordering::AcqRel);
  }
}
impl OwnedSample {
  /// Reserve before decoding/building additional node-owned representations.
  pub fn account_additional_bytes(&mut self, bytes: usize) -> Result<()> {
    let charged = self
      .charged_bytes
      .checked_add(bytes)
      .ok_or(PoolError::ResourceExhausted)?;
    self.reservation.reserve_bytes(bytes)?;
    self.charged_bytes = charged;
    Ok(())
  }
  pub fn info(&self) -> &SampleInfo {
    &self.info
  }
  pub fn as_bytes(&self) -> &[u8] {
    &self.bytes
  }
  pub fn as_mut_bytes(&mut self) -> &mut [u8] {
    &mut self.bytes
  }
}
impl Drop for OwnedSample {
  fn drop(&mut self) {
    let bytes = std::mem::take(&mut self.bytes);
    let mut cache = self.reservation.cached.lock().unwrap();
    let old = self
      .reservation
      .used
      .fetch_sub(self.charged_bytes, Ordering::AcqRel);
    if self.reusable
      && self.reservation.enabled.load(Ordering::Acquire)
      && cache.is_none()
      && old
        .saturating_sub(self.charged_bytes)
        .checked_add(bytes.capacity())
        .is_some_and(|n| n <= self.reservation.ceiling)
    {
      *cache = Some(bytes);
    }
    self.reservation.handles.fetch_sub(1, Ordering::AcqRel);
  }
}

/// A task fences late results even after all borrowed input has been released.
pub struct TaskPermit {
  broker: Weak<Inner>,
  id: u64,
  node: String,
  epoch: u64,
  deadline: Instant,
  sources: Vec<(String, u64)>,
}
impl TaskPermit {
  pub fn track_source(&mut self, cursor: &Cursor) -> Result<()> {
    let inner = self.broker.upgrade().ok_or(PoolError::Stopped)?;
    let s = inner.state.lock().unwrap();
    check_running(&s)?;
    if !cursor_matches(cursor, &inner) || !s.nodes[&self.node].config.pools.contains(&cursor.pool) {
      return Err(PoolError::InvalidFence);
    }
    if s.pools[&cursor.pool].epoch != cursor.epoch {
      return Err(PoolError::SourceChanged);
    }
    if self
      .sources
      .iter()
      .any(|(pool, epoch)| pool == &cursor.pool && *epoch != cursor.epoch)
    {
      return Err(PoolError::SourceChanged);
    }
    if !self.sources.iter().any(|(pool, _)| pool == &cursor.pool) {
      self.sources.push((cursor.pool.clone(), cursor.epoch));
    }
    Ok(())
  }
  pub fn accept_result(&self) -> Result<()> {
    let inner = self.broker.upgrade().ok_or(PoolError::Stopped)?;
    let mut s = inner.state.lock().unwrap();
    expire(&mut s, Instant::now());
    check_running(&s)?;
    let n = s.nodes.get(&self.node).ok_or(PoolError::Unauthorized)?;
    if n.disabled || n.epoch != self.epoch {
      return Err(PoolError::NodeDisabled);
    }
    if Instant::now() >= self.deadline {
      return Err(PoolError::Timeout);
    }
    for (pool, epoch) in &self.sources {
      let p = &s.pools[pool];
      if p.epoch != *epoch {
        return Err(PoolError::SourceChanged);
      }
      if !p.available {
        return Err(PoolError::ProducerUnavailable);
      }
      if p.invalid {
        return Err(PoolError::InvalidSample);
      }
    }
    Ok(())
  }
}
impl Drop for TaskPermit {
  fn drop(&mut self) {
    if let Some(inner) = self.broker.upgrade() {
      let mut s = inner.state.lock().unwrap();
      s.task_records.remove(&self.id);
      if let Some(n) = s.nodes.get_mut(&self.node) {
        n.tasks = n.tasks.saturating_sub(1);
      }
    }
  }
}

impl PoolBroker {
  fn metadata_budget(pools: &[PoolConfig], nodes: &[NodeConfig]) -> Result<usize> {
    if pools.len() > 4096 || nodes.len() > 4096 {
      return Err(PoolError::InvalidConfig);
    }
    let blocks = pools
      .iter()
      .map(|p| {
        p.capacity_bytes
          .checked_div(p.max_sample_bytes)
          .map(|v| v as u64)
          .ok_or(PoolError::InvalidConfig)
      })
      .collect::<Result<Vec<_>>>()?;
    let limits = nodes
      .iter()
      .map(|n| aether_node_profile::pool::MetadataNodeLimits {
        resource_count: n.pools.len() as u64,
        lease_count: n.max_leases as u64,
        task_count: n.max_tasks as u64,
        waiter_count: n.max_waiters as u64,
        copy_count: n.max_copies as u64,
      })
      .collect::<Vec<_>>();
    let bytes = aether_node_profile::pool::metadata_reserved_bytes(&blocks, &limits)
      .map_err(|_| PoolError::InvalidConfig)?;
    usize::try_from(bytes).map_err(|_| PoolError::InvalidConfig)
  }
  /// Conservative payload plus bookkeeping ceiling for Apply admission.
  pub fn required_budget(pools: &[PoolConfig], nodes: &[NodeConfig]) -> Result<usize> {
    let mut bytes = Self::metadata_budget(pools, nodes)?;
    for p in pools {
      bytes = bytes
        .checked_add(p.capacity_bytes)
        .ok_or(PoolError::InvalidConfig)?;
    }
    for n in nodes {
      bytes = bytes
        .checked_add(n.max_copy_bytes)
        .ok_or(PoolError::InvalidConfig)?;
    }
    Ok(bytes)
  }
  pub fn domain_reserved_bytes(&self) -> usize {
    self.inner.domain.state.quota.lock().unwrap().used
  }

  pub fn metadata_reserved_bytes(&self) -> usize {
    self.inner.metadata
  }
  pub fn new(
    identity: RunIdentity,
    pools: Vec<PoolConfig>,
    nodes: Vec<NodeConfig>,
    eos_budget: usize,
  ) -> Result<Self> {
    Self::new_in_domain(identity, pools, nodes, &PoolDomain::new(eos_budget))
  }
  pub fn new_in_domain(
    identity: RunIdentity,
    pools: Vec<PoolConfig>,
    nodes: Vec<NodeConfig>,
    domain: &PoolDomain,
  ) -> Result<Self> {
    let total = Self::required_budget(&pools, &nodes)?;
    let eos_budget = {
      let mut quota = domain.state.quota.lock().unwrap();
      let next = quota
        .used
        .checked_add(total)
        .ok_or(PoolError::ResourceExhausted)?;
      if next > quota.ceiling {
        return Err(PoolError::ResourceExhausted);
      }
      quota.used = next;
      quota.ceiling
    };
    let domain = Arc::new(DomainReservation {
      state: domain.state.clone(),
      bytes: total,
    });

    if [
      &identity.robot,
      &identity.eos,
      &identity.run_id,
      &identity.revision,
    ]
    .iter()
    .any(|v| !valid_id(v))
      || pools.len() > 4096
      || nodes.len() > 4096
    {
      return Err(PoolError::InvalidConfig);
    }
    let metadata = Self::metadata_budget(&pools, &nodes)?;
    let mut ps = BTreeMap::new();
    let mut ns = BTreeMap::new();
    let mut reserved = 0usize;
    for p in pools {
      if !valid_id(&p.id)
        || !valid_id(&p.type_id)
        || !valid_id(&p.producer_node)
        || !valid_id(&p.producer_port)
        || p.max_sample_bytes == 0
        || p.max_sample_bytes > 256 * 1024 * 1024
        || p.max_age_ms == 0
        || p.max_age_ms > 86_400_000
        || p.history_max_age_ms == 0
        || p.history_max_age_ms > 86_400_000
        || p.history_samples > 4096
        || (p.history_samples == 0) != (p.history_bytes == 0)
        || p.history_bytes > p.capacity_bytes
        || ps.contains_key(&p.id)
      {
        return Err(PoolError::InvalidConfig);
      }
      reserved = reserved
        .checked_add(p.capacity_bytes)
        .ok_or(PoolError::InvalidConfig)?;
      let allocation = Arc::new(Allocation {
        used: AtomicUsize::new(0),
        ceiling: p.capacity_bytes,
        block_bytes: p.max_sample_bytes,
        _domain: domain.clone(),
      });
      ps.insert(
        p.id.clone(),
        PoolState {
          config: p,
          epoch: 1,
          sequence: 0,
          available: true,
          invalid: false,
          samples: VecDeque::new(),
          allocation,
        },
      );
    }
    for n in nodes {
      if !valid_id(&n.id)
        || ns.contains_key(&n.id)
        || n.max_leases > 4096
        || n.max_tasks == 0
        || n.max_tasks > 4096
        || n.max_waiters > 4096
        || n.max_copies > 4096
        || n.lease_ms == 0
        || n.lease_ms > 60_000
        || n.release_grace_ms > 60_000
        || n.pools.len() > 4096
        || n.pools.iter().any(|p| !ps.contains_key(p))
        || n
          .pools
          .iter()
          .collect::<std::collections::BTreeSet<_>>()
          .len()
          != n.pools.len()
        || matches!(&n.isolation,Isolation::Supervised{worker} if !valid_id(worker))
      {
        return Err(PoolError::InvalidConfig);
      }
      reserved = reserved
        .checked_add(n.max_copy_bytes)
        .ok_or(PoolError::InvalidConfig)?;
      let copy_budget = Arc::new(CopyBudget {
        _domain: domain.clone(),
        used: AtomicUsize::new(0),
        handles: AtomicUsize::new(0),
        ceiling: n.max_copy_bytes,
        cached: Mutex::new(None),
        enabled: AtomicBool::new(true),
      });
      ns.insert(
        n.id.clone(),
        NodeState {
          config: n,
          epoch: 1,
          disabled: false,
          handles: 0,
          pinned: 0,
          copies: copy_budget,
          tasks: 0,
          waiters: 0,
        },
      );
    }
    for p in ps.values() {
      let pinned = ns
        .values()
        .filter(|n| {
          !matches!(n.config.isolation, Isolation::CopyOnly)
            && n.config.pools.contains(&p.config.id)
        })
        .try_fold(0usize, |a, n| a.checked_add(n.config.max_borrowed_bytes))
        .ok_or(PoolError::InvalidConfig)?;
      let required = p
        .config
        .max_sample_bytes
        .checked_mul(2)
        .and_then(|v| v.checked_add(p.config.history_bytes))
        .and_then(|v| v.checked_add(pinned))
        .ok_or(PoolError::InvalidConfig)?;
      if p.config.capacity_bytes < required {
        return Err(PoolError::InvalidConfig);
      }
    }
    if reserved
      .checked_add(metadata)
      .is_none_or(|v| v > eos_budget)
    {
      return Err(PoolError::ResourceExhausted);
    }
    let generation = isos_foundation::identity::Id::random().map_err(|_| PoolError::Io)?;
    let inner = Arc::new(Inner {
      generation,
      storage: Mutex::new(Vec::new()),
      staging_bytes: AtomicUsize::new(0),
      storage_allocations: AtomicUsize::new(0),
      aliased_publications: AtomicUsize::new(0),
      identity,
      metadata,
      domain,
      state: Mutex::new(State {
        stopped: false,
        pools: ps,
        nodes: ns,
        leases: BTreeMap::new(),
        next_id: 1,
        task_records: BTreeMap::new(),
        actions: VecDeque::new(),
        metrics: Metrics::default(),
      }),
      changed: Condvar::new(),
    });
    let weak = Arc::downgrade(&inner);
    std::thread::Builder::new()
      .name("eos-pool-deadlines".into())
      .stack_size(128 * 1024)
      .spawn(move || loop {
        std::thread::sleep(Duration::from_millis(2));
        let Some(inner) = weak.upgrade() else { break };
        let mut state = inner.state.lock().unwrap();
        expire(&mut state, Instant::now());
        inner.changed.notify_all();
        if state.stopped && state.leases.is_empty() && state.task_records.is_empty() {
          break;
        }
      })
      .map_err(|_| PoolError::ResourceExhausted)?;
    Ok(Self { inner })
  }

  pub fn producer(&self, pool: &str, node: &str, port: &str) -> Result<ProducerHandle> {
    let s = self.inner.state.lock().unwrap();
    check_running(&s)?;
    let p = s.pools.get(pool).ok_or(PoolError::UnknownPool)?;
    if p.config.producer_node != node || p.config.producer_port != port {
      return Err(PoolError::Unauthorized);
    }
    Ok(ProducerHandle {
      broker: Arc::downgrade(&self.inner),
      pool: pool.into(),
      epoch: p.epoch,
    })
  }

  pub fn begin_publish(&self, h: &ProducerHandle, len: usize) -> Result<Publication> {
    let allocation = {
      let mut s = self.inner.state.lock().unwrap();
      check_producer(&self.inner, &s, h)?;
      let p = s.pools.get_mut(&h.pool).unwrap();
      if len == 0 || len > p.config.max_sample_bytes {
        p.invalid = true;
        return Err(PoolError::InvalidSample);
      }
      trim(p, Instant::now());
      let a = p.allocation.clone();
      if reserve(&a.used, a.block_bytes, a.ceiling).is_err() {
        s.metrics.dropped += 1;
        return Err(PoolError::ResourceExhausted);
      }
      a
    };
    let mut bytes = Vec::new();
    if bytes.try_reserve_exact(len).is_err() {
      allocation
        .used
        .fetch_sub(allocation.block_bytes, Ordering::AcqRel);
      return Err(PoolError::ResourceExhausted);
    }
    bytes.resize(len, 0);
    self
      .inner
      .staging_bytes
      .fetch_add(bytes.capacity(), Ordering::AcqRel);
    Ok(Publication {
      broker: self.clone(),
      producer: h.clone(),
      bytes: Some(bytes),
      allocation: Some(allocation),
    })
  }

  /// Ingestion copy/ownership transfer is bounded. Domain codecs validate before this call.
  pub fn publish(
    &self,
    producer: &ProducerHandle,
    source: SampleMeta,
    bytes: Vec<u8>,
  ) -> Result<Cursor> {
    self.publish_storage(producer, source, bytes, false, Instant::now())
  }
  /// Linux committed payload uses a sealed memfd and a read-only host mapping.
  pub fn publish_shared(
    &self,
    producer: &ProducerHandle,
    source: SampleMeta,
    bytes: Vec<u8>,
  ) -> Result<Cursor> {
    self.publish_storage(producer, source, bytes, true, Instant::now())
  }
  /// Create one immutable mapping reusable by trusted typed host routes.
  pub(crate) fn publish_host_sample_at(
    &self,
    producer: &ProducerHandle,
    source: SampleMeta,
    bytes: Vec<u8>,
    received: Instant,
  ) -> Result<SharedSample> {
    self.publish_sample_storage(producer, source, bytes, false, received)
  }
  pub(crate) fn publish_shared_sample_at(
    &self,
    producer: &ProducerHandle,
    source: SampleMeta,
    bytes: Vec<u8>,
    received: Instant,
  ) -> Result<SharedSample> {
    self.publish_sample_storage(producer, source, bytes, true, received)
  }
  /// Alias payload storage, retaining independent pool quotas, cursor and validity.
  pub(crate) fn publish_alias(
    &self,
    producer: &ProducerHandle,
    sample: &SharedSample,
  ) -> Result<SharedSample> {
    if !sample.broker.ptr_eq(&Arc::downgrade(&self.inner)) {
      return Err(PoolError::InvalidFence);
    }
    let allocation = {
      let mut state = self.inner.state.lock().unwrap();
      check_producer(&self.inner, &state, producer)?;
      check_selected(&state, &sample.block)?;
      let pool = state.pools.get_mut(&producer.pool).unwrap();
      if pool.config.type_id != sample.block.info.type_id
        || match sample.block.bytes.as_ref() {
          Storage::Host(bytes) => bytes.capacity(),
          Storage::Shared(mapping) => mapping.as_bytes().len(),
        } > pool.config.max_sample_bytes
      {
        pool.invalid = true;
        state.metrics.rejected += 1;
        self.inner.changed.notify_all();
        return Err(PoolError::InvalidSample);
      }
      trim(pool, Instant::now());
      let allocation = pool.allocation.clone();
      if reserve(&allocation.used, allocation.block_bytes, allocation.ceiling).is_err() {
        state.metrics.dropped += 1;
        return Err(PoolError::ResourceExhausted);
      }
      allocation
    };
    self
      .commit_shared_storage(
        producer,
        sample.info().source.clone(),
        sample.block.bytes.clone(),
        allocation,
        sample.info().received,
        Some(sample.info().origin.clone()),
      )
      .inspect(|_| {
        self
          .inner
          .aliased_publications
          .fetch_add(1, Ordering::Relaxed);
      })
  }
  fn publish_storage(
    &self,
    h: &ProducerHandle,
    source: SampleMeta,
    bytes: Vec<u8>,
    shared: bool,
    received: Instant,
  ) -> Result<Cursor> {
    self
      .publish_sample_storage(h, source, bytes, shared, received)
      .map(|sample| sample.info().cursor.clone())
  }
  fn publish_sample_storage(
    &self,
    h: &ProducerHandle,
    source: SampleMeta,
    bytes: Vec<u8>,
    shared: bool,
    received: Instant,
  ) -> Result<SharedSample> {
    let allocation = {
      let mut s = self.inner.state.lock().unwrap();
      check_producer(&self.inner, &s, h)?;
      let p = s.pools.get_mut(&h.pool).unwrap();
      if bytes.len() > p.config.max_sample_bytes
        || bytes.capacity() > p.config.max_sample_bytes
        || bytes.is_empty()
        || !source.valid
        || !valid_id(&source.clock)
      {
        p.invalid = true;
        s.metrics.rejected += 1;
        self.inner.changed.notify_all();
        return Err(PoolError::InvalidSample);
      }
      trim(p, Instant::now());
      let a = p.allocation.clone();
      if reserve(&a.used, a.block_bytes, a.ceiling).is_err() {
        s.metrics.dropped += 1;
        return Err(PoolError::ResourceExhausted);
      }
      a
    };
    // No host lock spans allocation, ingestion, mmap, or copying.
    let storage = if shared {
      match SharedMapping::new(&bytes) {
        Ok(m) => {
          drop(bytes);
          Storage::Shared(m)
        }
        Err(e) => {
          allocation
            .used
            .fetch_sub(allocation.block_bytes, Ordering::AcqRel);
          return Err(e);
        }
      }
    } else {
      Storage::Host(bytes)
    };
    self.commit_shared_storage(
      h,
      source,
      self.track_storage(storage),
      allocation,
      received,
      None,
    )
  }

  fn commit_storage(
    &self,
    h: &ProducerHandle,
    source: SampleMeta,
    storage: Storage,
    allocation: Arc<Allocation>,
    received: Instant,
  ) -> Result<Cursor> {
    self
      .commit_shared_storage(
        h,
        source,
        self.track_storage(storage),
        allocation,
        received,
        None,
      )
      .map(|sample| sample.info().cursor.clone())
  }
  fn track_storage(&self, storage: Storage) -> Arc<Storage> {
    let storage = Arc::new(storage);
    self
      .inner
      .storage_allocations
      .fetch_add(1, Ordering::Relaxed);
    let mut tracked = self.inner.storage.lock().unwrap();
    tracked.retain(|storage| storage.strong_count() > 0);
    tracked.push(Arc::downgrade(&storage));
    storage
  }
  fn commit_shared_storage(
    &self,
    h: &ProducerHandle,
    source: SampleMeta,
    storage: Arc<Storage>,
    allocation: Arc<Allocation>,
    received: Instant,
    origin: Option<Arc<PublicationOrigin>>,
  ) -> Result<SharedSample> {
    let size = match storage.as_ref() {
      Storage::Host(b) => b.len(),
      Storage::Shared(b) => b.as_bytes().len(),
    };
    let mut s = self.inner.state.lock().unwrap();
    if let Err(e) = check_producer(&self.inner, &s, h) {
      drop(s);
      drop(storage);
      allocation
        .used
        .fetch_sub(allocation.block_bytes, Ordering::AcqRel);
      return Err(e);
    }
    let p = s.pools.get_mut(&h.pool).unwrap();
    p.sequence = match p.sequence.checked_add(1) {
      Some(v) => v,
      None => {
        drop(s);
        drop(storage);
        allocation
          .used
          .fetch_sub(allocation.block_bytes, Ordering::AcqRel);
        return Err(PoolError::ResourceExhausted);
      }
    };
    let cursor = self.cursor(&h.pool, p.epoch, p.sequence);
    let info = SampleInfo {
      identity: self.inner.identity.clone(),
      cursor: cursor.clone(),
      type_id: p.config.type_id.clone(),
      producer_node: p.config.producer_node.clone(),
      producer_port: p.config.producer_port.clone(),
      origin: origin.unwrap_or_else(|| {
        Arc::new(PublicationOrigin {
          generation: self.inner.generation.clone(),
          node: p.config.producer_node.clone(),
          port: p.config.producer_port.clone(),
          pool: h.pool.clone(),
          epoch: p.epoch,
          sequence: p.sequence,
        })
      }),
      source,
      received,
      payload_bytes: size,
    };
    let block = Arc::new(Block {
      info,
      bytes: storage,
      allocation,
    });
    p.samples.push_back(block.clone());
    p.available = true;
    p.invalid = false;
    trim(p, Instant::now());
    s.metrics.published += 1;
    self.inner.changed.notify_all();
    Ok(SharedSample {
      broker: Arc::downgrade(&self.inner),
      block,
    })
  }

  pub fn source_unavailable(&self, h: &ProducerHandle) -> Result<()> {
    let mut s = self.inner.state.lock().unwrap();
    check_producer(&self.inner, &s, h)?;
    s.pools.get_mut(&h.pool).unwrap().available = false;
    self.inner.changed.notify_all();
    Ok(())
  }
  pub fn invalidate(&self, h: &ProducerHandle) -> Result<()> {
    let mut s = self.inner.state.lock().unwrap();
    check_producer(&self.inner, &s, h)?;
    s.pools.get_mut(&h.pool).unwrap().invalid = true;
    self.inner.changed.notify_all();
    Ok(())
  }
  pub fn restart_producer(&self, h: &ProducerHandle) -> Result<ProducerHandle> {
    let mut s = self.inner.state.lock().unwrap();
    check_producer(&self.inner, &s, h)?;
    let p = s.pools.get_mut(&h.pool).unwrap();
    p.epoch = p.epoch.checked_add(1).ok_or(PoolError::ResourceExhausted)?;
    p.sequence = 0;
    p.available = true;
    p.invalid = false;
    p.samples.clear();
    self.inner.changed.notify_all();
    Ok(ProducerHandle {
      broker: h.broker.clone(),
      pool: h.pool.clone(),
      epoch: p.epoch,
    })
  }

  pub fn borrow(
    &self,
    node: &str,
    pool: &str,
    request: ReadRequest,
    cancel: &Cancellation,
  ) -> Result<BorrowedSample> {
    let block = self.select(node, pool, &request, cancel)?;
    let mut s = self.inner.state.lock().unwrap();
    expire(&mut s, Instant::now());
    check_running(&s)?;
    check_selected(&s, &block)?;
    fresh(&s.pools[pool], &block, request.max_age)?;
    let next_id = s
      .next_id
      .checked_add(1)
      .ok_or(PoolError::ResourceExhausted)?;
    let n = check_node_mut(&mut s, node, pool)?;
    if matches!(n.config.isolation, Isolation::CopyOnly) {
      return Err(PoolError::BorrowUnsupported);
    }
    if n.handles >= n.config.max_leases
      || n
        .pinned
        .checked_add(block.allocation.block_bytes)
        .is_none_or(|v| v > n.config.max_borrowed_bytes)
    {
      return Err(PoolError::ResourceExhausted);
    }
    if cancel.is_cancelled() {
      return Err(PoolError::Cancelled);
    }
    if Instant::now() >= request.deadline {
      return Err(PoolError::Timeout);
    }
    let expires = Instant::now() + Duration::from_millis(n.config.lease_ms);
    let grace = expires + Duration::from_millis(n.config.release_grace_ms);
    let epoch = n.epoch;
    n.handles += 1;
    n.pinned += block.allocation.block_bytes;
    let id = s.next_id;
    s.next_id = next_id;
    s.leases.insert(
      id,
      Lease {
        node: node.into(),
        node_epoch: epoch,
        bytes: block.allocation.block_bytes,
        expires,
        grace,
        expired: false,
        escalated: false,
      },
    );
    Ok(BorrowedSample {
      broker: Arc::downgrade(&self.inner),
      id,
      block,
    })
  }
  pub fn copy(
    &self,
    node: &str,
    pool: &str,
    request: ReadRequest,
    cancel: &Cancellation,
  ) -> Result<OwnedSample> {
    self.copy_inner(node, pool, request, cancel, false, None)
  }
  /// Reuse at most one sufficiently sized private copy allocation within the node grant.
  pub fn copy_recycled(
    &self,
    node: &str,
    pool: &str,
    request: ReadRequest,
    cancel: &Cancellation,
  ) -> Result<OwnedSample> {
    self.copy_inner(node, pool, request, cancel, true, None)
  }
  pub fn copy_recycled_if_newer(
    &self,
    node: &str,
    pool: &str,
    request: ReadRequest,
    cancel: &Cancellation,
    after: Option<&Cursor>,
  ) -> Result<OwnedSample> {
    self.copy_inner(node, pool, request, cancel, true, after)
  }
  fn cursor(&self, pool: &str, epoch: u64, sequence: u64) -> Cursor {
    let identity = &self.inner.identity;
    Cursor {
      robot: identity.robot.clone(),
      eos: identity.eos.clone(),
      revision: identity.revision.clone(),
      run_id: identity.run_id.clone(),
      pool: pool.into(),
      generation: self.inner.generation.clone(),
      epoch,
      sequence,
    }
  }

  pub(crate) fn initial_cursor(&self, pool: &str, run_id: &str) -> Result<Cursor> {
    let state = self.inner.state.lock().unwrap();
    check_running(&state)?;
    if run_id != self.inner.identity.run_id {
      return Err(PoolError::InvalidFence);
    }
    let producer = state.pools.get(pool).ok_or(PoolError::UnknownPool)?;
    Ok(self.cursor(pool, producer.epoch, 0))
  }

  fn copy_inner(
    &self,
    node: &str,
    pool: &str,
    request: ReadRequest,
    cancel: &Cancellation,
    reusable: bool,
    after: Option<&Cursor>,
  ) -> Result<OwnedSample> {
    let block = self.select(node, pool, &request, cancel)?;
    if let Some(after) = after {
      if !after.same_stream(&block.info.cursor) {
        return Err(PoolError::SourceChanged);
      }
      if block.info.cursor.sequence <= after.sequence {
        return Err(PoolError::Empty);
      }
    }
    let copies = {
      let mut s = self.inner.state.lock().unwrap();
      expire(&mut s, Instant::now());
      check_running(&s)?;
      check_selected(&s, &block)?;
      reserve_copy(&s, node, block.bytes().len(), 1)?
    };
    let copy = make_copy_recycled(&self.inner, &block, copies, node, Some(cancel), reusable)?;
    if Instant::now() >= request.deadline {
      return Err(PoolError::Timeout);
    }
    {
      let s = self.inner.state.lock().unwrap();
      fresh(&s.pools[pool], &block, request.max_age)?;
    }
    Ok(copy)
  }

  fn select(
    &self,
    node: &str,
    pool: &str,
    request: &ReadRequest,
    cancel: &Cancellation,
  ) -> Result<Arc<Block>> {
    if request.deadline.saturating_duration_since(Instant::now()) > Duration::from_secs(60) {
      return Err(PoolError::InvalidConfig);
    }
    let mut s = self.inner.state.lock().unwrap();
    expire(&mut s, Instant::now());
    check_running(&s)?;
    check_node_mut(&mut s, node, pool)?;
    let mut registered = false;
    let result = loop {
      expire(&mut s, Instant::now());
      if let Err(e) = check_running(&s) {
        break Err(e);
      }
      if let Err(e) = check_node_mut(&mut s, node, pool) {
        break Err(e);
      }
      if cancel.is_cancelled() {
        break Err(PoolError::Cancelled);
      }
      if Instant::now() >= request.deadline {
        break Err(PoolError::Timeout);
      }
      let p = &s.pools[pool];
      if !p.available {
        break Err(PoolError::ProducerUnavailable);
      }
      if p.invalid {
        break Err(PoolError::InvalidSample);
      }
      let after = match &request.selection {
        Selection::Latest => None,
        Selection::Newer(c) => {
          if !cursor_matches(c, &self.inner) || c.pool != pool || c.epoch != p.epoch {
            break Err(PoolError::SourceChanged);
          }
          Some(c.sequence)
        }
      };
      if let Some(block) = p
        .samples
        .back()
        .filter(|b| after.is_none_or(|seq| b.info.cursor.sequence > seq))
      {
        if let Err(e) = fresh(p, block, request.max_age) {
          break Err(e);
        }
        let block = block.clone();
        if after.is_some_and(|seq| block.info.cursor.sequence > seq.saturating_add(1)) {
          s.metrics.gaps += 1;
        }
        break Ok(block);
      }
      if matches!(request.selection, Selection::Latest) {
        break Err(PoolError::Empty);
      }
      if !registered {
        let n = s.nodes.get_mut(node).unwrap();
        // Waiting while holding a borrow risks circular resource exhaustion.
        if n.handles > 0 || n.waiters >= n.config.max_waiters {
          break Err(PoolError::ResourceExhausted);
        }
        n.waiters += 1;
        registered = true;
      }
      let duration = request
        .deadline
        .saturating_duration_since(Instant::now())
        .min(Duration::from_millis(5));
      s = self.inner.changed.wait_timeout(s, duration).unwrap().0;
    };
    if registered {
      s.nodes.get_mut(node).unwrap().waiters -= 1;
    }
    result
  }

  /// History is all-or-nothing. A gap never silently supplies a partial temporal window.
  pub fn history(
    &self,
    node: &str,
    pool: &str,
    after: &Cursor,
    max_samples: usize,
    max_bytes: usize,
    max_age: Duration,
  ) -> Result<Vec<OwnedSample>> {
    self.history_request(
      node,
      pool,
      HistoryRequest {
        after: after.clone(),
        max_samples,
        max_bytes,
        max_age,
        deadline: Instant::now() + Duration::from_secs(1),
      },
      &Cancellation::default(),
    )
  }

  fn history_blocks(
    &self,
    node: &str,
    pool: &str,
    request: &HistoryRequest,
    cancel: &Cancellation,
  ) -> Result<Vec<Arc<Block>>> {
    if request.deadline.saturating_duration_since(Instant::now()) > Duration::from_secs(60) {
      return Err(PoolError::InvalidConfig);
    }
    if cancel.is_cancelled() {
      return Err(PoolError::Cancelled);
    }
    if Instant::now() >= request.deadline {
      return Err(PoolError::Timeout);
    }
    let mut s = self.inner.state.lock().unwrap();
    expire(&mut s, Instant::now());
    check_running(&s)?;
    check_node_mut(&mut s, node, pool)?;
    let p = &s.pools[pool];
    if request.after.pool != pool
      || !cursor_matches(&request.after, &self.inner)
      || request.after.epoch != p.epoch
    {
      return Err(PoolError::SourceChanged);
    }
    if !p.available {
      return Err(PoolError::ProducerUnavailable);
    }
    if p.invalid {
      return Err(PoolError::InvalidSample);
    }
    if request.max_samples == 0
      || request.max_samples > p.config.history_samples
      || request.max_bytes > p.config.history_bytes
    {
      return Err(PoolError::ResourceExhausted);
    }
    if p
      .samples
      .front()
      .is_some_and(|b| b.info.cursor.sequence > request.after.sequence.saturating_add(1))
    {
      return Err(PoolError::Gap);
    }
    let blocks: Vec<_> = p
      .samples
      .iter()
      .filter(|b| b.info.cursor.sequence > request.after.sequence)
      .take(request.max_samples)
      .cloned()
      .collect();
    if blocks.is_empty() {
      return Err(PoolError::Empty);
    }
    let bytes = blocks.iter().map(|b| b.bytes().len()).sum::<usize>();
    if bytes > request.max_bytes {
      return Err(PoolError::ResourceExhausted);
    }
    for b in &blocks {
      fresh(p, b, request.max_age)?;
    }
    Ok(blocks)
  }

  pub fn borrow_history(
    &self,
    node: &str,
    pool: &str,
    request: HistoryRequest,
    cancel: &Cancellation,
  ) -> Result<Vec<BorrowedSample>> {
    let blocks = self.history_blocks(node, pool, &request, cancel)?;
    let mut s = self.inner.state.lock().unwrap();
    expire(&mut s, Instant::now());
    check_running(&s)?;
    for block in &blocks {
      check_selected(&s, block)?;
      fresh(&s.pools[pool], block, request.max_age)?;
    }
    if cancel.is_cancelled() {
      return Err(PoolError::Cancelled);
    }
    if Instant::now() >= request.deadline {
      return Err(PoolError::Timeout);
    }
    let first_id = s.next_id;
    let next_id = first_id
      .checked_add(blocks.len() as u64)
      .ok_or(PoolError::ResourceExhausted)?;
    let bytes = blocks
      .iter()
      .try_fold(0usize, |a, b| a.checked_add(b.allocation.block_bytes))
      .ok_or(PoolError::ResourceExhausted)?;
    let n = check_node_mut(&mut s, node, pool)?;
    if matches!(n.config.isolation, Isolation::CopyOnly) {
      return Err(PoolError::BorrowUnsupported);
    }
    if n
      .handles
      .checked_add(blocks.len())
      .is_none_or(|v| v > n.config.max_leases)
      || n
        .pinned
        .checked_add(bytes)
        .is_none_or(|v| v > n.config.max_borrowed_bytes)
    {
      return Err(PoolError::ResourceExhausted);
    }
    let epoch = n.epoch;
    let expires = Instant::now() + Duration::from_millis(n.config.lease_ms);
    let grace = expires + Duration::from_millis(n.config.release_grace_ms);
    n.handles += blocks.len();
    n.pinned += bytes;
    s.next_id = next_id;
    let mut result = Vec::with_capacity(blocks.len());
    for (offset, block) in blocks.into_iter().enumerate() {
      let id = first_id + offset as u64;
      s.leases.insert(
        id,
        Lease {
          node: node.into(),
          node_epoch: epoch,
          bytes: block.allocation.block_bytes,
          expires,
          grace,
          expired: false,
          escalated: false,
        },
      );
      result.push(BorrowedSample {
        broker: Arc::downgrade(&self.inner),
        id,
        block,
      });
    }
    Ok(result)
  }

  pub fn history_request(
    &self,
    node: &str,
    pool: &str,
    request: HistoryRequest,
    cancel: &Cancellation,
  ) -> Result<Vec<OwnedSample>> {
    let deadline = request.deadline;
    let blocks = self.history_blocks(node, pool, &request, cancel)?;
    let total = blocks.iter().map(|b| b.bytes().len()).sum::<usize>();
    let reservation = {
      let mut s = self.inner.state.lock().unwrap();
      expire(&mut s, Instant::now());
      check_running(&s)?;
      for block in &blocks {
        check_selected(&s, block)?;
      }
      reserve_copy(&s, node, total, blocks.len())?
    };
    // One reservation backs the whole operation, transferred to individual copies.
    let count = blocks.len();
    let mut result = Vec::new();
    let mut allocated = 0;
    for block in blocks {
      if cancel.is_cancelled() || Instant::now() >= deadline {
        reservation
          .used
          .fetch_sub(total - allocated, Ordering::AcqRel);
        reservation
          .handles
          .fetch_sub(count - result.len(), Ordering::AcqRel);
        return Err(if cancel.is_cancelled() {
          PoolError::Cancelled
        } else {
          PoolError::Timeout
        });
      }
      match make_copy(&self.inner, &block, reservation.clone(), node, Some(cancel)) {
        Ok(c) => {
          allocated += c.as_bytes().len();
          result.push(c)
        }
        Err(e) => {
          reservation
            .used
            .fetch_sub(total - allocated - block.bytes().len(), Ordering::AcqRel);
          reservation
            .handles
            .fetch_sub(count - result.len() - 1, Ordering::AcqRel);
          return Err(e);
        }
      }
    }
    if Instant::now() >= deadline {
      return Err(PoolError::Timeout);
    }
    {
      let s = self.inner.state.lock().unwrap();
      check_running(&s)?;
      let p = &s.pools[pool];
      for sample in &result {
        if sample.info.cursor.epoch != p.epoch {
          return Err(PoolError::SourceChanged);
        }
        fresh_info(p, &sample.info, request.max_age)?;
      }
    }
    Ok(result)
  }

  pub fn reserve_copy_bytes(&self, node: &str, bytes: usize) -> Result<CopyReservation> {
    let mut s = self.inner.state.lock().unwrap();
    expire(&mut s, Instant::now());
    check_running(&s)?;
    let reservation = reserve_copy(&s, node, bytes, 1)?;
    Ok(CopyReservation { bytes, reservation })
  }

  pub fn begin_task(&self, node: &str, timeout: Duration) -> Result<TaskPermit> {
    if timeout.is_zero() || timeout > Duration::from_secs(60) {
      return Err(PoolError::InvalidConfig);
    }
    let mut s = self.inner.state.lock().unwrap();
    expire(&mut s, Instant::now());
    check_running(&s)?;
    let next_id = s
      .next_id
      .checked_add(1)
      .ok_or(PoolError::ResourceExhausted)?;
    let n = s.nodes.get_mut(node).ok_or(PoolError::Unauthorized)?;
    if n.disabled {
      return Err(PoolError::NodeDisabled);
    }
    if n.tasks >= n.config.max_tasks {
      return Err(PoolError::ResourceExhausted);
    }
    n.tasks += 1;
    let epoch = n.epoch;
    let pools = n.config.pools.clone();
    let deadline = Instant::now() + timeout;
    let grace = deadline + Duration::from_millis(n.config.release_grace_ms);
    let id = s.next_id;
    s.next_id = next_id;
    s.task_records.insert(
      id,
      TaskRecord {
        node: node.into(),
        epoch,
        deadline,
        grace,
        expired: false,
        escalated: false,
      },
    );
    let sources = pools
      .into_iter()
      .map(|id| {
        let epoch = s.pools[&id].epoch;
        (id, epoch)
      })
      .collect();
    Ok(TaskPermit {
      broker: Arc::downgrade(&self.inner),
      id,
      node: node.into(),
      epoch,
      deadline,
      sources,
    })
  }

  /// Supervisor calls this only after all old handles/copies/tasks have drained.
  pub fn restart_node(&self, node: &str) -> Result<()> {
    let mut s = self.inner.state.lock().unwrap();
    check_running(&s)?;
    let n = s.nodes.get_mut(node).ok_or(PoolError::Unauthorized)?;
    if n.handles > 0 || n.tasks > 0 || n.waiters > 0 || n.copies.used.load(Ordering::Acquire) > 0 {
      return Err(PoolError::ResourceExhausted);
    }
    n.epoch = n.epoch.checked_add(1).ok_or(PoolError::ResourceExhausted)?;
    n.disabled = false;
    Ok(())
  }
  pub fn take_recovery_actions(&self) -> Vec<RecoveryAction> {
    let mut s = self.inner.state.lock().unwrap();
    expire(&mut s, Instant::now());
    s.actions.drain(..).collect()
  }
  pub fn metrics(&self) -> Metrics {
    let mut s = self.inner.state.lock().unwrap();
    expire(&mut s, Instant::now());
    let mut m = s.metrics.clone();
    m.active_leases = s.leases.len();
    m.pinned_bytes = s.leases.values().map(|l| l.bytes).sum();
    m.quarantined_bytes = s
      .leases
      .values()
      .filter(|l| l.expired)
      .map(|l| l.bytes)
      .sum();
    m.logical_reserved_bytes = s
      .pools
      .values()
      .map(|p| p.allocation.used.load(Ordering::Acquire))
      .sum();
    m.physical_reserved_bytes = self
      .inner
      .storage
      .lock()
      .unwrap()
      .iter()
      .filter_map(Weak::upgrade)
      .map(|storage| match storage.as_ref() {
        Storage::Host(bytes) => bytes.capacity(),
        Storage::Shared(mapping) => mapping.as_bytes().len(),
      })
      .sum::<usize>()
      + self.inner.staging_bytes.load(Ordering::Acquire);
    m.storage_allocations = self.inner.storage_allocations.load(Ordering::Relaxed) as u64;
    m.aliased_publications = self.inner.aliased_publications.load(Ordering::Relaxed) as u64;
    m.copy_bytes = s
      .nodes
      .values()
      .map(|n| n.copies.used.load(Ordering::Acquire))
      .sum();
    m.cached_copy_bytes = s
      .nodes
      .values()
      .map(|n| {
        n.copies
          .cached
          .lock()
          .unwrap()
          .as_ref()
          .map_or(0, Vec::capacity)
      })
      .sum();
    m.waiters = s.nodes.values().map(|n| n.waiters).sum();
    m.metadata_reserved_bytes = self.inner.metadata;
    m
  }
  pub fn stop(&self) {
    let mut s = self.inner.state.lock().unwrap();
    s.stopped = true;
    for n in s.nodes.values_mut() {
      n.copies.enabled.store(false, Ordering::Release);
      n.copies.cached.lock().unwrap().take();
      n.disabled = true;
    }
    for p in s.pools.values_mut() {
      p.samples.clear();
      p.available = false;
    }
    self.inner.changed.notify_all();
  }
}

fn cursor_matches(cursor: &Cursor, inner: &Inner) -> bool {
  let identity = &inner.identity;
  cursor.generation == inner.generation
    && cursor.robot == identity.robot
    && cursor.eos == identity.eos
    && cursor.run_id == identity.run_id
    && cursor.revision == identity.revision
}

fn valid_id(s: &str) -> bool {
  !s.is_empty() && s.len() <= 1024 && !s.chars().any(char::is_control)
}
fn check_running(s: &State) -> Result<()> {
  if s.stopped {
    Err(PoolError::Stopped)
  } else {
    Ok(())
  }
}
fn check_producer(inner: &Arc<Inner>, s: &State, h: &ProducerHandle) -> Result<()> {
  check_running(s)?;
  if !Weak::ptr_eq(&h.broker, &Arc::downgrade(inner)) {
    return Err(PoolError::InvalidFence);
  }
  if s.pools.get(&h.pool).is_none_or(|p| p.epoch != h.epoch) {
    return Err(PoolError::SourceChanged);
  }
  Ok(())
}
fn check_node_mut<'a>(s: &'a mut State, node: &str, pool: &str) -> Result<&'a mut NodeState> {
  let n = s.nodes.get_mut(node).ok_or(PoolError::Unauthorized)?;
  if n.disabled {
    return Err(PoolError::NodeDisabled);
  }
  if !n.config.pools.iter().any(|p| p == pool) {
    return Err(PoolError::Unauthorized);
  }
  Ok(n)
}
fn check_selected(s: &State, b: &Block) -> Result<()> {
  let p = &s.pools[&b.info.cursor.pool];
  if p.epoch != b.info.cursor.epoch {
    return Err(PoolError::SourceChanged);
  }
  if !p.available {
    return Err(PoolError::ProducerUnavailable);
  }
  if p.invalid {
    return Err(PoolError::InvalidSample);
  }
  Ok(())
}
fn fresh(p: &PoolState, b: &Block, max_age: Duration) -> Result<()> {
  fresh_info(p, &b.info, max_age)
}
fn fresh_info(p: &PoolState, info: &SampleInfo, max_age: Duration) -> Result<()> {
  let limit = max_age.min(Duration::from_millis(p.config.max_age_ms));
  let residence = info.received.elapsed();
  if residence > limit {
    return Err(PoolError::Stale);
  }
  match info.source.source_age_ms {
    Some(age) if Duration::from_millis(age).saturating_add(residence) > limit => {
      Err(PoolError::Stale)
    }
    None if p.config.require_source_age => Err(PoolError::FreshnessUnknown),
    _ => Ok(()),
  }
}
fn trim(p: &mut PoolState, now: Instant) {
  let mut bytes = p
    .samples
    .iter()
    .map(|b| b.allocation.block_bytes)
    .sum::<usize>();
  while p.samples.len() > 1
    && (p.samples.len() > p.config.history_samples.saturating_add(1)
      || bytes.saturating_sub(p.samples.back().unwrap().allocation.block_bytes)
        > p.config.history_bytes
      || now.duration_since(p.samples.front().unwrap().info.received)
        > Duration::from_millis(p.config.history_max_age_ms))
  {
    if let Some(b) = p.samples.pop_front() {
      bytes -= b.allocation.block_bytes;
    }
  }
}
fn reserve(counter: &AtomicUsize, bytes: usize, ceiling: usize) -> Result<()> {
  counter
    .fetch_update(Ordering::AcqRel, Ordering::Acquire, |old| {
      old.checked_add(bytes).filter(|v| *v <= ceiling)
    })
    .map(|_| ())
    .map_err(|_| PoolError::ResourceExhausted)
}
fn reserve_copy(s: &State, node: &str, bytes: usize, count: usize) -> Result<Arc<CopyBudget>> {
  let n = s.nodes.get(node).ok_or(PoolError::Unauthorized)?;
  if n.disabled {
    return Err(PoolError::NodeDisabled);
  }
  reserve(&n.copies.handles, count, n.config.max_copies)?;
  if let Err(error) = n.copies.reserve_bytes(bytes) {
    n.copies.handles.fetch_sub(count, Ordering::AcqRel);
    return Err(error);
  }
  Ok(n.copies.clone())
}
fn make_copy(
  inner: &Arc<Inner>,
  block: &Arc<Block>,
  reservation: Arc<CopyBudget>,
  node: &str,
  cancel: Option<&Cancellation>,
) -> Result<OwnedSample> {
  make_copy_recycled(inner, block, reservation, node, cancel, false)
}
fn make_copy_recycled(
  inner: &Arc<Inner>,
  block: &Arc<Block>,
  reservation: Arc<CopyBudget>,
  node: &str,
  cancel: Option<&Cancellation>,
  reusable: bool,
) -> Result<OwnedSample> {
  let len = block.bytes().len();
  let (cached, charged_bytes) = if reusable {
    let mut cache = reservation.cached.lock().unwrap();
    if cache.as_ref().is_some_and(|v| v.capacity() < len) {
      cache.take();
    }
    let charged = cache.as_ref().map_or(len, Vec::capacity);
    // Transfer cached capacity to active accounting while holding the same lock
    // used by every new reservation; no uncharged buffer can escape the cache.
    if let Err(error) = reserve(&reservation.used, charged - len, reservation.ceiling) {
      reservation.used.fetch_sub(len, Ordering::AcqRel);
      reservation.handles.fetch_sub(1, Ordering::AcqRel);
      return Err(error);
    }
    (cache.take(), charged)
  } else {
    (None, len)
  };
  let reused = cached.is_some();
  let mut bytes = cached.unwrap_or_default();
  bytes.clear();
  if bytes.try_reserve_exact(len).is_err() {
    reservation.used.fetch_sub(charged_bytes, Ordering::AcqRel);
    reservation.handles.fetch_sub(1, Ordering::AcqRel);
    return Err(PoolError::ResourceExhausted);
  }
  bytes.extend_from_slice(block.bytes());
  let sample = OwnedSample {
    info: block.info.clone(),
    bytes,
    charged_bytes,
    reusable,
    reservation,
  };
  let mut s = inner.state.lock().unwrap();
  if reused {
    s.metrics.reused_copy_buffers += 1;
  } else {
    s.metrics.copy_buffer_allocations += 1;
  }
  s.metrics.copied_bytes_total = s.metrics.copied_bytes_total.saturating_add(len as u64);
  s.metrics.copy_operations = s.metrics.copy_operations.saturating_add(1);
  expire(&mut s, Instant::now());
  check_running(&s)?;
  check_selected(&s, block)?;
  if s.nodes.get(node).is_none_or(|n| n.disabled) {
    return Err(PoolError::NodeDisabled);
  }
  if cancel.is_some_and(Cancellation::is_cancelled) {
    return Err(PoolError::Cancelled);
  }
  Ok(sample)
}
fn expire(s: &mut State, now: Instant) {
  for lease in s.leases.values_mut() {
    if !lease.expired && now >= lease.expires {
      lease.expired = true;
      s.metrics.expired += 1;
      let n = s.nodes.get_mut(&lease.node).unwrap();
      if n.epoch == lease.node_epoch && !n.disabled {
        n.disabled = true;
        let action = RecoveryAction::CancelNode {
          node: lease.node.clone(),
        };
        if !s.actions.contains(&action) {
          s.actions.push_back(action);
        }
      }
    }
    if lease.expired && !lease.escalated && now >= lease.grace {
      lease.escalated = true;
      if let Isolation::Supervised { worker } = &s.nodes[&lease.node].config.isolation {
        let action = RecoveryAction::StopWorker {
          worker: worker.clone(),
        };
        if !s.actions.contains(&action) {
          s.actions.push_back(action);
        }
      }
    }
  }
  for task in s.task_records.values_mut() {
    if !task.expired && now >= task.deadline {
      task.expired = true;
      let n = s.nodes.get_mut(&task.node).unwrap();
      if n.epoch == task.epoch && !n.disabled {
        n.disabled = true;
        let action = RecoveryAction::CancelNode {
          node: task.node.clone(),
        };
        if !s.actions.contains(&action) {
          s.actions.push_back(action);
        }
      }
    }
    if task.expired && !task.escalated && now >= task.grace {
      task.escalated = true;
      if let Isolation::Supervised { worker } = &s.nodes[&task.node].config.isolation {
        let action = RecoveryAction::StopWorker {
          worker: worker.clone(),
        };
        if !s.actions.contains(&action) {
          s.actions.push_back(action);
        }
      }
    }
  }
}
fn release(s: &mut State, id: u64) {
  if let Some(l) = s.leases.remove(&id) {
    if let Some(n) = s.nodes.get_mut(&l.node) {
      n.handles = n.handles.saturating_sub(1);
      n.pinned = n.pinned.saturating_sub(l.bytes);
    }
  }
}
