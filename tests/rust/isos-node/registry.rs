use isos_builtin_nodes::{Host, bridge_adapters, compiled_nodes, declarations, hosts};
use isos_node_interface::{Payload, Result};
use serde_json::{Value, json};

#[test]
fn every_builtin_describes_its_purpose() {
  for node in isos_builtin_nodes::declarations().unwrap() {
    let description = node["description"].as_str().unwrap_or_default().trim();
    assert!(
      !description.is_empty(),
      "missing description for {}",
      node["id"]
    );
    assert_ne!(node["id"], description, "description repeats the type ID");
  }
}

#[test]
fn compiled_builtin_catalog_preserves_existing_public_declarations() -> Result<()> {
  assert_eq!(
    declarations()?
      .into_iter()
      .find(|node| node["id"] == "isos.ui.button.trigger@v0.2")
      .unwrap(),
    serde_json::from_str::<Value>(include_str!("fixtures/button.json"))?,
  );
  assert_eq!(
    hosts(),
    vec![
      ("isos.ui.button.trigger@v0.2", Host::Button),
      ("isos.ui.model.monitor@v0.2", Host::Model),
      ("isos.ui.monitor.camera@v0.2", Host::Camera),
      ("isos.ui.text.hear_text@v0.2", Host::HearText),
      ("isos.ui.text.speak_text@v0.2", Host::SpeakText),
    ]
  );
  assert_eq!(bridge_adapters()?.len(), 5);
  Ok(())
}

#[test]
fn activation_builder_uses_the_canonical_payload() {
  use isos_builtin_nodes::ui::button::trigger::{Activation, activation};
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
fn workbench_callbacks_emit_canonical_outputs_from_native_declarations() -> Result<()> {
  let definitions = declarations()?;
  let button = definitions
    .iter()
    .find(|entry| entry["id"] == "isos.ui.button.trigger@v0.2")
    .unwrap();
  let text = definitions
    .iter()
    .find(|entry| entry["id"] == "isos.ui.text.speak_text@v0.2")
    .unwrap();
  for (profile, host, component, event) in [
    (button, Host::Button, "button", "activate"),
    (text, Host::SpeakText, "text_speak", "submit"),
  ] {
    assert_eq!(profile["implementation"]["kind"], "built_in");
    assert_eq!(
      profile["extensions"][0]["config"],
      json!({"component":component,"event":event})
    );
    let mut instance = json!({"node_type":profile["id"]});
    assert_eq!(isos_builtin_nodes::workbench_host(&instance), Some(host));
    instance["package"] = json!({"id":"vendor/untrusted","version":"1.0.0"});
    assert!(isos_builtin_nodes::workbench_host(&instance).is_none());
  }
  let button_instance = json!({"node_type":button["id"]});
  let click = json!({"event_id":"click-1","kind":"activate"});
  assert_eq!(
    isos_builtin_nodes::dispatch_ui_event(&button_instance, "activate", click.clone())?,
    click
  );
  assert!(
    isos_builtin_nodes::dispatch_ui_event(&button_instance, "submit", click.clone()).is_err()
  );
  let wrong_settings = json!({"node_type":button["id"],"settings":{"undeclared":true}});
  assert!(isos_builtin_nodes::dispatch_ui_event(&wrong_settings, "activate", click).is_err());
  assert!(isos_builtin_nodes::dispatch_ui_event(
    &button_instance,
    "activate",
    json!({"event_id":"click-1","kind":"command"})
  )
  .is_err());
  let text_instance = json!({"node_type":text["id"]});
  let submit =
    |value: &str| isos_builtin_nodes::dispatch_ui_event(&text_instance, "submit", json!(value));
  assert_eq!(submit("test goal")?, "test goal");
  assert!(submit("  ").is_err());
  assert!(submit(&"🦾".repeat(16385)).is_err());
  Ok(())
}

#[test]
fn route_claim_requires_exact_compiled_port_and_protocol() -> Result<()> {
  let mut route = json!({"source_type":"isos.ui.button.trigger@v0.2","output":"activation",
    "target_type":"ei.system.transfer.trigger@v0.2","input":"activation",
    "transport":"unix_socket","delivery_mode":"event","data_type":"button_activation@v0.2",
    "contract":{"owner":"isos","id":"button-activation","version":"1"}});
  assert!(isos_builtin_nodes::accepts_route(&route)?);
  route["contract"]["version"] = json!("2");
  assert!(!isos_builtin_nodes::accepts_route(&route)?);
  route["source_type"] = json!("isos.ui.custom.source@v0.2");
  assert!(!isos_builtin_nodes::accepts_route(&route)?);
  for route in isos_builtin_nodes::routes() {
    assert!(isos_builtin_nodes::accepts_route(&route)?);
  }
  assert_eq!(compiled_nodes()?.len(), 7);
  Ok(())
}

#[test]
fn compiled_camera_host_rejects_bad_frames_and_fences_after_stop() -> Result<()> {
  use isos_node_interface::{Router, Runtime};
  let definition = isos_builtin_nodes::ui::monitor::camera::compiled()?;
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
  use isos_builtin_nodes::ui::monitor::camera::compiled;
  let definition = compiled()?;
  let frame = &definition.metadata()["inputs"][0];
  assert_eq!(frame["name"], "frame");
  assert_eq!(frame["required"], false);
  let metadata = definition.metadata();
  let port = &metadata["outputs"][0];
  assert_eq!(port["name"], "control");
  assert_eq!(port["data_type"], "camera_control@v0.1");
  assert_eq!(
    port["contract"],
    json!({"owner":"isos","id":"camera_control@v0.1","version":"0.1"})
  );
  assert_eq!(port["transport"], "unix_socket");
  assert_eq!(port["required"], false);
  Ok(())
}

#[test]
fn monitor_discovers_independent_plain_string_ports() -> Result<()> {
  use isos_builtin_nodes::{
    dispatch_ui_event,
    ui::text::{hear_text, speak_text},
  };
  use isos_node_interface::{Router, Runtime};
  let send = speak_text::compiled()?;
  let hear = hear_text::compiled()?;
  assert_eq!(send.inputs().count(), 0);
  assert_eq!(hear.outputs().count(), 0);
  let output = &send.metadata()["outputs"][0];
  let input = &hear.metadata()["inputs"][0];
  for port in [output, input] {
    assert_eq!(port["name"], "text");
    assert_eq!(port["data_type"], "string@v0.1");
    assert_eq!(
      port["contract"],
      json!({"owner":"shared","id":"string","version":"0.1"})
    );
  }
  let speaker = json!({"node_type":speak_text::TYPE});
  let listener = json!({"node_type":hear_text::TYPE});
  let message = json!("  你好！\n");
  assert_eq!(
    dispatch_ui_event(&speaker, "submit", message.clone())?,
    message
  );
  assert!(dispatch_ui_event(&listener, "submit", message.clone()).is_err());
  let runtime = Runtime::new(&hear, Router::new(1), "monitor")?;
  let mut host = hear.instantiate(json!({}), runtime)?;
  host.start()?;
  host.input("text", message.clone())?;
  for invalid in [
    json!({"text":"message"}),
    Value::Null,
    json!(""),
    json!("x".repeat(16385)),
    json!("🦾".repeat(16385)),
  ] {
    assert!(dispatch_ui_event(&speaker, "submit", invalid.clone()).is_err());
    assert!(host.input("text", invalid).is_err());
  }
  assert!(dispatch_ui_event(&speaker, "submit", json!(" ")).is_err());
  host.stop()?;
  assert!(host.input("text", message).is_err());
  Ok(())
}
