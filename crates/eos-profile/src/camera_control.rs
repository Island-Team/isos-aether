//! Admission of the explicit UI control → EOS ingress → virtual camera chain.
use crate::{
  DataClass, DeliveryMode, NodeKind, NodeTypeRegistry, Port, PortTransport, Profile, ProfileError,
};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
  pub control_source_path: String,
  pub ingress_path: String,
  pub source_path: String,
}
pub const TYPE_ID: &str = "eos.interface.ingress.camera_control@v0.2";
fn canonical(port: &Port, transport: PortTransport) -> bool {
  port.name == "control"
    && port.data_type.id() == "camera_control@v0.1"
    && port.transport == Some(transport)
    && port.delivery_mode == DeliveryMode::Event
    && port.data_class == Some(DataClass::Event)
    && port
      .contract
      .as_ref()
      .is_some_and(|c| c.owner == "isos" && c.id == "camera_control@v0.1" && c.version == "0.1")
}
pub fn bindings(
  profile: &Profile,
  registry: &NodeTypeRegistry,
) -> Result<Vec<Binding>, ProfileError> {
  let mut routes = Vec::new();
  for ingress in profile.all_nodes().filter(|n| n.node_type == TYPE_ID) {
    let (inputs, outputs) = profile.effective_ports(ingress, registry)?;
    if !inputs
      .iter()
      .any(|p| canonical(p, PortTransport::UnixSocket))
      || !outputs
        .iter()
        .any(|p| canonical(p, PortTransport::InProcess))
    {
      return Err(ProfileError(
        "camera_control_ingress_contract_invalid".into(),
      ));
    }
    let sources = ingress
      .inputs
      .get("control")
      .map(|s| s.values())
      .unwrap_or_default();
    if sources.len() != 1 || sources[0].output != "control" || !valid_ui_source(&sources[0].node) {
      return Err(ProfileError("camera_control_source_invalid".into()));
    }
    for target in profile.all_nodes() {
      let Some(control) = target.inputs.get("control") else {
        continue;
      };
      if !control.values().iter().any(|s| s.node == ingress.path()) {
        continue;
      }
      let definition = registry
        .get(&target.node_type)
        .ok_or_else(|| ProfileError("camera_control_target_missing".into()))?;
      if definition.kind != NodeKind::Camera
        || !definition
          .inputs
          .iter()
          .any(|p| canonical(p, PortTransport::InProcess))
        || control.values().len() != 1
        || control.values()[0].output != "control"
      {
        return Err(ProfileError("camera_control_target_invalid".into()));
      }
      routes.push(Binding {
        control_source_path: sources[0].node.clone(),
        ingress_path: ingress.path().into(),
        source_path: target.path().into(),
      });
    }
  }
  // A camera's software control input cannot bypass its owner ingress.
  for target in profile.all_nodes().filter(|n| {
    registry
      .get(&n.node_type)
      .is_some_and(|d| d.kind == NodeKind::Camera)
  }) {
    if target.inputs.contains_key("control")
      && !routes.iter().any(|r| r.source_path == target.path())
    {
      return Err(ProfileError("camera_control_ingress_required".into()));
    }
  }
  Ok(routes)
}
fn valid_ui_source(path: &str) -> bool {
  let parts = path.split('/').collect::<Vec<_>>();
  matches!(parts.as_slice(),["isos","ui","control",id] if !id.is_empty())
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;
  fn fixture() -> (Profile, NodeTypeRegistry) {
    let mut registry = NodeTypeRegistry::builtin();
    let mut camera = registry
      .get("eos.hardware.mock.camera@v0.2")
      .unwrap()
      .clone();
    camera.id = "eos.hardware.mock.virtual_camera@v0.2".into();
    camera.inputs = registry.get(TYPE_ID).unwrap().outputs.clone();
    camera.inputs[0].port_type = Some("sub".into());
    camera.inputs[0].required = false;
    registry.register(camera).unwrap();
    let mut profile:Profile=serde_json::from_value(json!({"version":"0.2.1","robot":{"id":"robot","name":"Robot"},"cores":{"eos":{"layers":{
      "interface":{"groups":{"ingress":{"nodes":{"camera_0":{"id":"camera_0","node_type":TYPE_ID,"label":"Control","description":"test","observation":null,"movement":null,"inputs":{"control":{"node":"isos/ui/control/camera_0","output":"control"}}}}}}},
      "hardware":{"groups":{"mock":{"nodes":{"camera":{"id":"camera","node_type":"eos.hardware.mock.virtual_camera@v0.2","label":"Camera","description":"test","observation":null,"movement":null,"inputs":{"control":{"node":"eos/interface/ingress/camera_0","output":"control"}}}}}}}
    }}}})).unwrap();
    for (layer, l) in &mut profile.cores.get_mut("eos").unwrap().layers {
      for (group, g) in &mut l.groups {
        for (id, n) in &mut g.nodes {
          n.path = format!("eos/{layer}/{group}/{id}");
          n.kind = registry.get(&n.node_type).unwrap().kind;
        }
      }
    }
    (profile, registry)
  }
  #[test]
  fn explicit_chain_resolves_exact_camera_and_source() {
    let (profile, registry) = fixture();
    assert_eq!(
      bindings(&profile, &registry).unwrap(),
      vec![Binding {
        control_source_path: "isos/ui/control/camera_0".into(),
        ingress_path: "eos/interface/ingress/camera_0".into(),
        source_path: "eos/hardware/mock/camera".into()
      }]
    );
    assert!(registry
      .catalog_port_routes()
      .iter()
      .any(|r| r["source_type"] == TYPE_ID
        && r["target_type"] == "eos.hardware.mock.virtual_camera@v0.2"));
  }
  #[test]
  fn foreign_sources_wrong_outputs_and_bypasses_reject() {
    let (profile, registry) = fixture();
    for (source, output) in [
      ("ei/bridge/output/foreign", "control"),
      ("isos/ui/monitor/camera_0", "control"),
      ("isos/ui/control/camera_0", "frame"),
    ] {
      let mut bad = profile.clone();
      let n = bad
        .cores
        .get_mut("eos")
        .unwrap()
        .layers
        .get_mut("interface")
        .unwrap()
        .groups
        .get_mut("ingress")
        .unwrap()
        .nodes
        .get_mut("camera_0")
        .unwrap();
      n.inputs.insert(
        "control".into(),
        serde_json::from_value(json!({"node":source,"output":output})).unwrap(),
      );
      assert!(bindings(&bad, &registry).is_err());
    }
    let mut bad = profile.clone();
    let n = bad
      .cores
      .get_mut("eos")
      .unwrap()
      .layers
      .get_mut("hardware")
      .unwrap()
      .groups
      .get_mut("mock")
      .unwrap()
      .nodes
      .get_mut("camera")
      .unwrap();
    n.inputs.insert(
      "control".into(),
      serde_json::from_value(json!({"node":"isos/ui/control/camera_0","output":"control"}))
        .unwrap(),
    );
    assert!(bindings(&bad, &registry).is_err());
  }
  #[test]
  fn read_only_camera_has_no_control_binding() {
    let (mut profile, registry) = fixture();
    profile
      .cores
      .get_mut("eos")
      .unwrap()
      .layers
      .remove("interface");
    profile
      .cores
      .get_mut("eos")
      .unwrap()
      .layers
      .get_mut("hardware")
      .unwrap()
      .groups
      .get_mut("mock")
      .unwrap()
      .nodes
      .get_mut("camera")
      .unwrap()
      .inputs
      .clear();
    assert!(bindings(&profile, &registry).unwrap().is_empty());
  }
}
