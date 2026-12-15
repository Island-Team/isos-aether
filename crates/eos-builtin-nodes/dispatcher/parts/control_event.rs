//! Graph command admission node backed by the owner Dispatcher.
use eos_node_interface::{
  CompiledNode, Datatype, Node, Payload, Result, Runtime, SdkError,
  Settings, Setup,
};
use crate::contracts::{command_datatype, COMMAND_TYPE, RECEIPT_TYPE, STEP_TYPE, STEP_RECEIPT_TYPE, command_port};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub const TYPE_ID: &str = "eos.dispatcher.parts.control_event@v0.2";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
  port: String,
  hardware_node: String,
  hardware_input: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Config<const REMOTE: bool> {
  parts: Vec<Part>,
  #[serde(default = "default_bound")]
  max_command_bytes: usize,
}
fn default_bound() -> usize {
  32768
}
impl<const REMOTE: bool> Settings for Config<REMOTE> {
  fn schema() -> Value {
    let mut schema = json!({"type":"object","additionalProperties":false,"properties":{"parts":{"type":"array","minItems":1,"maxItems":256,"description":"Named dispatcher hardware part bindings","items":{"type":"object","additionalProperties":false,"properties":{"port":{"type":"string"},"hardware_node":{"type":"string"},"hardware_input":{"type":"string"}},"required":["port","hardware_node","hardware_input"]}}},"required":["parts"]});
    if REMOTE {
      schema["properties"]["max_command_bytes"] = json!({
        "type":"integer","default":default_bound(),"minimum":256,"maximum":32768,
        "description":"Maximum serialized command intent bytes."
      });
    }
    schema
  }
}
#[derive(Serialize, Deserialize)]
struct Command(Value);
impl Payload for Command {
  fn datatype() -> Datatype {
    command_datatype(COMMAND_TYPE)
  }
}
#[derive(Serialize, Deserialize)]
struct Receipt(Value);
impl Payload for Receipt {
  fn datatype() -> Datatype {
    command_datatype(RECEIPT_TYPE)
  }
}
#[derive(Serialize, Deserialize)]
struct Step(Value);
impl Payload for Step {
  fn datatype() -> Datatype {
    command_datatype(STEP_TYPE)
  }
}
#[derive(Serialize, Deserialize)]
struct StepReceipt(Value);
impl Payload for StepReceipt {
  fn datatype() -> Datatype {
    command_datatype(STEP_RECEIPT_TYPE)
  }
}
pub(super) struct Control<const REMOTE: bool> {
  settings: Config<REMOTE>,
  runtime: Runtime,
}
impl<const REMOTE: bool> Node for Control<REMOTE> {
  type Settings = Config<REMOTE>;
  fn metadata() -> Value {
    let id = if REMOTE { super::control_remote::TYPE_ID } else { TYPE_ID };
    json!({"id":id,"core":"eos","layer":"dispatcher","group":"parts","kind":"software","lifecycle":"internal","description":"Admits commands for the named hardware parts of one robot"})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    let carrier = if REMOTE { "unix_socket" } else { "in_process" };
    let mut request = command_port(COMMAND_TYPE, carrier);
    request.required = false;
    setup.input_with::<Command>("request", request)?;
    setup.output_with::<Receipt>("receipt", command_port(RECEIPT_TYPE, "unix_socket"))?;
    if REMOTE {
      let mut step = command_port(STEP_TYPE, carrier);
      step.required = false;
      setup.input_with::<Step>("step", step)?;
      setup.output_with::<StepReceipt>("step_receipt", command_port(STEP_RECEIPT_TYPE, "unix_socket"))?;
    }
    setup.dispatcher("receipt")
  }
  fn create(settings: Config<REMOTE>, runtime: Runtime) -> Result<Self> {
    let mut ports = BTreeSet::new();
    let mut hardware = BTreeSet::new();
    for part in &settings.parts {
      if part.port.is_empty()
        || matches!(part.port.as_str(), "request" | "receipt" | "step" | "step_receipt")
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
  fn input(&mut self, port: &str, value: Value) -> Result<()> {
    if value["dispatcher"].as_str() != Some(self.runtime.instance()) {
      return Err(SdkError("dispatcher_grant_mismatch".into()));
    }
    // The SDK host already enforces each command port's canonical byte bound.
    if REMOTE
      && self.settings.max_command_bytes < default_bound()
      && serde_json::to_vec(&value)?.len() > self.settings.max_command_bytes
    {
      return Err(SdkError("command_byte_limit".into()));
    }
    if port == "step" {
      let mut parts = BTreeSet::new();
      let actions = value["actions"].as_array().ok_or_else(|| SdkError("invalid_step".into()))?;
      for action in actions {
        let part = action["part_port"].as_str().unwrap_or_default();
        if action["op"] != "command" || action["dispatcher"] != value["dispatcher"]
          || !parts.insert(part)
          || !self.settings.parts.iter().any(|binding| {
            binding.port == part && action["node"] == binding.hardware_node && action["port"] == binding.hardware_input
          })
        {
          return Err(SdkError("dispatcher_step_part_conflict".into()));
        }
      }
      return self.runtime.dispatch(value);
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
pub fn compiled() -> Result<CompiledNode> {
  CompiledNode::compile::<Control<false>>()
}
pub fn declaration() -> Value {
  compiled().expect("parts Dispatcher").metadata().clone()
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
    json!({"op":"command","event_id":"move-1","dispatcher":"eos/dispatcher/parts/control","part_port":"torso","node":"eos/hardware/robot/torso","port":"command","payload":{"axes":{"lift":0.1},"lease_ms":50}})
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
    assert_eq!(input.datatype.id, "robot_command@v0.2");
    let receipt = definition
      .outputs()
      .find(|port| port.name == "receipt")
      .unwrap();
    assert_eq!(receipt.options.transport, "unix_socket");
    assert_eq!(receipt.datatype.id, "command_receipt@v0.2");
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
        json!({"op":"stop","event_id":"stop-1","dispatcher":"eos/dispatcher/parts/control"}),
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
