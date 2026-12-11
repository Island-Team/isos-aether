//! SDK command ingress; all actuation remains subject to owner Dispatcher admission.
use eos_node_interface::{
  CompiledNode, Datatype, Node, Payload, Result, Runtime, SdkError,
  Settings, Setup,
};
use crate::contracts::{command_datatype, CommandWire};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;
pub const TYPE_ID: &str = "eos.interface.ingress.command@v0.2";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
  dispatcher: String,
  #[serde(default = "default_bound")]
  max_command_bytes: usize,
}
fn default_bound() -> usize {
  32768
}
impl Settings for Config {
  fn schema() -> Value {
    json!({"type":"object","additionalProperties":false,"properties":{"dispatcher":{"type":"string","description":"Expected owner-local Dispatcher target; the graph edge carries commands to its request input."},"max_command_bytes":{"type":"integer","default":32768,"minimum":256,"maximum":32768,"description":"Maximum serialized command intent bytes."}},"required":["dispatcher"]})
  }
}
#[derive(Serialize, Deserialize)]
struct Command<const EVENT: bool>(Value);
pub(super) const fn wire<const EVENT: bool>() -> CommandWire {
  if EVENT { CommandWire::Event } else { CommandWire::Legacy }
}
impl<const EVENT: bool> Payload for Command<EVENT> {
  fn datatype() -> Datatype {
    command_datatype(wire::<EVENT>().command())
  }
}
struct Ingress<const EVENT: bool> {
  settings: Config,
  runtime: Runtime,
}
impl<const EVENT: bool> Node for Ingress<EVENT> {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":if EVENT {super::command_event::TYPE_ID} else {TYPE_ID},"core":"eos","layer":"interface","group":"ingress","kind":"software","lifecycle":"internal","description":"Validate received command envelopes and publish them to the connected Dispatcher request input."})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    let wire = wire::<EVENT>();
    setup.input_with::<Command<EVENT>>("command", wire.port(wire.command(), "unix_socket"))?;
    setup.output_with::<Command<EVENT>>("command", wire.port(wire.command(), "in_process"))
  }
  fn create(settings: Config, runtime: Runtime) -> Result<Self> {
    if !settings.dispatcher.starts_with("eos/dispatcher/parts/") {
      return Err(SdkError("dispatcher_path_invalid".into()));
    }
    Ok(Self { settings, runtime })
  }
  fn input(&mut self, _: &str, value: Value) -> Result<()> {
    if value["dispatcher"] != self.settings.dispatcher {
      return Err(SdkError("dispatcher_grant_mismatch".into()));
    }
    if serde_json::to_vec(&value)?.len() > self.settings.max_command_bytes {
      return Err(SdkError("command_byte_limit".into()));
    }
    self
      .runtime
      .output("command")?
      .publish_value(value, Duration::ZERO)
  }
}
pub(super) fn compile_event() -> Result<CompiledNode> {
  CompiledNode::compile::<Ingress<true>>()
}
pub fn compiled() -> Result<CompiledNode> {
  CompiledNode::compile::<Ingress<false>>()
}
pub fn declaration() -> Value {
  compiled().expect("command ingress").metadata().clone()
}
pub fn routes() -> Vec<Value> {
  vec![
    json!({"source_type":"ei.bridge.command.dispatch@v0.2","output":"command","target_type":TYPE_ID,"input":"command","transport":"unix_socket","delivery_mode":"event","data_type":"robot_command@v0.1","contract":{"owner":"eos","id":"robot_command@v0.1","version":"0.1"}}),
    json!({"source_type":TYPE_ID,"output":"command","target_type":"eos.dispatcher.parts.control@v0.2","input":"request","transport":"in_process","delivery_mode":"event","data_type":"robot_command@v0.1","contract":{"owner":"eos","id":"robot_command@v0.1","version":"0.1"}}),
  ]
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::sync::{Arc, Mutex};
  fn request() -> Value {
    json!({"op":"command","command_id":"move-1","dispatcher":"eos/dispatcher/parts/control","part_port":"torso","node":"eos/hardware/robot/torso","port":"command","payload":{"axes":[0.1],"lease_ms":50}})
  }
  #[test]
  fn ingress_publishes_graph_command_without_dispatcher_capability() {
    let definition = compiled().unwrap();
    assert_eq!(definition.dispatcher_receipt(), None);
    let publications = Arc::new(Mutex::new(Vec::new()));
    let observed = publications.clone();
    let runtime = Runtime::new(
      &definition,
      eos_node_interface::Router::new(1),
      "eos/interface/ingress/command",
    )
    .unwrap()
    .with_emitter(Arc::new(move |source, value| {
      observed
        .lock()
        .unwrap()
        .push((source.to_owned(), value.clone()));
      Ok(())
    }));
    let mut host = definition
      .instantiate(
        json!({"dispatcher":"eos/dispatcher/parts/control"}),
        runtime,
      )
      .unwrap();
    host.start().unwrap();
    host.input("command", request()).unwrap();
    assert_eq!(publications.lock().unwrap().len(), 1);
    assert!(publications.lock().unwrap()[0].0.ends_with("/command"));
    let mut stop =
      json!({"op":"stop","command_id":"stop-1","dispatcher":"eos/dispatcher/parts/control"});
    host.input("command", stop.clone()).unwrap();
    assert_eq!(publications.lock().unwrap()[1].1["op"], "stop");
    stop["dispatcher"] = json!("eos/dispatcher/parts/other");
    assert!(host.input("command", stop).is_err());
    let mut bad = request();
    bad["extra"] = json!(true);
    assert!(host.input("command", bad).is_err());
    assert_eq!(publications.lock().unwrap().len(), 2);
    host.stop().unwrap();
    assert!(host.input("command", request()).is_err());
  }
}
