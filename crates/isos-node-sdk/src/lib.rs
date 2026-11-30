//! IsOS node authoring and synchronous external-worker adapter.
//! The owner retains package verification, run identity, routing and supervision.
extern crate self as isos_node_sdk;
pub use node_sdk::*;
mod worker;
pub use worker::{Worker, WorkerConfig};
use std::path::Path;

pub fn compile<N: Node>() -> Result<CompiledNode> {
  CompiledNode::compile_for::<N>(Owner::Isos)
}
pub fn export(registry: &Registry, destination: &Path) -> Result<()> {
  node_sdk::export_for(registry, destination, Owner::Isos)
}
#[macro_export]
macro_rules! settings {
  ($($tokens:tt)*) => { $crate::settings_model!(@serde "isos_node_sdk::__serde"; $($tokens)*); };
}
#[macro_export]
macro_rules! payload {
  ($($tokens:tt)*) => { $crate::payload_model!(@serde "isos_node_sdk::__serde"; $($tokens)*); };
}
