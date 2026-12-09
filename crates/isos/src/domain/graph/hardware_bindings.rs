//! Admit hardware references and project private package selectors.

mod registry;

use super::graph_contract::Diagnostic;
use registry::{Locator, Registry, legacy_locator};
use crate::domain::packages::{self, VerifiedPackage};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const INVENTORY_PATH: &str = "core-setup/hardware-inventory.json";

#[derive(Debug, Serialize)]
pub(crate) struct Binding<'a> {
  robot_id: &'a str,
  hardware_id: &'a str,
  locator: Locator<'a>,
  nodes: Vec<&'a str>,
}

impl Binding<'_> {
  pub(crate) fn contains_node(&self, node: &str) -> bool {
    self.nodes.contains(&node)
  }

  pub(crate) fn inspection(&self) -> Value {
    serde_json::json!({
      "reference": format!("{}/{}", self.robot_id, self.hardware_id),
      "robot_id": self.robot_id,
      "hardware_id": self.hardware_id,
      "eos_instance": self.locator.eos_instance,
      "package": {"id": self.locator.package_id, "version": self.locator.package_version},
      "service_instance": self.locator.service_instance,
      "nodes": self.nodes
    })
  }
}

fn problem(node: &str, code: &'static str, message: &'static str) -> Diagnostic {
  Diagnostic {
    path: format!(
      "/nodes/{}/hardware_id",
      node.replace('~', "~0").replace('/', "~1")
    ),
    code,
    message: message.into(),
    context: Default::default(),
  }
}

fn selection<'a>(
  path: &str,
  instance: &'a str,
  robot: &'a str,
  node: &'a Value,
  registry: &Registry<'a>,
) -> Result<Option<Locator<'a>>, Diagnostic> {
  let legacy = legacy_locator(instance, node);
  let Some(id) = node["hardware_id"].as_str() else {
    return Ok(legacy);
  };
  let Some(reference) = registry.get(&(robot, id)) else {
    return Ok(legacy);
  };
  if reference.eos_instance != instance
    || node["adapter"]["package"]["id"] != reference.package_id
    || node["adapter"]["package"]["version"] != reference.package_version
    || node["adapter"]["settings"]["service_instance"] != reference.service_instance
    || node["adapter"]["settings"]
      .get("device_id")
      .is_some_and(|id| id != reference.device_selector)
  {
    return Err(problem(
      path,
      "ambiguous_hardware_binding",
      "node adapter settings disagree with the robot hardware reference",
    ));
  }
  Ok(Some(reference.clone()))
}

/// The options view consumes a validated graph and can report the effective
/// selection without writing it into the saved node.
pub(super) fn effective_device<'a>(
  graph: &'a Value,
  path: &str,
  node: &'a Value,
) -> Option<&'a str> {
  if let Some(id) = node["hardware_id"].as_str()
    && let Some(instance) = path
      .strip_prefix("eos/")
      .and_then(|path| path.split('/').next())
    && let Some(robot) = graph["eos_instances"][instance]["robot_id"].as_str()
    && let Some(device) = graph["robots"][robot]["hardware"][id]["device_id"].as_str()
  {
    return Some(device);
  }
  node["adapter"]["settings"]["device_id"].as_str()
}

/// Hydrate the private selector only when projecting a saved node for an owner.
pub(super) fn materialize_device(node: &mut Value, binding: &Binding<'_>) {
  node["adapter"]["settings"]["device_id"] =
    Value::String(binding.locator.device_selector.to_owned());
}

/// Only a graph with an authored registry opts into normalization on save.
pub(crate) fn complete_saved_draft(graph: &mut Value) -> Result<(), Diagnostic> {
  if graph["robots"]
    .as_object()
    .is_some_and(|robots| robots.values().any(|robot| robot.get("hardware").is_some()))
  {
    allocate_draft(graph)?;
  }
  Ok(())
}

/// Assign missing identities in an authored draft. Check and Apply never use it.
pub(crate) fn allocate_draft(graph: &mut Value) -> Result<(), Diagnostic> {
  let inventory = inventory(graph)?;
  let canonical = registry::parse(graph)?;
  let mut used = BTreeSet::new();
  let mut devices = BTreeMap::new();
  for binding in inventory.values() {
    used.insert((binding.robot_id, binding.hardware_id.to_owned()));
    devices.insert(
      (binding.robot_id, binding.locator.clone()),
      binding.hardware_id.to_owned(),
    );
  }
  for ((robot, id), device) in canonical {
    used.insert((robot, id.to_owned()));
    devices.insert((robot, device), id.to_owned());
  }
  let mut assigned = Vec::new();
  for (path, node) in graph["nodes"].as_object().into_iter().flatten() {
    if node.get("hardware_id").is_some() {
      continue;
    }
    let parts: Vec<_> = path.split('/').collect();
    let ["eos", instance, "hardware", group, _] = parts.as_slice() else {
      continue;
    };
    if !super::multi_eos::segment(group) {
      continue;
    }
    let Some(robot) = graph["eos_instances"][instance]["robot_id"]
      .as_str()
      .filter(|id| graph["robots"][id].is_object())
    else {
      continue;
    };
    let Some(locator) = legacy_locator(instance, node) else {
      continue;
    };
    let id = devices.entry((robot, locator)).or_insert_with(|| {
      let stem = if *group == "manipulator" {
        "arm"
      } else {
        group
      };
      // Leave room for the ASCII index within the graph identifier bound,
      // including for exceptionally long package group names.
      let stem = &stem[..stem.len().min(28)];
      for index in 0..=used.len() {
        let candidate = format!("{stem}-{index}");
        if used.insert((robot, candidate.clone())) {
          return candidate;
        }
      }
      unreachable!("one more candidate than reserved IDs");
    });
    assigned.push((path.clone(), id.clone()));
  }
  let declared: Vec<_> = devices
    .into_iter()
    .map(|((robot, locator), id)| (robot.to_owned(), id, locator.entry()))
    .collect();
  for (path, id) in assigned {
    graph["nodes"][path]["hardware_id"] = Value::String(id);
  }
  for (robot, id, entry) in declared {
    graph["robots"][robot]["hardware"][id] = entry;
  }
  for node in graph["nodes"]
    .as_object_mut()
    .into_iter()
    .flat_map(|nodes| nodes.values_mut())
  {
    if node["hardware_id"].is_string()
      && let Some(settings) = node["adapter"]["settings"].as_object_mut()
    {
      settings.remove("device_id");
    }
  }
  Ok(())
}

pub(crate) fn inventory(graph: &Value) -> Result<BTreeMap<String, Binding<'_>>, Diagnostic> {
  let registry = registry::parse(graph)?;
  let mut result = BTreeMap::<String, Binding<'_>>::new();
  let mut selected_devices = BTreeSet::new();
  for (path, node) in graph["nodes"].as_object().into_iter().flatten() {
    let Some(hardware_id) = node.get("hardware_id") else {
      continue;
    };
    let Some(hardware_id) = hardware_id
      .as_str()
      .filter(|id| super::multi_eos::segment(id))
    else {
      return Err(problem(
        path,
        "invalid_hardware_id",
        "hardware_id must be a canonical graph identifier",
      ));
    };
    let parts: Vec<_> = path.split('/').collect();
    let ["eos", eos_instance, "hardware", _, _] = parts.as_slice() else {
      return Err(problem(
        path,
        "invalid_hardware_binding",
        "hardware_id requires an EOS hardware node",
      ));
    };
    let robot_id = graph["eos_instances"][eos_instance]["robot_id"]
      .as_str()
      .filter(|id| graph["robots"][id].is_object())
      .ok_or_else(|| {
        problem(
          path,
          "invalid_hardware_binding",
          "hardware requires an existing robot",
        )
      })?;
    if graph["robots"][robot_id].get("hardware").is_some()
      && !registry.contains_key(&(robot_id, hardware_id))
    {
      return Err(problem(
        path,
        "unresolved_hardware_binding",
        "hardware reference is absent from the robot registry",
      ));
    }
    let Some(locator) = selection(path, eos_instance, robot_id, node, &registry)? else {
      return Err(problem(
        path,
        "unresolved_hardware_binding",
        "hardware_id requires a selected package service and device selector",
      ));
    };
    let reference = format!("{robot_id}/{hardware_id}");
    if let Some(binding) = result.get_mut(&reference) {
      if binding.locator != locator {
        return Err(problem(
          path,
          "ambiguous_hardware_binding",
          "one hardware reference selects different package service devices",
        ));
      }
      binding.nodes.push(path);
    } else {
      if !selected_devices.insert((robot_id, locator.clone())) {
        return Err(problem(
          path,
          "ambiguous_hardware_binding",
          "one package service device has multiple hardware references",
        ));
      }
      result.insert(
        reference,
        Binding {
          robot_id,
          hardware_id,
          locator,
          nodes: vec![path],
        },
      );
    }
  }
  Ok(result)
}

pub(super) fn verify_command_owners(
  graph: &Value,
  claimed: &BTreeSet<String>,
  inventory: &BTreeMap<String, Binding<'_>>,
) -> Result<(), Diagnostic> {
  let registry = registry::parse(graph)?;
  let explicit_devices: BTreeSet<_> = registry
    .values()
    .chain(inventory.values().map(|binding| &binding.locator))
    .collect();
  let mut devices = BTreeSet::new();
  for path in claimed {
    let node = &graph["nodes"][path];
    let Some(instance) = path.split('/').nth(1) else {
      continue;
    };
    let robot = graph["eos_instances"][instance]["robot_id"]
      .as_str()
      .unwrap_or_default();
    let Some(locator) = selection(path, instance, robot, node, &registry)? else {
      continue;
    };
    if explicit_devices.contains(&locator) && !devices.insert(locator) {
      return Err(problem(
        path,
        "duplicate_hardware_command_owner",
        "aliases of one hardware service device cannot both have Dispatcher command bindings",
      ));
    }
  }
  Ok(())
}

/// Read only settings the service declaration selects for the device.
pub(crate) fn selected_node_settings(node: &Value, fields: &[String]) -> Value {
  Value::Object(
    fields
      .iter()
      .map(|field| (field.clone(), node["settings"][field].clone()))
      .collect(),
  )
}

pub(crate) fn verify(graph: &Value, packages: &[VerifiedPackage]) -> Result<(), Diagnostic> {
  let mut legacy_aliases = BTreeMap::<Locator<'_>, Vec<(&str, &Value)>>::new();
  for (path, node) in graph["nodes"].as_object().into_iter().flatten() {
    if node.get("hardware_id").is_none()
      && let Some(instance) = path
        .strip_prefix("eos/")
        .and_then(|path| path.split('/').next())
      && let Some(device) = legacy_locator(instance, node)
    {
      legacy_aliases.entry(device).or_default().push((path, node));
    }
  }
  for binding in inventory(graph)?.values() {
    let locator = &binding.locator;
    let selected_service = packages
      .iter()
      .find(|package| {
        package.release.id == locator.package_id
          && package.release.version == locator.package_version
      })
      .and_then(|package| {
        let contributions = package.release.node_contributions.as_ref()?;
        let service = contributions
          .runtime_services
          .iter()
          .find(|service| service.config_service_type == locator.service_instance)?;
        Some((package, service))
      });
    let mut required_settings = None;
    for path in &binding.nodes {
      let Some((package, service)) = selected_service else {
        return Err(problem(
          path,
          "unresolved_hardware_binding",
          "the verified package does not provide the selected service",
        ));
      };
      let node = &graph["nodes"][path];
      let node_type = node["node_type"].as_str().unwrap_or_default();
      if !service
        .node_types
        .iter()
        .any(|declared| declared == node_type)
        || locator.device_selector.len() > 128
        || (node_type == "eos.hardware.camera.device@v0.2"
          && !packages::camera_source_declared(
            package,
            node_type,
            locator.service_instance,
            locator.device_selector,
          ))
      {
        return Err(problem(
          path,
          "unresolved_hardware_binding",
          "the verified service does not provide the selected device or node type",
        ));
      }
      service.check_selected_node_settings(node).map_err(|_| {
        problem(
          path,
          "unresolved_hardware_binding",
          "required service node settings are missing or invalid",
        )
      })?;
      if let Some(fields) = service.required_node_settings.get(node_type) {
        let settings = selected_node_settings(node, fields);
        if required_settings
          .as_ref()
          .is_some_and(|existing| existing != &settings)
        {
          return Err(problem(
            path,
            "ambiguous_hardware_binding",
            "nodes sharing a hardware reference must agree on selected service settings",
          ));
        }
        required_settings = Some(settings);
      }
    }
    if let Some(((_, service), aliases)) = selected_service.zip(legacy_aliases.get(locator)) {
      let mut selected = aliases.iter().filter(|(_, node)| {
        node["node_type"]
          .as_str()
          .is_some_and(|kind| service.required_node_settings.contains_key(kind))
      });
      if let Some((path, _)) = selected.nth(usize::from(required_settings.is_none())) {
        return Err(problem(
          path,
          "ambiguous_hardware_binding",
          "service settings for one device require the same explicit hardware reference on all aliases",
        ));
      }
    }
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  const CONTROL: &str = "eos/primary/hardware/manipulator/right-arm";
  const OBSERVER: &str = "eos/primary/hardware/manipulator/right-observer";
  const SECOND: &str = "eos/primary/hardware/manipulator/left-arm";

  fn demo() -> Value {
    serde_json::from_str(include_str!(
      "../../../../../config/graph-pool/demo-mujoco.nodes.json"
    ))
    .unwrap()
  }

  fn legacy_demo() -> Value {
    let mut graph = demo();
    let registry = graph["robots"]["default"]
      .as_object_mut()
      .unwrap()
      .remove("hardware")
      .unwrap();
    for node in graph["nodes"].as_object_mut().unwrap().values_mut() {
      if let Some(id) = node["hardware_id"].as_str() {
        node["adapter"]["settings"]["device_id"] = registry[id]["device_id"].clone();
      }
    }
    graph
  }

  #[test]
  fn demo_hardware_identity_survives_save_and_is_private_to_isos() {
    let graph = demo();
    let bindings = inventory(&graph).unwrap();
    assert_eq!(bindings.len(), 8);
    let arm = &bindings["default/arm-0"];
    assert_eq!(arm.inspection()["nodes"], json!([CONTROL]));
    assert!(arm.inspection().get("locator").is_none());
    let internal = super::super::graph_contract::to_internal(&graph).unwrap();
    let saved = super::super::graph_contract::to_flat(&internal).unwrap();
    assert_eq!(saved["nodes"][CONTROL]["hardware_id"], "arm-0");
    assert!(
      saved["nodes"][CONTROL]["adapter"]["settings"]
        .get("device_id")
        .is_none()
    );
    assert_eq!(
      saved["robots"]["default"]["hardware"],
      graph["robots"]["default"]["hardware"]
    );
    let owner = super::super::multi_eos::eos_owner_projection(&internal, "primary").unwrap();
    let node =
      &owner["cores"]["eos"]["layers"]["hardware"]["groups"]["manipulator"]["nodes"]["right-arm"];
    assert!(node.get("hardware_id").is_none());
    assert_eq!(
      node["adapter"]["settings"]["device_id"],
      "robocasa/arm/right-arm"
    );
  }

  #[test]
  fn shared_device_and_two_independent_package_selectors() {
    let mut graph = legacy_demo();
    graph["nodes"][OBSERVER] = graph["nodes"][CONTROL].clone();
    graph["nodes"][SECOND] = graph["nodes"][CONTROL].clone();
    graph["nodes"][SECOND]["adapter"]["package"]["id"] = json!("vendor/independent-hardware");
    graph["nodes"][SECOND]["hardware_id"] = json!("arm-1");
    let bindings = inventory(&graph).unwrap();
    assert_eq!(bindings["default/arm-0"].nodes, vec![CONTROL, OBSERVER]);
    assert_eq!(bindings["default/arm-1"].nodes, vec![SECOND]);
    graph["nodes"][SECOND]["hardware_id"] = json!("arm-0");
    assert_eq!(
      inventory(&graph).unwrap_err().code,
      "ambiguous_hardware_binding"
    );
    graph["nodes"][SECOND]["adapter"]["package"] =
      graph["nodes"][CONTROL]["adapter"]["package"].clone();
    graph["nodes"][SECOND]["hardware_id"] = json!("arm-1");
    assert_eq!(
      inventory(&graph).unwrap_err().code,
      "ambiguous_hardware_binding"
    );
  }

  #[test]
  fn draft_allocation_preserves_authored_ids_and_reuses_the_exact_device() {
    let mut graph = legacy_demo();
    graph["nodes"][OBSERVER] = graph["nodes"][CONTROL].clone();
    graph["nodes"][SECOND] = graph["nodes"][CONTROL].clone();
    graph["nodes"][SECOND]["adapter"]["settings"]["device_id"] = json!("other-arm");
    for path in [OBSERVER, SECOND] {
      graph["nodes"][path]
        .as_object_mut()
        .unwrap()
        .remove("hardware_id");
    }
    allocate_draft(&mut graph).unwrap();
    assert_eq!(graph["nodes"][CONTROL]["hardware_id"], "arm-0");
    assert_eq!(graph["nodes"][OBSERVER]["hardware_id"], "arm-0");
    assert_eq!(graph["nodes"][SECOND]["hardware_id"], "arm-1");
    assert_eq!(
      graph["robots"]["default"]["hardware"]["arm-1"]["device_id"],
      "other-arm"
    );
    assert!(
      graph["nodes"][SECOND]["adapter"]["settings"]
        .get("device_id")
        .is_none()
    );
    let assigned = graph.clone();
    allocate_draft(&mut graph).unwrap();
    assert_eq!(graph, assigned);
  }

  #[test]
  fn saving_a_registry_graph_assigns_only_new_devices() {
    let mut graph = demo();
    let mut template = legacy_demo()["nodes"][CONTROL].clone();
    template.as_object_mut().unwrap().remove("inputs");
    template.as_object_mut().unwrap().remove("hardware_id");
    graph["nodes"][OBSERVER] = template.clone();
    template["adapter"]["settings"]["device_id"] = json!("other-arm");
    graph["nodes"][SECOND] = template;
    complete_saved_draft(&mut graph).unwrap();
    assert_eq!(graph["nodes"][CONTROL]["hardware_id"], "arm-0");
    assert_eq!(graph["nodes"][OBSERVER]["hardware_id"], "arm-0");
    assert_eq!(graph["nodes"][SECOND]["hardware_id"], "arm-1");
    assert_eq!(
      graph["robots"]["default"]["hardware"]["arm-1"]["device_id"],
      "other-arm"
    );
    assert!(
      graph["nodes"][SECOND]["adapter"]["settings"]
        .get("device_id")
        .is_none()
    );
    let original = legacy_demo();
    let mut legacy = original.clone();
    complete_saved_draft(&mut legacy).unwrap();
    assert_eq!(legacy, original);
  }

  #[test]
  fn shared_hardware_can_have_only_one_dispatcher_command_target() {
    let mut graph = legacy_demo();
    let dispatcher = "eos/primary/dispatcher/parts/control";
    graph["nodes"][OBSERVER] = graph["nodes"][CONTROL].clone();
    graph["nodes"][OBSERVER]
      .as_object_mut()
      .unwrap()
      .remove("inputs");
    assert!(super::super::graph_contract::to_internal(&graph).is_ok());
    graph["nodes"][dispatcher]["settings"]["parts"]
      .as_array_mut()
      .unwrap()
      .push(json!({
        "port": "second_arm", "hardware_node": OBSERVER, "hardware_input": "command"
      }));
    graph["nodes"][OBSERVER]["inputs"]["command"] =
      json!({"node":dispatcher,"output":"second_arm"});
    for explicit in [true, false] {
      if !explicit {
        graph["nodes"][OBSERVER]
          .as_object_mut()
          .unwrap()
          .remove("hardware_id");
      }
      assert_eq!(
        super::super::graph_contract::to_internal(&graph)
          .unwrap_err()
          .code,
        "duplicate_hardware_command_owner"
      );
    }
    graph["nodes"][SECOND] = graph["nodes"][CONTROL].clone();
    graph["nodes"][SECOND]
      .as_object_mut()
      .unwrap()
      .remove("inputs");
    graph["nodes"][CONTROL]
      .as_object_mut()
      .unwrap()
      .remove("hardware_id");
    assert_eq!(
      super::super::graph_contract::to_internal(&graph)
        .unwrap_err()
        .code,
      "duplicate_hardware_command_owner"
    );
  }

  #[test]
  fn source_pin_matches_the_verified_slot_and_declared_service() {
    let graph = demo();
    let package = |version: &str| VerifiedPackage {
      root: Default::default(),
      store: Default::default(),
      sidecar: None,
      release: serde_json::from_value(json!({
        "contract": "fixture", "schema_version": "0.2.2",
        "id": "island/mujoco-sim", "kind": "hardware", "version": version,
        "source_commit": "fixture", "assets": [],
        "node_contributions": {
          "runtime_services": [{
            "id": "simulator", "entrypoint": "fixture",
            "config_service_type": "robocasa",
            "node_types": graph["nodes"].as_object().unwrap().values()
              .filter(|node| node["hardware_id"].is_string())
              .map(|node| node["node_type"].clone()).collect::<Vec<_>>()
          }]
        }
      }))
      .unwrap(),
      receipt: serde_json::from_value(json!({
        "schema_version": 1, "id": "island/mujoco-sim", "version": version
      }))
      .unwrap(),
    };
    assert!(verify(&graph, &[package("source")]).is_ok());
    assert_eq!(
      verify(&graph, &[package("0.2.8")]).unwrap_err().code,
      "unresolved_hardware_binding"
    );
    let mut verified = package("source");
    let arm_type = graph["nodes"][CONTROL]["node_type"].as_str().unwrap();
    let service = &mut verified
      .release
      .node_contributions
      .as_mut()
      .unwrap()
      .runtime_services[0];
    service
      .required_node_settings
      .insert(arm_type.to_owned(), vec!["fixture_rate".to_owned()]);
    let mut graph = graph;
    graph["nodes"][OBSERVER] = graph["nodes"][CONTROL].clone();
    graph["nodes"][CONTROL]["settings"]["fixture_rate"] = json!(10);
    graph["nodes"][OBSERVER]["settings"]["fixture_rate"] = json!(10);
    assert!(verify(&graph, std::slice::from_ref(&verified)).is_ok());
    graph["nodes"][OBSERVER]["settings"]["fixture_rate"] = json!(20);
    assert_eq!(
      verify(&graph, std::slice::from_ref(&verified))
        .unwrap_err()
        .code,
      "ambiguous_hardware_binding"
    );
    graph["nodes"][OBSERVER]["settings"]["fixture_rate"] = json!(10);
    graph["nodes"][OBSERVER]
      .as_object_mut()
      .unwrap()
      .remove("hardware_id");
    graph["nodes"][OBSERVER]["adapter"]["settings"]["device_id"] = json!("robocasa/arm/right-arm");
    assert_eq!(
      verify(&graph, &[verified]).unwrap_err().code,
      "ambiguous_hardware_binding"
    );
  }

  #[test]
  fn registry_rejects_missing_conflicting_and_foreign_references() {
    let mut graph = demo();
    graph["nodes"][CONTROL]["hardware_id"] = json!("unknown");
    assert_eq!(
      inventory(&graph).unwrap_err().code,
      "unresolved_hardware_binding"
    );
    graph["nodes"][CONTROL]["hardware_id"] = json!("arm-0");
    graph["nodes"][CONTROL]["adapter"]["settings"]["device_id"] = json!("foreign-device");
    assert_eq!(
      inventory(&graph).unwrap_err().code,
      "ambiguous_hardware_binding"
    );
    graph["nodes"][CONTROL]["adapter"]["settings"]
      .as_object_mut()
      .unwrap()
      .remove("device_id");
    graph["robots"]["default"]["hardware"]["arm-0"]["eos_instance"] = json!("foreign");
    assert_eq!(
      inventory(&graph).unwrap_err().code,
      "invalid_hardware_registry"
    );
  }

  #[test]
  fn malformed_and_unverified_bindings_are_rejected() {
    let mut graph = legacy_demo();
    assert_eq!(
      verify(&graph, &[]).unwrap_err().code,
      "unresolved_hardware_binding"
    );
    graph["nodes"][CONTROL]["adapter"]["settings"]["device_id"] = Value::Null;
    assert_eq!(
      inventory(&graph).unwrap_err().code,
      "unresolved_hardware_binding"
    );
    graph["nodes"][CONTROL]["hardware_id"] = json!("robot/arm-0");
    assert_eq!(inventory(&graph).unwrap_err().code, "invalid_hardware_id");
  }
}
