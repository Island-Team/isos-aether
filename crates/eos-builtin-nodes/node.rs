//! Built-in EOS nodes using the same Linux node ABI as package nodes.
pub mod contracts;
pub mod declarations;
pub mod runtime;
pub mod direct;
// Preserve the installed native ABI while its concrete demo implementation
// stays beside the node. New software uses the generic EOS SDK adapter.
pub use skill::demo::joint_position::native::{Api, api};

include!(concat!(env!("OUT_DIR"), "/node_modules.rs"));
