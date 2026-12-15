//! Resolve public hardware metadata from the same validated profile used by EOS.
use crate::{NodeKind, NodeTypeRegistry, Profile, ProfileError, capability, pool};
use serde_json::{Value, json};
use std::collections::BTreeMap;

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
      let Some(result) = capability::resolve(profile, registry, node)? else {
        continue;
      };

      for mut control in result["controls"].as_array().into_iter().flatten().cloned() {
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
