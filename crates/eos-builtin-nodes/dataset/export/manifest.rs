//! eos.dataset.export.manifest@v0.2 declaration.

#[path = "manifest/runtime.rs"]
mod runtime;

pub use runtime::DatasetManifest;

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "capabilities": [],
    "core": "eos",
    "description": "Writes a deterministic manifest from owner-authorized episode references",
    "group": "export",
    "id": "eos.dataset.export.manifest@v0.2",
    "implementation": {
      "kind": "built_in"
    },
    "inputs": [
      {
        "cardinality": "one",
        "data_class": "command",
        "data_type": "manifest_request@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated manifest_request@v0.2 value",
        "name": "request",
        "required": false,
        "transport": "none"
      }
    ],
    "kind": "software",
    "layer": "dataset",
    "lifecycle": "internal",
    "outputs": [
      {
        "cardinality": "one",
        "data_class": "state",
        "data_type": "dataset_manifest_reference@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated dataset_manifest_reference@v0.2 value",
        "name": "manifest",
        "required": false,
        "transport": "none"
      }
    ],
    "safety_adapter_type": null,
    "settings": []
  })
}

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::DirectOnly,
  mock_workspace: false,
  observation_output: None,
  command_output: None,
  dispatcher_part: false,
};
