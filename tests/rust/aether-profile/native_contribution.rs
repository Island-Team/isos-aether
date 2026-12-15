use eos_profile::{NodeTypeRegistry, NodeTypeContribution, PackageRef};
use serde_json::json;
use sha2::{Digest, Sha256};

#[test]
fn source_selector_registers_verified_sidecars_without_relaxing_library_checks() {
  let directory = tempfile::tempdir().unwrap();
  let library = directory.path().join("adapter.so");
  std::fs::write(&library, b"source-adapter").unwrap();
  let digest = format!("{:x}", Sha256::digest(b"source-adapter"));
  let sidecar = json!({
    "package":{"id":"vendor/example","version":"source"},
    "libraries":[{"path":"adapter.so","sha256":digest}],
    "adapters":[{"family":"source-sim","library":"adapter.so","sha256":digest}],
    "adapter_families":[{"id":"source-sim","device_kinds":["camera"],
      "transport":"unix_socket","description":"Source camera adapter"}]
  });
  let path = directory.path().join("node-types.json");
  std::fs::write(&path, sidecar.to_string()).unwrap();
  let registry = NodeTypeRegistry::with_contribution_files(std::slice::from_ref(&path)).unwrap();
  assert_eq!(
    registry
      .package_for_adapter_family("source-sim")
      .unwrap()
      .version,
    "source"
  );
  assert!(registry
    .verified_adapter_library_for_family("source-sim")
    .is_ok());
  std::fs::write(&library, b"changed").unwrap();
  assert!(registry
    .verified_adapter_library_for_family("source-sim")
    .is_err());
  assert!(NodeTypeRegistry::with_contribution_files(&[path]).is_err());
  for version in ["latest", "source/../1", "source-other", "1.0"] {
    assert!(PackageRef {
      id: "vendor/example".into(),
      version: version.into()
    }
    .validate()
    .is_err());
  }
}

#[test]
fn sidecar_verifies_linux_library_bytes_and_rejects_change() {
  let directory = tempfile::tempdir().unwrap();
  std::fs::write(directory.path().join("node.so"), b"sample-native-bytes").unwrap();
  let digest = format!("{:x}", Sha256::digest(b"sample-native-bytes"));
  let mut node = serde_json::to_value(
    NodeTypeRegistry::builtin()
      .get("eos.skill.demo.joint_position@v0.2")
      .unwrap(),
  )
  .unwrap();
  node["id"] = json!("eos.skill.demo.custom_delta@v0.2");
  node["implementation"] = json!({"kind":"native_plugin","abi":"isos_node_v1","library":"node.so"});
  let sidecar = json!({"package":{"id":"vendor/example","version":"1.0.0"},
    "libraries":[{"path":"node.so","sha256":digest}],"node_types":[node]});
  let path = directory.path().join("node-types.json");
  std::fs::write(&path, sidecar.to_string()).unwrap();
  let registry = NodeTypeRegistry::with_contribution_files(std::slice::from_ref(&path)).unwrap();
  assert!(registry.get("eos.skill.demo.custom_delta@v0.2").is_some());
  assert!(registry
    .verified_native_library_for_type("eos.skill.demo.custom_delta@v0.2")
    .is_ok());
  std::fs::write(directory.path().join("node.so"), b"changed").unwrap();
  assert!(registry
    .verified_native_library_for_type("eos.skill.demo.custom_delta@v0.2")
    .is_err());
  assert!(NodeTypeRegistry::with_contribution_files(&[path]).is_err());
}

#[test]
fn contribution_rejects_other_library_suffix_and_missing_abi() {
  let mut node = serde_json::to_value(
    NodeTypeRegistry::builtin()
      .get("eos.skill.demo.joint_position@v0.2")
      .unwrap(),
  )
  .unwrap();
  node["id"] = json!("eos.skill.demo.custom_delta@v0.2");
  node["implementation"] = json!({"kind":"native_plugin","abi":"wrong","library":"node.dll"});
  let contribution: NodeTypeContribution = serde_json::from_value(json!({
    "package":{"id":"vendor/example","version":"1.0.0"},
    "libraries":[{"path":"node.dll","sha256":"a".repeat(64)}],"node_types":[node]
  }))
  .unwrap();
  assert!(NodeTypeRegistry::builtin()
    .register_contribution(contribution)
    .is_err());
}

#[test]
fn adapter_family_uses_only_its_verified_external_library() {
  let directory = tempfile::tempdir().unwrap();
  std::fs::write(directory.path().join("adapter.so"), b"adapter-bytes").unwrap();
  let digest = format!("{:x}", Sha256::digest(b"adapter-bytes"));
  let sidecar = json!({
    "package":{"id":"vendor/example","version":"1.0.0"},
    "libraries":[{"path":"adapter.so","sha256":digest}],
    "adapters":[{"family":"vendor-sim","library":"adapter.so","sha256":digest}],
    "adapter_families":[{"id":"vendor-sim","device_kinds":["camera"],
      "transport":"unix_socket","description":"Example camera adapter"}]
  });
  let path = directory.path().join("node-types.json");
  std::fs::write(&path, sidecar.to_string()).unwrap();
  let registry = NodeTypeRegistry::with_contribution_files(std::slice::from_ref(&path)).unwrap();
  assert!(registry
    .verified_adapter_library_for_family("vendor-sim")
    .is_ok());
  assert!(registry
    .catalog_adapter_families()
    .iter()
    .any(|family| family.descriptor.id == "vendor-sim" && family.loadable));
  std::fs::write(directory.path().join("adapter.so"), b"changed").unwrap();
  assert!(registry
    .verified_adapter_library_for_family("vendor-sim")
    .is_err());
  assert!(NodeTypeRegistry::with_contribution_files(&[path]).is_err());
}

#[test]
fn media_v3_admits_only_observation_software_image_nodes() {
  let registry = NodeTypeRegistry::builtin();
  let source = registry
    .all()
    .find(|node| {
      node.kind == eos_profile::NodeKind::Camera
        && !node.outputs.is_empty()
        && node
          .outputs
          .iter()
          .all(|port| port.data_type.id() == "image_frame@v0.2")
    })
    .unwrap();
  let mut node = serde_json::to_value(source).unwrap();
  node["id"] = json!("eos.hardware.mock.test_media@v0.2");
  node["implementation"] =
    json!({"kind":"native_plugin","abi":"isos_node_v3","library":"media.so"});
  node["inputs"] = json!([]);
  let register = |node| {
    let contribution = serde_json::from_value(json!({
      "package":{"id":"vendor/media","version":"1.0.0"},
      "libraries":[{"path":"media.so","sha256":"a".repeat(64)}],"node_types":[node]
    }))
    .unwrap();
    NodeTypeRegistry::builtin().register_contribution(contribution)
  };
  register(node.clone()).unwrap();
  let mut actuator = node.clone();
  actuator["kind"] = json!("manipulator");
  assert!(register(actuator)
    .unwrap_err()
    .to_string()
    .contains("v3 supports only"));
  let mut command = node.clone();
  command["outputs"][0]["data_type"] = json!("joint_position_command@v0.2");
  assert!(register(command)
    .unwrap_err()
    .to_string()
    .contains("v3 supports only"));
  node["safety_adapter_type"] = json!("vendor.safety");
  assert!(register(node)
    .unwrap_err()
    .to_string()
    .contains("v3 supports only"));
}

#[test]
fn package_ports_resolve_shared_datatypes_before_node_registration() {
  let directory = tempfile::tempdir().unwrap();
  let consumer = directory.path().join("consumer.json");
  let provider = directory.path().join("provider.json");
  let mut node = serde_json::to_value(
    NodeTypeRegistry::builtin()
      .get("eos.skill.demo.joint_position@v0.2")
      .unwrap(),
  )
  .unwrap();
  let datatype = "vendor.shared.sample@v0.2";
  node["id"] = json!("eos.skill.demo.shared_sample@v0.2");
  node["implementation"] = json!({"kind":"native_plugin","abi":"isos_node_v1","library":"node.so"});
  node["inputs"].as_array_mut().unwrap().push(json!({
    "name":"sample","required":false,"description":"Shared sample","data_type":datatype,
    "transport":"in_process","delivery_mode":"event","data_class":"state",
    "contract":{"owner":"eos","id":datatype,"version":"0.2"}
  }));
  let library = b"sample-native-bytes";
  std::fs::write(directory.path().join("node.so"), library).unwrap();
  let digest = format!("{:x}", Sha256::digest(library));
  std::fs::write(
    &consumer,
    json!({
      "package":{"id":"vendor/consumer","version":"1.0.0"},
      "libraries":[{"path":"node.so","sha256":digest}],"node_types":[node]
    })
    .to_string(),
  )
  .unwrap();
  std::fs::write(
    &provider,
    json!({
      "package":{"id":"vendor/provider","version":"1.0.0"},
      "data_types":[{"id":datatype,"version":"0.2","purpose":"Shared sample",
        "media_type":"application/json","codec":"json_v1","max_payload_bytes":1024,
        "schema":{"type":"object"}}]
    })
    .to_string(),
  )
  .unwrap();

  assert!(NodeTypeRegistry::with_contribution_files(std::slice::from_ref(&consumer)).is_err());
  let both =
    NodeTypeRegistry::with_contribution_files(&[consumer.clone(), provider.clone()]).unwrap();
  assert!(both.get("eos.skill.demo.shared_sample@v0.2").is_some());
  let catalog = NodeTypeRegistry::with_datatype_providers(&[consumer], &[provider]).unwrap();
  assert!(catalog.get("eos.skill.demo.shared_sample@v0.2").is_some());
}
