//! Mock hardware services composed by the EOS worker and exposed by the selected graph nodes.
use std::sync::atomic::AtomicBool;
#[path = "mock/arm.rs"]
mod adapter;
#[path = "mock/observer.rs"]
mod observer;
pub use adapter::Arm;
pub use observer::ArmObserver;

include!(concat!(env!("OUT_DIR"), "/hardware_mock_modules.rs"));


pub static STOP: AtomicBool = AtomicBool::new(false);
pub const MAX_EVENTS_PER_RUN: usize = 4096;
pub use crate::direct::valid_identity as valid_id;

/// Read-only sample from the owner's selected mock hardware adapter.
pub trait ObservationSampler: Send {
  fn observation(&self, run_id: &str, revision: &str) -> serde_json::Value;
}
pub fn valid_button_source(path: &str) -> bool {
  let parts: Vec<_> = path.split('/').collect();
  matches!(parts.as_slice(), ["isos", "ui", "button", id] if !id.is_empty() && id.len() <= 48 && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')))
}
pub fn valid_dispatcher_source(path: &str) -> bool {
  let parts: Vec<_> = path.split('/').collect();
  matches!(parts.as_slice(), ["eos", "dispatcher", "parts", id] if valid_id(id, 48))
}
