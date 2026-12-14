//! eos.hardware.mock.camera@v0.2 declaration.

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "capabilities": [],
    "core": "eos",
    "description": "Produces a deterministic bounded mock RGB frame on direct input",
    "group": "mock",
    "id": "eos.hardware.mock.camera@v0.2",
    "implementation": {
      "kind": "built_in"
    },
    "inputs": [
      {
        "cardinality": "one",
        "data_class": "event",
        "data_type": "sample_request@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated sample_request@v0.2 value",
        "name": "sample",
        "required": false,
        "transport": "none"
      }
    ],
    "kind": "camera",
    "layer": "hardware",
    "lifecycle": "adapter",
    "outputs": [
      {
        "cardinality": "one",
        "data_class": "image",
        "data_type": "image_frame@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated image_frame@v0.2 value",
        "name": "frame",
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
  _run_id: &str,
  source_time_ns: u64,
  frame_id: &str,
) -> Result<TypedOutput, DirectError> {
  // Four deterministic RGB pixels. The caller's sample metadata is retained and marked mock.
  let image = json!({"sample":{"source_time_ns":source_time_ns,"clock":"monotonic",
          "sequence":payload["sequence"],"frame_id":frame_id},"width_px":2,"height_px":2,
          "encoding":"rgb8","data":"AAECAwQFBgcICQoL"});
  crate::interface::egress::standard_vision_flow::validate_frame_encoding(&image)
    .map_err(|error| DirectError(format!("mock frame invalid: {error}")))?;
  Ok(TypedOutput {
    port: "frame",
    data_type: "image_frame@v0.2",
    payload: image,
  })
}

pub(crate) const DIRECT: crate::direct::DirectDefinition = crate::direct::DirectDefinition {
  declaration,
  input_port: "sample",
  input_type: "sample_request@v0.2",
  nested_sample: false,
  process,
};

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::DirectOnly,
  mock_workspace: false,
  observation_output: None,
  command_output: None,
  dispatcher_part: false,
};
