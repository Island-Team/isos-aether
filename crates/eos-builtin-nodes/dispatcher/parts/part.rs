//! eos.dispatcher.parts.part@v0.2 declaration.

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
  "capabilities": [],
  "core": "eos",
  "description": "Admits commands for one hardware part through the shared Rust dispatcher",
  "group": "parts",
  "id": "eos.dispatcher.parts.part@v0.2",
  "inputs": [],
  "kind": "software",
  "layer": "dispatcher",
  "lifecycle": "internal",
  "outputs": [],
  "safety_adapter_type": null,
  "settings": [
    {
      "data_type": "string",
      "description": "Bound actuator node path",
      "name": "hardware_node",
      "required": true
    },
    {
      "data_type": "string",
      "description": "Exact actuator command input",
      "name": "hardware_input",
      "required": true
    },
    {
      "choices": [
        "direct",
        "delta"
      ],
      "data_type": "string",
      "default": "direct",
      "description": "Direct hardware command or joint delta",
      "name": "input_mode",
      "required": false
    },
    {
      "data_type": "object",
      "description": "Per-joint direction multiplier (+1 or -1)",
      "name": "directions",
      "required": false
    }
  ]
})
}

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::Dispatcher,
  mock_workspace: false,
  observation_output: None,
  command_output: None,
  dispatcher_part: true,
};
