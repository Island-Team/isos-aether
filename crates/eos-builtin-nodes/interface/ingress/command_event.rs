//! The event-ID command envelope uses the same ingress admission as v0.1.
use super::command::compile_event;
use crate::contracts::CommandWire;
use eos_node_interface::{CompiledNode, Result};
use serde_json::{json, Value};

pub const TYPE_ID: &str = "eos.interface.ingress.command_event@v0.2";

pub fn compiled() -> Result<CompiledNode> {
  compile_event()
}

pub fn routes() -> Vec<Value> {
  let wire = CommandWire::Event;
  let contract = json!({"owner":"eos","id":wire.command(),"version":wire.version()});
  vec![
    json!({"source_type":"ei.bridge.command.dispatch_event@v0.2","output":"command","target_type":TYPE_ID,"input":"command","transport":"unix_socket","delivery_mode":"event","data_type":wire.command(),"contract":contract}),
    json!({"source_type":TYPE_ID,"output":"command","target_type":crate::dispatcher::parts::control_event::TYPE_ID,"input":"request","transport":"in_process","delivery_mode":"event","data_type":wire.command(),"contract":contract}),
  ]
}
