//! eos.inference.vision.pose@v0.2 declaration.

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
      "pose"
    ],
    "core": "eos",
    "description": "Buffered vision.human_pose inference through a configured provider.",
    "group": "vision",
    "id": "eos.inference.vision.pose@v0.2",
    "implementation": {
      "kind": "built_in"
    },
    "inputs": [
      {
        "cardinality": "one",
        "contract": {
          "id": "inference_pose_request@v0.2",
          "owner": "eos",
          "version": "0.2"
        },
        "data_class": "observation",
        "data_type": "inference_pose_request@v0.2",
        "delivery_mode": "event",
        "description": "vision.human_pose request",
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
        "description": "vision.human_pose frame",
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
          "id": "inference_pose_result@v0.2",
          "owner": "eos",
          "version": "0.2"
        },
        "data_class": "observation",
        "data_type": "inference_pose_result@v0.2",
        "delivery_mode": "event",
        "description": "vision.human_pose result",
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
  "pose",
  "vision",
  "vision.human_pose",
  "human_pose",
  true,
  None,
  validate_request,
  crate::inference::accept_result
);

fn validate_request(request: &serde_json::Value, frame: bool) -> Result<(), String> {
  super::validate_request(request, frame)?;
  if ["depth_input", "depth_scale", "depth_intrinsics"]
    .iter()
    .any(|key| request.get(key).is_some())
  {
    return Err("depth inference unsupported".into());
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
