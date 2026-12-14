use eos_profile::{pool, NodeTypeContribution, NodeTypeRegistry, Profile};
use serde_json::{json, Value};

fn fixture() -> (NodeTypeRegistry, Value) {
  let mut registry = NodeTypeRegistry::builtin();
  let mut producer = registry.get("eos.pool.vision.export@v0.2").unwrap().clone();
  producer.id = "eos.hardware.fixture.source@v0.2".into();
  producer.layer = "hardware".into();
  producer.group = "fixture".into();
  producer.outputs[0].name = "frame".into();
  registry.register(producer).unwrap();
  let graph = json!({"version":"0.2.1","robot":{"id":"robot","name":"Robot"},"cores":{"eos":{
    "pool_budget_bytes":1073741824,
    "pools":{"camera":{"kind":"vision","source_node":"eos/hardware/fixture/camera","source_port":"frame","type_id":"image_frame@v0.2","max_sample_bytes":4096,"capacity_bytes":16384}},
    "layers":{"hardware":{"groups":{"fixture":{"nodes":{"camera":{"id":"camera","node_type":"eos.hardware.fixture.source@v0.2","label":"Camera"}}}}},"inference":{"groups":{"vision":{"nodes":{"objects":{"id":"objects","node_type":"eos.inference.vision.objects@v0.2","label":"Objects","settings":{"provider_id":"local"}}}}}}}
  }}});
  (registry, graph)
}
fn parse(graph: &Value, registry: &NodeTypeRegistry) -> Result<Profile, eos_profile::ProfileError> {
  Profile::from_json_with_registry(&graph.to_string(), registry)
}
fn binding(pool: &str) -> Value {
  json!({"pool":pool,"max_borrowed_bytes":4096,"max_copy_bytes":4096})
}
#[test]
fn apply_resolves_unique_internal_resource_without_reader_node() {
  let (registry, graph) = fixture();
  let profile = parse(&graph, &registry).unwrap();
  let node = profile.node("eos/inference/vision/objects").unwrap();
  let resource = &node.resources["frame"];
  assert_eq!(resource.pool, "camera");
  assert_eq!(
    resource.max_copy_bytes,
    pool::copy_reservation(4096).unwrap()
  );
  assert_eq!(resource.max_age_ms, 1000);
  assert!(node.inputs.is_empty());
  let encoded = serde_json::to_string(&profile).unwrap();
  let roundtrip = Profile::from_json_with_registry(&encoded, &registry).unwrap();
  assert_eq!(roundtrip.node(node.path()).unwrap().resources.len(), 1);
}
#[test]
fn apply_rejects_ambiguous_pools_and_graph_resource_double_delivery() {
  let (registry, mut graph) = fixture();
  graph["cores"]["eos"]["pools"]["other"] = graph["cores"]["eos"]["pools"]["camera"].clone();
  assert!(parse(&graph, &registry)
    .unwrap_err()
    .to_string()
    .contains("ambiguous"));
  graph["cores"]["eos"]["layers"]["inference"]["groups"]["vision"]["nodes"]["objects"]
    ["resources"] = json!({"frame":binding("camera")});
  assert!(parse(&graph, &registry).is_ok());
  graph["cores"]["eos"]["layers"]["inference"]["groups"]["vision"]["nodes"]["objects"]["inputs"] =
    json!({"frame":{"node":"eos/hardware/fixture/camera","output":"frame"}});
  assert!(parse(&graph, &registry)
    .unwrap_err()
    .to_string()
    .contains("conflict"));
}
#[test]
fn apply_checks_source_type_kind_schema_and_independent_memory_reservations() {
  for (pointer, value) in [
    (
      "/cores/eos/pools/camera/source_node",
      json!("eos/hardware/fixture/missing"),
    ),
    ("/cores/eos/pools/camera/source_port", json!("missing")),
    (
      "/cores/eos/pools/camera/type_id",
      json!("arm_monitor_state@v0.2"),
    ),
    ("/cores/eos/pools/camera/kind", json!("status")),
    ("/cores/eos/pools/camera/capacity_bytes", json!(8192)),
    ("/cores/eos/pools/camera/max_sample_bytes", json!(0)),
    ("/cores/eos/pool_budget_bytes", json!(16384)),
    ("/cores/eos/pool_budget_bytes", json!(u64::MAX)),
  ] {
    let (registry, mut graph) = fixture();
    *graph.pointer_mut(pointer).unwrap() = value;
    assert!(parse(&graph, &registry).is_err(), "accepted {pointer}");
  }
}
#[test]
fn apply_requires_bounded_history_and_freshness_and_rejects_cycles() {
  let (registry, mut graph) = fixture();
  let node =
    &mut graph["cores"]["eos"]["layers"]["inference"]["groups"]["vision"]["nodes"]["objects"];
  node["resources"] = json!({"frame":binding("camera")});
  node["resources"]["frame"]["selection"] = json!("history");
  assert!(parse(&graph, &registry)
    .unwrap_err()
    .to_string()
    .contains("history"));
  graph["cores"]["eos"]["pools"]["camera"]["history"] =
    json!({"max_samples":1,"max_bytes":4096,"max_age_ms":500});
  assert!(parse(&graph, &registry)
    .unwrap_err()
    .to_string()
    .contains("scalar node"));
  graph["cores"]["eos"]["layers"]["inference"]["groups"]["vision"]["nodes"]["objects"]
    ["resources"]["frame"]["selection"] = json!("latest");
  assert!(parse(&graph, &registry).is_ok());
  graph["cores"]["eos"]["pools"]["camera"]["max_age_ms"] = json!(100);
  assert!(parse(&graph, &registry).is_err());
  // Auto binding follows the source freshness requirement.
  graph["cores"]["eos"]["layers"]["inference"]["groups"]["vision"]["nodes"]["objects"]
    .as_object_mut()
    .unwrap()
    .remove("resources");
  assert_eq!(
    parse(&graph, &registry)
      .unwrap()
      .node("eos/inference/vision/objects")
      .unwrap()
      .resources["frame"]
      .max_age_ms,
    100
  );
  // A pool export cannot be its own upstream producer.
  graph["cores"]["eos"]["layers"]["pool"] = json!({"groups":{"vision":{"nodes":{"export":{"id":"export","node_type":"eos.pool.vision.export@v0.2","label":"Export","resources":{"data":binding("camera")}}}}}});
  graph["cores"]["eos"]["pools"]["camera"]["source_node"] = json!("eos/pool/vision/export");
  graph["cores"]["eos"]["pools"]["camera"]["source_port"] = json!("data");
  graph["cores"]["eos"]["pools"]["camera"]["capacity_bytes"] = json!(24576);
  graph["cores"]["eos"]["pools"]["camera"]["max_age_ms"] = json!(1000);
  assert!(parse(&graph, &registry)
    .unwrap_err()
    .to_string()
    .contains("cycle"));
}
#[test]
fn export_catalog_advertises_real_typed_routes_and_point_cloud_payload() {
  let registry = NodeTypeRegistry::builtin();
  for node in eos_builtin_nodes::pool::node_types() {
    let id = node["id"].as_str().unwrap();
    assert!(pool::is_export(id, &registry));
    assert!(pool::bound_resource_type(id, "data", &registry).is_some());
  }
  let joint_export = "eos.pool.status.joint_export@v0.2";
  assert_eq!(
    pool::bound_resource_type(joint_export, "data", &registry),
    Some("joint_state@v0.2")
  );
  let joint_export = &registry.get(joint_export).unwrap().outputs[0];
  assert_eq!(joint_export.data_type.id(), "joint_state@v0.2");
  assert_eq!(
    joint_export.data_class,
    Some(eos_profile::DataClass::Observation)
  );
  assert_eq!(
    joint_export.transport,
    Some(eos_profile::PortTransport::InProcess)
  );
  assert_eq!(joint_export.delivery_mode, eos_profile::DeliveryMode::Event);
  assert!(registry
    .catalog_port_routes()
    .iter()
    .any(
      |route| route["source_type"] == "eos.pool.vision.export@v0.2"
        && route["target_type"] == "eos.interface.egress.standard_vision_flow@v0.2"
    ));
  let cloud = json!({"frame_id":"camera","clock":"simulation","source_time_ns":1,"sequence":1,"points":[[1.0,2.0,3.0]]});
  assert!(registry
    .validate_data_payload("point_cloud@v0.2", &cloud)
    .is_ok());
  let mut bad = cloud.clone();
  bad["points"] = json!([[1, 2]]);
  assert!(registry
    .validate_data_payload("point_cloud@v0.2", &bad)
    .is_err());
  let mut bad = cloud;
  bad["points"] = json!([[1, 2, 1000001]]);
  assert!(registry
    .validate_data_payload("point_cloud@v0.2", &bad)
    .is_err());
}
#[test]
fn custom_export_is_exact_schema_checked_host_contribution_without_native_code() {
  let mut registry = NodeTypeRegistry::builtin();
  let contribution:NodeTypeContribution=serde_json::from_value(json!({"package":{"id":"test/pools","version":"0.2.8"},"data_types":[{"id":"test.temperature@v0.2","version":"0.2","purpose":"Temperature sample","media_type":"application/json","codec":"json_v1","max_payload_bytes":1024,"schema":{"type":"object","additionalProperties":false,"required":["celsius"],"properties":{"celsius":{"type":"number","minimum":-100,"maximum":200}}}}],"node_types":[{"id":"eos.pool.custom.temperature@v0.2","description":"Export temperature pool","core":"eos","layer":"pool","group":"custom","kind":"software","lifecycle":"internal","capabilities":["pool","export"],"settings":[],"inputs":[],"outputs":[{"name":"data","required":false,"description":"Temperature","data_type":"test.temperature@v0.2","transport":"in_process","delivery_mode":"event","data_class":"state","contract":{"owner":"eos","id":"test.temperature@v0.2","version":"0.2"}}],"implementation":{"kind":"host_pool","interface":"pool_export","version":"1"}}]})).unwrap();
  registry
    .register_contribution(contribution.clone())
    .unwrap();
  assert!(pool::is_export(
    "eos.pool.custom.temperature@v0.2",
    &registry
  ));
  assert_eq!(
    pool::bound_resource_type("eos.pool.custom.temperature@v0.2", "data", &registry),
    Some("test.temperature@v0.2")
  );
  assert!(registry
    .validate_data_payload("test.temperature@v0.2", &json!({"celsius":25}))
    .is_ok());
  assert!(registry
    .validate_data_payload("test.temperature@v0.2", &json!({"blob":"arbitrary"}))
    .is_err());
  let mut malformed = contribution;
  malformed.node_types[0].outputs[0].data_class = Some(eos_profile::DataClass::Command);
  assert!(NodeTypeRegistry::builtin()
    .register_contribution(malformed)
    .is_err());
}

#[test]
fn apply_reserves_implicit_outputs_host_copies_and_bounded_metadata() {
  let (registry, graph) = fixture();
  let profile = parse(&graph, &registry).unwrap();
  let budget = pool::runtime_budget(&profile, &registry).unwrap();
  assert_eq!(budget.mock_reserved_bytes, 0);
  assert!(budget.native_reserved_bytes > 300 * 1024 * 1024);
  let mut small = graph.clone();
  small["cores"]["eos"]["pool_budget_bytes"] = json!(budget.required_bytes - 1);
  assert!(parse(&small, &registry).is_err());
  small["cores"]["eos"]["pool_budget_bytes"] = json!(budget.required_bytes);
  assert!(parse(&small, &registry).is_ok());
  let metadata = pool::metadata_reserved_bytes(
    &[2],
    &[pool::MetadataNodeLimits {
      resource_count: 1,
      lease_count: 1,
      task_count: 1,
      waiter_count: 1,
      copy_count: 1,
    }],
  )
  .unwrap();
  assert_eq!(metadata, 114688 + 2 * 128 * 1024);
  assert_eq!(
    pool::mock_compatibility_reservation().unwrap(),
    4 * 1024 * 1024 + pool::copy_reservation(1024 * 1024).unwrap() + metadata
  );
}
#[test]
fn typed_pool_vision_export_is_accepted_as_vision_transfer_source() {
  let (registry, mut graph) = fixture();
  graph["cores"]["eos"]["layers"]["pool"] = json!({"groups":{"vision":{"nodes":{"export":{"id":"export","node_type":"eos.pool.vision.export@v0.2","label":"Export","resources":{"data":binding("camera")}}}}}});
  graph["cores"]["eos"]["layers"]["interface"] = json!({"groups":{"egress":{"nodes":{"vision":{"id":"vision","node_type":"eos.interface.egress.standard_vision_flow@v0.2","label":"Vision","inputs":{"frame":{"node":"eos/pool/vision/export","output":"data"}}}}}}});
  let profile = parse(&graph, &registry).unwrap();
  assert!(profile
    .eos_edge_contract(&registry)
    .unwrap()
    .iter()
    .any(|edge| edge.source_node == "eos/pool/vision/export"
      && edge.target_node == "eos/interface/egress/vision"));
}

#[test]
fn bookkeeping_tables_have_finite_apply_limits() {
  assert!(pool::metadata_reserved_bytes(&vec![2; 4097], &[]).is_err());
  assert!(
    pool::metadata_reserved_bytes(&[], &vec![pool::MetadataNodeLimits::default(); 4097]).is_err()
  );
  assert!(pool::metadata_reserved_bytes(&[u64::MAX], &[]).is_err());
}

#[test]
fn export_only_graph_reserves_owner_io_and_independent_native_output_cache() {
  let (registry, mut graph) = fixture();
  graph["cores"]["eos"]["layers"]
    .as_object_mut()
    .unwrap()
    .remove("inference");
  let profile = parse(&graph, &registry).unwrap();
  let before = pool::runtime_budget(&profile, &registry).unwrap();
  let registered_max = registry
    .data_type("image_frame@v0.2")
    .unwrap()
    .max_payload_bytes;
  assert!(before.required_bytes >= 2 * registered_max + 16384);
  graph["cores"]["eos"]["layers"]["pool"] = json!({"groups":{"vision":{"nodes":{"export":{"id":"export","node_type":"eos.pool.vision.export@v0.2","label":"Export","resources":{"data":binding("camera")}}}}}});
  let profile = parse(&graph, &registry).unwrap();
  let after = pool::runtime_budget(&profile, &registry).unwrap();
  assert!(after.required_bytes >= before.required_bytes + pool::owner_inference_reservation());
  // An explicit pool on a native output does not replace its ordinary typed output cache.
  graph["cores"]["eos"]["pools"]["extra"] = json!({"kind":"vision","source_node":"eos/hardware/fixture/camera","source_port":"frame","type_id":"image_frame@v0.2","max_sample_bytes":4096,"capacity_bytes":8192});
  let profile = parse(&graph, &registry).unwrap();
  let extra = pool::runtime_budget(&profile, &registry).unwrap();
  assert!(extra.required_bytes > after.required_bytes);
}

#[test]
fn external_pool_sources_reserve_registered_canonical_cache() {
  let (registry, mut graph) = fixture();
  graph["cores"]["eos"]["layers"]
    .as_object_mut()
    .unwrap()
    .remove("inference");
  let mut profile = parse(&graph, &registry).unwrap();
  let core = profile.cores.get_mut("eos").unwrap();
  // Model the owner-to-native mock observer mirror: its node executes in the
  // mock owner, but its declared pool source also has a native output cache.
  core
    .layers
    .get_mut("hardware")
    .unwrap()
    .groups
    .get_mut("fixture")
    .unwrap()
    .nodes
    .get_mut("camera")
    .unwrap()
    .node_type = "eos.hardware.mock.arm_observer@v0.2".into();
  let pool = core.pools.get_mut("camera").unwrap();
  pool.type_id = "arm_monitor_state@v0.2".into();
  pool.source_port = "observation".into();
  let registered_max = registry.data_type(&pool.type_id).unwrap().max_payload_bytes;
  let required = pool::runtime_budget(&profile, &registry).unwrap();
  assert!(required.native_reserved_bytes >= 2 * registered_max + 16384);
}

#[test]
fn owner_projection_instance_identity_is_canonical_and_optional_for_legacy_profiles() {
  let (registry, mut graph) = fixture();
  assert!(parse(&graph, &registry).unwrap().cores["eos"]
    .instance_id
    .is_none());
  graph["cores"]["eos"]["instance_id"] = json!("secondary-1");
  assert_eq!(
    parse(&graph, &registry).unwrap().cores["eos"]
      .instance_id
      .as_deref(),
    Some("secondary-1")
  );
  for invalid in ["", "eos/foreign", "invalid.name"] {
    graph["cores"]["eos"]["instance_id"] = json!(invalid);
    assert!(parse(&graph, &registry).is_err());
  }
}

fn with_writer(graph: &mut Value) {
  graph["cores"]["eos"]["layers"]["pool"] = json!({"groups":{"ingest":{"nodes":{"writer":{
    "id":"writer","node_type":pool::INGEST_TYPE,"label":"Writer",
    "inputs":{"data":{"node":"eos/hardware/fixture/camera","output":"frame"}}
  }}}}});
  graph["cores"]["eos"]["pools"]["camera"]["source_node"] = json!("eos/pool/ingest/writer");
  graph["cores"]["eos"]["pools"]["camera"]["source_port"] = json!("data");
}
#[test]
fn writer_derives_exact_graph_selected_contract_and_reserves_output_cache() {
  let (registry, mut graph) = fixture();
  let before = parse(&graph, &registry).unwrap();
  let before = pool::runtime_budget(&before, &registry)
    .unwrap()
    .required_bytes;
  with_writer(&mut graph);
  let profile = parse(&graph, &registry).unwrap();
  let writer = profile.node("eos/pool/ingest/writer").unwrap();
  let (inputs, outputs) = profile.effective_ports(writer, &registry).unwrap();
  assert_eq!(inputs.len(), 1);
  assert_eq!(outputs.len(), 1);
  assert_eq!(inputs[0].name, "data");
  assert!(inputs[0].required);
  assert!(!outputs[0].required);
  assert_eq!(outputs[0].data_type.id(), "image_frame@v0.2");
  let original = registry.get("eos.hardware.fixture.source@v0.2").unwrap();
  assert_eq!(outputs[0].data_type, original.outputs[0].data_type);
  assert_eq!(
    serde_json::to_value(&outputs[0].contract).unwrap(),
    serde_json::to_value(&original.outputs[0].contract).unwrap()
  );
  assert!(
    pool::runtime_budget(&profile, &registry)
      .unwrap()
      .required_bytes
      > before
  );
}
#[test]
fn writer_rejects_missing_multiple_command_resource_and_cycle_sources() {
  let (mut registry, base) = fixture();
  for input in [
    json!({}),
    json!({"data":[]}),
    json!({"data":[{"node":"eos/hardware/fixture/camera","output":"frame"},{"node":"eos/hardware/fixture/camera","output":"frame"}]}),
    json!({"data":{"node":"eos/pool/ingest/writer","output":"data"}}),
  ] {
    let mut graph = base.clone();
    with_writer(&mut graph);
    graph["cores"]["eos"]["layers"]["pool"]["groups"]["ingest"]["nodes"]["writer"]["inputs"] =
      input;
    assert!(parse(&graph, &registry).is_err());
  }
  let mut graph = base.clone();
  with_writer(&mut graph);
  graph["cores"]["eos"]["layers"]["pool"]["groups"]["ingest"]["nodes"]["writer"]["resources"] =
    json!({"data":binding("camera")});
  assert!(parse(&graph, &registry).is_err());
  let mut producer = registry
    .get("eos.hardware.fixture.source@v0.2")
    .unwrap()
    .clone();
  producer.id = "eos.hardware.fixture.command@v0.2".into();
  producer.outputs[0].data_class = Some(eos_profile::DataClass::Command);
  registry.register(producer).unwrap();
  let mut graph = base;
  with_writer(&mut graph);
  graph["cores"]["eos"]["layers"]["hardware"]["groups"]["fixture"]["nodes"]["camera"]
    ["node_type"] = json!("eos.hardware.fixture.command@v0.2");
  assert!(parse(&graph, &registry).is_err());
}

#[test]
fn larger_images_propagate_finite_limits_and_require_the_complete_budget() {
  let (registry, mut graph) = fixture();
  with_writer(&mut graph);
  let sample = 128 * 1024 * 1024u64;
  graph["cores"]["eos"]["pool_budget_bytes"] = json!(8 * 1024 * 1024 * 1024u64);
  graph["cores"]["eos"]["pools"]["camera"]["max_sample_bytes"] = json!(sample);
  graph["cores"]["eos"]["pools"]["camera"]["capacity_bytes"] = json!(sample * 3);
  graph["cores"]["eos"]["layers"]["pool"]["groups"]["vision"] = json!({"nodes":{"export":{"id":"export","node_type":"eos.pool.vision.export@v0.2","label":"Export","resources":{"data":{"pool":"camera","max_borrowed_bytes":sample,"max_copy_bytes":sample}}}}});
  graph["cores"]["eos"]["pools"]["camera"]["capacity_bytes"] = json!(sample * 4);
  let profile = parse(&graph, &registry).unwrap();
  let limits = pool::output_limits(&profile, &registry).unwrap();
  assert_eq!(
    limits[&("eos/hardware/fixture/camera".into(), "frame".into())],
    sample
  );
  assert_eq!(
    limits[&("eos/pool/ingest/writer".into(), "data".into())],
    sample
  );
  assert_eq!(
    limits[&("eos/pool/vision/export".into(), "data".into())],
    sample
  );
  let budget = pool::runtime_budget(&profile, &registry).unwrap();
  assert!(budget.required_bytes > 1024 * 1024 * 1024);
  graph["cores"]["eos"]["pool_budget_bytes"] = json!(budget.required_bytes - 1);
  assert!(parse(&graph, &registry)
    .unwrap_err()
    .to_string()
    .contains("configured pool_budget_bytes"));
  graph["cores"]["eos"]["pool_budget_bytes"] = json!(budget.required_bytes);
  assert!(parse(&graph, &registry).is_ok());
}
#[test]
fn explicit_image_limit_preserves_schema_and_rejects_unadmitted_large_payloads() {
  let registry = NodeTypeRegistry::builtin();
  let image = json!({"sample":{"source_time_ns":0,"sequence":1,"clock":"simulation","frame_id":"camera"},"width_px":7680,"height_px":4320,"encoding":"rgb8","data":"A".repeat(21*1024*1024)});
  assert!(registry
    .validate_data_payload("image_frame@v0.2", &image)
    .is_err());
  assert!(registry
    .validate_data_payload_with_limit("image_frame@v0.2", &image, 24 * 1024 * 1024)
    .is_ok());
  assert!(registry
    .validate_data_payload_with_limit("image_frame@v0.2", &image, 1024)
    .is_err());
  let mut invalid = image;
  invalid["width_px"] = json!(0);
  assert!(registry
    .validate_data_payload_with_limit("image_frame@v0.2", &invalid, 24 * 1024 * 1024)
    .is_err());
}

#[test]
fn large_output_reply_plan_reserves_memory_and_rejects_overflow() {
  let limits = std::collections::BTreeMap::from([
    (
      ("eos/hardware/camera/front".into(), "frame".into()),
      128 * 1024 * 1024,
    ),
    (
      ("eos/pool/ingest/front".into(), "data".into()),
      128 * 1024 * 1024,
    ),
  ]);
  let (reply, workspace) = pool::owner_reply_plan(&limits).unwrap();
  assert!(reply > 256 * 1024 * 1024);
  assert!(workspace >= reply * 8);
  let too_large = std::collections::BTreeMap::from([(
    ("eos/hardware/camera/front".into(), "frame".into()),
    u64::MAX,
  )]);
  assert!(pool::owner_reply_plan(&too_large).is_err());
}

#[test]
fn writer_vision_transfer_requires_typed_pool_export() {
  let (registry, mut graph) = fixture();
  with_writer(&mut graph);
  graph["cores"]["eos"]["layers"]["interface"] = json!({"groups":{"egress":{"nodes":{"vision":{"id":"vision","node_type":"eos.interface.egress.standard_vision_flow@v0.2","label":"Vision","inputs":{"frame":{"node":"eos/pool/ingest/writer","output":"data"}}}}}}});
  assert!(parse(&graph, &registry)
    .unwrap_err()
    .to_string()
    .contains("must read a camera frame output"));
}

#[test]
fn combined_status_reader_admits_heterogeneous_latest_resources_and_warmup() {
  let (mut registry, mut graph) = fixture();
  let mut producer =
    serde_json::to_value(registry.get("eos.hardware.fixture.source@v0.2").unwrap()).unwrap();
  producer["id"] = json!("eos.hardware.fixture.joints@v0.2");
  producer["outputs"][0]["data_type"] = json!("joint_channels@v0.1");
  producer["outputs"][0]["data_class"] = json!("observation");
  producer["outputs"][0]["contract"] =
    json!({"owner":"eos","id":"joint_channels@v0.1","version":"0.1"});
  registry
    .register(serde_json::from_value(producer).unwrap())
    .unwrap();
  graph["cores"]["eos"]["layers"]
    .as_object_mut()
    .unwrap()
    .remove("inference");
  graph["cores"]["eos"]["layers"]["hardware"]["groups"]["fixture"]["nodes"]["camera"]
    ["node_type"] = json!("eos.hardware.fixture.joints@v0.2");
  graph["cores"]["eos"]["pools"]["camera"]["kind"] = json!("status");
  graph["cores"]["eos"]["pools"]["camera"]["type_id"] = json!("joint_channels@v0.1");
  graph["cores"]["eos"]["layers"]["interface"] = json!({"groups":{"egress":{"nodes":{"body":{"id":"body","label":"Body","node_type":"eos.interface.egress.status_snapshot@v0.2","settings":{"warmup":{"required_members":["torso"],"timeout_ms":1000}},"resources":{"torso":{"pool":"camera","access":"copy","max_borrowed_bytes":4096,"max_copy_bytes":262144}}}}}}});
  assert!(parse(&graph, &registry).is_ok());
  graph["cores"]["eos"]["layers"]["interface"]["groups"]["egress"]["nodes"]["body"]["settings"]
    ["warmup"]["timeout_ms"] = json!("invalid");
  assert!(parse(&graph, &registry).is_err());
  graph["cores"]["eos"]["layers"]["interface"]["groups"]["egress"]["nodes"]["body"]["settings"]
    ["warmup"]["timeout_ms"] = json!(1000);
  graph["cores"]["eos"]["layers"]["interface"]["groups"]["egress"]["nodes"]["body"]["settings"]
    ["warmup"]["required_members"] = json!(["missing"]);
  assert!(parse(&graph, &registry)
    .unwrap_err()
    .to_string()
    .contains("warmup"));
  graph["cores"]["eos"]["layers"]["interface"]["groups"]["egress"]["nodes"]["body"]["settings"]
    ["warmup"] = json!({});
  graph["cores"]["eos"]["layers"]["interface"]["groups"]["egress"]["nodes"]["body"]["resources"]
    ["torso"]["selection"] = json!("newer");
  assert!(parse(&graph, &registry).is_err());
}

#[test]
fn robot_snapshot_bridges_advertise_real_cross_owner_carriers() {
  let registry = NodeTypeRegistry::builtin();
  for (id, output, input, data_type, class) in [
    (
      "eos.interface.egress.status_snapshot@v0.2",
      "snapshot",
      "snapshot",
      "robot_snapshot@v0.1",
      "observation",
    ),
    (
      "eos.interface.egress.image_snapshot@v0.2",
      "frame",
      "image",
      "image_frame@v0.2",
      "image",
    ),
  ] {
    let definition = registry.get(id).unwrap();
    let value = serde_json::to_value(definition).unwrap();
    assert_eq!(
      value["bridge"],
      json!({"adapter":"unix_socket","inputs":[],"outputs":[output]})
    );
    assert_eq!(value["outputs"][0]["transport"], "unix_socket");
    assert_eq!(value["outputs"][0]["data_class"], class);
    assert_eq!(value["outputs"][0]["data_type"], data_type);
    assert!(registry
      .catalog_bridge_adapters()
      .iter()
      .any(|bridge| bridge["node_type"] == id && bridge["adapter"] == "unix_socket"));
    let routes = registry.catalog_port_routes();
    let admitted = |target: &str| {
      routes.iter().any(|route| {
        route["source_type"] == id
          && route["output"] == output
          && route["target_type"] == target
          && route["input"] == input
          && route["data_type"] == data_type
          && route["transport"] == "unix_socket"
      })
    };
    assert!(!admitted("ei.cognition.context.environment@v0.2"));
    assert!(admitted("ei.cognition.context.observations@v0.2"));
    assert_eq!(
      admitted("ei.bridge.command.execute@v0.2"),
      output == "snapshot"
    );
  }
  let routes = registry.catalog_port_routes();
  assert!(!routes.iter().any(|route| {
    route["source_type"] == "eos.dispatcher.parts.control_event@v0.2"
      && route["output"] == "receipt"
  }));
  let mut execute = routes
    .iter()
    .filter(|route| route["source_type"] == "ei.bridge.command.execute@v0.2");
  let command = execute.next().expect("Execute command ingress");
  assert_eq!(
    command["target_type"],
    "eos.interface.ingress.command_event@v0.2"
  );
  assert_eq!(command["output"], "command");
  assert_eq!(command["input"], "command");
  assert_eq!(command["data_type"], "robot_command@v0.2");
  assert_eq!(command["transport"], "unix_socket");
  assert!(execute.next().is_none());
  // Existing local image export remains a local data port, with no new owner-crossing claim.
  assert_eq!(
    serde_json::to_value(registry.get("eos.pool.vision.export@v0.2").unwrap()).unwrap()["outputs"]
      [0]["transport"],
    "in_process"
  );
}

#[test]
fn four_camera_graph_honors_adjustable_bounds_and_binary_export_budget() {
  let (mut registry, mut graph) = fixture();
  let mut definition = registry
    .get("eos.hardware.fixture.source@v0.2")
    .unwrap()
    .clone();
  definition.id = "eos.hardware.fixture.camera@v0.2".into();
  definition.kind = eos_profile::NodeKind::Camera;
  definition.lifecycle = eos_profile::Lifecycle::Adapter;
  definition.capabilities.push("jpeg".into());
  registry.register(definition).unwrap();
  let bytes = 4 * 1024 * 1024u64;
  graph["cores"]["eos"]["layers"]
    .as_object_mut()
    .unwrap()
    .remove("inference");
  let mut camera =
    graph["cores"]["eos"]["layers"]["hardware"]["groups"]["fixture"]["nodes"]["camera"].clone();
  camera["node_type"] = json!("eos.hardware.fixture.camera@v0.2");
  camera["frame_id"] = json!("camera");
  camera["adapter"] = json!({"type":"fixture"});
  camera["capabilities"] = json!(["jpeg"]);
  camera["health_timing"] = json!({"poll_interval_ms":1000,"stale_after_ms":3000});
  camera["observation"] = json!({"max_rate_hz":30,"max_payload_bytes":bytes});
  graph["cores"]["eos"]["layers"]["hardware"]["groups"]["fixture"]["nodes"]["camera"] =
    camera.clone();
  graph["cores"]["eos"]["pools"]["camera"]["max_sample_bytes"] = json!(bytes);
  graph["cores"]["eos"]["pools"]["camera"]["capacity_bytes"] = json!(bytes * 2);
  for id in ["right", "wrist", "free"] {
    camera["id"] = json!(id);
    graph["cores"]["eos"]["layers"]["hardware"]["groups"]["fixture"]["nodes"][id] = camera.clone();
    let mut pool = graph["cores"]["eos"]["pools"]["camera"].clone();
    pool["source_node"] = json!(format!("eos/hardware/fixture/{id}"));
    graph["cores"]["eos"]["pools"][id] = pool;
  }
  graph["cores"]["eos"]["layers"]["interface"] = json!({"groups":{"egress":{"nodes":{"agent":{"id":"agent","label":"Agent camera","node_type":"eos.interface.egress.image_snapshot@v0.2","resources":{"data":{"pool":"camera","access":"copy","max_copy_bytes":bytes*4,"max_borrowed_bytes":bytes}}}}}}});
  let profile = parse(&graph, &registry).unwrap();
  let limits = pool::output_limits(&profile, &registry).unwrap();
  assert_eq!(
    limits[&("eos/hardware/fixture/camera".into(), "frame".into())],
    bytes
  );
  assert_eq!(
    limits[&("eos/interface/egress/agent".into(), "frame".into())],
    bytes
  );
  let budget = pool::runtime_budget(&profile, &registry).unwrap();
  println!("four-camera required_bytes={}", budget.required_bytes);
  assert!(budget.required_bytes < 1024 * 1024 * 1024);
}
