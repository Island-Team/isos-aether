//! Graph command admission node backed by the owner Dispatcher.
use eos_node_interface::{
  CompiledNode, Datatype, Node, Payload, Result, Runtime, SdkError,
  Settings, Setup,
};
use crate::contracts::{command_datatype, CommandWire};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub const TYPE_ID: &str = "eos.dispatcher.parts.control@v0.2";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
  port: String,
  hardware_node: String,
  hardware_input: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
  parts: Vec<Part>,
}
impl Settings for Config {
  fn schema() -> Value {
    json!({"type":"object","additionalProperties":false,"properties":{"parts":{"type":"array","minItems":1,"maxItems":256,"description":"Named dispatcher hardware part bindings","items":{"type":"object","additionalProperties":false,"properties":{"port":{"type":"string"},"hardware_node":{"type":"string"},"hardware_input":{"type":"string"}},"required":["port","hardware_node","hardware_input"]}}},"required":["parts"]})
  }
}
#[derive(Serialize, Deserialize)]
struct Command<const EVENT: bool>(Value);
const fn wire<const EVENT: bool>() -> CommandWire {
  if EVENT { CommandWire::Event } else { CommandWire::Legacy }
}
impl<const EVENT: bool> Payload for Command<EVENT> {
  fn datatype() -> Datatype {
    command_datatype(wire::<EVENT>().command())
  }
}
#[derive(Serialize, Deserialize)]
struct Receipt<const EVENT: bool>(Value);
impl<const EVENT: bool> Payload for Receipt<EVENT> {
  fn datatype() -> Datatype {
    command_datatype(wire::<EVENT>().receipt())
  }
}
struct Control<const EVENT: bool> {
  settings: Config,
  runtime: Runtime,
}
impl<const EVENT: bool> Node for Control<EVENT> {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":if EVENT {super::control_event::TYPE_ID} else {TYPE_ID},"core":"eos","layer":"dispatcher","group":"parts","kind":"software","lifecycle":"internal","description":"Admits commands for the named hardware parts of one robot"})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    let wire = wire::<EVENT>();
    let mut request = wire.port(wire.command(), "in_process");
    request.required = false;
    setup.input_with::<Command<EVENT>>("request", request)?;
    setup.output_with::<Receipt<EVENT>>("receipt", wire.port(wire.receipt(), "unix_socket"))?;
    setup.dispatcher("receipt")
  }
  fn create(settings: Config, runtime: Runtime) -> Result<Self> {
    let mut ports = BTreeSet::new();
    let mut hardware = BTreeSet::new();
    for part in &settings.parts {
      if part.port.is_empty()
        || matches!(part.port.as_str(), "request" | "receipt")
        || !ports.insert(part.port.clone())
        || !hardware.insert(part.hardware_node.clone())
        || part.hardware_node.is_empty()
        || part.hardware_input.is_empty()
      {
        return Err(SdkError("dispatcher_part_binding_invalid".into()));
      }
    }
    Ok(Self { settings, runtime })
  }
  fn input(&mut self, _: &str, value: Value) -> Result<()> {
    if value["dispatcher"].as_str() != Some(self.runtime.instance()) {
      return Err(SdkError("dispatcher_grant_mismatch".into()));
    }
    if value["op"] == "command"
      && !self.settings.parts.iter().any(|part| {
        value["part_port"] == part.port
          && value["node"] == part.hardware_node
          && value["port"] == part.hardware_input
      })
    {
      return Err(SdkError("dispatcher_part_binding_mismatch".into()));
    }
    self.runtime.dispatch(value)
  }
}
pub(super) fn compile_event() -> Result<CompiledNode> {
  CompiledNode::compile::<Control<true>>()
}
pub fn compiled() -> Result<CompiledNode> {
  CompiledNode::compile::<Control<false>>()
}
pub fn declaration() -> Value {
  compiled().expect("parts Dispatcher").metadata().clone()
}
pub fn routes() -> Vec<Value> {
  vec![
    json!({"source_type":TYPE_ID,"output":"receipt","target_type":"ei.cognition.context.robot@v0.2","input":"receipt","transport":"unix_socket","delivery_mode":"event","data_type":"command_receipt@v0.1","contract":{"owner":"eos","id":"command_receipt@v0.1","version":"0.1"}}),
  ]
}

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::Dispatcher,
  mock_workspace: false,
  observation_output: None,
  command_output: None,
  dispatcher_part: false,
};

#[cfg(test)]
mod tests {
  use super::*;
  use std::sync::{Arc, Mutex};
  fn settings() -> Value {
    json!({"parts":[{"port":"torso","hardware_node":"eos/hardware/robot/torso","hardware_input":"command"}]})
  }
  fn request() -> Value {
    json!({"op":"command","command_id":"move-1","dispatcher":"eos/dispatcher/parts/control","part_port":"torso","node":"eos/hardware/robot/torso","port":"command","payload":{"axes":{"lift":0.1},"lease_ms":50}})
  }
  #[test]
  fn envelope_request_is_optional_and_uses_the_canonical_event_carrier() {
    let definition = compiled().unwrap();
    let input = definition
      .inputs()
      .find(|port| port.name == "request")
      .unwrap();
    assert!(!input.options.required);
    assert_eq!(input.options.transport, "in_process");
    assert_eq!(input.options.data_class, "event");
    assert_eq!(input.datatype.id, "robot_command@v0.1");
    let receipt = definition
      .outputs()
      .find(|port| port.name == "receipt")
      .unwrap();
    assert_eq!(receipt.options.transport, "unix_socket");
    assert_eq!(receipt.datatype.id, "command_receipt@v0.1");
  }
  #[test]
  fn dispatcher_admits_only_graph_requests_for_its_own_selected_parts() {
    let definition = compiled().unwrap();
    assert_eq!(definition.dispatcher_receipt(), Some("receipt"));
    let intents = Arc::new(Mutex::new(Vec::new()));
    let observed = intents.clone();
    let runtime = Runtime::new(
      &definition,
      eos_node_interface::Router::new(1),
      "eos/dispatcher/parts/control",
    )
    .unwrap()
    .with_dispatcher(Arc::new(move |intent, receipt| {
      observed.lock().unwrap().push((intent, receipt.to_owned()));
      Ok(())
    }))
    .unwrap();
    let cancelled = runtime.clone();
    let mut host = definition.instantiate(settings(), runtime).unwrap();
    host.start().unwrap();
    host.input("request", request()).unwrap();
    assert_eq!(intents.lock().unwrap().len(), 1);
    assert_eq!(intents.lock().unwrap()[0].1, "receipt");
    host
      .input(
        "request",
        json!({"op":"stop","command_id":"stop-1","dispatcher":"eos/dispatcher/parts/control"}),
      )
      .unwrap();
    assert_eq!(intents.lock().unwrap()[1].0["op"], "stop");
    host.stop().unwrap();
    assert!(cancelled.dispatch(request()).is_err());
    assert!(host.input("request", request()).is_err());
    for field in ["dispatcher", "part_port", "node", "port", "extra"] {
      let runtime = Runtime::new(
        &definition,
        eos_node_interface::Router::new(1),
        "eos/dispatcher/parts/control",
      )
      .unwrap()
      .with_dispatcher(Arc::new(|_, _| {
        panic!("mismatched request reached admission")
      }))
      .unwrap();
      let mut host = definition.instantiate(settings(), runtime).unwrap();
      host.start().unwrap();
      let mut bad = request();
      bad[field] = json!("other");
      assert!(
        host.input("request", bad).is_err(),
        "accepted mismatched {field}"
      );
    }
  }
  #[test]
  fn reserved_and_duplicate_part_bindings_are_rejected() {
    let definition = compiled().unwrap();
    for name in ["request", "receipt", ""] {
      let mut config = settings();
      config["parts"][0]["port"] = json!(name);
      let runtime = Runtime::new(
        &definition,
        eos_node_interface::Router::new(1),
        "eos/dispatcher/parts/control",
      )
      .unwrap();
      assert!(definition.instantiate(config, runtime).is_err());
    }
    let mut config = settings();
    let part = config["parts"][0].clone();
    config["parts"].as_array_mut().unwrap().push(part);
    let runtime = Runtime::new(
      &definition,
      eos_node_interface::Router::new(1),
      "eos/dispatcher/parts/control",
    )
    .unwrap();
    assert!(definition.instantiate(config, runtime).is_err());
  }
}
