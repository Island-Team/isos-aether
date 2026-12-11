//! eos.interface.ingress.trigger@v0.2 declaration.

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "bridge": {
      "adapter": "unix_socket",
      "inputs": [
        "activation"
      ],
      "outputs": []
    },
    "capabilities": [
      "bridge"
    ],
    "core": "eos",
    "description": "Receives run-fenced EI activation events",
    "group": "ingress",
    "id": "eos.interface.ingress.trigger@v0.2",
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
    "layer": "interface",
    "lifecycle": "internal",
    "outputs": [
      {
        "cardinality": "one",
        "contract": {
          "id": "activation-local",
          "owner": "eos",
          "version": "1"
        },
        "data_class": "event",
        "data_type": "button_activation@v0.2",
        "delivery_mode": "event",
        "description": "button_activation@v0.2 delivery",
        "name": "activation",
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
  command_output: None,
  dispatcher_part: false,
};

/// Qualified activation routes owned by the ingress node.
pub fn routes() -> Vec<serde_json::Value> {
  let trigger = declaration();
  let skill = crate::skill::demo::joint_position::declaration();
  let route = |source: &str, output: &str, target: &str, input: &str, port: &serde_json::Value| {
    serde_json::json!({"source_type":source,"output":output,"target_type":target,"input":input,
      "transport":port["transport"],"delivery_mode":port["delivery_mode"],
      "data_type":port["data_type"],"contract":port["contract"]})
  };
  vec![
    route(
      "ei.bridge.output.forwarder@v0.2",
      "activation",
      trigger["id"].as_str().expect("trigger identity"),
      "activation",
      &trigger["inputs"][0],
    ),
    route(
      trigger["id"].as_str().expect("trigger identity"),
      "activation",
      skill["id"].as_str().expect("skill identity"),
      "activation",
      &skill["inputs"][0],
    ),
  ]
}
