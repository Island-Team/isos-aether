use std::{
  sync::{Arc, Mutex},
  time::Duration,
};
use island_node_sdk::*;
use serde_json::{json, Value};

settings! { struct Config { label: String } }
payload! { struct Sample("example.sample@v0.2", 128) { value: u32 } }

struct IsosNode {
  runtime: Runtime,
  recovered: bool,
}
impl Node for IsosNode {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":"isos.ui.example.sample@v0.2", "kind":"ui", "capabilities":["ui"]})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.input::<Sample>("input")?;
    setup.input_delivery("input", DeliveryMode::Stream)?;
    setup.input_description("input", "Admitted sample stream")?;
    setup.output::<Sample>("output")
  }
  fn create(settings: Config, runtime: Runtime) -> Result<Self> {
    if settings.label == "fail" {
      return Err(SdkError("construction failed".into()));
    }
    runtime.log(NodeLogLevel::Info, "Example started with token=secret");
    Ok(Self {
      runtime,
      recovered: false,
    })
  }
  fn input(&mut self, _: &str, value: Value) -> Result<()> {
    if value["value"] == 98 {
      self.recovered = true;
      return Err(SdkError("known transient input failure".into()));
    }
    if value["value"] == 99 {
      return Err(SdkError("callback failed".into()));
    }
    self
      .runtime
      .output("output")?
      .publish_value(value, Duration::ZERO)
  }
  fn recover_input(&mut self, _: &str) -> bool {
    std::mem::take(&mut self.recovered)
  }
}

#[test]
fn isos_owner_keeps_declared_identity_and_uses_shared_validated_lifecycle() {
  let definition = CompiledNode::compile_for::<IsosNode>(Owner::Isos).unwrap();
  let metadata = definition.metadata();
  assert_eq!(metadata["core"], "isos");
  assert_eq!(metadata["kind"], "ui");
  assert_eq!(metadata["inputs"][0]["delivery_mode"], "stream");
  assert_eq!(metadata["inputs"][0]["port_type"], "sub");
  assert_eq!(metadata["outputs"][0]["port_type"], "pub");
  assert_eq!(
    metadata["inputs"][0]["description"],
    "Admitted sample stream"
  );
  assert_eq!(metadata["capabilities"], json!(["ui"]));
  assert_eq!(metadata["inputs"][0]["contract"]["owner"], "isos");
  let router = Router::new(1);
  let events = Arc::new(Mutex::new(Vec::new()));
  let sink: NodeLogSink = {
    let events = events.clone();
    Arc::new(move |record| {
      assert_eq!(record.instance, "sample");
      events
        .lock()
        .unwrap()
        .push((record.event, record.level, record.message.to_owned()));
    })
  };
  let runtime = Runtime::new(&definition, router.clone(), "sample")
    .unwrap()
    .with_logger(sink.clone());
  assert!(definition
    .instantiate(json!({"label":"fail"}), runtime)
    .is_err());
  let runtime = Runtime::new(&definition, router.clone(), "sample")
    .unwrap()
    .with_logger(sink);
  assert!(definition
    .instantiate(json!({"label":4}), runtime.clone())
    .is_err());
  let output = runtime.output("output").unwrap();
  let inbox = router.inbox("sink", Sample::datatype(), 2, 256).unwrap();
  router.connect(&output, &inbox).unwrap();
  let mut host = definition
    .instantiate(json!({"label":"ok"}), runtime)
    .unwrap();
  host.start().unwrap();
  assert!(host.input("input", json!({"value":"bad"})).is_err());
  assert!(host.ready());
  assert!(host.input("input", json!({"value":98})).is_err());
  assert!(host.ready());
  assert_eq!(inbox.receive(Duration::ZERO).unwrap(), None);
  host.input("input", json!({"value":2})).unwrap();
  assert_eq!(
    inbox.receive(Duration::ZERO).unwrap(),
    Some(json!({"value":2}))
  );
  assert!(host.input("input", json!({"value":99})).is_err());
  assert!(!host.ready());
  host.stop().unwrap();
  assert!(output
    .publish(&Sample { value: 3 }, Duration::ZERO)
    .is_err());
  assert!(host.input("input", json!({"value":3})).is_err());
  let events = events.lock().unwrap();
  assert_eq!(
    events
      .iter()
      .map(|(event, level, _)| (*event, *level))
      .collect::<Vec<_>>(),
    [
      ("node_create_failed", NodeLogLevel::Error),
      ("node_message", NodeLogLevel::Info),
      ("node_ready", NodeLogLevel::Info),
      ("node_input_recovered", NodeLogLevel::Warn),
      ("node_input_failed", NodeLogLevel::Error),
      ("node_stopped", NodeLogLevel::Info),
    ]
  );
  assert_eq!(events[1].2, "Example started with token=<redacted>");
}

#[test]
fn compiling_for_the_wrong_owner_rejects_before_construction() {
  assert!(CompiledNode::compile::<IsosNode>().is_err());
}

#[test]
fn isos_export_preserves_owner_inventory_identity_and_fresh_directory_rule() {
  let mut registry = Registry::new();
  registry
    .insert(CompiledNode::compile_for::<IsosNode>(Owner::Isos).unwrap())
    .unwrap();
  let destination = std::env::temp_dir().join(format!("node-sdk-isos-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&destination);
  export_for(&registry, &destination, Owner::Isos).unwrap();
  let inventory: Value =
    serde_json::from_slice(&std::fs::read(destination.join("inventory.json")).unwrap()).unwrap();
  assert_eq!(inventory["format"], "isos.sdk.inventory.v1");
  assert_eq!(inventory["nodes"][0]["node_type"]["core"], "isos");
  assert!(export_for(&registry, &destination, Owner::Isos).is_err());
  std::fs::remove_dir_all(destination).unwrap();
}

#[test]
fn port_annotations_require_a_declared_endpoint() {
  let mut setup = Setup::default();
  assert!(setup.input_description("absent", "description").is_err());
  assert!(setup.output_description("absent", "description").is_err());
  assert!(setup
    .input_delivery("absent", DeliveryMode::Stream)
    .is_err());
  assert!(setup
    .output_delivery("absent", DeliveryMode::Event)
    .is_err());
}

#[test]
fn port_types_follow_explicit_endpoint_links_without_changing_operations() {
  let mut node = json!({
    "interaction_roles":["action","service"],
    "inputs":[{"name":"request"},{"name":"feedback"},{"name":"ordinary"}],
    "outputs":[{"name":"reply"},{"name":"feedback"},{"name":"ordinary"},{"name":"ack"}],
    "endpoints":[
      {"name":"check","role":"service","input":"request","output":"reply"},
      {"name":"execute","role":"action","input":"request","output":"reply","feedback":"feedback"},
      {"name":"query","role":"service","input":"request","output":"ack"}
    ]
  });
  validate_endpoints(&node).unwrap();
  let operations = declared_operations(&node);
  project_port_types(&mut node);
  validate_endpoints(&node).unwrap();
  assert_eq!(declared_operations(&node), operations);
  for direction in ["inputs", "outputs"] {
    assert_eq!(node[direction][0]["port_type"], "action");
    assert_eq!(
      node[direction][0]["port_types"],
      json!(["action", "service"])
    );
    assert!(node[direction][1].get("port_types").is_none());
  }
  assert_eq!(node["inputs"][1]["port_type"], "sub");
  assert_eq!(node["inputs"][2]["port_type"], "sub");
  assert_eq!(node["outputs"][1]["port_type"], "action");
  assert_eq!(node["outputs"][2]["port_type"], "pub");
  assert_eq!(node["outputs"][3]["port_type"], "service");
  let mut typed = node.clone();
  typed.as_object_mut().unwrap().remove("interaction_roles");
  validate_endpoints(&typed).unwrap();
  typed["outputs"][1]
    .as_object_mut()
    .unwrap()
    .remove("port_type");
  assert!(validate_endpoints(&typed).is_err());
  let mut reversed = node.clone();
  reversed["endpoints"].as_array_mut().unwrap().reverse();
  project_port_types(&mut reversed);
  assert_eq!(reversed["inputs"], node["inputs"]);
  assert_eq!(reversed["outputs"], node["outputs"]);
  for (path, invalid) in [
    ("/inputs/0/port_types", json!(["service", "action"])),
    ("/inputs/0/port_type", json!("service")),
    ("/outputs/1/port_type", json!("pub")),
    ("/outputs/2/port_type", json!("action")),
    ("/inputs/1/port_type", json!("pub")),
  ] {
    let mut rejected = node.clone();
    *rejected.pointer_mut(path).unwrap() = invalid;
    assert!(validate_endpoints(&rejected).is_err());
  }
  node["inputs"][0]
    .as_object_mut()
    .unwrap()
    .remove("port_types");
  assert!(validate_endpoints(&node).is_err());
  assert!(
    validate_endpoints(&json!({"inputs":[{"name":"service","port_type":"service"}]})).is_err()
  );
}
