//! eos.evidence.episode.recorder@v0.2 declaration.

#[path = "recorder/runtime.rs"]
mod runtime;

pub use runtime::EpisodeRecorder;

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "capabilities": [],
    "core": "eos",
    "description": "Writes bounded run-fenced physical metadata to an owner-supplied append-only store",
    "group": "episode",
    "id": "eos.evidence.episode.recorder@v0.2",
    "implementation": {
      "kind": "built_in"
    },
    "inputs": [
      {
        "cardinality": "one",
        "data_class": "event",
        "data_type": "evidence_record@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated evidence_record@v0.2 value",
        "name": "record",
        "required": false,
        "transport": "none"
      }
    ],
    "kind": "software",
    "layer": "evidence",
    "lifecycle": "internal",
    "outputs": [
      {
        "cardinality": "one",
        "data_class": "event",
        "data_type": "gap_record@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated gap_record@v0.2 value",
        "name": "gap",
        "required": false,
        "transport": "none"
      },
      {
        "cardinality": "one",
        "data_class": "state",
        "data_type": "episode_reference@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated episode_reference@v0.2 value",
        "name": "episode",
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
