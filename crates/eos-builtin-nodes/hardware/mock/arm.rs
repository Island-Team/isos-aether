//! Built-in mock arm and its graph-bound observation endpoint.

#[path = "arm/runtime.rs"]
mod runtime;

pub use super::{MAX_EVENTS_PER_RUN, STOP, valid_button_source, valid_dispatcher_source, valid_id};
pub use runtime::Arm;

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "capabilities": [
      "joint_positions"
    ],
    "core": "eos",
    "description": "Holds six mock arm joint positions and applies admitted position commands",
    "group": "mock",
    "id": "eos.hardware.mock.arm@v0.2",
    "inputs": [
      {
        "cardinality": "one",
        "contract": {
          "id": "joint_position_command@v0.2",
          "owner": "isos",
          "version": "1.0"
        },
        "data_class": "command",
        "data_type": "joint_position_command@v0.2",
        "delivery_mode": "event",
        "description": "joint_position_command@v0.2 delivery",
        "name": "command",
        "required": true,
        "transport": "in_process"
      }
    ],
    "kind": "manipulator",
    "layer": "hardware",
    "lifecycle": "adapter",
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
    "safety_adapter_type": "mock_arm",
    "settings": [
      {
        "data_type": "positive_integer",
        "default": 10,
        "description": "Mock joint sampling period (10 ms = 100 Hz)",
        "max": 1000,
        "min": 1,
        "name": "sample_interval_ms",
        "required": false,
        "unit": "ms"
      },
      {
        "data_type": "positive_integer",
        "default": 50,
        "description": "Maximum sample age before movement is blocked",
        "max": 5000,
        "min": 2,
        "name": "freshness_timeout_ms",
        "required": false,
        "unit": "ms"
      }
    ]
  })
}

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::Demo,
  mock_workspace: true,
  observation_output: None,
  command_output: None,
  dispatcher_part: false,
};
