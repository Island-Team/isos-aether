use aether_node_profile::{DataClass, NodeTypeRegistry, PortTransport, SettingType};

#[test]
fn status_pool_declares_exact_read_only_observation_contract() {
  let registry = NodeTypeRegistry::builtin();
  let node = registry.get("eos.hardware.status.pool@v0.2").unwrap();
  assert_eq!(
    (node.core.as_str(), node.layer.as_str(), node.group.as_str()),
    ("eos", "hardware", "status")
  );
  assert!(node.inputs.is_empty());
  assert_eq!(node.outputs.len(), 1);
  let observation = &node.outputs[0];
  assert_eq!(observation.name, "observation");
  assert_eq!(observation.data_type.id(), "arm_monitor_state@v0.2");
  assert_eq!(observation.transport, Some(PortTransport::InProcess));
  assert_eq!(observation.data_class, Some(DataClass::Observation));
  for name in ["source_node", "source_port"] {
    let setting = node
      .settings
      .iter()
      .find(|setting| setting.name == name)
      .unwrap();
    assert_eq!(setting.data_type, SettingType::String);
    assert!(setting.required);
  }
  let max_age = node
    .settings
    .iter()
    .find(|setting| setting.name == "max_age_ms")
    .unwrap();
  assert_eq!(max_age.data_type, SettingType::PositiveInteger);
  assert_eq!(
    (max_age.min.clone(), max_age.max.clone()),
    (Some(1.into()), Some(5000.into()))
  );
  assert_eq!(max_age.default, Some(toml::Value::Integer(50)));
}
