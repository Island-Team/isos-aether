use isos_node::{Host, bridge_adapters, compiled_nodes, declarations, hosts};
use isos_node_sdk::{Payload, Result};
use serde_json::{Value, json};

#[test]
fn compiled_builtin_catalog_preserves_existing_public_declarations() -> Result<()> {
  assert_eq!(
    declarations()?
      .into_iter()
      .filter(|node| node["id"] != "isos.ui.text.input@v0.2"
        && node["id"] != "isos.ui.model.monitor@v0.2"
        && node["id"] != "isos.ui.control.camera@v0.2")
      .collect::<Vec<_>>(),
    vec![
      serde_json::from_str::<Value>(include_str!("fixtures/button.json"))?,
      serde_json::from_str::<Value>(include_str!("fixtures/camera.json"))?,
    ]
  );
  assert_eq!(
    hosts(),
    vec![
      ("isos.ui.button.trigger@v0.2", Host::Button),
      ("isos.ui.control.camera@v0.2", Host::CameraControl),
      ("isos.ui.model.monitor@v0.2", Host::Model),
      ("isos.ui.monitor.camera@v0.2", Host::Camera),
      ("isos.ui.text.input@v0.2", Host::Text)
    ]
  );
  assert_eq!(bridge_adapters()?.len(), 5);
  Ok(())
}

#[test]
fn activation_builder_uses_the_canonical_payload() {
  use isos_node::ui::button::trigger::{Activation, activation};
  assert_eq!(
    serde_json::to_value(activation("click-1").unwrap()).unwrap(),
    json!({"event_id":"click-1","kind":"activate"})
  );
  for invalid in ["", "bad/id", "a b"] {
    assert!(activation(invalid).is_err());
  }
  assert!(activation(&"a".repeat(65)).is_err());
  assert!(Activation::datatype().canonical);
}

#[test]
fn route_claim_requires_exact_compiled_port_and_protocol() -> Result<()> {
  let mut route = json!({"source_type":"isos.ui.button.trigger@v0.2","output":"activation",
    "target_type":"ei.bridge.input.trigger@v0.2","input":"activation",
    "transport":"unix_socket","delivery_mode":"event","data_type":"button_activation@v0.2",
    "contract":{"owner":"isos","id":"button-activation","version":"1"}});
  assert!(isos_node::accepts_route(&route)?);
  route["contract"]["version"] = json!("2");
  assert!(!isos_node::accepts_route(&route)?);
  route["source_type"] = json!("isos.ui.custom.source@v0.2");
  assert!(!isos_node::accepts_route(&route)?);
  for route in isos_node::routes() {
    assert!(isos_node::accepts_route(&route)?);
  }
  assert_eq!(compiled_nodes()?.len(), 5);
  Ok(())
}

#[test]
fn compiled_camera_host_rejects_bad_frames_and_fences_after_stop() -> Result<()> {
  use isos_node_sdk::{Router, Runtime};
  let definition = isos_node::ui::monitor::camera::compiled()?;
  let router = Router::new(1);
  let runtime = Runtime::new(&definition, router, "monitor")?;
  let mut host = definition.instantiate(json!({}), runtime)?;
  host.start()?;
  assert!(host.input("frame", json!({"bad":"frame"})).is_err());
  host.input(
    "frame",
    json!({
      "sample":{"clock":"monotonic","source_time_ns":1,"sequence":0,"frame_id":"front"},
      "width_px":1,"height_px":1,"encoding":"jpeg","data":"AA=="
    }),
  )?;
  host.stop()?;
  assert!(host.input("frame", json!({})).is_err());
  Ok(())
}

#[test]
fn camera_control_uses_canonical_pose_contract() -> Result<()> {
  use isos_node::ui::control::camera::{Control, compiled};
  let definition = compiled()?;
  assert!(Control::datatype().canonical);
  let metadata = definition.metadata();
  let port = &metadata["outputs"][0];
  assert_eq!(port["name"], "control");
  assert_eq!(port["data_type"], "camera_control@v0.1");
  assert_eq!(
    port["contract"],
    json!({"owner":"isos","id":"camera_control@v0.1","version":"0.1"})
  );
  assert_eq!(port["transport"], "unix_socket");
  Ok(())
}
