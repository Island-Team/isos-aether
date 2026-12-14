use eos_profile::{NodeTypeRegistry, Profile};
use serde_json::{json, Value};

fn fixture_with_abi(abi: &str) -> (NodeTypeRegistry, Value) {
  let mut registry = NodeTypeRegistry::builtin();
  let mut source = registry.get("eos.pool.vision.export@v0.2").unwrap().clone();
  source.id = "eos.vision.media.source@v0.2".into();
  source.layer = "vision".into();
  source.group = "media".into();
  source.outputs[0].name = "frame".into();
  source.implementation = Some(
    serde_json::from_value(json!({
      "kind":"native_plugin","abi":abi,"library":"media.so"
    }))
    .unwrap(),
  );
  let mut target = source.clone();
  target.id = "eos.vision.media.target@v0.2".into();
  target.inputs = source.outputs.clone();
  target.inputs[0].port_type = Some("sub".into());
  target.outputs.clear();
  registry.register(source).unwrap();
  registry.register(target).unwrap();
  let graph = json!({"version":"0.2.1","robot":{"id":"robot","name":"Robot"},"cores":{"eos":{
    "pool_budget_bytes":2147483648u64,
    "pools":{"frames":{"kind":"vision","source_node":"eos/pool/ingest/writer","source_port":"data",
      "type_id":"image_frame@v0.2","max_sample_bytes":4096,"capacity_bytes":16384}},
    "layers":{
      "vision":{"groups":{"media":{"nodes":{
        "source":{"id":"source","label":"Source","node_type":"eos.vision.media.source@v0.2"},
        "target":{"id":"target","label":"Target","node_type":"eos.vision.media.target@v0.2",
          "resources":{"frame":{"pool":"frames","access":"copy"}}}
      }}}},
      "pool":{"groups":{"ingest":{"nodes":{"writer":{"id":"writer","label":"Writer",
        "node_type":"eos.pool.ingest.writer@v0.2","inputs":{"data":{"node":"eos/vision/media/source","output":"frame"}}}
      }}}}
    }
  }}});
  (registry, graph)
}

fn fixture() -> (NodeTypeRegistry, Value) {
  fixture_with_abi("isos_node_v3")
}

#[test]
fn v3_pool_consumption_and_source_to_host_writer_remain_admitted() {
  let (registry, graph) = fixture();
  assert!(Profile::from_json_with_registry(&graph.to_string(), &registry).is_ok());
}

#[test]
fn v3_apply_rejects_ordinary_inputs_and_movement() {
  let (registry, mut graph) = fixture();
  let target = &mut graph["cores"]["eos"]["layers"]["vision"]["groups"]["media"]["nodes"]["target"];
  target["inputs"] = json!({"frame":{"node":"eos/vision/media/source","output":"frame"}});
  target.as_object_mut().unwrap().remove("resources");
  let error = Profile::from_json_with_registry(&graph.to_string(), &registry).unwrap_err();
  assert!(error.to_string().contains("pool resources only"));
  let target = &mut graph["cores"]["eos"]["layers"]["vision"]["groups"]["media"]["nodes"]["target"];
  target["inputs"] = json!({});
  target["movement"] = json!({"modes":["joint_positions"],"limits":{}});
  let error = Profile::from_json_with_registry(&graph.to_string(), &registry).unwrap_err();
  assert!(error.to_string().contains("cannot advertise movement"));
}

#[test]
fn binary_exports_reject_history_but_legacy_json_history_remains_admitted() {
  for abi in ["isos_node_v3", "isos_node_v1"] {
    let (registry, mut graph) = fixture_with_abi(abi);
    graph["cores"]["eos"]["layers"]["vision"]["groups"]["media"]["nodes"]
      .as_object_mut()
      .unwrap()
      .remove("target");
    graph["cores"]["eos"]["pools"]["frames"]["capacity_bytes"] = json!(32768);
    graph["cores"]["eos"]["pools"]["frames"]["history"] =
      json!({"max_samples":2,"max_bytes":8192,"max_age_ms":1000});
    graph["cores"]["eos"]["layers"]["pool"]["groups"]["vision"] = json!({"nodes":{"export":{
      "id":"export","label":"Export","node_type":"eos.pool.vision.export@v0.2",
      "resources":{"data":{"pool":"frames","access":"copy","selection":"history","max_copy_handles":2}}
    }}});
    let result = Profile::from_json_with_registry(&graph.to_string(), &registry);
    if abi == "isos_node_v3" {
      let error = result.unwrap_err().to_string();
      assert!(error.contains("latest/newer only"), "{error}");
    } else {
      result.unwrap();
    }
  }
}

#[test]
fn v3_sources_reject_ordinary_graph_targets() {
  let (registry, mut graph) = fixture();
  graph["cores"]["eos"]["layers"]["interface"] = json!({"groups":{"egress":{"nodes":{"camera_flow":{
    "id":"camera_flow","label":"Vision","node_type":"eos.interface.egress.standard_vision_flow@v0.2",
    "inputs":{"frame":{"node":"eos/vision/media/source","output":"frame"}}
  }}}}});
  assert!(
    Profile::from_json_with_registry(&graph.to_string(), &registry)
      .unwrap_err()
      .to_string()
      .contains("v3 source")
  );
}
