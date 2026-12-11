//! Event-ID Dispatcher front end. Admission and Stop are shared with the legacy front end.
use super::control::compile_event;
use crate::contracts::CommandWire;
use eos_node_interface::{CompiledNode, Result};
use serde_json::{json, Value};

pub const TYPE_ID: &str = "eos.dispatcher.parts.control_event@v0.2";
pub const HOST: crate::runtime::Binding = super::control::HOST;

pub fn compiled() -> Result<CompiledNode> {
  compile_event()
}

pub fn declaration() -> Value {
  compiled().expect("event Dispatcher").metadata().clone()
}

pub fn routes() -> Vec<Value> {
  let wire = CommandWire::Event;
  vec![json!({"source_type":TYPE_ID,"output":"receipt","target_type":"ei.cognition.context.robot_event@v0.2","input":"receipt","transport":"unix_socket","delivery_mode":"event","data_type":wire.receipt(),"contract":{"owner":"eos","id":wire.receipt(),"version":wire.version()}})]
}
