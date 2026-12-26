//! Built-in IsOS nodes compiled from one authored module per graph capability.
mod contracts;
use isos_node_interface::{CompiledNode, Result, SdkError};
use serde_json::Value;

pub const CANVAS_PROJECTION_INTERFACE: &str = "isos.ui.projection.v1";

/// Concrete workbench hosts remain owner adapters, separate from transport.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Host {
  Button,
  SpeakText,
  HearText,
  Camera,
  Model,
}

fn workbench_implementation() -> Value {
  serde_json::json!({"kind":"built_in","interface":"isos.ui.node.v1","version":"1"})
}

pub(crate) struct UiEvent {
  component: &'static str,
  name: &'static str,
  output: &'static str,
  invoke: fn(&Value, Value) -> Result<Value>,
}

impl UiEvent {
  fn presentation(&self) -> Value {
    serde_json::json!({"id":"isos.ui.component","version":"1","kind":"presentation",
      "required":false,"config":{"component":self.component,"event":self.name}})
  }
}

type UiBinding = (&'static str, fn() -> Result<CompiledNode>, UiEvent);

include!(concat!(env!("OUT_DIR"), "/node_modules.rs"));
include!(concat!(env!("OUT_DIR"), "/node_registry.rs"));

/// Resolve an owner-hosted Workbench instance from the generated built-in registry.
pub fn workbench_host(instance: &Value) -> Option<Host> {
  if !instance["package"].is_null() {
    return None;
  }
  let node_type = instance["node_type"].as_str()?;
  hosts()
    .into_iter()
    .find_map(|(id, host)| (id == node_type).then_some(host))
}

/// Use the settings schema of the discovered node for owner-side projections.
fn resolve_workbench_settings(instance: &Value, settings: &Value) -> Result<Value> {
  static NODES: std::sync::LazyLock<Result<Vec<CompiledNode>>> =
    std::sync::LazyLock::new(compiled_nodes);
  let node = NODES
    .as_ref()
    .map_err(|error| SdkError(error.to_string()))?
    .iter()
    .find(|node| instance["node_type"] == node.id())
    .ok_or_else(|| SdkError("unknown Workbench node".into()))?;
  node.resolve_settings(settings)
}

/// Invoke the browser event of one applied, built-in Workbench node.
/// Callers own run/revision admission and delivery of its declared publication.
pub fn dispatch_ui_event(instance: &Value, event: &str, payload: Value) -> Result<Value> {
  if workbench_host(instance).is_none() {
    return Err(SdkError("instance is not a built-in Workbench node".into()));
  }
  let (node_type, compile, binding) = ui_bindings()
    .into_iter()
    .find(|(id, _, binding)| instance["node_type"] == *id && event == binding.name)
    .ok_or_else(|| SdkError("Workbench event is not declared for this instance".into()))?;
  let compiled = compile()?;
  if compiled.id() != node_type {
    return Err(SdkError(
      "Workbench binding does not match its declaration".into(),
    ));
  }
  let empty_settings = serde_json::json!({});
  let settings = compiled.resolve_settings(instance.get("settings").unwrap_or(&empty_settings))?;
  let output = compiled
    .outputs()
    .find(|port| port.name == binding.output)
    .ok_or_else(|| SdkError("Workbench event output is not declared".into()))?;
  let value = (binding.invoke)(&settings, payload)?;
  if serde_json::to_vec(&value)?.len() > output.datatype.max_bytes
    || !isos_node_interface::compiled_data_schema(&output.datatype.schema)?.is_valid(&value)
  {
    return Err(SdkError(
      "Workbench event output violates its datatype".into(),
    ));
  }
  Ok(value)
}

fn checked(node: CompiledNode, layer: &str, group: &str, leaf: &str) -> Result<CompiledNode> {
  let metadata = node.metadata();
  let expected = format!("isos.{layer}.{group}.{leaf}@v");
  if !node.id().starts_with(&expected)
    || metadata["core"] != "isos"
    || metadata["layer"] != layer
    || metadata["group"] != group
  {
    return Err(SdkError(format!(
      "built-in node identity does not match source placement: {}",
      node.id()
    )));
  }
  Ok(node)
}

pub fn declarations() -> Result<Vec<Value>> {
  Ok(
    compiled_nodes()?
      .iter()
      .map(|node| node.metadata().clone())
      .collect(),
  )
}

pub fn bridge_adapters() -> Result<Vec<Value>> {
  Ok(
    compiled_nodes()?
      .iter()
      .filter_map(|node| {
        let metadata = node.metadata();
        metadata["bridge"]["adapter"]
          .as_str()
          .map(|adapter| serde_json::json!({"core":"isos","adapter":adapter,"node_type":node.id()}))
      })
      .collect(),
  )
}

/// A compiled port claims compatibility only through its exact declared protocol.
/// The other endpoint must separately claim the same route at aggregation.
pub fn accepts_route(route: &Value) -> Result<bool> {
  let definitions = compiled_nodes()?;
  for (endpoint, direction, port_key) in [
    ("source_type", "outputs", "output"),
    ("target_type", "inputs", "input"),
  ] {
    let Some(id) = route[endpoint]
      .as_str()
      .filter(|id| id.starts_with("isos."))
    else {
      continue;
    };
    let Some(definition) = definitions.iter().find(|definition| definition.id() == id) else {
      return Ok(false);
    };
    if !definition.metadata()[direction]
      .as_array()
      .into_iter()
      .flatten()
      .any(|port| {
        port["name"] == route[port_key]
          && ["transport", "delivery_mode", "data_type", "contract"]
            .iter()
            .all(|key| port[key] == route[key])
      })
    {
      return Ok(false);
    }
  }
  Ok(true)
}
