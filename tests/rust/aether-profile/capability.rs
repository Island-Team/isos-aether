use std::{path::PathBuf, process::Command};
use eos_profile::{capability, DataTypeDescriptor, NodeType, NodeTypeRegistry, Profile};
use serde_json::{json, Value};

fn fixture() -> (NodeTypeRegistry, Value) {
  let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
  let output = tempfile::tempdir().unwrap();
  let result = Command::new(root.join("ei/.venv/bin/python"))
    .current_dir(&root)
    .env("PYTHONPATH", root.join("crates/island-foundation/python"))
    .args([
      "-m",
      "ei.lib.node.proto",
      "--proto-root",
      "examples/eos-capability/proto",
      "--include",
      "contract/proto",
      "--output",
    ])
    .arg(output.path())
    .args(["posture.proto", "gait.proto"])
    .output()
    .unwrap();
  assert!(
    result.status.success(),
    "{}",
    String::from_utf8_lossy(&result.stderr)
  );
  let descriptors: Vec<DataTypeDescriptor> =
    serde_json::from_slice(&std::fs::read(output.path().join("data_types.json")).unwrap()).unwrap();
  let mut registry = NodeTypeRegistry::builtin();
  for descriptor in descriptors {
    registry.register_data_type(descriptor).unwrap();
  }
  registry.register_safety_adapter(serde_json::from_value(json!({
    "id":"fixture_command", "kind":"base", "movement_modes":["declared_command"], "supports_stop":true
  })).unwrap()).unwrap();
  let command = json!({"name":"command", "description":"Typed package command", "required":false,
    "data_type":"example.robot.posture@v0.1", "transport":"in_process", "delivery_mode":"event",
    "data_class":"command", "contract":{"owner":"isos", "id":"example.robot.posture@v0.1", "version":"1.1"}});
  let mut observation = command.clone();
  observation["name"] = json!("observation");
  observation["data_class"] = json!("observation");
  observation["contract"]["version"] = json!("0.1");
  let definition: NodeType = serde_json::from_value(json!({
    "id":"eos.hardware.base.fixture@v0.2", "description":"Fixture actuator; no runtime implementation",
    "core":"eos", "layer":"hardware", "group":"base", "kind":"base", "lifecycle":"adapter",
    "capabilities":["declared_command"], "settings":[], "inputs":[command], "outputs":[observation],
    "safety_adapter_type":"fixture_command"
  })).unwrap();
  registry.register(definition).unwrap();
  let graph = json!({"version":"0.2.1", "robot":{"id":"robot", "name":"Fixture"}, "cores":{"eos":{
    "pools":{"posture":{"kind":"status", "source_node":"eos/hardware/base/device", "source_port":"observation",
      "type_id":"example.robot.posture@v0.1", "max_sample_bytes":1024, "capacity_bytes":4096}},
    "layers":{
      "hardware":{"groups":{"base":{"nodes":{"device":{
        "id":"device", "node_type":"eos.hardware.base.fixture@v0.2", "label":"Device", "frame_id":"body",
        "adapter":{"type":"fixture"}, "capabilities":["declared_command"],
        "health_timing":{"poll_interval_ms":10, "stale_after_ms":100},
        "observation":{"max_rate_hz":10, "max_payload_bytes":1024},
        "movement":{"modes":["declared_command"], "limits":{}},
        "inputs":{"command":{"node":"eos/dispatcher/parts/control", "output":"body"}}
      }}}}},
      "dispatcher":{"groups":{"parts":{"nodes":{"control":{
        "id":"control", "node_type":"eos.dispatcher.parts.control_event@v0.2", "label":"Control",
        "settings":{"parts":[{"port":"body", "hardware_node":"eos/hardware/base/device", "hardware_input":"command"}]}
      }}}}},
      "interface":{"groups":{"egress":{"nodes":{"snapshot":{
        "id":"snapshot", "node_type":"eos.interface.egress.status_snapshot@v0.2", "label":"Snapshot",
        "settings":{"capability_bindings":{"posture":{"dispatcher":"eos/dispatcher/parts/control",
          "part_port":"body", "prerequisites":["posture"]}}},
        "resources":{"posture":{"pool":"posture", "max_borrowed_bytes":1024, "max_copy_bytes":4096}}
      }}}}}
    }
  }}});
  (registry, graph)
}

#[test]
fn adding_a_second_package_capability_needs_no_owner_action_mapping() {
  let (mut registry, mut graph) = fixture();
  let mut definition = registry
    .get("eos.hardware.base.fixture@v0.2")
    .unwrap()
    .clone();
  definition.id = "eos.hardware.base.fixture_gait@v0.2".into();
  for port in definition.inputs.iter_mut().chain(&mut definition.outputs) {
    port.data_type = serde_json::from_value(json!("example.robot.gait@v0.1")).unwrap();
    port.contract.as_mut().unwrap().id = "example.robot.gait@v0.1".into();
  }
  registry.register(definition).unwrap();
  graph["cores"]["eos"]["layers"]["hardware"]["groups"]["base"]["nodes"]["device"]["node_type"] =
    json!("eos.hardware.base.fixture_gait@v0.2");
  graph["cores"]["eos"]["pools"]["posture"]["type_id"] = json!("example.robot.gait@v0.1");
  let reader =
    &mut graph["cores"]["eos"]["layers"]["interface"]["groups"]["egress"]["nodes"]["snapshot"];
  let resource = reader["resources"]
    .as_object_mut()
    .unwrap()
    .remove("posture")
    .unwrap();
  reader["resources"]["gait"] = resource;
  reader["settings"]["capability_bindings"]["posture"]["prerequisites"] = json!(["gait"]);
  let profile = Profile::from_json_with_registry(&graph.to_string(), &registry).unwrap();
  let controls = capability::resolve(
    &profile,
    &registry,
    profile.node("eos/interface/egress/snapshot").unwrap(),
  )
  .unwrap()
  .unwrap();
  assert_eq!(controls["controls"][0]["capability"], "robot.gait.set");
  registry
    .validate_data_payload("example.robot.gait@v0.1", &json!({"gait":"trot"}))
    .unwrap();
  assert!(registry
    .validate_data_payload("example.robot.gait@v0.1", &json!({"gait":"unknown"}))
    .is_err());
}

#[test]
fn build_and_apply_resolve_verified_types_without_authored_schema() {
  let (registry, graph) = fixture();
  let profile = Profile::from_json_with_registry(&graph.to_string(), &registry).unwrap();
  let reader = profile.node("eos/interface/egress/snapshot").unwrap();
  let result = capability::resolve(&profile, &registry, reader)
    .unwrap()
    .unwrap();
  let control = &result["controls"][0];
  assert_eq!(
    control["schema"],
    registry
      .data_type("example.robot.posture@v0.1")
      .unwrap()
      .schema
  );
  assert_eq!(control["node"], "eos/hardware/base/device");
  assert_eq!(control["completion_checks"][0]["argument"], "posture");
  assert_eq!(control["binding_digest"].as_str().unwrap().len(), 64);
  for posture in ["stand", "prone"] {
    registry
      .validate_data_payload("example.robot.posture@v0.1", &json!({"posture":posture}))
      .unwrap();
  }
  assert!(registry
    .validate_data_payload("example.robot.posture@v0.1", &json!({"posture":"down"}))
    .is_err());
  let roundtrip =
    Profile::from_json_with_registry(&serde_json::to_string(&profile).unwrap(), &registry).unwrap();
  assert_eq!(
    result,
    capability::resolve(
      &roundtrip,
      &registry,
      roundtrip.node(reader.path()).unwrap()
    )
    .unwrap()
    .unwrap()
  );
}

#[test]
fn apply_rejects_forged_targets_schemas_and_unbound_evidence() {
  let (registry, original) = fixture();
  let path = "/cores/eos/layers/interface/groups/egress/nodes/snapshot/settings";
  for (field, value) in [
    ("dispatcher", json!("eos/dispatcher/parts/other")),
    ("part_port", json!("other")),
    ("prerequisites", json!([])),
    ("schema", json!({})),
    ("node", json!("eos/hardware/base/other")),
  ] {
    let mut graph = original.clone();
    graph.pointer_mut(path).unwrap()["capability_bindings"]["posture"][field] = value;
    assert!(
      Profile::from_json_with_registry(&graph.to_string(), &registry).is_err(),
      "accepted {field}"
    );
  }
  let mut graph = original;
  graph.pointer_mut(path).unwrap()["capabilities"] = json!({"controls":[]});
  assert!(Profile::from_json_with_registry(&graph.to_string(), &registry).is_err());
}

#[test]
fn command_ports_reject_unbounded_or_unsupported_declarations() {
  let (registry, _) = fixture();
  for (pointer, value) in [
    ("/additionalProperties", json!(true)),
    ("/properties/posture", json!({"type":"number"})),
    ("/x-isos-command/stop_semantics", json!("")),
    (
      "/x-isos-command/completion_checks/0/pointer",
      json!("/sample/sequence"),
    ),
    (
      "/x-isos-command/completion_checks/0/argument",
      json!("missing"),
    ),
  ] {
    let mut selected = registry.clone();
    let mut descriptor = registry
      .data_type("example.robot.posture@v0.1")
      .unwrap()
      .clone();
    descriptor.id = "example.robot.invalid@v0.1".into();
    *descriptor.schema.pointer_mut(pointer).unwrap() = value;
    selected.register_data_type(descriptor).unwrap();
    let mut definition = registry
      .get("eos.hardware.base.fixture@v0.2")
      .unwrap()
      .clone();
    definition.id = "eos.hardware.base.invalid@v0.2".into();
    definition.inputs[0].data_type =
      serde_json::from_value(json!("example.robot.invalid@v0.1")).unwrap();
    definition.inputs[0].contract.as_mut().unwrap().id = "example.robot.invalid@v0.1".into();
    assert!(selected.register(definition).is_err(), "accepted {pointer}");
  }
}

#[test]
fn schema_identity_and_metadata_cannot_be_replaced_under_the_same_id() {
  let (mut registry, _) = fixture();
  let mut descriptor = registry
    .data_type("example.robot.posture@v0.1")
    .unwrap()
    .clone();
  descriptor.schema["properties"]["posture"]["enum"] = json!(["stand", "prone", "down"]);
  assert!(registry.register_data_type(descriptor.clone()).is_err());
  descriptor.id = "example.robot.posture@v0.2".into();
  descriptor.version = "0.2".into();
  registry.register_data_type(descriptor).unwrap();
}
