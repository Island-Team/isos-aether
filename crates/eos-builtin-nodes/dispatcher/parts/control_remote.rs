//! Dispatcher request input on the Foundation owner data lane.
use super::{Control, ControlIdentity};
use eos_node_interface::{CompiledNode, Result};
use serde_json::Value;

pub const TYPE_ID: &str = "eos.dispatcher.parts.control_remote@v0.2";
impl ControlIdentity for Control<true> {
  const TYPE_ID: &'static str = TYPE_ID;
}
pub const HOST: crate::runtime::Binding = crate::runtime::Binding::new(crate::runtime::Host::Dispatcher);

pub fn compiled() -> Result<CompiledNode> {
  CompiledNode::compile::<Control<true>>()
}

pub fn declaration() -> Value {
  compiled().expect("remote parts Dispatcher").metadata().clone()
}

pub fn routes() -> Vec<Value> {
  vec![serde_json::json!({
    "source_type":"ei.mission.command.execute@v0.2","output":"step",
    "target_type":TYPE_ID,"input":"step"
  })]
}
