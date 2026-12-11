//! eos.inference.language.vlm@v0.2 declaration.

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
      "vlm"
    ],
    "core": "eos",
    "description": "Buffered vision.vlm inference through a configured provider.",
    "group": "language",
    "id": "eos.inference.language.vlm@v0.2",
    "implementation": {
      "kind": "built_in"
    },
    "inputs": [
      {
        "cardinality": "one",
        "contract": {
          "id": "inference_vlm_request@v0.2",
          "owner": "eos",
          "version": "0.2"
        },
        "data_class": "observation",
        "data_type": "inference_vlm_request@v0.2",
        "delivery_mode": "event",
        "description": "vision.vlm request",
        "name": "request",
        "required": false,
        "transport": "unix_socket"
      }
    ],
    "kind": "software",
    "layer": "inference",
    "lifecycle": "internal",
    "outputs": [
      {
        "cardinality": "one",
        "contract": {
          "id": "inference_vlm_result@v0.2",
          "owner": "eos",
          "version": "0.2"
        },
        "data_class": "observation",
        "data_type": "inference_vlm_result@v0.2",
        "delivery_mode": "event",
        "description": "vision.vlm result",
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
  "vlm",
  "language",
  "vision.vlm",
  "vlm",
  false,
  None,
  validate_request,
  crate::inference::accept_result
);

fn validate_request(request: &serde_json::Value, _: bool) -> Result<(), String> {
  if request.get("input").is_some() {
    crate::inference::media::jpeg(&request["input"]["data_b64"])?;
    if !request["messages"]
      .as_array()
      .is_some_and(|messages| messages.iter().any(|message| message["role"] == "user"))
    {
      return Err("image inference requires user message".into());
    }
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
