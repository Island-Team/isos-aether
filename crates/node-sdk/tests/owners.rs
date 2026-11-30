use std::time::Duration;
use node_sdk::*;
use serde_json::{json, Value};

settings! { struct Config { label: String } }
payload! { struct Sample("example.sample@v0.2", 128) { value: u32 } }

struct IsosNode {
  runtime: Runtime,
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
    Ok(Self { runtime })
  }
  fn input(&mut self, _: &str, value: Value) -> Result<()> {
    if value["value"] == 99 {
      return Err(SdkError("callback failed".into()));
    }
    self
      .runtime
      .output("output")?
      .publish_value(value, Duration::ZERO)
  }
}

#[test]
fn isos_owner_keeps_declared_identity_and_uses_shared_validated_lifecycle() {
  let definition = CompiledNode::compile_for::<IsosNode>(Owner::Isos).unwrap();
  let metadata = definition.metadata();
  assert_eq!(metadata["core"], "isos");
  assert_eq!(metadata["kind"], "ui");
  assert_eq!(metadata["inputs"][0]["delivery_mode"], "stream");
  assert_eq!(
    metadata["inputs"][0]["description"],
    "Admitted sample stream"
  );
  assert_eq!(metadata["capabilities"], json!(["ui"]));
  assert_eq!(metadata["inputs"][0]["contract"]["owner"], "isos");
  let router = Router::new(1);
  let runtime = Runtime::new(&definition, router.clone(), "sample").unwrap();
  assert!(definition
    .instantiate(json!({"label":"fail"}), runtime)
    .is_err());
  let runtime = Runtime::new(&definition, router.clone(), "sample").unwrap();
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
