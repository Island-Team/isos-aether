//! eos.safety.device.estop@v0.2 declaration.

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "capabilities": [],
    "core": "eos",
    "description": "Delegates an emergency Stop request to an injected EOS Stop service",
    "group": "device",
    "id": "eos.safety.device.estop@v0.2",
    "implementation": {
      "kind": "built_in"
    },
    "inputs": [
      {
        "cardinality": "one",
        "data_class": "command",
        "data_type": "stop_request@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated stop_request@v0.2 value",
        "name": "stop",
        "required": false,
        "transport": "none"
      }
    ],
    "kind": "software",
    "layer": "safety",
    "lifecycle": "internal",
    "outputs": [
      {
        "cardinality": "one",
        "data_class": "state",
        "data_type": "stop_latch@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated stop_latch@v0.2 value",
        "name": "latch",
        "required": false,
        "transport": "none"
      }
    ],
    "safety_adapter_type": null,
    "settings": []
  })
}

pub use super::{EmergencyStopService, IsolatedEstop};

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::DirectOnly,
  mock_workspace: false,
  observation_output: None,
  command_output: None,
  dispatcher_part: false,
};
