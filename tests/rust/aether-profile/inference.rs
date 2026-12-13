use eos_profile::{Lifecycle, NodeKind, NodeTypeRegistry, Profile};
use serde_json::json;

#[test]
fn inference_catalog_and_factory_share_seven_service_types_and_strict_data_contracts() {
  let registry = NodeTypeRegistry::builtin();
  for definition in eos_builtin_nodes::inference::definitions() {
    let registered = registry.get(definition.type_id).unwrap();
    assert_eq!(registered.layer, "inference");
    assert_eq!(registered.inputs[0].name, "request");
    assert_eq!(
      registered.inputs.len(),
      if definition.frame { 2 } else { 1 }
    );
    assert!(registry.validate_data_payload(&definition.request_type(),&json!({"sample":{"source_time_ns":1,"clock":"system","sequence":0,"frame_id":"sensor"},"request_id":"r","request":{"unknown":true}})).is_err());
  }
  assert_eq!(eos_builtin_nodes::inference::definitions().count(), 7);
}

#[test]
fn retired_language_type_and_payloads_are_unavailable() {
  let registry = NodeTypeRegistry::builtin();
  let vlm = "eos.inference.language.vlm@v0.2";
  assert!(registry.get(vlm).is_none());
  assert!(eos_builtin_nodes::inference::definition(vlm).is_none());
  assert!(registry.data_type("inference_vlm_request@v0.2").is_none());
  assert!(registry.data_type("inference_vlm_result@v0.2").is_none());

  let graph = json!({"version":"0.2.1","robot":{"id":"r","name":"Robot"},"cores":{"eos":{"layers":{
    "inference":{"groups":{"language":{"nodes":{
      "vlm":{"id":"vlm","node_type":vlm,"label":"VLM","settings":{"provider_id":"local"}}
    }}}}
  }}}});
  let error = Profile::from_json_with_registry(&graph.to_string(), &registry)
    .expect_err("a saved EOS language node must fail validation");
  assert!(error.to_string().contains(vlm), "{error}");
}

#[test]
fn graph_admits_external_typed_request_and_local_camera_frame() {
  let value = json!({"version":"0.2.1","robot":{"id":"r","name":"Robot"},"cores":{"eos":{"layers":{
    "inference":{"groups":{"vision":{"nodes":{"camera":{"id":"camera","node_type":"eos.inference.vision.fixture@v0.2","label":"Fixture"},"objects":{"id":"objects","node_type":"eos.inference.vision.objects@v0.2","label":"Objects","settings":{"provider_id":"local"},"inputs":{"frame":{"node":"eos/inference/vision/camera","output":"frame"}}}}},"audio":{"nodes":{"asr":{"id":"asr","node_type":"eos.inference.audio.asr@v0.2","label":"ASR","settings":{"provider_id":"local"},"inputs":{"request":{"node":"ei/cognition/audio/source","output":"request"}}}}}}}
  }}}});
  let mut registry = NodeTypeRegistry::builtin();
  let mut fixture = registry
    .get("eos.inference.vision.objects@v0.2")
    .unwrap()
    .clone();
  fixture.id = "eos.inference.vision.fixture@v0.2".into();
  fixture.settings.clear();
  fixture.bridge = None;
  let camera_frame = registry
    .get("eos.hardware.mock.camera@v0.2")
    .unwrap()
    .outputs[0]
    .clone();
  let mut live_camera_frame = fixture.inputs[1].clone();
  live_camera_frame.data_class = camera_frame.data_class;
  live_camera_frame.data_type = camera_frame.data_type;
  fixture.outputs = vec![live_camera_frame];
  fixture.inputs.clear();
  registry.register(fixture).unwrap();
  let profile = Profile::from_json_with_registry(&value.to_string(), &registry).unwrap();
  let edges = profile.eos_edge_contract(&registry).unwrap();
  assert_eq!(edges.len(), 1);
  assert_eq!(edges[0].class, eos_profile::EosEdgeClass::EosLocal);
}

#[test]
fn camera_inference_routes_and_external_request_bridges_are_discoverable() {
  let mut registry = NodeTypeRegistry::builtin();
  let mut camera = registry
    .get("eos.hardware.mock.camera@v0.2")
    .unwrap()
    .clone();
  camera.id = "eos.hardware.camera.fixture@v0.2".into();
  camera.group = "camera".into();
  let mut frame = registry
    .get("eos.inference.vision.objects@v0.2")
    .unwrap()
    .inputs[1]
    .clone();
  frame.required = false;
  camera.inputs.clear();
  camera.outputs = vec![frame];
  camera.kind = NodeKind::Camera;
  camera.lifecycle = Lifecycle::Adapter;
  registry.register(camera).unwrap();
  let routes = registry.catalog_port_routes();
  let bridges = registry.catalog_bridge_adapters();
  for node in registry.all().filter(|node| node.layer == "inference") {
    assert!(bridges.iter().any(|entry| entry["node_type"] == node.id));
    if node.inputs.iter().any(|port| port.name == "frame") {
      assert!(routes.iter().any(|route| route["source_type"]
        == "eos.hardware.camera.fixture@v0.2"
        && route["target_type"] == node.id
        && route["input"] == "frame"));
    }
  }
}
