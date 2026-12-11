//! EOS node authoring facade over the shared Rust declaration and local-host SDK.
//! Pools and Dispatcher authority remain with the EOS owner.
pub use island_node_sdk::*;
mod export;
pub use export::export_native;
#[doc(hidden)]
pub mod native;

#[macro_export]
macro_rules! settings {
  ($($tokens:tt)*) => { $crate::settings_model!(@serde "eos_node_interface::__serde"; $($tokens)*); };
}
#[macro_export]
macro_rules! payload {
  ($($tokens:tt)*) => { $crate::payload_model!(@serde "eos_node_interface::__serde"; $($tokens)*); };
}
