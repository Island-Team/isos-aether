//! Direct-call Stop service shared by the EOS library and the optional graph declaration.
#[path = "device/estop.rs"]
mod service;
pub use service::{EmergencyStopService, IsolatedEstop};

include!(concat!(env!("OUT_DIR"), "/safety_device_modules.rs"));
