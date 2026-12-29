//! Monitor graph bindings are also consumed by the IsOS server.
#[path = "monitor/bindings.rs"]
pub mod bindings;

include!(concat!(env!("OUT_DIR"), "/ui_monitor_modules.rs"));
