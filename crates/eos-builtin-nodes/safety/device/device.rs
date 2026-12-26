#[path = "device/estop.rs"]
mod service;
pub use service::{EmergencyStopService, IsolatedEstop};

include!(concat!(env!("OUT_DIR"), "/safety_device_modules.rs"));
