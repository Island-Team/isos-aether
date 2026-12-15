//! Resolve public hardware metadata from the same validated profile used by EOS.
use crate::{NodeKind, NodeProfile, NodeTypeRegistry, Profile, ProfileError, capability, pool};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub use eos_builtin_nodes::pool::status::robot_profile::TYPE_ID;
pub(crate) fn reservation(profile: &Profile) -> u64 {
  if profile.all_nodes().any(|node| node.node_type == TYPE_ID) {
    2 * eos_builtin_nodes::pool::status::robot_profile::MAX_BYTES as u64
  } else {
    0
  }
}

pub fn fragment(profile: &Profile, registry: &NodeTypeRegistry) -> Result<Value, ProfileError> {
  let core = &profile.cores["eos"];
  let owner = core.instance_id.as_deref().unwrap_or("default");
  let mut devices = Vec::new();
  let mut observations = Vec::new();
  let mut controls = Vec::new();
  let mut data_types = BTreeMap::new();
  for node in profile.all_nodes() {
    let definition = registry.get(&node.node_type).expect("validated node");
    if definition.layer == "hardware" && node.kind != NodeKind::Software {
      devices.push(json!({
        "id":node.path(), "label":node.label, "description":definition.description,
        "node_type":node.node_type, "package":node.package.as_ref().or(node.adapter.package.as_ref()),
        "frame_id":node.frame_id, "joint_names":node.joint_names
      }));
    }
    if pool::is_snapshot(&node.node_type) {
      let selected = match capability::resolve(profile, registry, node)? {
        Some(result) => result["controls"]
          .as_array()
          .expect("resolved capability list")
          .clone(),
        None => legacy_controls(profile, registry, node)?,
      };

      for mut control in selected {
        let type_id = control["data_type"]
          .as_str()
          .expect("resolved command type");
        data_types.insert(type_id.to_owned(), registry.data_type(type_id));
        control
          .as_object_mut()
          .expect("resolved control")
          .remove("schema");
        control["snapshot_node"] = json!(node.path());
        control["observation_pools"] = json!(node
          .resources
          .iter()
          .filter(|(id, _)| control["prerequisites"]
            .as_array()
            .unwrap()
            .contains(&json!(id)))
          .map(|(id, binding)| (id, &binding.pool))
          .collect::<BTreeMap<_, _>>());
        controls.push(control);
      }
    }
  }
  for (id, entry) in &core.pools {
    if entry.kind != pool::PoolKind::Status {
      continue;
    }
    let mut source = entry.source_node.as_str();
    let mut port = entry.source_port.as_str();
    while let Some(writer) = profile
      .node(source)
      .filter(|node| pool::is_ingest(&node.node_type))
    {
      let input = writer.inputs["data"]
        .one()
        .expect("admitted pool writer input");
      source = &input.node;
      port = &input.output;
    }
    data_types.insert(entry.type_id.clone(), registry.data_type(&entry.type_id));
    observations.push(json!({"id":id,"source":source,"port":port,
      "data_type":entry.type_id,"max_age_ms":entry.max_age_ms,"require_source_age":entry.require_source_age}));
  }
  Ok(
    json!({"owner":owner,"devices":devices,"observations":observations,
    "controls":controls,"data_types":data_types.into_values().collect::<Vec<_>>()}),
  )
}

/// Legacy selections describe the existing live snapshot controls. Reconcile
/// their route against the applied Dispatcher and keep authored constraints
/// separate from the registered datatype.
fn legacy_controls(
  profile: &Profile,
  registry: &NodeTypeRegistry,
  reader: &NodeProfile,
) -> Result<Vec<Value>, ProfileError> {
  let Some(controls) = reader
    .settings
    .get("capabilities")
    .and_then(|value| value.get("controls"))
  else {
    return Ok(Vec::new());
  };
  let fail = |reason: &str| ProfileError(format!("{}: {reason}", reader.path()));
  let controls = json!(controls);
  let mut ids = BTreeSet::new();
  controls
    .as_array()
    .ok_or_else(|| fail("legacy capability controls must be an array"))?
    .iter()
    .map(|control| {
      let id = control["id"]
        .as_str()
        .filter(|id| !id.is_empty() && ids.insert(*id))
        .ok_or_else(|| fail("invalid or duplicate legacy capability ID"))?;
      let fail = |reason: &str| fail(&format!("legacy capability {id}: {reason}"));
      let field = |key: &str| {
        control[key]
          .as_str()
          .filter(|value| !value.is_empty())
          .ok_or_else(|| fail(&format!("missing {key}")))
      };
      let part_port = field("part_port")?;
      let capability::CommandBinding {
        dispatcher,
        target,
        port,
        descriptor,
      } = capability::command_binding(
        profile,
        registry,
        field("dispatcher")?,
        part_port,
        "1.0",
        &fail,
      )?;
      if field("node")? != target.path() || field("port")? != port.name {
        return Err(fail("authored target does not match its Dispatcher part"));
      }
      let prerequisites: Vec<String> = control
        .get("prerequisites")
        .map(|value| serde_json::from_value(value.clone()))
        .transpose()
        .map_err(|_| fail("invalid prerequisites"))?
        .unwrap_or_default();
      let mut members = BTreeSet::new();
      if prerequisites
        .iter()
        .any(|member| !reader.resources.contains_key(member) || !members.insert(member))
      {
        return Err(fail("prerequisites must name distinct admitted resources"));
      }
      let schema = &control["schema"];
      if !schema.is_object() || !local_schema(schema) {
        return Err(fail("argument schema must be an object with local references"));
      }
      let validator = island_node_sdk::compiled_data_schema(schema)
        .map_err(|_| fail("invalid argument schema"))?;
      if control.get("stop_payload").is_some_and(|payload| {
        !validator.is_valid(payload) || registry.validate_data_payload(&descriptor.id, payload).is_err()
      }) {
        return Err(fail("documented Stop payload does not match the command schemas"));
      }
      let mut policy = json!({"argument_schema":schema});
      for key in [
        "units",
        "frame",
        "positive_directions",
        "motion",
        "stop_payload",
      ] {
        if let Some(value) = control.get(key) {
          policy[key] = value.clone();
        }
      }
      let description = control["description"].as_str().unwrap_or_default();
      let binding = json!([descriptor, target, dispatcher.path(), part_port, prerequisites, policy]);
      let bytes = serde_json::to_vec(&binding)
        .map_err(|_| fail("capability fingerprint unavailable"))?;
      let digest = format!("{:x}", Sha256::digest(bytes));
      Ok(json!({
        "id":id, "capability":id, "version":descriptor.version, "description":description,
        "stop_semantics":"EOS Dispatcher owns Stop and reports its outcome.",
        "completion_semantics":"Use measured observations to verify physical effects after Dispatcher completion.",
        "completion_checks":[], "data_type":descriptor.id, "max_payload_bytes":descriptor.max_payload_bytes,
        "node":target.path(), "port":port.name, "dispatcher":dispatcher.path(),
        "part_port":part_port, "prerequisites":prerequisites, "binding_digest":digest, "legacy_policy":policy
      }))
    })
    .collect()
}

fn local_schema(value: &Value) -> bool {
  match value {
    Value::Object(fields) => fields.iter().all(|(key, child)| match key.as_str() {
      "$ref" | "$dynamicRef" | "$recursiveRef" => child
        .as_str()
        .is_some_and(|reference| reference.starts_with('#')),
      _ => local_schema(child),
    }),
    Value::Array(items) => items.iter().all(local_schema),
    _ => true,
  }
}
