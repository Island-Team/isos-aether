pub(crate) const NATIVE: crate::native::Callback = output;
pub(crate) const TYPE: &str = "eos.skill.demo.joint_position@v0.2";

const DEMO_DELTA: [f64; 6] = [0.05, -0.04, 0.03, -0.02, 0.01, -0.01];
use serde_json::{json, Value};

fn output(envelope: &Value) -> Value {
  if envelope["payload"]
    .as_object()
    .is_none_or(|fields| fields.len() != 2)
    || envelope["payload"]["kind"] != "activate"
    || !envelope["payload"]["event_id"]
      .as_str()
      .is_some_and(|event| crate::hardware::mock::valid_id(event, 64))
  {
    return json!({"port":"error","payload":{"code":"activation_invalid"}});
  }
  let names = envelope["context"]["joint_state"]["joint_names"].as_array();
  let current = envelope["context"]["joint_state"]["position_rad"].as_array();
  let Some((names, current)) = names.zip(current) else {
    return json!({"port":"error","payload":{"code":"joint_state_required"}});
  };
  if names.len() != 6 || current.len() != 6 || names.iter().any(|name| name.as_str().is_none()) {
    return json!({"port":"error","payload":{"code":"joint_state_invalid"}});
  }
  let mut target = [0.0; 6];
  for (index, value) in current.iter().enumerate() {
    let Some(position) = value.as_f64().filter(|position| position.is_finite()) else {
      return json!({"port":"error","payload":{"code":"joint_state_invalid"}});
    };
    target[index] = position + DEMO_DELTA[index];
  }
  json!({"port":"command","payload":{"joint_names":names,"position_rad":target}})
}

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
  "capabilities": ["bridge"],
  "bridge": {"adapter":"unix_socket","inputs":["activation"],"outputs":[]},
  "core": "eos",
  "description": "Converts activation into a standard six-joint position command",
  "group": "demo",
  "id": TYPE,
  "implementation": {
    "abi": "isos_node_v1",
    "kind": "native_plugin",
    "library": "libaether_runtime.so"
  },
  "inputs": [
    {
      "cardinality": "one",
      "contract": {
        "id": "activation-to-eos",
        "owner": "ei",
        "version": "1"
      },
      "data_class": "event",
      "data_type": "button_activation@v0.2",
      "delivery_mode": "event",
      "description": "button_activation@v0.2 delivery",
      "name": "activation",
      "required": true,
      "transport": "unix_socket"
    }
  ],
  "kind": "software",
  "layer": "skill",
  "lifecycle": "internal",
  "outputs": [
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
  "safety_adapter_type": null,
  "settings": []
})
}

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::Demo,
  mock_workspace: false,
  observation_output: None,
  command_output: Some("command"),
  dispatcher_part: false,
};

pub fn routes() -> Vec<serde_json::Value> {
  vec![serde_json::json!({
    "source_type":"ei.system.transfer.trigger@v0.2","output":"activation",
    "target_type":TYPE,"input":"activation",
    "transport":"unix_socket","delivery_mode":"event","data_type":"button_activation@v0.2",
    "contract":{"owner":"ei","id":"activation-to-eos","version":"1"}
  })]
}

#[cfg(test)]
mod tests {
  #[test]
  fn joint_position_skill_requires_current_joint_state() {
    let missing =
      super::output(&serde_json::json!({"payload":{"kind":"activate","event_id":"click-1"}}));
    assert_eq!(missing["port"], "error");
    let current = serde_json::json!({"payload":{"kind":"activate","event_id":"click-1"},"context":{"joint_state":{"joint_names":["a","b","c","d","e","f"],"position_rad":[0.0,0.0,0.0,0.0,0.0,0.0]}}});
    let output = super::output(&current);
    assert_eq!(output["port"], "command");
    assert_eq!(
      output["payload"]["joint_names"],
      current["context"]["joint_state"]["joint_names"]
    );
    assert_eq!(
      output["payload"]["position_rad"],
      serde_json::json!([0.05, -0.04, 0.03, -0.02, 0.01, -0.01])
    );
  }
}
