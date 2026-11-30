//! eos.hardware.status.pool@v0.2 declaration.

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "capabilities": [],
    "core": "eos",
    "description": "Reads the latest run-fenced hardware observation without a return edge",
    "group": "status",
    "id": "eos.hardware.status.pool@v0.2",
    "inputs": [],
    "kind": "software",
    "layer": "hardware",
    "lifecycle": "internal",
    "outputs": [
      {
        "cardinality": "one",
        "contract": {
          "id": "arm-monitor-local",
          "owner": "eos",
          "version": "1"
        },
        "data_class": "observation",
        "data_type": "arm_monitor_state@v0.2",
        "delivery_mode": "event",
        "description": "arm_monitor_state@v0.2 delivery",
        "name": "observation",
        "required": true,
        "transport": "in_process"
      }
    ],
    "safety_adapter_type": null,
    "settings": [
      {
        "data_type": "string",
        "description": "Exact producing hardware node path",
        "name": "source_node",
        "required": true
      },
      {
        "data_type": "string",
        "description": "Declared producer observation output",
        "name": "source_port",
        "required": true
      },
      {
        "data_type": "positive_integer",
        "default": 50,
        "description": "Maximum accepted sample age",
        "max": 5000,
        "min": 1,
        "name": "max_age_ms",
        "required": false,
        "unit": "ms"
      }
    ]
  })
}

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::Demo,
  mock_workspace: false,
  observation_output: None,
  command_output: None,
  dispatcher_part: false,
};
