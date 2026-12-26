//! Combined pool snapshot interface.
pub const TYPE_ID: &str = "eos.pool.status.status_snapshot@v0.2";
pub fn declaration() -> serde_json::Value { serde_json::json!({
  "id": "eos.pool.status.status_snapshot@v0.2",
  "core": "eos",
  "layer": "pool",
  "group": "status",
  "description": "Export the status pool combined snapshot without triggering hardware capture.",
  "kind": "software",
  "lifecycle": "internal",
  "bridge":{"adapter":"unix_socket","inputs":[],"outputs":["snapshot"]},
  "capabilities": ["bridge",
    "pool",
    "export"
  ],
  "inputs": [],
  "outputs": [
    {
      "name": "snapshot",
      "description": "Combined exact typed status members and bounded availability diagnostics.",
      "required": false,
      "cardinality": "one",
      "data_type": "robot_snapshot@v0.1",
      "transport": "unix_socket",
      "delivery_mode": "event",
      "data_class": "observation",
      "contract": {
        "owner": "eos",
        "id": "robot_snapshot@v0.1",
        "version": "0.1"
      }
    }
  ],
  "settings": [
    {"name":"capability_bindings","data_type":"object","required":false,"description":"Select verified Protobuf command ports by logical ID mapped to dispatcher, part_port and prerequisite resource names. Schemas and targets are resolved from the applied registry; cannot combine with authored capabilities."},
    {"name":"warmup","data_type":"object","required":false,"default":{},"description":"Optional required_members array and a nonnegative timeout_ms; suppress partial exports until ready or deadline, then permit degraded available members."},
    {
      "name": "capabilities",
      "data_type": "object",
      "required": false,
      "default": {},
      "description": "Admitted robot controls with units, frames, directions and dispatcher bindings."
    },
    {
      "name": "min_members",
      "data_type": "nonnegative_integer",
      "required": false,
      "default": 1,
      "description": "Warm-up minimum available members; 0 permits diagnostics-only snapshots."
    }
  ],
  "implementation": {
    "kind": "built_in"
  },
  "safety_adapter_type": null
}) }
pub const HOST: crate::runtime::Binding = crate::runtime::Binding::new(crate::runtime::Host::Pool);

/// Explicitly qualified EOS-to-EI observation route; grants no actuator authority.
pub fn routes() -> Vec<serde_json::Value> {
  [
    "ei.cognition.context.observations@v0.2",
    "ei.mission.command.execute@v0.2",
  ]
    .into_iter()
    .map(|target| serde_json::json!({"source_type":TYPE_ID,"output":"snapshot","target_type":target,"input":"snapshot","transport":"unix_socket","delivery_mode":"event","data_type":"robot_snapshot@v0.1","contract":{"owner":"eos","id":"robot_snapshot@v0.1","version":"0.1"}}))
    .collect()
}
