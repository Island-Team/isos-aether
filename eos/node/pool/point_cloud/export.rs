//! eos.pool.point_cloud.export@v0.2 declaration.

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "capabilities": [
      "pool",
      "export"
    ],
    "core": "eos",
    "description": "Export a bounded point_cloud pool sample through an explicit typed graph output.",
    "group": "point_cloud",
    "id": "eos.pool.point_cloud.export@v0.2",
    "implementation": {
      "kind": "built_in"
    },
    "inputs": [],
    "kind": "software",
    "layer": "pool",
    "lifecycle": "internal",
    "outputs": [
      {
        "cardinality": "one",
        "contract": {
          "id": "point_cloud@v0.2",
          "owner": "eos",
          "version": "0.2"
        },
        "data_class": "observation",
        "data_type": "point_cloud@v0.2",
        "delivery_mode": "event",
        "description": "Immutable pool sample copied for graph delivery.",
        "name": "data",
        "required": false,
        "transport": "in_process"
      }
    ],
    "safety_adapter_type": null,
    "settings": []
  })
}

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::Pool,
  mock_workspace: false,
  observation_output: None,
  command_output: None,
  dispatcher_part: false,
};
