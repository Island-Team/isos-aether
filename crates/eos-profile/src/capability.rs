//! Resolve deployment-selected capabilities from verified typed actuator ports.
//! This is declaration admission, not live health or permission to release a command.
use std::collections::{BTreeMap, BTreeSet};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use crate::{
  DataClass, DataTypeDescriptor, NodeKind, NodeProfile, NodeTypeRegistry, Port, Profile,
  ProfileError,
};

pub const FEATURE: &str = "protobuf-command-v1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
  dispatcher: String,
  part_port: String,
  #[serde(default)]
  prerequisites: Vec<String>,
}

pub(crate) struct CommandBinding<'a> {
  pub dispatcher: &'a NodeProfile,
  pub target: &'a NodeProfile,
  pub port: &'a Port,
  pub descriptor: &'a DataTypeDescriptor,
}

/// Bind the existing Dispatcher route to its registered target input and datatype.
pub(crate) fn command_binding<'a>(
  profile: &'a Profile,
  registry: &'a NodeTypeRegistry,
  dispatcher: &str,
  part_port: &str,
  version: &str,
  fail: &impl Fn(&str) -> ProfileError,
) -> Result<CommandBinding<'a>, ProfileError> {
  let dispatcher = profile
    .node(dispatcher)
    .filter(|n| crate::is_dispatcher_type(&n.node_type))
    .ok_or_else(|| fail("selected capability Dispatcher is unavailable"))?;
  profile.effective_ports(dispatcher, registry)?;
  let parts = dispatcher.dispatcher_parts();
  let part = parts
    .iter()
    .find(|p| p.get("port").and_then(toml::Value::as_str) == Some(part_port))
    .ok_or_else(|| fail("selected capability part is unavailable"))?;
  let target = part
    .get("hardware_node")
    .and_then(toml::Value::as_str)
    .and_then(|path| profile.node(path))
    .filter(|n| !matches!(n.kind, NodeKind::Software | NodeKind::Camera))
    .ok_or_else(|| fail("selected capability target is not an actuator"))?;
  let port = registry
    .get(&target.node_type)
    .and_then(|d| {
      d.inputs
        .iter()
        .find(|p| part.get("hardware_input").and_then(toml::Value::as_str) == Some(p.name.as_str()))
    })
    .filter(|p| {
      p.data_class == Some(DataClass::Command)
        && p.contract.as_ref().is_some_and(|contract| {
          contract.owner == "isos" && contract.id == p.data_type.id() && contract.version == version
        })
    })
    .ok_or_else(|| {
      fail(&format!(
        "capability requires a registered IsOS {version} command port"
      ))
    })?;
  let descriptor = registry
    .data_type(port.data_type.id())
    .ok_or_else(|| fail("selected capability datatype is unavailable"))?;
  Ok(CommandBinding {
    dispatcher,
    target,
    port,
    descriptor,
  })
}

/// Resolve a selected capability list without accepting authored schemas or URLs.
/// The graph and exact package receipts freeze these bindings at Apply and Run.
pub fn resolve(
  profile: &Profile,
  registry: &NodeTypeRegistry,
  reader: &NodeProfile,
) -> Result<Option<Value>, ProfileError> {
  let Some(bindings) = reader.settings.get("capability_bindings") else {
    return Ok(None);
  };
  let fail = |reason: &str| ProfileError(format!("{}: {reason}", reader.path()));
  if reader
    .settings
    .get("capabilities")
    .is_some_and(|value| value.as_table().is_none_or(|table| !table.is_empty()))
  {
    return Err(fail(
      "capability_bindings cannot override authored capabilities",
    ));
  }
  let bindings: BTreeMap<String, Binding> =
    serde_json::from_value(json!(bindings)).map_err(|_| fail("invalid capability_bindings"))?;
  if bindings.len() > 32 {
    return Err(fail("at most 32 capabilities may be selected"));
  }
  let mut ids = BTreeSet::new();
  let mut controls = Vec::new();
  for (id, binding) in bindings {
    if id.is_empty() || id.len() > 128 || !ids.insert(id.clone()) {
      return Err(fail("invalid or duplicate selected capability ID"));
    }
    let mut prerequisites = BTreeSet::new();
    if binding.prerequisites.len() > 16
      || binding
        .prerequisites
        .iter()
        .any(|id| !reader.resources.contains_key(id) || !prerequisites.insert(id))
    {
      return Err(fail(
        "capability prerequisites must name distinct admitted resources",
      ));
    }
    let CommandBinding {
      dispatcher,
      target,
      port,
      descriptor,
    } = command_binding(
      profile,
      registry,
      &binding.dispatcher,
      &binding.part_port,
      "1.1",
      &fail,
    )?;
    let metadata =
      island_node_sdk::command_metadata(descriptor).map_err(|e| fail(&e.to_string()))?;
    if metadata
      .completion_checks
      .iter()
      .any(|check| !binding.prerequisites.contains(&check.member_id))
    {
      return Err(fail(
        "completion evidence must be an admitted prerequisite resource",
      ));
    }
    for check in &metadata.completion_checks {
      let resource = &reader.resources[&check.member_id];
      let source = profile
        .cores
        .values()
        .find_map(|core| core.pools.get(&resource.pool))
        .and_then(|pool| registry.data_type(&pool.type_id))
        .ok_or_else(|| fail("completion evidence datatype is unavailable"))?;
      let mut field = &source.schema;
      for token in check.pointer[1..].split('/') {
        // v1 evidence addresses named object fields; array-derived metrics and
        // conversions need their own explicit adapter contract.
        let token = token.replace("~1", "/").replace("~0", "~");
        field = &field["properties"][token];
      }
      let expected = &descriptor.schema["properties"][&check.argument]["type"];
      let enum_matches = field["enum"].as_array().is_some_and(|choices| {
        !choices.is_empty()
          && choices.iter().all(|value| match expected.as_str() {
            Some("string") => value.is_string(),
            Some("boolean") => value.is_boolean(),
            Some("integer") => value.as_i64().is_some() || value.as_u64().is_some(),
            Some("number") => value.is_number(),
            _ => false,
          })
      });
      if (field["type"].is_null() && !enum_matches)
        || (!field["type"].is_null() && field["type"] != *expected)
      {
        return Err(fail(
          "completion evidence pointer must resolve to the argument's scalar type",
        ));
      }
    }
    // Include the complete descriptor, selected target and resource requirements;
    // callers compare this identity rather than reconstruct it from model text.
    let digest = format!(
      "{:x}",
      Sha256::digest(
        serde_json::to_vec(&json!([
          descriptor,
          target,
          dispatcher.path(),
          binding.part_port,
          binding.prerequisites
        ]))
        .map_err(|_| fail("capability fingerprint unavailable"))?
      )
    );
    controls.push(json!({
      "id":id, "capability":metadata.capability, "version":descriptor.version,
      "description":metadata.description, "stop_semantics":metadata.stop_semantics,
      "completion_semantics":metadata.completion_semantics,
      "completion_checks":metadata.completion_checks,
      "data_type":descriptor.id, "schema":descriptor.schema, "max_payload_bytes":descriptor.max_payload_bytes,
      "node":target.path(), "port":port.name, "dispatcher":dispatcher.path(),
      "part_port":binding.part_port, "prerequisites":binding.prerequisites,
      "binding_digest":digest
    }));
  }
  controls.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
  let result = json!({"format":"protobuf_capabilities/1", "controls":controls});
  if serde_json::to_vec(&result).map_or(true, |bytes| bytes.len() > 16384) {
    return Err(fail("selected capability descriptions exceed 16384 bytes"));
  }
  Ok(Some(result))
}
