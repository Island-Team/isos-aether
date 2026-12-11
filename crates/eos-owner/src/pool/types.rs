use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunIdentity {
  pub robot: String,
  pub eos: String,
  pub run_id: String,
  pub revision: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoolConfig {
  pub id: String,
  pub type_id: String,
  pub producer_node: String,
  pub producer_port: String,
  pub max_sample_bytes: usize,
  pub capacity_bytes: usize,
  #[serde(default)]
  pub history_samples: usize,
  #[serde(default)]
  pub history_bytes: usize,
  #[serde(default = "default_age")]
  pub history_max_age_ms: u64,
  #[serde(default = "default_age")]
  pub max_age_ms: u64,
  #[serde(default)]
  pub require_source_age: bool,
}
fn default_age() -> u64 {
  1000
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Isolation {
  /// Only scoped trusted host callbacks may use these borrows. Expiry cannot preempt them.
  Cooperative,
  /// A dedicated/failure-group worker with containment of every mapping holder.
  Supervised { worker: String },
  /// ABI boundaries without proven mapping lifetime must use owned copies.
  CopyOnly,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeConfig {
  pub id: String,
  pub pools: Vec<String>,
  pub max_borrowed_bytes: usize,
  pub max_copy_bytes: usize,
  #[serde(default = "one")]
  pub max_copies: usize,
  #[serde(default = "one")]
  pub max_leases: usize,
  #[serde(default = "one")]
  pub max_tasks: usize,
  #[serde(default = "one")]
  pub max_waiters: usize,
  pub lease_ms: u64,
  pub release_grace_ms: u64,
  pub isolation: Isolation,
}
fn one() -> usize {
  1
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
  pub robot: String,
  pub eos: String,
  pub revision: String,
  pub run_id: String,
  pub pool: String,
  pub generation: island_foundation::identity::Id,
  pub epoch: u64,
  pub sequence: u64,
}

impl Cursor {
  pub(crate) fn same_stream(&self, other: &Self) -> bool {
    self.robot == other.robot
      && self.eos == other.eos
      && self.revision == other.revision
      && self.run_id == other.run_id
      && self.pool == other.pool
      && self.generation == other.generation
      && self.epoch == other.epoch
  }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SampleMeta {
  pub source_sequence: u64,
  pub source_time_ns: Option<u64>,
  pub clock: String,
  /// Producer-qualified source age at ingestion, never inferred across clock domains.
  pub source_age_ms: Option<u64>,
  pub valid: bool,
}
impl Default for SampleMeta {
  fn default() -> Self {
    Self {
      source_sequence: 0,
      source_time_ns: None,
      clock: "monotonic".into(),
      source_age_ms: Some(0),
      valid: true,
    }
  }
}

#[derive(Clone, Debug)]
pub struct SampleInfo {
  pub identity: RunIdentity,
  pub cursor: Cursor,
  pub type_id: String,
  pub producer_node: String,
  pub producer_port: String,
  pub origin: Arc<PublicationOrigin>,
  pub source: SampleMeta,
  pub received: Instant,
  pub payload_bytes: usize,
}

/// The first retained output, shared by all storage aliases of a publication.
/// Its deployment scope is supplied by the containing sample's identity.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct PublicationOrigin {
  pub generation: island_foundation::identity::Id,
  pub node: String,
  pub port: String,
  pub pool: String,
  pub epoch: u64,
  pub sequence: u64,
}

#[derive(Clone, Debug)]
pub enum Selection {
  Latest,
  Newer(Cursor),
}
#[derive(Clone, Debug)]
pub struct ReadRequest {
  pub selection: Selection,
  pub max_age: Duration,
  pub deadline: Instant,
}
impl ReadRequest {
  pub fn latest(max_age: Duration) -> Self {
    Self {
      selection: Selection::Latest,
      max_age,
      deadline: Instant::now() + Duration::from_secs(1),
    }
  }
}

#[derive(Clone, Debug)]
pub struct HistoryRequest {
  pub after: Cursor,
  pub max_samples: usize,
  pub max_bytes: usize,
  pub max_age: Duration,
  pub deadline: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoolError {
  InvalidConfig,
  Unauthorized,
  UnknownPool,
  Stopped,
  Empty,
  Stale,
  FreshnessUnknown,
  InvalidSample,
  ProducerUnavailable,
  SourceChanged,
  Gap,
  Timeout,
  Cancelled,
  ResourceExhausted,
  BorrowUnsupported,
  LeaseExpired,
  NodeDisabled,
  InvalidFence,
  Io,
}
impl std::fmt::Display for PoolError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "pool_{:?}", self)
  }
}
impl std::error::Error for PoolError {}
pub type Result<T> = std::result::Result<T, PoolError>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecoveryAction {
  CancelNode { node: String },
  StopWorker { worker: String },
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct Metrics {
  pub published: u64,
  pub rejected: u64,
  pub dropped: u64,
  pub gaps: u64,
  pub expired: u64,
  pub active_leases: usize,
  pub pinned_bytes: usize,
  pub quarantined_bytes: usize,
  /// Live unique payload allocations and private staging, excluding consumer copies.
  pub physical_reserved_bytes: usize,
  /// Independent per-pool quota reservations; aliases each retain their own charge.
  pub logical_reserved_bytes: usize,
  pub copy_bytes: usize,
  pub copied_bytes_total: u64,
  pub copy_operations: u64,
  pub copy_buffer_allocations: u64,
  pub reused_copy_buffers: u64,
  pub cached_copy_bytes: usize,
  pub storage_allocations: u64,
  pub aliased_publications: u64,
  pub waiters: usize,
  pub metadata_reserved_bytes: usize,
}
