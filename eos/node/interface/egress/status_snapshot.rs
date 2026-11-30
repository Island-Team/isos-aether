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

/// Explicitly qualified EOS-to-EI observation route; grants no actuator authority.
pub fn routes() -> Vec<serde_json::Value> {
  let legacy = vec![serde_json::json!({"source_type":TYPE_ID,"output":"snapshot","target_type":"ei.bridge.command.robot@v0.2","input":"snapshot","transport":"unix_socket","delivery_mode":"event","data_type":"robot_snapshot@v0.1","contract":{"owner":"eos","id":"robot_snapshot@v0.1","version":"0.1"}})];
 let mut routes=legacy.clone();
 for mut route in legacy { route["target_type"] = serde_json::json!("ei.cognition.context.robot@v0.2"); route["input"] = serde_json::json!("snapshot"); routes.push(route); }
 routes
}
