use std::{
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  },
  thread,
  time::Duration,
};
use eos_node_interface::*;
use serde::{Serialize, Deserialize};
use serde_json::{json, Value};
const NOW: Duration = Duration::ZERO;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
  value: i64,
}
impl Payload for Sample {
  fn datatype() -> Datatype {
    Datatype::local(
      "example.sample@v0.2",
      json!({"type":"object","properties":{"value":{"type":"integer"}},"required":["value"],"additionalProperties":false}),
      64,
    )
  }
}
#[derive(Deserialize)]
struct Config {}
impl Settings for Config {
  fn schema() -> Value {
    json!({"type":"object","additionalProperties":false})
  }
}
static CREATED: AtomicUsize = AtomicUsize::new(0);
struct Echo {
  runtime: Runtime,
}
impl Node for Echo {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":"eos.software.test.echo@v0.2"})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.input::<Sample>("sample")?;
    setup.output::<Sample>("out")
  }
  fn create(_: Config, runtime: Runtime) -> Result<Self> {
    CREATED.fetch_add(1, Ordering::SeqCst);
    Ok(Self { runtime })
  }
  fn input(&mut self, _: &str, value: Value) -> Result<()> {
    if value["value"] == 99 {
      return Err(SdkError("callback failed".into()));
    }
    self.runtime.output("out")?.publish_value(value, NOW)
  }
}
#[test]
fn compilation_is_pure_and_factory_host_validates() {
  let before = CREATED.load(Ordering::SeqCst);
  let definition = CompiledNode::compile::<Echo>().unwrap();
  assert_eq!(CREATED.load(Ordering::SeqCst), before);
  assert!(definition.executable());
  let router = Router::new(7);
  let runtime = Runtime::new(&definition, router.clone(), "echo").unwrap();
  let inbox = router
    .inbox("consumer", Sample::datatype(), 2, 128)
    .unwrap();
  router
    .connect(&runtime.output("out").unwrap(), &inbox)
    .unwrap();
  assert!(definition
    .instantiate(json!({"unknown":1}), runtime.clone())
    .is_err());
  let mut host = definition.instantiate(json!({}), runtime).unwrap();
  assert!(!host.ready());
  host.start().unwrap();
  assert!(host.input("sample", json!({"value":"wrong"})).is_err());
  assert!(host.ready());
  host.input("sample", json!({"value":3})).unwrap();
  assert_eq!(inbox.receive(NOW).unwrap(), Some(json!({"value":3})));
  assert!(host.input("sample", json!({"value":99})).is_err());
  assert!(!host.ready());
  host.stop().unwrap();
  host.stop().unwrap();
}
struct DeferredFixture<const MODE: u8>;
impl<const MODE: u8> Node for DeferredFixture<MODE> {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":"eos.software.test.deferred@v0.2","capabilities": if MODE == 1 { vec![] } else { vec!["eos_sdk_poll_v1"] }})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    let mut options = PortOptions::default();
    if MODE == 2 {
      options.data_class = "command".into();
    }
    if MODE == 3 {
      options.transport = "unix_socket".into();
    }
    setup.deferred_input_with::<Sample>("sample", options)?;
    if MODE == 4 {
      setup.input_delivery("sample", DeliveryMode::Stream)?;
    }
    setup.output::<Sample>("out")
  }
  fn create(_: Config, _: Runtime) -> Result<Self> {
    Ok(Self)
  }
  fn input(&mut self, _: &str, _: Value) -> Result<()> {
    Ok(())
  }
}
#[test]
fn deferred_input_compilation_declares_only_admissible_poll_event() {
  let definition = CompiledNode::compile::<DeferredFixture<0>>().unwrap();
  assert!(definition.deferred_inputs().contains("sample"));
  assert!(definition.metadata()["capabilities"]
    .as_array()
    .unwrap()
    .contains(&json!(deferred_input_capability("sample"))));
  assert!(CompiledNode::compile::<DeferredFixture<1>>().is_err());
  assert!(CompiledNode::compile::<DeferredFixture<2>>().is_err());
  assert!(CompiledNode::compile::<DeferredFixture<3>>().is_err());
  assert!(CompiledNode::compile::<DeferredFixture<4>>().is_err());
}
#[test]
fn metadata_only_has_no_runtime_factory() {
  let definition = CompiledNode::declaration(json!({"type_id":"owner.managed"})).unwrap();
  assert!(!definition.executable());
  let runtime = Runtime::new(&definition, Router::new(1), "owner").unwrap();
  assert!(definition.instantiate(json!({}), runtime).is_err());
  let mut registry = Registry::new();
  registry.insert(definition.clone()).unwrap();
  assert!(registry.insert(definition).is_err());
}
#[test]
fn fifo_is_shared_across_producers_and_byte_and_count_bounded() {
  let router = Router::new(1);
  let inbox = router.inbox("input", Sample::datatype(), 2, 128).unwrap();
  let a = router.publisher("a", Sample::datatype()).unwrap();
  let b = router.publisher("b", Sample::datatype()).unwrap();
  router.connect(&a, &inbox).unwrap();
  router.connect(&b, &inbox).unwrap();
  a.publish(&Sample { value: 1 }, NOW).unwrap();
  b.publish(&Sample { value: 2 }, NOW).unwrap();
  assert!(a.publish(&Sample { value: 3 }, NOW).is_err());
  assert_eq!(inbox.receive(NOW).unwrap(), Some(json!({"value":1})));
  assert_eq!(inbox.receive(NOW).unwrap(), Some(json!({"value":2})));
  let tiny = router.inbox("tiny", Sample::datatype(), 1, 1).unwrap();
  router.connect(&a, &tiny).unwrap();
  assert!(a.publish(&Sample { value: 3 }, NOW).is_err());
  // Impossible fan-out admission is rejected before delivery to the first queue.
  assert_eq!(inbox.receive(NOW).unwrap(), None);
}
#[test]
fn fanout_and_consumption_release_backpressure() {
  let router = Router::new(1);
  let a = router.inbox("a", Sample::datatype(), 1, 64).unwrap();
  let b = router.inbox("b", Sample::datatype(), 1, 64).unwrap();
  let publisher = router.publisher("out", Sample::datatype()).unwrap();
  router.connect(&publisher, &a).unwrap();
  router.connect(&publisher, &b).unwrap();
  publisher.publish(&Sample { value: 1 }, NOW).unwrap();
  let task = thread::spawn(move || publisher.publish(&Sample { value: 2 }, Duration::from_secs(2)));
  assert_eq!(a.receive(NOW).unwrap(), Some(json!({"value":1})));
  assert_eq!(b.receive(NOW).unwrap(), Some(json!({"value":1})));
  task.join().unwrap().unwrap();
  assert_eq!(a.receive(NOW).unwrap(), Some(json!({"value":2})));
  assert_eq!(b.receive(NOW).unwrap(), Some(json!({"value":2})));
}
#[test]
fn stop_wakes_blocked_publication_and_fences_handles() {
  let router = Router::new(9);
  let inbox = router.inbox("input", Sample::datatype(), 1, 64).unwrap();
  let publisher = router.publisher("out", Sample::datatype()).unwrap();
  router.connect(&publisher, &inbox).unwrap();
  publisher.publish(&Sample { value: 1 }, NOW).unwrap();
  let stale = publisher.clone();
  let task =
    thread::spawn(move || publisher.publish(&Sample { value: 2 }, Duration::from_secs(30)));
  router.stop();
  assert!(task.join().unwrap().is_err());
  assert!(stale.publish(&Sample { value: 3 }, NOW).is_err());
  assert!(inbox.receive(NOW).is_err());
  let replacement = Router::new(10);
  let new_inbox = replacement.inbox("new", Sample::datatype(), 1, 64).unwrap();
  assert!(replacement.connect(&stale, &new_inbox).is_err());
}
struct Pooled;
fn pool() -> PoolRequirement {
  PoolRequirement {
    type_id: "vision_frame".into(),
    max_sample_bytes: 1024,
    access: PoolAccess::Read,
  }
}
impl Node for Pooled {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":"eos.software.test.pool@v0.2"})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.pool("frames", pool())
  }
  fn create(_: Config, runtime: Runtime) -> Result<Self> {
    assert_eq!(*runtime.pool::<u64>("frames")?, 7);
    Ok(Self)
  }
  fn input(&mut self, _: &str, _: Value) -> Result<()> {
    Ok(())
  }
}
#[test]
fn pool_requirement_requires_matching_owner_capability() {
  let definition = CompiledNode::compile::<Pooled>().unwrap();
  let runtime = Runtime::new(&definition, Router::new(1), "pooled").unwrap();
  assert!(definition.instantiate(json!({}), runtime.clone()).is_err());
  let runtime = runtime.with_pool("frames", pool(), Arc::new(7u64)).unwrap();
  assert!(runtime.pool::<String>("frames").is_err());
  let mut host = definition.instantiate(json!({}), runtime.clone()).unwrap();
  host.start().unwrap();
  host.stop().unwrap();
  assert!(runtime.pool::<u64>("frames").is_err());
}
struct Shared;
impl Payload for Shared {
  fn datatype() -> Datatype {
    let mut datatype = Sample::datatype();
    datatype.canonical = true;
    datatype
  }
}
impl Serialize for Shared {
  fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
    s.serialize_unit()
  }
}
impl<'de> Deserialize<'de> for Shared {
  fn deserialize<D: serde::Deserializer<'de>>(_: D) -> std::result::Result<Self, D::Error> {
    Ok(Self)
  }
}
struct Canonical;
impl Node for Canonical {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":"eos.software.test.canonical@v0.2"})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.input::<Shared>("shared")
  }
  fn create(_: Config, _: Runtime) -> Result<Self> {
    Ok(Self)
  }
  fn input(&mut self, _: &str, _: Value) -> Result<()> {
    Ok(())
  }
}
#[test]
fn canonical_types_require_pinned_inventory_and_cannot_be_redefined() {
  let node = CompiledNode::compile::<Canonical>().unwrap();
  assert!(Registry::new().insert(node.clone()).is_err());
  let mut registry = Registry::with_canonical([Shared::datatype()]).unwrap();
  registry.insert(node).unwrap();
  assert!(registry
    .insert(CompiledNode::compile::<Echo>().unwrap())
    .is_err());
  assert!(registry.get("eos.software.test.echo@v0.2").is_none());
}
#[test]
fn export_is_deterministic_fresh_only_and_protects_contract() {
  let base = std::env::temp_dir().join(format!("eos-sdk-{}", std::process::id()));
  std::fs::create_dir_all(&base).unwrap();
  let mut registry = Registry::new();
  registry
    .insert(CompiledNode::compile::<Echo>().unwrap())
    .unwrap();
  export(&registry, &base.join("a")).unwrap();
  export(&registry, &base.join("b")).unwrap();
  assert_eq!(
    std::fs::read(base.join("a/inventory.json")).unwrap(),
    std::fs::read(base.join("b/inventory.json")).unwrap()
  );
  assert!(export(&registry, &base.join("a")).is_err());
  assert!(export(&registry, &base.join("contract")).is_err());
  std::fs::remove_dir_all(base).unwrap();
}

#[test]
fn native_v1_table_executes_same_factory_and_fences_after_stop() {
  use std::{ffi::c_void, mem::size_of, ptr};
  #[derive(Default)]
  struct Capture {
    outputs: Vec<Value>,
    logs: Vec<(u32, String)>,
  }
  unsafe extern "C" fn log(context: *mut c_void, level: u32, bytes: *const u8, length: usize) {
    let capture = unsafe { &mut *context.cast::<Capture>() };
    let message = String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(bytes, length) });
    capture.logs.push((level, message.into_owned()));
  }
  unsafe extern "C" fn emit(context: *mut c_void, bytes: *const u8, length: usize) -> i32 {
    let capture = unsafe { &mut *context.cast::<Capture>() };
    let value =
      serde_json::from_slice(unsafe { std::slice::from_raw_parts(bytes, length) }).unwrap();
    capture.outputs.push(value);
    0
  }
  let mut capture = Capture::default();
  let host = native::HostV1 {
    abi_version: 1,
    struct_size: size_of::<native::HostV1>() as u32,
    context: (&mut capture as *mut Capture).cast(),
    emit: Some(emit),
    log: Some(log),
  };
  let api = native::api::<Echo>();
  assert_eq!(api.abi_version, 1);
  let mut handle = ptr::null_mut();
  let config =
    br#"{"instance":{"node":{"node_type":"eos.software.test.echo@v0.2","settings":{}}}}"#;
  unsafe {
    assert_eq!(
      (api.create)(config.as_ptr(), config.len(), &host, &mut handle),
      0
    );
    assert!(!handle.is_null());
    assert_eq!((api.health)(handle), 0);
    assert_eq!((api.start)(handle), 0);
    assert_eq!((api.health)(handle), 1);
    let invalid = br#"{"port":"sample","payload":{"value":"wrong"}}"#;
    assert_ne!((api.input)(handle, invalid.as_ptr(), invalid.len()), 0);
    assert_eq!((api.health)(handle), 1);
    let input = br#"{"port":"sample","payload":{"value":4}}"#;
    assert_eq!((api.input)(handle, input.as_ptr(), input.len()), 0);
    assert_eq!((api.stop)(handle), 0);
    assert_eq!((api.health)(handle), 0);
    assert_ne!((api.input)(handle, input.as_ptr(), input.len()), 0);
    (api.destroy)(handle);
  }
  assert_eq!(
    capture.outputs,
    vec![json!({"port":"out","payload":{"value":4}})]
  );
  assert_eq!(
    capture.logs,
    [
      (2, "node_ready: Node started".into()),
      (2, "node_stopped: Node Stop confirmed".into()),
    ]
  );
  let mut invalid = ptr::null_mut();
  let pooled = native::api::<Pooled>();
  unsafe {
    assert_ne!(
      (pooled.create)(config.as_ptr(), config.len(), &host, &mut invalid),
      0
    );
  }
  assert!(invalid.is_null());
}

struct Cleanup {
  attempts: usize,
}
impl Node for Cleanup {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":"eos.software.example.cleanup@v0.2"})
  }
  fn declare(_: &mut Setup) -> Result<()> {
    Ok(())
  }
  fn create(_: Config, _: Runtime) -> Result<Self> {
    Ok(Self { attempts: 0 })
  }
  fn input(&mut self, _: &str, _: Value) -> Result<()> {
    Ok(())
  }
  fn stop(&mut self) -> Result<()> {
    self.attempts += 1;
    if self.attempts == 1 {
      Err(SdkError("cleanup incomplete".into()))
    } else {
      Ok(())
    }
  }
}
#[test]
fn failed_stop_retains_instance_and_allows_cleanup_retry() {
  let definition = CompiledNode::compile::<Cleanup>().unwrap();
  let runtime = Runtime::new(&definition, Router::new(1), "cleanup").unwrap();
  let mut host = definition.instantiate(json!({}), runtime).unwrap();
  host.start().unwrap();
  assert!(host.stop().is_err());
  assert!(!host.ready());
  host.stop().unwrap();
  host.stop().unwrap();
}

#[test]
fn compiled_metadata_validates_against_existing_node_idl() {
  let schema: Value = serde_json::from_str(include_str!(
    "../../../contract/foundation/schemas/graph/node-type.v3.schema.json"
  ))
  .unwrap();
  let validator = jsonschema::validator_for(&schema).unwrap();
  let definition = CompiledNode::compile::<Echo>().unwrap();
  validator.validate(definition.metadata()).unwrap();
  assert!(definition.metadata().get("settings_schema").is_none());
  assert!(definition.inventory().get("settings_schema").is_some());
  assert_eq!(
    definition.outputs().next().unwrap().datatype.descriptor()["codec"],
    "json_v1"
  );
}

#[test]
fn graph_stop_fences_readiness_inputs_and_pool_capabilities() {
  let definition = CompiledNode::compile::<Echo>().unwrap();
  let router = Router::new(1);
  let runtime = Runtime::new(&definition, router.clone(), "echo").unwrap();
  let mut host = definition.instantiate(json!({}), runtime).unwrap();
  host.start().unwrap();
  router.stop();
  assert!(!host.ready());
  assert!(host.input("sample", json!({"value":1})).is_err());
  host.stop().unwrap();
  let pooled = CompiledNode::compile::<Pooled>().unwrap();
  let router = Router::new(2);
  let runtime = Runtime::new(&pooled, router.clone(), "pooled")
    .unwrap()
    .with_pool("frames", pool(), Arc::new(7u64))
    .unwrap();
  router.stop();
  assert!(runtime.pool::<u64>("frames").is_err());
}

eos_node_interface::settings! { struct GeneratedSettings { count:u32, label:String } }
eos_node_interface::payload! { struct GeneratedPayload("example.generated@v0.2",128) { value:f64, values:Vec<u32> } }
#[test]
fn authoring_macros_derive_schema_from_the_typed_fields() {
  assert_eq!(
    GeneratedSettings::schema()["properties"]["count"]["minimum"],
    0
  );
  let config: GeneratedSettings =
    serde_json::from_value(json!({"count":2,"label":"sample"})).unwrap();
  assert_eq!(config.count, 2);
  assert_eq!(config.label, "sample");
  let payload = GeneratedPayload {
    value: 1.5,
    values: vec![1, 2],
  };
  assert_eq!(
    serde_json::to_value(payload).unwrap(),
    json!({"value":1.5,"values":[1,2]})
  );
  assert_eq!(
    GeneratedPayload::datatype().schema["properties"]["values"]["items"]["type"],
    "integer"
  );
}

#[test]
fn canonical_descriptor_preserves_semantic_fields() {
  let descriptor = json!({"id":"vendor.reading@v0.2","version":"0.2","purpose":"A source-qualified reading","codec":"json_v1","media_type":"application/json","schema":Sample::datatype().schema,"max_payload_bytes":64});
  let datatype = Datatype::from_shared_descriptor(descriptor.clone()).unwrap();
  assert_eq!(datatype.descriptor(), descriptor);
  let mut changed = descriptor;
  changed["purpose"] = json!("different meaning");
  assert_ne!(datatype, Datatype::from_shared_descriptor(changed).unwrap());
}

#[derive(Deserialize)]
struct AlternateSettings<const KIND: u8> {}
impl<const KIND: u8> Settings for AlternateSettings<KIND> {
  fn schema() -> Value {
    match KIND {
      0 => {
        json!({"type":"object","properties":{"nested":{"type":"object","properties":{"value":{"type":"string"}}}},"additionalProperties":false})
      }
      1 => {
        json!({"type":"object","properties":{},"required":["absent"],"additionalProperties":false})
      }
      2 => json!({"type":"object","properties":{},"maxProperties":0,"additionalProperties":false}),
      _ => {
        json!({"type":"object","properties":{"text":{"type":"string","minLength":1}},"additionalProperties":false})
      }
    }
  }
}
struct Alternate<const KIND: u8>;
impl<const KIND: u8> Node for Alternate<KIND> {
  type Settings = AlternateSettings<KIND>;
  fn metadata() -> Value {
    json!({"id":"eos.software.example.alternate@v0.2"})
  }
  fn declare(_: &mut Setup) -> Result<()> {
    Ok(())
  }
  fn create(_: Self::Settings, _: Runtime) -> Result<Self> {
    Ok(Self)
  }
  fn input(&mut self, _: &str, _: Value) -> Result<()> {
    Ok(())
  }
}
#[test]
fn unsupported_settings_constraints_fail_compilation() {
  assert!(CompiledNode::compile::<Alternate<0>>().is_err());
  assert!(CompiledNode::compile::<Alternate<1>>().is_err());
  assert!(CompiledNode::compile::<Alternate<2>>().is_err());
  assert!(CompiledNode::compile::<Alternate<3>>().is_err());
}
#[derive(Deserialize)]
struct DefaultSettings {
  count: u32,
}
impl Settings for DefaultSettings {
  fn schema() -> Value {
    json!({"type":"object","properties":{"count":{"type":"integer","minimum":0,"default":3}},"required":["count"],"additionalProperties":false})
  }
}
struct DefaultNode;
impl Node for DefaultNode {
  type Settings = DefaultSettings;
  fn metadata() -> Value {
    json!({"id":"eos.software.example.default@v0.2"})
  }
  fn declare(_: &mut Setup) -> Result<()> {
    Ok(())
  }
  fn create(config: Self::Settings, _: Runtime) -> Result<Self> {
    assert_eq!(config.count, 3);
    Ok(Self)
  }
  fn input(&mut self, _: &str, _: Value) -> Result<()> {
    Ok(())
  }
}
#[test]
fn catalog_defaults_apply_before_typed_construction_and_runtime_is_unique() {
  let definition = CompiledNode::compile::<DefaultNode>().unwrap();
  assert_eq!(definition.metadata()["settings"][0]["default"], 3);
  definition.validate_settings(&json!({})).unwrap();
  let runtime = Runtime::new(&definition, Router::new(1), "defaults").unwrap();
  let mut host = definition.instantiate(json!({}), runtime.clone()).unwrap();
  assert!(definition.instantiate(json!({}), runtime).is_err());
  host.stop().unwrap();
}
#[test]
fn relative_export_without_parent_directory_is_supported() {
  let name = format!("sdk-relative-export-{}", std::process::id());
  let path = std::path::Path::new(&name);
  export(&Registry::new(), path).unwrap();
  assert!(path.join("inventory.json").is_file());
  std::fs::remove_dir_all(path).unwrap();
}

static RETAINED_RUNTIME: std::sync::Mutex<Option<Runtime>> = std::sync::Mutex::new(None);
struct FailingCreate<const PANIC: bool>;
impl<const PANIC: bool> Node for FailingCreate<PANIC> {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":"eos.software.example.failing@v0.2"})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.output::<Sample>("sample")
  }
  fn create(_: Config, runtime: Runtime) -> Result<Self> {
    *RETAINED_RUNTIME.lock().unwrap() = Some(runtime);
    if PANIC {
      panic!("construction failure");
    }
    Err(SdkError("construction failure".into()))
  }
  fn input(&mut self, _: &str, _: Value) -> Result<()> {
    Ok(())
  }
}
#[test]
fn failed_or_panicking_construction_fences_retained_publishers() {
  for should_panic in [false, true] {
    let definition = if should_panic {
      CompiledNode::compile::<FailingCreate<true>>().unwrap()
    } else {
      CompiledNode::compile::<FailingCreate<false>>().unwrap()
    };
    let runtime = Runtime::new(&definition, Router::new(1), "failing").unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
      definition.instantiate(json!({}), runtime)
    }));
    assert!(match result {
      Ok(result) => result.is_err(),
      Err(_) => should_panic,
    });
    let retained = RETAINED_RUNTIME.lock().unwrap().take().unwrap();
    assert!(retained.cancelled());
    assert!(retained
      .output("sample")
      .unwrap()
      .publish(&Sample { value: 1 }, NOW)
      .is_err());
  }
}
#[test]
fn legacy_identity_alias_is_normalized_and_conflicts_reject() {
  let definition =
    CompiledNode::declaration(json!({"type_id":"eos.software.example.alias@v0.2"})).unwrap();
  assert_eq!(
    definition.metadata()["id"],
    "eos.software.example.alias@v0.2"
  );
  assert!(definition.metadata().get("type_id").is_none());
  assert!(CompiledNode::declaration(json!({"id":"first","type_id":"second"})).is_err());
}

struct PanickingCallback;
impl Node for PanickingCallback {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":"eos.software.example.panic@v0.2"})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.input::<Sample>("sample")
  }
  fn create(_: Config, _: Runtime) -> Result<Self> {
    Ok(Self)
  }
  fn input(&mut self, _: &str, _: Value) -> Result<()> {
    panic!("callback panic")
  }
}
#[test]
fn panicking_callback_fences_runtime_before_unwinding_to_owner() {
  let definition = CompiledNode::compile::<PanickingCallback>().unwrap();
  let runtime = Runtime::new(&definition, Router::new(1), "panic").unwrap();
  let mut host = definition.instantiate(json!({}), runtime.clone()).unwrap();
  host.start().unwrap();
  assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(
    || host.input("sample", json!({"value":1}))
  ))
  .is_err());
  assert!(!host.ready());
  assert!(runtime.cancelled());
  host.stop().unwrap();
}

#[allow(dead_code)]
#[path = "../../../crates/eos-node-interface/examples/single_file.rs"]
mod single_file;
#[test]
fn example_exports_exact_bridge_and_factory_catalog_with_pinned_library() {
  use sha2::{Digest, Sha256};
  let definition = single_file::compiled().unwrap();
  assert_eq!(
    definition.metadata()["implementation"]["kind"],
    "native_plugin"
  );
  assert!(definition.metadata()["capabilities"]
    .as_array()
    .unwrap()
    .contains(&json!("eos_sdk_sync_v1")));
  assert!(definition.metadata()["capabilities"]
    .as_array()
    .unwrap()
    .contains(&json!("peer_event_bridge_v1")));
  assert_eq!(
    definition.metadata()["bridge"],
    json!({"adapter":"unix_socket","inputs":["sample"],"outputs":[]})
  );
  let inputs = definition.metadata()["inputs"].as_array().unwrap();
  let bridge = inputs.iter().find(|port| port["name"] == "sample").unwrap();
  let local = inputs
    .iter()
    .find(|port| port["name"] == "reading")
    .unwrap();
  assert_eq!(bridge["transport"], "unix_socket");
  assert_eq!(local["transport"], "in_process");
  let root = std::env::temp_dir().join(format!("eos-sdk-native-{}", std::process::id()));
  std::fs::create_dir_all(&root).unwrap();
  let library = root.join("fixture.so");
  let bytes = b"\x7fELFfixture";
  std::fs::write(&library, bytes).unwrap();
  let destination = root.join("staged");
  export_native(
    &definition,
    &json!({"id":"example/sdk","version":"0.2.3"}),
    &library,
    &destination,
  )
  .unwrap();
  let sidecar: Value =
    serde_json::from_slice(&std::fs::read(destination.join("node-types.json")).unwrap()).unwrap();
  assert_eq!(sidecar["node_types"][0], *definition.metadata());
  assert_eq!(
    sidecar["libraries"][0]["sha256"],
    format!("{:x}", Sha256::digest(bytes))
  );
  assert_eq!(sidecar["data_types"][0]["codec"], "json_v1");
  assert_eq!(sidecar["bridge_adapters"][0]["node_type"], definition.id());
  assert_eq!(
    std::fs::read(destination.join("lib/libsingle_file_native.so")).unwrap(),
    bytes
  );
  assert!(export_native(
    &definition,
    &json!({"id":"example/sdk","version":"0.2.3"}),
    &library,
    &destination
  )
  .is_err());
  std::fs::remove_dir_all(root).unwrap();
}

struct StartPublisher<const IGNORE: bool> {
  runtime: Runtime,
}
impl<const IGNORE: bool> Node for StartPublisher<IGNORE> {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":"eos.software.example.startup@v0.2"})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.output::<Sample>("out")
  }
  fn create(_: Config, runtime: Runtime) -> Result<Self> {
    Ok(Self { runtime })
  }
  fn start(&mut self) -> Result<()> {
    let result = self
      .runtime
      .output("out")?
      .publish(&Sample { value: 1 }, NOW);
    if IGNORE {
      let _ = result;
      Ok(())
    } else {
      result
    }
  }
  fn input(&mut self, _: &str, _: Value) -> Result<()> {
    Ok(())
  }
  fn stop(&mut self) -> Result<()> {
    assert!(self
      .runtime
      .output("out")?
      .publish(&Sample { value: 2 }, NOW)
      .is_err());
    Ok(())
  }
}
#[test]
fn native_startup_publication_rejects_even_when_author_ignores_error() {
  use std::{ffi::c_void, mem::size_of, ptr};
  unsafe extern "C" fn emit(context: *mut c_void, _: *const u8, _: usize) -> i32 {
    unsafe { &*context.cast::<AtomicUsize>() }.fetch_add(1, Ordering::SeqCst);
    0
  }
  let emitted = AtomicUsize::new(0);
  let host = native::HostV1 {
    abi_version: 1,
    struct_size: size_of::<native::HostV1>() as u32,
    context: (&emitted as *const AtomicUsize).cast_mut().cast(),
    emit: Some(emit),
    log: None,
  };
  let config =
    br#"{"instance":{"node":{"node_type":"eos.software.example.startup@v0.2","settings":{}}}}"#;
  for ignored in [false, true] {
    let api = if ignored {
      native::api::<StartPublisher<true>>()
    } else {
      native::api::<StartPublisher<false>>()
    };
    let mut handle = ptr::null_mut();
    unsafe {
      assert_eq!(
        (api.create)(config.as_ptr(), config.len(), &host, &mut handle),
        0
      );
      assert_ne!((api.start)(handle), 0);
      assert_eq!((api.health)(handle), -1);
      assert_eq!((api.stop)(handle), 0);
      (api.destroy)(handle);
    }
  }
  assert_eq!(emitted.load(Ordering::SeqCst), 0);
}
struct UnsupportedHost<const KIND: u8>;
impl<const KIND: u8> Node for UnsupportedHost<KIND> {
  type Settings = Config;
  fn metadata() -> Value {
    let (kind, lifecycle) = match KIND {
      0 => ("software", "process"),
      1 => ("software", "adapter"),
      _ => ("manipulator", "adapter"),
    };
    json!({"id":"eos.hardware.example.specialized@v0.2","kind":kind,"lifecycle":lifecycle})
  }
  fn declare(_: &mut Setup) -> Result<()> {
    Ok(())
  }
  fn create(_: Config, _: Runtime) -> Result<Self> {
    Ok(Self)
  }
  fn input(&mut self, _: &str, _: Value) -> Result<()> {
    Ok(())
  }
}
#[test]
fn ordinary_executable_nodes_reject_specialized_lifecycles_and_actuators() {
  assert!(CompiledNode::compile::<UnsupportedHost<0>>().is_err());
  assert!(CompiledNode::compile::<UnsupportedHost<1>>().is_err());
  assert!(CompiledNode::compile::<UnsupportedHost<2>>().is_err());
  assert!(!CompiledNode::declaration(
    json!({"id":"eos.hardware.example.specialized@v0.2","kind":"manipulator","lifecycle":"adapter"})
  )
  .unwrap()
  .executable());
}

#[derive(Serialize, Deserialize)]
#[serde(transparent)]
struct ArmObservation(Value);
impl Payload for ArmObservation {
  fn datatype() -> Datatype {
    let manifest: Value = serde_json::from_str(include_str!(
      "../../../contract/foundation/schemas/node/payloads.json"
    ))
    .unwrap();
    let mut descriptor = manifest["payloads"]
      .as_array()
      .unwrap()
      .iter()
      .find(|entry| entry["descriptor"]["id"] == "arm_monitor_state@v0.2")
      .unwrap()["descriptor"]
      .clone();
    let mut schema: Value = serde_json::from_str(include_str!(
      "../../../contract/foundation/schemas/node/arm_monitor_state.v0.2.schema.json"
    ))
    .unwrap();
    // This schema has no references. Canonical embedding removes document
    // identifiers; use the same resolved descriptor rather than a second schema.
    schema.as_object_mut().unwrap().remove("$id");
    schema.as_object_mut().unwrap().remove("$schema");
    descriptor["schema"] = schema;
    Datatype::from_shared_descriptor(descriptor).unwrap()
  }
}
struct PoolReader;
impl Node for PoolReader {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":"eos.software.test.pool_reader@v0.2","implementation":{"kind":"native_plugin","abi":"isos_node_v1","library":"lib/reader.so"}})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.input_with::<ArmObservation>(
      "reading",
      PortOptions {
        data_class: "observation".into(),
        required: false,
        ..PortOptions::default()
      },
    )?;
    setup.output_with::<Sample>(
      "result",
      PortOptions {
        transport: "unix_socket".into(),
        data_class: "state".into(),
        required: false,
        cardinality: "many".into(),
        contract: Some(PortContract {
          owner: "eos".into(),
          id: "example.result.protocol".into(),
          version: "1".into(),
        }),
      },
    )
  }
  fn create(_: Config, _: Runtime) -> Result<Self> {
    Ok(Self)
  }
  fn input(&mut self, _: &str, _: Value) -> Result<()> {
    Ok(())
  }
}
#[test]
fn canonical_observation_port_preserves_pool_contract_and_explicit_options() {
  let definition = CompiledNode::compile::<PoolReader>().unwrap();
  let input = &definition.metadata()["inputs"][0];
  for (key, expected) in [
    ("data_type", json!("arm_monitor_state@v0.2")),
    ("data_class", json!("observation")),
    ("transport", json!("in_process")),
    ("delivery_mode", json!("event")),
    ("cardinality", json!("one")),
    ("required", json!(false)),
  ] {
    assert_eq!(input[key], expected);
  }
  assert_eq!(
    input["contract"],
    json!({"owner":"eos","id":"arm_monitor_state@v0.2","version":"0.2"})
  );
  let output = &definition.metadata()["outputs"][0];
  assert_eq!(output["data_class"], "state");
  assert_eq!(output["cardinality"], "many");
  assert_eq!(output["required"], false);
  assert_eq!(
    output["contract"],
    json!({"owner":"eos","id":"example.result.protocol","version":"1"})
  );
  assert_eq!(
    definition.metadata()["bridge"]["outputs"],
    json!(["result"])
  );
  let schema: Value = serde_json::from_str(include_str!(
    "../../../contract/foundation/schemas/graph/node-type.v3.schema.json"
  ))
  .unwrap();
  jsonschema::validator_for(&schema)
    .unwrap()
    .validate(definition.metadata())
    .unwrap();
  let mut registry = Registry::with_canonical([ArmObservation::datatype()]).unwrap();
  registry.insert(definition.clone()).unwrap();
  assert_eq!(registry.metadata()[0], *definition.metadata());
  // The canonical observation descriptor is referenced, not republished by the
  // package's data_types; the independent result payload remains a local type.
  let root = std::env::temp_dir().join(format!("eos-sdk-options-{}", std::process::id()));
  std::fs::create_dir_all(&root).unwrap();
  let library = root.join("fixture.so");
  std::fs::write(&library, b"\x7fELFfixture").unwrap();
  let stage = root.join("stage");
  export_native(
    &definition,
    &json!({"id":"example/reader","version":"0.2.3"}),
    &library,
    &stage,
  )
  .unwrap();
  let sidecar: Value =
    serde_json::from_slice(&std::fs::read(stage.join("node-types.json")).unwrap()).unwrap();
  assert_eq!(sidecar["node_types"][0], *definition.metadata());
  assert_eq!(sidecar["data_types"].as_array().unwrap().len(), 1);
  assert_eq!(sidecar["data_types"][0]["id"], Sample::datatype().id);
  std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn unsupported_port_options_and_malformed_contracts_reject() {
  for options in [
    PortOptions {
      transport: "http".into(),
      ..PortOptions::default()
    },
    PortOptions {
      transport: "none".into(),
      ..PortOptions::default()
    },
    PortOptions {
      data_class: "configuration".into(),
      ..PortOptions::default()
    },
    PortOptions {
      cardinality: "unbounded".into(),
      ..PortOptions::default()
    },
    PortOptions {
      contract: Some(PortContract {
        owner: " ".into(),
        id: "sample".into(),
        version: "0.2".into(),
      }),
      ..PortOptions::default()
    },
    PortOptions {
      contract: Some(PortContract {
        owner: "eos".into(),
        id: "".into(),
        version: "0.2".into(),
      }),
      ..PortOptions::default()
    },
    PortOptions {
      contract: Some(PortContract {
        owner: "eos".into(),
        id: "sample".into(),
        version: "".into(),
      }),
      ..PortOptions::default()
    },
  ] {
    assert!(Setup::default()
      .input_with::<Sample>("sample", options.clone())
      .is_err());
    assert!(Setup::default()
      .output_with::<Sample>("sample", options)
      .is_err());
  }
  assert!(serde_json::from_value::<PortContract>(
    json!({"owner":"eos","id":"sample","version":"0.2","unknown":true})
  )
  .is_err());
  assert!(serde_json::from_value::<PortContract>(json!({"owner":"eos","id":"sample"})).is_err());
  let defaults = CompiledNode::compile::<Echo>().unwrap();
  assert_eq!(defaults.metadata()["inputs"][0]["data_class"], "event");
  assert_eq!(defaults.metadata()["inputs"][0]["transport"], "in_process");
  assert_eq!(defaults.metadata()["inputs"][0]["required"], true);
  assert_eq!(defaults.metadata()["inputs"][0]["cardinality"], "one");
}

#[test]
fn local_datatype_identity_matches_core_contribution_rules() {
  let router = Router::new(1);
  for identity in [
    "",
    "reading@v0.2",
    "vendor.reading",
    "vendor.reading@0.2",
    "vendor.reading@v1",
    "vendor.reading@v0.2.3",
    "vendor.reading@v-1.2",
    "vendor.reading@v.2",
    "vendor.reading@v1.",
    "vendor.reading@v١.2",
    ".vendor.reading@v0.2",
    "vendor..reading@v0.2",
    "vendor.reading name@v0.2",
    "vendor/reading@v0.2",
  ] {
    let datatype = Datatype::local(identity, json!({"type":"object"}), 64);
    assert!(
      router.publisher("invalid", datatype).is_err(),
      "unexpectedly accepted {identity:?}"
    );
  }
  for identity in ["vendor.reading@v0.2", "Vendor-name.reading_Value@v12.3"] {
    assert!(router
      .publisher(
        identity,
        Datatype::local(identity, json!({"type":"object"}), 64)
      )
      .is_ok());
  }
  // Root-owned canonical identities retain their established single segment;
  // the same spelling cannot be introduced as a new local package datatype.
  let canonical = ArmObservation::datatype();
  assert!(router.publisher("canonical", canonical).is_ok());
  assert!(router
    .publisher(
      "local_canonical",
      Datatype::local("arm_monitor_state@v0.2", json!({"type":"object"}), 64)
    )
    .is_err());
}

#[test]
fn dispatcher_capability_requires_declared_receipt_and_fences_retained_handles() {
  struct DispatchNode {
    runtime: Runtime,
  }
  impl Node for DispatchNode {
    type Settings = Config;
    fn metadata() -> Value {
      json!({"id":"eos.software.test.dispatch@v0.2"})
    }
    fn declare(setup: &mut Setup) -> Result<()> {
      setup.input::<Sample>("sample")?;
      setup.output::<Sample>("receipt")?;
      setup.dispatcher("receipt")
    }
    fn create(_: Config, runtime: Runtime) -> Result<Self> {
      Ok(Self { runtime })
    }
    fn input(&mut self, _: &str, value: Value) -> Result<()> {
      self.runtime.dispatch(value)
    }
  }
  let plain = CompiledNode::compile::<Echo>().unwrap();
  let runtime = Runtime::new(&plain, Router::new(1), "plain").unwrap();
  assert!(runtime.with_dispatcher(Arc::new(|_, _| Ok(()))).is_err());
  let definition = CompiledNode::compile::<DispatchNode>().unwrap();
  let calls = Arc::new(AtomicUsize::new(0));
  let observed = calls.clone();
  let runtime = Runtime::new(&definition, Router::new(1), "dispatch")
    .unwrap()
    .with_dispatcher(Arc::new(move |_, port| {
      assert_eq!(port, "receipt");
      observed.fetch_add(1, Ordering::SeqCst);
      Ok(())
    }))
    .unwrap();
  let retained = runtime.clone();
  let mut host = definition.instantiate(json!({}), runtime).unwrap();
  host.start().unwrap();
  host.input("sample", json!({"value":1})).unwrap();
  assert_eq!(calls.load(Ordering::SeqCst), 1);
  host.stop().unwrap();
  assert!(retained.dispatch(json!({"value":2})).is_err());
  assert_eq!(calls.load(Ordering::SeqCst), 1);
}
