//! eos.pool.ingest.writer@v0.2 declaration.

pub const TYPE_ID: &str = "eos.pool.ingest.writer@v0.2";

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "capabilities": [
      "pool",
      "ingest"
    ],
    "core": "eos",
    "description": "Publishes graph-selected typed data into pools without hardware binding",
    "group": "ingest",
    "id": TYPE_ID,
    "implementation": {
      "interface": "pool_ingest",
      "kind": "host_pool",
      "version": "1"
    },
    "inputs": [],
    "kind": "software",
    "layer": "pool",
    "lifecycle": "internal",
    "outputs": [],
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
