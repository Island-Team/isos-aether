use std::sync::atomic::AtomicBool;
pub use arm::Arm;

include!(concat!(env!("OUT_DIR"), "/hardware_mock_modules.rs"));

pub use arm_observer::ArmObserver;

pub static STOP: AtomicBool = AtomicBool::new(false);
pub const MAX_EVENTS_PER_RUN: usize = 4096;
pub fn valid_id(value: &str, max: usize) -> bool {
  !value.is_empty()
    && value.len() <= max
    && value
      .bytes()
      .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}
pub fn valid_button_source(path: &str) -> bool {
  let parts: Vec<_> = path.split('/').collect();
  matches!(parts.as_slice(), ["isos", "ui", "button", id] if !id.is_empty() && id.len() <= 48 && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')))
}
pub fn valid_dispatcher_source(path: &str) -> bool {
  let parts: Vec<_> = path.split('/').collect();
  matches!(parts.as_slice(), ["eos", "dispatcher", "parts", id] if valid_id(id, 48))
}
