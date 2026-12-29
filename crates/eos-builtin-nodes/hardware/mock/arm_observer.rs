//! eos.hardware.mock.arm_observer@v0.2 declaration.

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "capabilities": ["mock_arm_sampler_v1"],
    "core": "eos",
    "description": "Reads the sole mock arm sampler as an independent observation source",
    "group": "mock",
    "id": "eos.hardware.mock.arm_observer@v0.2",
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
    "settings": []
  })
}

pub use super::ArmObserver;

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::Demo,
  mock_workspace: false,
  observation_output: Some("observation"),
  command_output: None,
  dispatcher_part: false,
};
