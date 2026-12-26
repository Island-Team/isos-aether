//! Built-in EOS nodes using the same Linux node ABI as package nodes.
pub mod contracts;
pub mod declarations;
pub mod runtime;
pub mod direct;
mod native;
pub use native::{api, Api};

include!(concat!(env!("OUT_DIR"), "/node_modules.rs"));
