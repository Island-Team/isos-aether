use aether_node_profile::{NodeTypeContribution, NodeTypeRegistry, Profile};
use serde_json::{json, Value};
fn node(id: &str, node_type: &str, input: Option<(&str, &str, &str)>) -> Value {
  let mut value = json!({"id":id,"node_type":node_type,"label":id,"description":"Demo node","observation":null,"movement":null});
  if let Some((port, source, output)) = input {
    value["inputs"][port] = json!({"node":source,"output":output});
  }
  if id == "arm" {
    value["frame_id"] = json!("mock_arm");
    value["joint_names"] =
      json!(["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]);
    value["adapter"] = json!({"type":"mock-arm","settings":{}});
    value["capabilities"] = json!(["joint_positions"]);
    value["health_timing"] = json!({"poll_interval_ms":100,"stale_after_ms":500});
    value["observation"] = json!({"max_rate_hz":10,"max_payload_bytes":1024});
    value["movement"] =
      json!({"modes":["joint_positions"],"limits":{"max_joint_position_rad":314.0 / 100.0}});
  }
  value
}
fn graph() -> Value {
  json!({"version":"0.2.1","robot":{"id":"robot","name":"Robot"},"cores":{"eos":{"layers":{
    "interface":{"groups":{"ingress":{"nodes":{"trigger":node("trigger","eos.interface.ingress.trigger@v0.2",Some(("activation","ei/bridge/output/forwarder","activation")))}}}},
    "skill":{"groups":{"demo":{"nodes":{"joint_position":node("joint_position","eos.skill.demo.joint_position@v0.2",Some(("activation","eos/interface/ingress/trigger","activation")))}}}},
    "dispatcher":{"groups":{"parts":{"nodes":{"control":{
      "id":"control","node_type":"eos.dispatcher.parts.control@v0.2","label":"Control",
      "settings":{"parts":[{"port":"arm","hardware_node":"eos/hardware/mock/arm","hardware_input":"command"}]},
      "inputs":{"arm":{"node":"eos/skill/demo/joint_position","output":"command"}}
    }}}}},
    "hardware":{"groups":{
      "mock":{"nodes":{
        "arm":node("arm","eos.hardware.mock.arm@v0.2",Some(("command","eos/dispatcher/parts/control","arm"))),
        "arm_observer":node("arm_observer","eos.hardware.mock.arm_observer@v0.2",None)
      }},
      "status":{"nodes":{"arm":{
        "id":"arm","node_type":"eos.hardware.status.pool@v0.2","label":"Arm status pool",
        "settings":{"source_node":"eos/hardware/mock/arm_observer","source_port":"observation","max_age_ms":100}
      }}}
    }}
  }}}})
}

fn status_pool_graph() -> Value {
  graph()
}

#[test]
fn demo_status_pool_replaces_return_chain() {
  let registry = NodeTypeRegistry::builtin();
  let mut value = status_pool_graph();
  let profile = Profile::from_json_with_registry(&value.to_string(), &registry).unwrap();
  profile.validate_demo_chain().unwrap();
  assert!(profile.demo_activation_chain_complete());
  value["cores"]["eos"]["layers"]["hardware"]["groups"]["status"]["nodes"]["arm"]["settings"]
    ["source_node"] = json!("eos/hardware/mock/arm");
  let profile = Profile::from_json_with_registry(&value.to_string(), &registry).unwrap();
  assert!(profile.validate_demo_chain().is_err());
}
#[test]
fn parts_dispatcher_derives_exact_hardware_port() {
  let mut value = graph();
  value["cores"]["eos"]["layers"]["dispatcher"]["groups"]["parts"] = json!({"nodes":{
    "control":{"id":"control","node_type":"eos.dispatcher.parts.control@v0.2",
      "label":"Control","observation":null,"movement":null,
      "settings":{"parts":[{"port":"left_arm","hardware_node":"eos/hardware/mock/arm","hardware_input":"command"}]}}
  }});
  value["cores"]["eos"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["arm"]["inputs"]
    ["command"] = json!({"node":"eos/dispatcher/parts/control","output":"left_arm"});
  let registry = NodeTypeRegistry::builtin();
  let profile = Profile::from_json_with_registry(&value.to_string(), &registry).unwrap();
  let dispatcher = profile.node("eos/dispatcher/parts/control").unwrap();
  let (inputs, outputs) = profile.effective_ports(dispatcher, &registry).unwrap();
  let hardware_type = registry.get("eos.hardware.mock.arm@v0.2").unwrap();
  assert!(inputs.iter().any(|port| port.name == "left_arm"));
  let output = outputs.iter().find(|port| port.name == "left_arm").unwrap();
  assert_eq!(output.data_type, hardware_type.inputs[0].data_type);
  assert_eq!(
    output.contract.as_ref().unwrap().id,
    hardware_type.inputs[0].contract.as_ref().unwrap().id
  );
  value["cores"]["eos"]["layers"]["dispatcher"]["groups"]["parts"]["nodes"]["control"]
    ["settings"]["parts"][0]["port"] = json!("wrong");
  assert!(Profile::from_json_with_registry(&value.to_string(), &registry).is_err());
}
#[test]
fn demo_projection_has_six_typed_nodes_and_three_local_edges() {
  let registry = NodeTypeRegistry::builtin();
  let profile = Profile::from_json_with_registry(&graph().to_string(), &registry).unwrap();
  assert_eq!(profile.all_nodes().count(), 6);
  assert_eq!(profile.hardware_nodes().count(), 0); // EOS projection owns its own hardware layer.
  assert_eq!(profile.eos_edge_contract(&registry).unwrap().len(), 3);
}
#[test]
fn node_description_may_be_empty_or_omitted() {
  let registry = NodeTypeRegistry::builtin();
  let mut value = graph();
  let nodes = &mut value["cores"]["eos"]["layers"]["hardware"]["groups"]["mock"]["nodes"];
  nodes["arm"]["description"] = json!("");
  nodes["arm_observer"]
    .as_object_mut()
    .unwrap()
    .remove("description");
  let profile = Profile::from_json_with_registry(&value.to_string(), &registry).unwrap();
  assert_eq!(
    profile.node("eos/hardware/mock/arm").unwrap().description,
    ""
  );
  assert_eq!(
    profile
      .node("eos/hardware/mock/arm_observer")
      .unwrap()
      .description,
    ""
  );
}
#[test]
fn observer_rejects_command_chain_input() {
  let mut value = graph();
  value["cores"]["eos"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["arm_observer"]
    ["inputs"]["observation"] = json!({"node":"eos/hardware/mock/arm","output":"observation"});
  assert!(Profile::from_json(&value.to_string()).is_err());
}
#[test]
fn stale_types_and_wrong_placement_are_rejected() {
  let mut value = graph();
  value["cores"]["eos"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["arm"]["node_type"] =
    json!("eos.hardware.mock.health@v0.2");
  assert!(Profile::from_json(&value.to_string()).is_err());
  let ids = aether_node_profile::builtin_reader_node_types();
  assert_eq!(
    ids,
    vec![
      "eos.dataset.export.manifest@v0.2",
      "eos.dispatcher.parts.control@v0.2",
      "eos.dispatcher.parts.control_event@v0.2",
      "eos.dispatcher.parts.part@v0.2",
      "eos.evidence.episode.recorder@v0.2",
      "eos.hardware.mock.arm@v0.2",
      "eos.hardware.mock.arm_observer@v0.2",
      "eos.hardware.mock.camera@v0.2",
      "eos.hardware.status.pool@v0.2",
      "eos.inference.audio.asr@v0.2",
      "eos.inference.audio.tts@v0.2",
      "eos.inference.audio.vad@v0.2",
      "eos.inference.language.vlm@v0.2",
      "eos.inference.vision.faces@v0.2",
      "eos.inference.vision.humans@v0.2",
      "eos.inference.vision.objects@v0.2",
      "eos.inference.vision.pose@v0.2",
      "eos.interface.egress.camera_flow@v0.2",
      "eos.interface.egress.image_snapshot@v0.2",
      "eos.interface.egress.status_snapshot@v0.2",
      "eos.interface.ingress.camera_control@v0.2",
      "eos.interface.ingress.command@v0.2",
      "eos.interface.ingress.command_event@v0.2",
      "eos.interface.ingress.trigger@v0.2",
      "eos.perception.physical.features@v0.2",
      "eos.pool.ingest.writer@v0.2",
      "eos.pool.point_cloud.export@v0.2",
      "eos.pool.status.export@v0.2",
      "eos.pool.status.joint_export@v0.2",
      "eos.pool.vision.export@v0.2",
      "eos.safety.device.estop@v0.2",
      "eos.safety.device.guard@v0.2",
      "eos.skill.demo.joint_position@v0.2"
    ]
  );
}

#[test]
fn mock_arm_sampling_settings_are_bounded_and_coherent() {
  let mut value = graph();
  let set = |value: &mut Value, settings: Value| {
    value["cores"]["eos"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["arm"]["settings"] =
      settings;
  };
  set(
    &mut value,
    json!({"sample_interval_ms":20,"freshness_timeout_ms":80}),
  );
  let profile = Profile::from_json(&value.to_string()).unwrap();
  assert!(profile.validate_demo_chain().is_ok());
  assert!(profile.demo_activation_chain_complete());
  set(
    &mut value,
    json!({"sample_interval_ms":0,"freshness_timeout_ms":80}),
  );
  assert!(Profile::from_json(&value.to_string()).is_err());
  set(
    &mut value,
    json!({"sample_interval_ms":1001,"freshness_timeout_ms":5000}),
  );
  assert!(Profile::from_json(&value.to_string()).is_err());
  set(
    &mut value,
    json!({"sample_interval_ms":20,"freshness_timeout_ms":30}),
  );
  assert!(Profile::from_json(&value.to_string())
    .unwrap()
    .validate_demo_chain()
    .is_err());
}

#[test]
fn mock_arm_rejects_position_limit_that_runtime_cannot_honor() {
  let mut value = graph();
  value["cores"]["eos"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["arm"]["movement"]
    ["limits"]["max_joint_position_rad"] = json!(3.15);
  let profile = Profile::from_json(&value.to_string()).unwrap();
  let error = profile.validate_demo_chain().unwrap_err();
  assert!(error.to_string().contains("exceeds 3.14 rad safety bound"));
}

#[test]
fn mock_arm_rejects_speed_limit_that_runtime_cannot_honor() {
  let mut value = graph();
  value["cores"]["eos"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["arm"]["movement"]
    ["limits"]["max_joint_speed_rad_s"] = json!(1.0);
  let error = Profile::from_json(&value.to_string()).unwrap_err();
  assert!(error
    .to_string()
    .contains("mock arm cannot enforce max_joint_speed_rad_s"));
}

#[test]
fn disconnected_demo_activation_is_valid_but_cannot_activate() {
  let mut value = graph();
  value["cores"]["eos"]["layers"]["skill"]["groups"]["demo"]["nodes"]["joint_position"]["inputs"] =
    json!({});
  let profile = Profile::from_json(&value.to_string()).unwrap();
  profile.validate_demo_chain().unwrap();
  assert!(!profile.demo_activation_chain_complete());
}

#[test]
fn disconnected_hardware_rejects_missing_dispatcher_route() {
  let mut value = graph();
  for layer in value["cores"]["eos"]["layers"]
    .as_object_mut()
    .unwrap()
    .values_mut()
  {
    for group in layer["groups"].as_object_mut().unwrap().values_mut() {
      for node in group["nodes"].as_object_mut().unwrap().values_mut() {
        if node.get("inputs").is_some() {
          node["inputs"] = json!({});
        }
      }
    }
  }
  assert!(Profile::from_json(&value.to_string()).is_err());
}

#[test]
fn non_mock_hardware_requires_package_registration() {
  let value = json!({
    "version":"0.2.1","robot":{"id":"robot","name":"Robot"},
    "cores":{"eos":{"layers":{"hardware":{"groups":{"camera":{"nodes":{
      "front":{
        "id":"front","node_type":"eos.hardware.camera.device@v0.2",
        "label":"Front camera","description":"Front image source",
        "frame_id":"front_optical","adapter":{"type":"unknown"},
        "capabilities":["rgb8"],
        "health_timing":{"poll_interval_ms":100,"stale_after_ms":500},
        "observation":{"max_rate_hz":30,"max_payload_bytes":12000000},
        "movement":null
      }
    }}}}}}}
  });
  let error =
    Profile::from_json_with_registry(&value.to_string(), &NodeTypeRegistry::builtin()).unwrap_err();
  assert!(error.to_string().contains("unknown node type"));
}

#[test]
fn package_adapter_family_requires_its_exact_pin() {
  let mut registry = NodeTypeRegistry::builtin();
  let contribution: NodeTypeContribution = serde_json::from_value(json!({
    "package":{"id":"vendor/driver","version":"1.0.0"},
    "libraries":[{"path":"lib/driver.so","sha256":"a".repeat(64)}],
    "node_types":[{
      "id":"eos.hardware.camera.device@v0.2","core":"eos","layer":"hardware",
      "group":"camera","kind":"camera","lifecycle":"adapter",
      "description":"Vendor camera","capabilities":["rgb8"],"settings":[],"inputs":[],
      "outputs":[{"name":"frame","data_type":"image_frame@v0.2","required":false,
        "description":"Camera frame","frequency_hz":30.0,"transport":"in_process","delivery_mode":"event",
        "data_class":"image","contract":{"owner":"eos","id":"image-local","version":"1"}}],
      "implementation":{"kind":"native_plugin","abi":"isos_node_v2","library":"lib/driver.so"}
    }],
    "adapter_families":[{
      "id":"vendor-socket","device_kinds":["camera"],
      "transport":"unix_socket","description":"Vendor camera adapter",
      "supported_primitives":[]
    }]
  }))
  .unwrap();
  registry.register_contribution(contribution).unwrap();
  assert_eq!(
    registry
      .get("eos.hardware.camera.device@v0.2")
      .unwrap()
      .outputs[0]
      .frequency_hz,
    Some(30.0)
  );
  assert_eq!(
    registry
      .get("eos.interface.egress.camera_flow@v0.2")
      .unwrap()
      .outputs[0]
      .frequency_hz,
    None
  );
  let graph = json!({
    "version":"0.2.1","robot":{"id":"robot","name":"Robot"},
    "cores":{"eos":{"layers":{"hardware":{"groups":{"camera":{"nodes":{
      "front":{
        "id":"front","node_type":"eos.hardware.camera.device@v0.2",
        "package":{"id":"vendor/driver","version":"1.0.0"},
        "label":"Front camera","description":"Front image source",
        "frame_id":"front_optical","capabilities":["rgb8"],
        "adapter":{"type":"vendor-socket","package":{"id":"other/driver","version":"1.0.0"}},
        "health_timing":{"poll_interval_ms":100,"stale_after_ms":500},
        "observation":{"max_rate_hz":30,"max_payload_bytes":12000000},
        "movement":null
      }
    }}}}}}}
  });
  let mut valid = graph.clone();
  valid["cores"]["eos"]["layers"]["hardware"]["groups"]["camera"]["nodes"]["front"]["adapter"]
    ["package"] = json!({"id":"vendor/driver","version":"1.0.0"});
  valid["cores"]["eos"]["layers"]["interface"]["groups"]["egress"]["nodes"]["vision"] = json!({"id":"vision","node_type":"eos.interface.egress.camera_flow@v0.2",
      "label":"Vision","description":"Camera transfer","observation":null,"movement":null,
      "inputs":{"frame":{"sources":{"node":"eos/hardware/camera/front","output":"frame"},
        "desired_rate_hz":{"max":24.0}}}});
  let profile = Profile::from_json_with_registry(&valid.to_string(), &registry).unwrap();
  assert_eq!(
    registry
      .get("eos.interface.egress.camera_flow@v0.2")
      .unwrap()
      .inputs[0]
      .data_class,
    Some(aether_node_profile::DataClass::Image)
  );
  assert!(registry.catalog_port_routes().iter().any(|route| {
    route["source_type"] == "eos.hardware.camera.device@v0.2"
      && route["target_type"] == "eos.interface.egress.camera_flow@v0.2"
  }));
  let route = profile.eos_edge_contract(&registry).unwrap();
  assert_eq!(route.len(), 1);
  assert_eq!(route[0].class, aether_node_profile::EosEdgeClass::EosLocal);
  assert_eq!(route[0].frequency_hz, Some(24.0));
  valid["cores"]["eos"]["layers"]["interface"]["groups"]["egress"]["nodes"]["vision"]["inputs"]
    ["frame"]["sources"]["frequency_hz"] = json!(10.0);
  assert!(Profile::from_json_with_registry(&valid.to_string(), &registry).is_err());
  let error = Profile::from_json_with_registry(&graph.to_string(), &registry).unwrap_err();
  assert!(error
    .to_string()
    .contains("adapter family provenance or kind mismatch"));
}

#[test]
fn package_can_register_its_own_layer_and_group() {
  let mut registry = NodeTypeRegistry::builtin();
  let contribution: NodeTypeContribution = serde_json::from_value(json!({
    "package":{"id":"vendor/skills","version":"1.0.0"},
    "libraries":[{"path":"lib/filter.so","sha256":"b".repeat(64)}],
    "node_types":[{
      "id":"eos.perception.vendor.filter@v0.2","core":"eos",
      "layer":"perception","group":"vendor","kind":"software",
      "lifecycle":"internal","description":"Vendor filter",
      "capabilities":[],"settings":[],"inputs":[],"outputs":[],
      "implementation":{"kind":"native_plugin","abi":"isos_node_v2",
        "library":"lib/filter.so"}
    }]
  }))
  .unwrap();
  registry.register_contribution(contribution).unwrap();
  let graph = json!({
    "version":"0.2.1","robot":{"id":"robot","name":"Robot"},
    "cores":{"eos":{"layers":{"perception":{"groups":{"vendor":{"nodes":{
      "filter":{"id":"filter","node_type":"eos.perception.vendor.filter@v0.2",
        "package":{"id":"vendor/skills","version":"1.0.0"},
        "label":"Filter","description":"Vendor filter"}
    }}}}}}}
  });
  assert!(Profile::from_json_with_registry(&graph.to_string(), &registry).is_ok());
  let mut unpinned = graph;
  unpinned["cores"]["eos"]["layers"]["perception"]["groups"]["vendor"]["nodes"]["filter"]
    .as_object_mut()
    .unwrap()
    .remove("package");
  assert!(Profile::from_json_with_registry(&unpinned.to_string(), &registry).is_err());
}

#[test]
fn hardware_command_cannot_bypass_dispatcher() {
  let mut value = graph();
  value["cores"]["eos"]["layers"]
    .as_object_mut()
    .unwrap()
    .remove("dispatcher");
  value["cores"]["eos"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["arm"]["inputs"]
    ["command"] = json!({"node":"eos/skill/demo/joint_position","output":"command"});
  let error = Profile::from_json(&value.to_string()).unwrap_err();
  assert!(error
    .to_string()
    .contains("hardware commands require their bound EOS Dispatcher part"));
}

#[test]
fn dispatcher_accepts_interface_and_skill_commands_but_rejects_other_layers() {
  for layer in ["interface", "skill", "perception"] {
    let mut registry = NodeTypeRegistry::builtin();
    let mut source = registry
      .get("eos.skill.demo.joint_position@v0.2")
      .unwrap()
      .clone();
    source.id = format!("eos.{layer}.test.command@v0.2");
    source.layer = layer.into();
    source.group = "test".into();
    source.inputs.clear();
    registry.register(source.clone()).unwrap();
    let mut value = graph();
    let path = format!("eos/{layer}/test/command");
    value["cores"]["eos"]["layers"][layer]["groups"]["test"]["nodes"]["command"] =
      node("command", &source.id, None);
    value["cores"]["eos"]["layers"]["dispatcher"]["groups"]["parts"]["nodes"]["control"]
      ["inputs"]["arm"] = json!({"node":path,"output":"command"});
    let result = Profile::from_json_with_registry(&value.to_string(), &registry);
    if layer == "perception" {
      assert!(result
        .unwrap_err()
        .to_string()
        .contains("Dispatcher commands require an EOS interface or skill source"));
    } else {
      result.unwrap();
    }
  }
}

#[test]
fn dispatcher_output_cannot_release_to_an_unassigned_hardware_part() {
  let mut value = graph();
  let mut extra =
    value["cores"]["eos"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["arm"].clone();
  extra["id"] = json!("extra");
  value["cores"]["eos"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["extra"] = extra;
  let error = Profile::from_json(&value.to_string()).unwrap_err();
  assert!(error
    .to_string()
    .contains("hardware commands require their bound EOS Dispatcher part"));
}

#[test]
fn dispatcher_command_bridge_cannot_skip_the_local_interface() {
  let mut registry = NodeTypeRegistry::builtin();
  let mut definition =
    serde_json::to_value(registry.get("eos.skill.demo.joint_position@v0.2").unwrap()).unwrap();
  definition["id"] = json!("eos.dispatcher.test.command@v0.2");
  definition["layer"] = json!("dispatcher");
  definition["group"] = json!("test");
  definition["inputs"] = definition["outputs"].clone();
  definition["inputs"][0]["transport"] = json!("unix_socket");
  definition["outputs"] = json!([]);
  definition["capabilities"] = json!(["bridge"]);
  definition["bridge"] = json!({"adapter":"unix_socket","inputs":["command"],"outputs":[]});
  registry
    .register(serde_json::from_value(definition).unwrap())
    .unwrap();
  let mut value = graph();
  value["cores"]["eos"]["layers"]["dispatcher"]["groups"]["test"]["nodes"]["command"] = node(
    "command",
    "eos.dispatcher.test.command@v0.2",
    Some(("command", "ei/governance/safety/gate", "command")),
  );
  let error = Profile::from_json_with_registry(&value.to_string(), &registry).unwrap_err();
  assert!(error
    .to_string()
    .contains("hardware and Dispatcher commands require a local EOS source"));
}

#[test]
fn standard_joint_position_contract_does_not_require_a_speed_claim() {
  for standard in [false, true] {
    let mut registry = NodeTypeRegistry::builtin();
    let mut definition =
      serde_json::to_value(registry.get("eos.hardware.mock.arm@v0.2").unwrap()).unwrap();
    definition["id"] = json!("eos.hardware.mock.standard_arm@v0.2");
    definition["inputs"][0]["contract"] =
      json!({"owner":"eos","id":"joint_position_command@v0.2","version":"1.0"});
    if standard {
      definition["inputs"][0]["contract"] =
        json!({"owner":"isos","id":"joint_position_command@v0.2","version":"1.0"});
    }
    registry
      .register(serde_json::from_value(definition).unwrap())
      .unwrap();
    let mut value = graph();
    value["cores"]["eos"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["arm"]["node_type"] =
      json!("eos.hardware.mock.standard_arm@v0.2");
    let result = Profile::from_json_with_registry(&value.to_string(), &registry);
    if standard {
      result.unwrap();
      value["cores"]["eos"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["arm"]["movement"]
        ["limits"]["max_joint_speed_rad_s"] = json!(-1.0);
      assert!(
        Profile::from_json_with_registry(&value.to_string(), &registry)
          .unwrap_err()
          .to_string()
          .contains("invalid movement limit")
      );
    } else {
      assert!(result
        .unwrap_err()
        .to_string()
        .contains("missing limits for joint_positions"));
    }
  }
}

#[test]
fn extension_defaults_and_constraints_are_admitted_at_profile_boundary() {
  let mut registry = NodeTypeRegistry::builtin();
  let mut contribution = json!({
    "package":{"id":"vendor/skills","version":"1.0.0"},
    "libraries":[{"path":"lib/filter.so","sha256":"b".repeat(64)}],
    "node_types":[{
      "id":"eos.perception.vendor.filter@v0.2","core":"eos",
      "layer":"perception","group":"vendor","kind":"software",
      "lifecycle":"internal","description":"Vendor filter","capabilities":[],
      "settings":[{"name":"text","data_type":"string","required":true,"description":"Prompt","default":"你好"}],
      "extensions":[{"id":"isos.node.string_constraints","version":"1","kind":"validation","required":true,"config":{"settings":{"text":{"min_length":2,"max_length":2}}}}],
      "inputs":[],"outputs":[],"implementation":{"kind":"native_plugin","abi":"isos_node_v1","library":"lib/filter.so"}
    }]
  });
  registry
    .register_contribution(serde_json::from_value(contribution.clone()).unwrap())
    .unwrap();
  let mut graph = json!({"version":"0.2.1","robot":{"id":"robot","name":"Robot"},"cores":{"eos":{"layers":{"perception":{"groups":{"vendor":{"nodes":{"filter":{"id":"filter","node_type":"eos.perception.vendor.filter@v0.2","package":{"id":"vendor/skills","version":"1.0.0"},"label":"Filter"}}}}}}}}});
  let profile = Profile::from_json_with_registry(&graph.to_string(), &registry).unwrap();
  assert_eq!(
    profile.cores["eos"].layers["perception"].groups["vendor"].nodes["filter"].settings["text"]
      .as_str(),
    Some("你好")
  );
  graph["cores"]["eos"]["layers"]["perception"]["groups"]["vendor"]["nodes"]["filter"]
    ["settings"] = json!({"text":"bad"});
  assert!(Profile::from_json_with_registry(&graph.to_string(), &registry).is_err());
  contribution["node_types"][0]["settings"][0]["default"] = json!("bad");
  assert!(NodeTypeRegistry::builtin()
    .register_contribution(serde_json::from_value(contribution).unwrap())
    .is_err());
}

#[test]
fn independent_part_has_typed_delta_ingress_and_exact_hardware_output() {
  let mut value = graph();
  let layers = &mut value["cores"]["eos"]["layers"];
  let dispatcher = &mut layers["dispatcher"]["groups"]["parts"]["nodes"]["control"];
  dispatcher["node_type"] = json!("eos.dispatcher.parts.part@v0.2");
  dispatcher.as_object_mut().unwrap().remove("inputs");
  dispatcher["settings"] = json!({"hardware_node":"eos/hardware/mock/arm","hardware_input":"command","input_mode":"delta","directions":{"joint_1":-1.0}});
  layers["hardware"]["groups"]["mock"]["nodes"]["arm"]["inputs"]["command"]["output"] =
    json!("command");
  let registry = NodeTypeRegistry::builtin();
  let profile = Profile::from_json_with_registry(&value.to_string(), &registry).unwrap();
  let part = profile.node("eos/dispatcher/parts/control").unwrap();
  let (inputs, outputs) = profile.effective_ports(part, &registry).unwrap();
  assert_eq!(inputs[0].name, "command");
  assert_eq!(inputs[0].data_type.id(), "joint_delta_command@v0.2");
  assert_eq!(inputs[0].contract.as_ref().unwrap().owner, "isos");
  assert_eq!(inputs[0].contract.as_ref().unwrap().version, "1.0");
  assert_eq!(outputs[0].data_type.id(), "joint_position_command@v0.2");
  profile.validate_demo_chain().unwrap();
  assert!(!profile.demo_activation_chain_complete());
  for directions in [
    json!({"joint_1":0}),
    json!({"joint_1":"-1"}),
    json!({"missing_joint":-1}),
  ] {
    let mut invalid = value.clone();
    invalid["cores"]["eos"]["layers"]["dispatcher"]["groups"]["parts"]["nodes"]["control"]
      ["settings"]["directions"] = directions;
    assert!(Profile::from_json_with_registry(&invalid.to_string(), &registry).is_err());
  }
}

#[test]
fn camera_transfer_has_one_canonical_type_and_carrier() {
  let registry = NodeTypeRegistry::builtin();
  let transfer = registry
    .get("eos.interface.egress.camera_flow@v0.2")
    .unwrap();
  assert_eq!(transfer.outputs[0].name, "frame");
  assert_eq!(
    serde_json::to_value(&transfer.outputs[0].data_type).unwrap(),
    json!("image_frame@v0.2")
  );
  assert_eq!(
    transfer.outputs[0].contract.as_ref().unwrap().id,
    "camera-flow-to-isos"
  );
  assert_eq!(
    serde_json::to_value(transfer.outputs[0].transport).unwrap(),
    json!("unix_socket")
  );
  assert!(registry
    .get("eos.interface.egress.vision_flow@v0.2")
    .is_none());
}
