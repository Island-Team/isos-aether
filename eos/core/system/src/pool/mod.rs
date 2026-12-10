//! Run-scoped typed resource storage. Payload validation belongs to the owning node codec.
//! Committed storage is immutable; expiry fences access/results but never revokes live memory.
mod broker;
mod memory;
mod types;
mod worker;

pub use broker::{
  BorrowedSample, Cancellation, CopyReservation, OwnedSample, PoolBroker, PoolDomain,
  ProducerHandle, Publication, TaskPermit,
};
pub use memory::SharedMapping;
pub use worker::IsolatedJob;
pub use types::*;

#[cfg(test)]
#[path = "../../../../../tests/rust/aether-system/pool_unit.rs"]
mod tests;

pub(crate) use broker::SharedSample;
