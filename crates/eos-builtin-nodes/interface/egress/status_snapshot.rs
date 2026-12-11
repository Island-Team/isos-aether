//! Combined pool snapshot interface.
pub const TYPE_ID: &str = "eos.interface.egress.status_snapshot@v0.2";
pub fn declaration() -> serde_json::Value { serde_json::json!({
  "id": "eos.interface.egress.status_snapshot@v0.2",
  "core": "eos",
  "layer": "interface",
  "group": "egress",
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
    {"name":"warmup","data_type":"object","required":false,"default":{},"description":"Optional required_members array and timeout_ms (0–60000); suppress partial exports until ready or deadline, then permit degraded available members."},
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

/// Observation eligibility is distinct from live Dispatcher admission and Stop.
/// Retain every selected contract and attach reasons instead of dropping rules.
pub fn capability_availability(capabilities: &mut serde_json::Value, members: &[serde_json::Value]) {
  use serde_json::json;
  if capabilities["format"] != "protobuf_capabilities/1" {
    return;
  }
  let controls = capabilities["controls"].as_array().cloned().unwrap_or_default();
  capabilities["availability"] = json!(controls.iter().map(|control| {
    let missing: Vec<_> = control["prerequisites"].as_array().into_iter().flatten()
      .filter(|id| !members.iter().any(|member| member["id"] == **id)).cloned().collect();
    json!({"control_id":control["id"], "state":if missing.is_empty() {"eligible"} else {"unavailable"},
      "reason_code":if missing.is_empty() {serde_json::Value::Null} else {json!("observation_unavailable")},
      "missing_members":missing})
  }).collect::<Vec<_>>());
}

/// Explicitly qualified EOS-to-EI observation route; grants no actuator authority.
pub fn routes() -> Vec<serde_json::Value> {
  ["ei.bridge.command.robot@v0.2", "ei.cognition.context.robot@v0.2", "ei.cognition.context.robot_event@v0.2"]
    .into_iter()
    .map(|target| serde_json::json!({"source_type":TYPE_ID,"output":"snapshot","target_type":target,"input":"snapshot","transport":"unix_socket","delivery_mode":"event","data_type":"robot_snapshot@v0.1","contract":{"owner":"eos","id":"robot_snapshot@v0.1","version":"0.1"}}))
    .collect()
}
