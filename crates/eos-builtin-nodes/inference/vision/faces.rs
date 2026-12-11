//! eos.inference.vision.faces@v0.2 declaration.

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "bridge": {
      "adapter": "unix_socket",
      "inputs": [
        "request"
      ],
      "outputs": []
    },
    "capabilities": [
      "inference",
      "bridge",
      "faces"
    ],
    "core": "eos",
    "description": "Buffered vision.face inference through a configured provider.",
    "group": "vision",
    "id": "eos.inference.vision.faces@v0.2",
    "implementation": {
      "kind": "built_in"
    },
    "inputs": [
      {
        "cardinality": "one",
        "contract": {
          "id": "inference_faces_request@v0.2",
          "owner": "eos",
          "version": "0.2"
        },
        "data_class": "observation",
        "data_type": "inference_faces_request@v0.2",
        "delivery_mode": "event",
        "description": "vision.face request",
        "name": "request",
        "required": false,
        "transport": "unix_socket"
      },
      {
        "cardinality": "one",
        "contract": {
          "id": "image_frame@v0.2",
          "owner": "eos",
          "version": "0.2"
        },
        "data_class": "image",
        "data_type": "image_frame@v0.2",
        "delivery_mode": "event",
        "description": "vision.face frame",
        "name": "frame",
        "required": false,
        "transport": "in_process"
      }
    ],
    "kind": "software",
    "layer": "inference",
    "lifecycle": "internal",
    "outputs": [
      {
        "cardinality": "one",
        "contract": {
          "id": "inference_faces_result@v0.2",
          "owner": "eos",
          "version": "0.2"
        },
        "data_class": "observation",
        "data_type": "inference_faces_result@v0.2",
        "delivery_mode": "event",
        "description": "vision.face result",
        "name": "result",
        "required": false,
        "transport": "in_process"
      }
    ],
    "safety_adapter_type": null,
    "settings": [
      {
        "data_type": "string",
        "description": "Local configured inference provider identity.",
        "name": "provider_id",
        "required": true
      },
      {
        "data_type": "positive_integer",
        "default": 1000,
        "description": "Provider call deadline.",
        "max": 1000,
        "min": 1,
        "name": "timeout_ms",
        "required": false,
        "unit": "ms"
      }
    ]
  })
}

/// Runtime capability compiled from this node.
pub const DEFINITION: crate::inference::Definition = crate::inference::node_definition!(
  "faces",
  "vision",
  "vision.face",
  "face",
  true,
  Some("recognize"),
  super::validate_request,
  validate_result
);

fn validate_result(request: &serde_json::Value, result: &serde_json::Value) -> Result<(), String> {
  if request["operation"] == "register" && request["name"] != result["data"]["name"] {
    return Err("registered face identity mismatch".into());
  }
  if request["operation"] == "delete" && request["name"] != result["data"]["deleted"] {
    return Err("deleted face identity mismatch".into());
  }
  if request["operation"] != result["operation"] {
    return Err("inference operation mismatch".into());
  }
  Ok(())
}

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::Inference,
  mock_workspace: false,
  observation_output: None,
  command_output: None,
  dispatcher_part: false,
};
