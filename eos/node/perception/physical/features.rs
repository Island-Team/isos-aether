//! eos.perception.physical.features@v0.2 declaration.

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "capabilities": [],
    "core": "eos",
    "description": "Checks measured joint positions for physical limit proximity",
    "group": "physical",
    "id": "eos.perception.physical.features@v0.2",
    "implementation": {
      "kind": "built_in"
    },
    "inputs": [
      {
        "cardinality": "one",
        "data_class": "observation",
        "data_type": "joint_state@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated joint_state@v0.2 value",
        "name": "state",
        "required": false,
        "transport": "none"
      }
    ],
    "kind": "software",
    "layer": "perception",
    "lifecycle": "internal",
    "outputs": [
      {
        "cardinality": "one",
        "data_class": "event",
        "data_type": "physical_event@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated physical_event@v0.2 value",
        "name": "event",
        "required": false,
        "transport": "none"
      }
    ],
    "safety_adapter_type": null,
    "settings": [
      {
        "data_type": "string",
        "description": "Exact source frame identity",
        "name": "frame_id",
        "required": true
      }
    ]
  })
}

use serde_json::{json, Value};
use crate::direct::{DirectError, TypedOutput};

pub(crate) fn process(
  payload: &Value,
  run_id: &str,
  source_time_ns: u64,
  frame_id: &str,
) -> Result<TypedOutput, DirectError> {
  let positions = payload["position_rad"]
    .as_array()
    .ok_or_else(|| DirectError("joint positions missing".into()))?;
  if positions.len() != payload["joint_names"].as_array().map_or(0, Vec::len)
    || positions.len() != payload["velocity_rad_s"].as_array().map_or(0, Vec::len)
  {
    return Err(DirectError("joint vector lengths mismatch".into()));
  }
  let near_limit = positions
    .iter()
    .any(|value| value.as_f64().is_some_and(|rad| rad.abs() >= 3.0));
  Ok(TypedOutput {
    port: "event",
    data_type: "physical_event@v0.2",
    payload: json!({"run_id":run_id,"source_time_ns":source_time_ns,"frame_id":frame_id,
            "source_sequence":payload["sample"]["sequence"],"event":"joint_limit_proximity",
            "state":if near_limit {"detected"} else {"clear"},"provenance":"input_joint_state",
            "rule_version":"1"}),
  })
}

pub(crate) const DIRECT: crate::direct::DirectDefinition = crate::direct::DirectDefinition {
  declaration,
  input_port: "state",
  input_type: "joint_state@v0.2",
  nested_sample: true,
  process,
};

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::DirectOnly,
  mock_workspace: false,
  observation_output: None,
  command_output: None,
  dispatcher_part: false,
};
