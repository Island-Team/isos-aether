//! Built-in IsOS nodes compiled from one authored module per graph capability.
mod contracts;
use isos_node_sdk::{CompiledNode, Result, SdkError};
use serde_json::Value;

/// Concrete workbench hosts remain owner adapters, separate from transport.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Host {
  Button,
  Text,
  Camera,
  CameraControl,
  Model,
}

include!(concat!(env!("OUT_DIR"), "/node_modules.rs"));
include!(concat!(env!("OUT_DIR"), "/node_registry.rs"));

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
