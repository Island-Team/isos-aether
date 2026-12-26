//! Shared settings, ports and command admission for multi-part Dispatchers.
use eos_node_interface::{
  Datatype, Node, Payload, Result, Runtime, SdkError,
  Settings, Setup,
};
use crate::contracts::{command_datatype, COMMAND_TYPE, RECEIPT_TYPE, STEP_TYPE, STEP_RECEIPT_TYPE, command_port};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(super) trait ControlIdentity {
  const TYPE_ID: &'static str;
}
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
impl<const REMOTE: bool> Node for Control<REMOTE> where Self: ControlIdentity {
  type Settings = Config<REMOTE>;
  fn metadata() -> Value {
    let id = Self::TYPE_ID;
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

include!(concat!(env!("OUT_DIR"), "/dispatcher_parts_modules.rs"));
