//! Admission of the explicit UI control → virtual camera route.
pub const CONTROL_TYPE: &str = "eos.hardware.camera.control@v0.2";

use crate::{
  DataClass, DeliveryMode, NodeKind, NodeTypeRegistry, Port, PortTransport, Profile, ProfileError,
};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
  pub control_source_path: String,
  pub ingress_path: String,
  pub source_path: String,
}
pub(crate) fn canonical(port: &Port) -> bool {
  port.name == "control"
    && port.data_type.id() == "camera_control@v0.1"
    && port.transport == Some(PortTransport::UnixSocket)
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
  let mut controlled_devices = std::collections::BTreeSet::new();
  for target in profile.all_nodes() {
    let Some(control) = target.inputs.get("control") else {
      continue;
    };
    let definition = registry
      .get(&target.node_type)
      .ok_or_else(|| ProfileError("camera_control_target_missing".into()))?;
    if definition.kind != NodeKind::Camera {
      continue;
    }
    if target.node_type != CONTROL_TYPE {
      return Err(ProfileError(
        "camera_control_requires_dedicated_node".into(),
      ));
    }
    let sources = control.values();
    if !definition.inputs.iter().any(canonical)
      || sources.len() != 1
      || sources[0].output != "control"
      || !valid_ui_source(&sources[0].node)
    {
      return Err(ProfileError("camera_control_route_invalid".into()));
    }
    if let (Some(pin), Some(service), Some(device)) = (
      &target.adapter.package,
      target
        .adapter
        .settings
        .get("service_instance")
        .and_then(toml::Value::as_str),
      target
        .adapter
        .settings
        .get("device_id")
        .and_then(toml::Value::as_str),
    ) {
      if !controlled_devices.insert((&pin.id, &pin.version, service, device)) {
        return Err(ProfileError("camera_control_device_duplicate".into()));
      }
    }
    routes.push(Binding {
      control_source_path: sources[0].node.clone(),
      ingress_path: target.path().into(),
      source_path: target.path().into(),
    });
  }
  Ok(routes)
}
pub(crate) fn valid_ui_source(path: &str) -> bool {
  let parts = path.split('/').collect::<Vec<_>>();
  matches!(parts.as_slice(), ["isos", "ui", "monitor", id] if !id.is_empty())
}

pub fn validate_payload(
  payload: &serde_json::Value,
) -> std::result::Result<serde_json::Value, String> {
  static VALIDATOR: std::sync::LazyLock<jsonschema::Validator> = std::sync::LazyLock::new(|| {
    let descriptor = eos_builtin_nodes::contracts::data_type("camera_control@v0.1")
      .expect("shared camera control payload");
    jsonschema::validator_for(&descriptor["schema"]).expect("valid camera control schema")
  });
  VALIDATOR
    .validate(payload)
    .map_err(|error| error.to_string())?;
  Ok(payload.clone())
}
