//! Saved graph 0.3.1 robot and EOS-instance boundary.
//!
//! EOS node paths have one additional segment naming the owner instance. This
//! module keeps that identity in saved graphs and strips it only when creating
//! the single-owner 0.2.1 projection read by an EOS process.

use super::graph_contract::{Diagnostic, pointer_segment};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use super::edge_admission::{Edge, EdgeReference, PortDirection, PortReference};

pub const MULTI_VERSION: &str = "0.3.1";

fn problem(path: impl Into<String>, code: &'static str, message: impl Into<String>) -> Diagnostic {
  Diagnostic {
    path: path.into(),
    code,
    message: message.into(),
    context: BTreeMap::new(),
  }
}

pub fn is_parts_dispatcher(node: &Value) -> bool {
  is_multi_parts_dispatcher(node) || node["node_type"] == "eos.dispatcher.parts.part@v0.2"
}

pub(crate) fn is_multi_parts_dispatcher(node: &Value) -> bool {
  matches!(
    node["node_type"].as_str(),
    Some("eos.dispatcher.parts.control_event@v0.2" | "eos.dispatcher.parts.control_remote@v0.2")
  )
}

fn dispatcher_parts(node: &Value) -> Vec<Value> {
  if node["node_type"] == "eos.dispatcher.parts.part@v0.2" {
    vec![
      json!({"port":"command","hardware_node":node["settings"]["hardware_node"],"hardware_input":node["settings"]["hardware_input"]}),
    ]
  } else {
    node["settings"]["parts"]
      .as_array()
      .cloned()
      .unwrap_or_default()
  }
}

pub(super) fn segment(value: &str) -> bool {
  !value.is_empty()
    && value.len() <= 48
    && value
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

pub(crate) fn parts(path: &str) -> Option<Vec<&str>> {
  let pieces: Vec<_> = path.split('/').collect();
  let length_ok = if pieces.first() == Some(&"eos") {
    pieces.len() == 5
  } else {
    pieces.len() == 4 && matches!(pieces.first(), Some(&"isos" | &"ei"))
  };
  (length_ok && pieces.iter().all(|piece| segment(piece))).then_some(pieces)
}

fn local_path(path: &str, instance: &str) -> Option<String> {
  let pieces = parts(path)?;
  if pieces[0] != "eos" {
    return Some(path.into());
  }
  (pieces[1] == instance).then(|| format!("eos/{}/{}/{}", pieces[2], pieces[3], pieces[4]))
}

pub(crate) fn source_bindings(binding: &Value) -> Vec<&Value> {
  let sources = binding.get("sources").unwrap_or(binding);
  sources
    .as_array()
    .map(|items| items.iter().collect())
    .unwrap_or_else(|| vec![sources])
}

fn rewrite_sources(
  binding: &mut Value,
  mut rewrite: impl FnMut(&str) -> Option<String>,
) -> Result<(), Diagnostic> {
  let sources = if binding.get("sources").is_some() {
    binding.get_mut("sources").expect("checked source wrapper")
  } else {
    binding
  };
  let mut change = |source: &mut Value| -> Result<(), Diagnostic> {
    if let Some(path) = source.get("node").and_then(Value::as_str) {
      source["node"] = json!(rewrite(path).ok_or_else(|| problem(
        "/nodes",
        "cross_eos_edge",
        "source is outside selected EOS instance"
      ))?);
    }
    Ok(())
  };
  if let Some(items) = sources.as_array_mut() {
    for source in items {
      change(source)?;
    }
  } else {
    change(sources)?;
  }
  Ok(())
}

pub(super) fn single_robot(graph: &Value) -> Result<&str, Diagnostic> {
  let robot = &graph["robot"];
  let id = robot["id"]
    .as_str()
    .filter(|id| segment(id))
    .ok_or_else(|| {
      problem(
        "/robot/id",
        "invalid_robot",
        "robot requires a canonical ID",
      )
    })?;
  if robot["name"]
    .as_str()
    .is_none_or(|name| name.trim().is_empty())
  {
    return Err(problem(
      "/robot/name",
      "invalid_robot",
      "robot requires a nonblank name",
    ));
  }
  Ok(id)
}

pub(crate) fn ei_owner_projection(graph: &Value) -> Result<Value, Diagnostic> {
  let robot_id = single_robot(graph)?;
  Ok(json!({
    "version": "0.2.1",
    "robot": {"id": robot_id, "name": graph["robot"]["name"]},
    "cores": {"ei": graph["cores"]["ei"]},
  }))
}

/// Validate the saved graph and Dispatcher ownership. Retain saved paths for EOS owner projections.
pub fn to_multi_internal(graph: &Value) -> Result<Value, Diagnostic> {
  if graph["version"] != MULTI_VERSION {
    return Err(problem(
      "/version",
      "unsupported_graph_version",
      format!("graph must use {MULTI_VERSION}"),
    ));
  }
  let root = graph
    .as_object()
    .ok_or_else(|| problem("", "invalid_graph", "graph must be an object"))?;
  if let Some(extra) = root.keys().find(|key| {
    !matches!(
      key.as_str(),
      "version" | "robot" | "eos_instances" | "nodes" | "requirements"
    )
  }) {
    return Err(problem(
      format!("/{}", pointer_segment(extra)),
      "invalid_graph",
      "unknown graph field",
    ));
  }
  single_robot(graph)?;
  let instances = graph["eos_instances"].as_object().ok_or_else(|| {
    problem(
      "/eos_instances",
      "invalid_eos_instances",
      "eos_instances must be a map",
    )
  })?;
  for (id, instance) in instances {
    if !segment(id)
      || instance.as_object().is_none_or(|fields| {
        fields
          .keys()
          .any(|key| !matches!(key.as_str(), "pools" | "pool_budget_bytes"))
      })
    {
      return Err(problem(
        format!("/eos_instances/{}", pointer_segment(id)),
        "invalid_eos_instance",
        "EOS instance requires a canonical key and accepts optional pools/pool_budget_bytes",
      ));
    }
  }
  let nodes = graph["nodes"]
    .as_object()
    .ok_or_else(|| problem("/nodes", "invalid_graph", "nodes must be a map"))?;
  let profile_nodes: Vec<_> = nodes
    .iter()
    .filter(|(_, node)| node["node_type"] == eos_lib::ROBOT_PROFILE_NODE)
    .map(|(path, _)| path.as_str())
    .collect();
  if match graph["robot"].get("profile_node") {
    None => !profile_nodes.is_empty(),
    Some(selected) => selected
      .as_str()
      .is_none_or(|path| profile_nodes.as_slice() != [path]),
  } {
    return Err(problem(
      "/robot/profile_node",
      "robot_profile_required",
      "select exactly one existing Robot Profile node, or omit the selection and node",
    ));
  }
  if profile_nodes.is_empty()
    && nodes
      .values()
      .any(|node| node["node_type"] == "ei.mission.command.execute@v0.2")
  {
    return Err(problem(
      "/robot/profile_node",
      "robot_profile_required",
      "Mission Execution requires an applied Robot Profile",
    ));
  }
  // Pool resources are local to one EOS owner. The owning EOS contract validates
  // type, capacity and access semantics after this identity-only boundary.
  for (id, instance) in instances {
    if let Some(pools) = instance.get("pools") {
      let pools = pools.as_object().ok_or_else(|| {
        problem(
          format!("/eos_instances/{}/pools", pointer_segment(id)),
          "invalid_pool_declaration",
          "pools must be a map",
        )
      })?;
      for (pool_id, pool) in pools {
        let pointer = format!(
          "/eos_instances/{}/pools/{}",
          pointer_segment(id),
          pointer_segment(pool_id)
        );
        let source = pool["source_node"].as_str().unwrap_or("");
        if !segment(pool_id)
          || !pool.is_object()
          || !source.starts_with(&format!("eos/{id}/"))
          || local_path(source, id).is_none()
          || !nodes.contains_key(source)
        {
          return Err(problem(
            pointer,
            "invalid_pool_source",
            "pool must name an existing producer in its EOS instance",
          ));
        }
      }
    }
    if instance.get("pool_budget_bytes").is_some_and(|value| {
      value
        .as_u64()
        .is_none_or(|bytes| bytes == 0 || bytes > isize::MAX as u64)
    }) {
      return Err(problem(
        format!("/eos_instances/{}/pool_budget_bytes", pointer_segment(id)),
        "invalid_pool_budget",
        "EOS pool budget must be a positive integer within the platform allocation range",
      ));
    }
  }
  let mut claimed = BTreeSet::new();
  for (path, node) in nodes {
    let pointer = format!("/nodes/{}", pointer_segment(path));
    if path.split('/').count() == 4 && !matches!(path.split('/').next(), Some("isos" | "ei")) {
      return Err(problem(
        &pointer,
        "unsupported_core",
        "node owner must be isos, ei, or an EOS instance",
      ));
    }
    let pieces = parts(path).ok_or_else(|| {
      problem(
        &pointer,
        "invalid_node_path",
        "node path must be four parts, or five for EOS",
      )
    })?;
    if pieces[0] == "eos" && !instances.contains_key(pieces[1]) {
      return Err(problem(
        &pointer,
        "unknown_eos_instance",
        "EOS node names an undeclared instance",
      ));
    }
    if node
      .get("resources")
      .is_some_and(|resources| !resources.is_object() || pieces[0] != "eos")
    {
      return Err(problem(
        format!("{pointer}/resources"),
        "invalid_pool_access",
        "pool resources are a map local to an EOS node; other cores require an export",
      ));
    }
    let placement = if pieces[0] == "eos" {
      &pieces[2..]
    } else {
      &pieces[1..]
    };
    let prefix = format!("{}.{}.{}.", pieces[0], placement[0], placement[1]);
    if !node["node_type"]
      .as_str()
      .is_some_and(|kind| kind.starts_with(&prefix))
    {
      return Err(problem(
        format!("{pointer}/node_type"),
        "node_placement",
        "node type does not match path placement",
      ));
    }
    if node["node_type"] == "eos.dispatcher.arm.delta@v0.2" {
      return Err(problem(
        format!("{pointer}/node_type"),
        "legacy_dispatcher_type",
        "new graphs must use the named parts dispatcher",
      ));
    }
    if !node.is_object() || node.get("id").is_some() {
      return Err(problem(
        &pointer,
        "invalid_node",
        "node must be an object without an id field",
      ));
    }
    if let Some(inputs) = node["inputs"].as_object() {
      for (input, binding) in inputs {
        for source_binding in source_bindings(binding) {
          let source = source_binding["node"].as_str().ok_or_else(|| {
            problem(
              format!("{pointer}/inputs/{}", pointer_segment(input)),
              "invalid_edge",
              "input source must name a node",
            )
          })?;
          let source_parts = parts(source).ok_or_else(|| {
            problem(
              format!("{pointer}/inputs/{}", pointer_segment(input)),
              "invalid_edge",
              "input source path is invalid",
            )
          })?;
          if !nodes.contains_key(source) {
            return Err(problem(
              format!("{pointer}/inputs/{}", pointer_segment(input)),
              "unknown_source",
              "input source does not exist",
            ));
          }
          if pieces[0] == "eos" && source_parts[0] == "eos" && pieces[1] != source_parts[1] {
            return Err(problem(
              format!("{pointer}/inputs/{}", pointer_segment(input)),
              "cross_eos_edge",
              "EOS owner instances cannot share a local edge",
            ));
          }
        }
      }
    }
    if is_parts_dispatcher(node) {
      if pieces[0] != "eos" || placement != ["dispatcher", "parts", pieces[4]] {
        return Err(problem(
          &pointer,
          "invalid_dispatcher_path",
          "parts dispatcher must use eos/<instance>/dispatcher/parts/<id>",
        ));
      }
      if node["node_type"] == "eos.dispatcher.parts.part@v0.2" {
        let settings = &node["settings"];
        if settings.as_object().is_none_or(|fields| {
          fields.keys().any(|key| {
            !matches!(
              key.as_str(),
              "hardware_node" | "hardware_input" | "input_mode" | "directions"
            )
          })
        }) || !matches!(
          settings["input_mode"].as_str(),
          None | Some("direct" | "delta")
        ) || settings
          .get("input_mode")
          .is_some_and(|value| !value.is_string())
          || settings.get("directions").is_some_and(|directions| {
            directions.as_object().is_none_or(|axes| {
              axes.iter().any(|(name, value)| {
                name.is_empty()
                  || value
                    .as_f64()
                    .is_none_or(|direction| direction != -1.0 && direction != 1.0)
              })
            })
          })
        {
          return Err(problem(
            format!("{pointer}/settings"),
            "invalid_part_settings",
            "part requires direct or delta mode and named directions of +1 or -1",
          ));
        }
      }
      let selected = dispatcher_parts(node);
      if selected.is_empty() {
        return Err(problem(
          format!("{pointer}/settings/parts"),
          "invalid_dispatcher_parts",
          "dispatcher requires a nonempty parts array",
        ));
      }
      let mut port_names = BTreeSet::new();
      for (index, part) in selected.iter().enumerate() {
        let at = format!("{pointer}/settings/parts/{index}");
        let port = part["port"].as_str().unwrap_or("");
        let hardware = part["hardware_node"].as_str().unwrap_or("");
        let input = part["hardware_input"].as_str().unwrap_or("");
        if is_multi_parts_dispatcher(node)
          && matches!(port, "request" | "receipt" | "step" | "step_receipt")
        {
          return Err(problem(
            &at,
            "invalid_part_port",
            "request and receipt are reserved Dispatcher control ports",
          ));
        }
        if !segment(port) || !segment(input) || !port_names.insert(port) {
          return Err(problem(
            &at,
            "invalid_part_port",
            "part ports and hardware inputs must have unique canonical names",
          ));
        }
        if part.as_object().is_none_or(|fields| {
          fields.len() != 3
            || !["port", "hardware_node", "hardware_input"]
              .iter()
              .all(|field| fields.contains_key(*field))
        }) {
          return Err(problem(
            &at,
            "invalid_dispatcher_part",
            "part requires port, hardware_node, and hardware_input only",
          ));
        }
        let Some(target_parts) = parts(hardware) else {
          return Err(problem(
            format!("{at}/hardware_node"),
            "invalid_hardware_path",
            "part must name an EOS hardware node",
          ));
        };
        if target_parts[0] != "eos"
          || target_parts[1] != pieces[1]
          || target_parts[2] != "hardware"
          || !nodes.contains_key(hardware)
        {
          return Err(problem(
            format!("{at}/hardware_node"),
            "cross_eos_part",
            "part must be hardware in the dispatcher's EOS instance",
          ));
        }
        if !claimed.insert(hardware.to_owned()) {
          return Err(problem(
            format!("{at}/hardware_node"),
            "duplicate_part_owner",
            "hardware part is assigned to more than one dispatcher",
          ));
        }
        let binding = &nodes[hardware]["inputs"][input];
        if binding["node"] != *path || binding["output"] != port {
          return Err(problem(
            format!("{at}/hardware_input"),
            "part_route_mismatch",
            "hardware input must bind the named dispatcher output",
          ));
        }
      }
      if let Some(inputs) = node.get("inputs") {
        let inputs = inputs.as_object().ok_or_else(|| {
          problem(
            format!("{pointer}/inputs"),
            "invalid_dispatcher_inputs",
            "dispatcher inputs must be an object",
          )
        })?;
        if inputs.keys().any(|port| {
          !port_names.contains(port.as_str())
            && !(is_multi_parts_dispatcher(node) && port == "request")
            && !(node["node_type"] == "eos.dispatcher.parts.control_remote@v0.2" && port == "step")
        }) {
          return Err(problem(
            format!("{pointer}/inputs"),
            "invalid_dispatcher_inputs",
            "dispatcher graph inputs must name a selected part, request, or remote step port",
          ));
        }
      }
    }
    if node["node_type"] == "eos.hardware.status.pool@v0.2" {
      let source = node["settings"]["source_node"].as_str().unwrap_or("");
      let source_parts = parts(source).ok_or_else(|| {
        problem(
          format!("{pointer}/settings/source_node"),
          "invalid_status_source",
          "status source must name an EOS node",
        )
      })?;
      if source_parts[0] != "eos"
        || source_parts[1] != pieces[1]
        || !nodes.contains_key(source)
        || node["settings"]["source_port"]
          .as_str()
          .is_none_or(str::is_empty)
        || node["settings"]["max_age_ms"]
          .as_u64()
          .is_none_or(|age| age == 0)
        || node.get("inputs").is_some()
      {
        return Err(problem(
          format!("{pointer}/settings"),
          "invalid_status_source",
          "status pool must read an existing local EOS observation source without graph inputs",
        ));
      }
    }
  }
  let hardware_inventory = super::hardware_bindings::inventory(graph)?;
  super::hardware_bindings::verify_command_owners(graph, &claimed, &hardware_inventory)?;
  let mut internal = json!({"version":MULTI_VERSION,"robot":graph["robot"],"eos_instances":{},"cores":{"isos":{"layers":{}},"ei":{"layers":{}},"eos":{"layers":{}}}});
  if let Some(requirements) = graph.get("requirements") {
    internal["requirements"] = requirements.clone();
  }
  for (id, instance) in instances {
    internal["eos_instances"][id] = json!({"layers":{}});
    for field in ["pools", "pool_budget_bytes"] {
      if let Some(value) = instance.get(field) {
        internal["eos_instances"][id][field] = value.clone();
      }
    }
  }
  for (path, original) in nodes {
    let pieces = parts(path).expect("validated path");
    let (core, layer, group, id, eos_instance) = if pieces[0] == "eos" {
      ("eos", pieces[2], pieces[3], pieces[4], Some(pieces[1]))
    } else {
      (pieces[0], pieces[1], pieces[2], pieces[3], None)
    };
    let mut node = original.clone();
    node["id"] = json!(id);
    if let Some(instance) = eos_instance {
      internal["eos_instances"][instance]["layers"][layer]["groups"][group]["nodes"][id] = node;
    } else {
      internal["cores"][core]["layers"][layer]["groups"][group]["nodes"][id] = node;
    }
  }
  Ok(internal)
}

/// Render a single EOS instance for existing owner readers. EOS node paths in
/// inputs and part settings become four-part paths local to this owner.
pub fn eos_owner_projection(graph: &Value, instance_id: &str) -> Result<Value, Diagnostic> {
  eos_projection(graph, instance_id, false)
}

/// Keep authored identities when IsOS inspects the graph rather than calling EOS.
pub(crate) fn eos_graph_projection(graph: &Value, instance_id: &str) -> Result<Value, Diagnostic> {
  eos_projection(graph, instance_id, false)
}

/// IsOS's package launcher needs the logical reference to admit shared device
/// configuration. EOS receives the separate owner projection.
pub(crate) fn eos_service_projection(
  graph: &Value,
  instance_id: &str,
) -> Result<Value, Diagnostic> {
  eos_projection(graph, instance_id, true)
}

fn eos_projection(
  graph: &Value,
  instance_id: &str,
  include_hardware_id: bool,
) -> Result<Value, Diagnostic> {
  let saved = if graph.get("nodes").is_some() {
    graph.clone()
  } else {
    to_multi_flat(graph)?
  };
  to_multi_internal(&saved)?;
  let hardware = super::hardware_bindings::inventory(&saved)?;
  if saved["eos_instances"].get(instance_id).is_none() {
    return Err(problem(
      format!("/eos_instances/{}", pointer_segment(instance_id)),
      "unknown_eos_instance",
      "EOS instance does not exist",
    ));
  }
  let robot_id = single_robot(&saved)?;
  let mut projection = json!({"version":"0.2.1","robot":{"id":robot_id,"name":saved["robot"]["name"]},"cores":{"eos":{"instance_id":instance_id,"layers":{}}}});
  if let Some(pools) = saved["eos_instances"][instance_id].get("pools") {
    let mut pools = pools.clone();
    for pool in pools
      .as_object_mut()
      .into_iter()
      .flat_map(|map| map.values_mut())
    {
      if let Some(source) = pool["source_node"].as_str() {
        pool["source_node"] = json!(local_path(source, instance_id).ok_or_else(|| problem(
          format!("/eos_instances/{}/pools", pointer_segment(instance_id)),
          "invalid_pool_source",
          "pool source is outside selected EOS instance"
        ))?);
      }
    }
    projection["cores"]["eos"]["pools"] = pools;
  }
  if let Some(budget) = saved["eos_instances"][instance_id].get("pool_budget_bytes") {
    projection["cores"]["eos"]["pool_budget_bytes"] = budget.clone();
  }
  for (path, original) in saved["nodes"].as_object().into_iter().flatten() {
    if !path.starts_with("eos/") {
      continue;
    }
    let Some(local) = local_path(path, instance_id) else {
      continue;
    };
    let pieces: Vec<_> = local.split('/').collect();
    let mut node = original.clone();
    if let Some(id) = node["hardware_id"].as_str()
      && let Some(binding) = hardware.get(&format!("{robot_id}/{id}"))
    {
      super::hardware_bindings::materialize_device(&mut node, binding);
    }
    if !include_hardware_id {
      node
        .as_object_mut()
        .expect("validated node")
        .remove("hardware_id");
    }
    node["id"] = json!(pieces[3]);
    if let Some(inputs) = node.get_mut("inputs").and_then(Value::as_object_mut) {
      for binding in inputs.values_mut() {
        rewrite_sources(binding, |source| local_path(source, instance_id))?;
      }
    }
    if let Some(bindings) = node
      .pointer_mut("/settings/capability_bindings")
      .and_then(Value::as_object_mut)
    {
      for binding in bindings.values_mut() {
        if let Some(dispatcher) = binding["dispatcher"]
          .as_str()
          .filter(|path| path.split('/').count() == 5)
        {
          let local = local_path(dispatcher, instance_id).ok_or_else(|| {
            problem(
              format!(
                "/nodes/{}/settings/capability_bindings",
                pointer_segment(path)
              ),
              "cross_eos_capability",
              "capability Dispatcher is outside its EOS instance",
            )
          })?;
          binding["dispatcher"] = json!(local);
        }
      }
    }
    if let Some(selected) = node
      .pointer_mut("/settings/parts")
      .and_then(Value::as_array_mut)
    {
      for part in selected {
        if let Some(hardware) = part["hardware_node"].as_str() {
          let local_hardware = local_path(hardware, instance_id).ok_or_else(|| {
            problem(
              format!("/nodes/{}/settings/parts", pointer_segment(path)),
              "cross_eos_part",
              "part is outside EOS instance",
            )
          })?;
          part["hardware_node"] = json!(local_hardware);
        }
      }
    }
    if node["node_type"] == "eos.dispatcher.parts.part@v0.2"
      && let Some(hardware) = node.pointer_mut("/settings/hardware_node")
      && let Some(path) = hardware.as_str()
    {
      *hardware = json!(local_path(path, instance_id).ok_or_else(|| problem(
        "/settings/hardware_node",
        "cross_eos_part",
        "part is outside EOS instance"
      ))?);
    }
    if let Some(source) = node.pointer_mut("/settings/source_node")
      && let Some(path) = source.as_str()
    {
      *source = json!(local_path(path, instance_id).ok_or_else(|| problem(
        format!("/nodes/{}/settings/source_node", pointer_segment(path)),
        "cross_eos_edge",
        "status source is outside EOS instance"
      ))?);
    }
    projection["cores"][pieces[0]]["layers"][pieces[1]]["groups"][pieces[2]]["nodes"][pieces[3]] =
      node;
  }
  let mut vision_sources = std::collections::BTreeMap::new();
  for (path, node) in saved["nodes"].as_object().into_iter().flatten() {
    if !path.starts_with("isos/ui/monitor/") || node["node_type"] != "isos.ui.monitor.camera@v0.2" {
      continue;
    }
    if let [source] = source_bindings(&node["inputs"]["frame"]).as_slice()
      && let (Some(path), Some(port)) = (source["node"].as_str(), source["output"].as_str())
      && path.starts_with("eos/")
      && let Some(local) = local_path(path, instance_id)
    {
      vision_sources.insert(local, port);
    }
  }
  if !vision_sources.is_empty() {
    projection["cores"]["eos"]["vision_sources"] = json!(vision_sources);
  }
  Ok(projection)
}

/// Flatten a validated multi-owner internal graph for saving and projection.
pub fn to_multi_flat(internal: &Value) -> Result<Value, Diagnostic> {
  if internal["version"] != MULTI_VERSION {
    return Err(problem(
      "/version",
      "unsupported_graph_version",
      "multi-owner internal graph requires 0.3.1",
    ));
  }
  let mut saved =
    json!({"version":MULTI_VERSION,"robot":internal["robot"],"eos_instances":{},"nodes":{}});
  if let Some(requirements) = internal.get("requirements") {
    saved["requirements"] = requirements.clone();
  }
  for (id, instance) in internal["eos_instances"].as_object().into_iter().flatten() {
    saved["eos_instances"][id] = json!({});
    for field in ["pools", "pool_budget_bytes"] {
      if let Some(value) = instance.get(field) {
        saved["eos_instances"][id][field] = value.clone();
      }
    }
  }
  for core in ["isos", "ei"] {
    for (layer, layer_value) in internal["cores"][core]["layers"]
      .as_object()
      .into_iter()
      .flatten()
    {
      for (group, group_value) in layer_value["groups"].as_object().into_iter().flatten() {
        for (id, node) in group_value["nodes"].as_object().into_iter().flatten() {
          let mut instance = node.clone();
          instance.as_object_mut().map(|object| object.remove("id"));
          saved["nodes"][format!("{core}/{layer}/{group}/{id}")] = instance;
        }
      }
    }
  }
  for (owner, instance) in internal["eos_instances"].as_object().into_iter().flatten() {
    for (layer, layer_value) in instance["layers"].as_object().into_iter().flatten() {
      for (group, group_value) in layer_value["groups"].as_object().into_iter().flatten() {
        for (id, node) in group_value["nodes"].as_object().into_iter().flatten() {
          let mut profile = node.clone();
          profile.as_object_mut().map(|object| object.remove("id"));
          saved["nodes"][format!("eos/{owner}/{layer}/{group}/{id}")] = profile;
        }
      }
    }
  }
  to_multi_internal(&saved)?;
  Ok(saved)
}

/// Derive exact dispatcher output declarations from selected hardware inputs.
/// The catalog's hardware declaration remains the authority for payload and
/// carrier identity; graph settings supply names and bindings only.
pub fn derived_dispatcher_ports(
  graph: &Value,
  dispatcher_path: &str,
  catalog: &Value,
) -> Result<Map<String, Value>, Diagnostic> {
  to_multi_internal(graph)?;
  let nodes = graph["nodes"].as_object().unwrap();
  let dispatcher = nodes.get(dispatcher_path).ok_or_else(|| {
    problem(
      "/nodes",
      "unknown_dispatcher",
      "dispatcher node does not exist",
    )
  })?;
  if !is_parts_dispatcher(dispatcher) {
    return Err(problem(
      "/nodes",
      "unknown_dispatcher",
      "node is not a parts dispatcher",
    ));
  }
  let mut outputs = Map::new();
  for part in dispatcher_parts(dispatcher) {
    let hardware = &nodes[part["hardware_node"].as_str().unwrap()];
    let definition = catalog["types"]
      .as_array()
      .and_then(|types| {
        types.iter().find(|entry| {
          entry["id"] == hardware["node_type"] && entry.get("package") == hardware.get("package")
        })
      })
      .ok_or_else(|| {
        problem(
          "/types",
          "unknown_hardware_type",
          "hardware type is not registered for its exact package pin",
        )
      })?;
    let input = definition["inputs"]
      .as_array()
      .and_then(|ports| {
        ports
          .iter()
          .find(|port| port["name"] == part["hardware_input"])
      })
      .ok_or_else(|| {
        problem(
          "/types",
          "unknown_hardware_input",
          "selected hardware input is not registered",
        )
      })?;
    if input["data_class"] != "command" || input["transport"] != "in_process" {
      return Err(problem(
        "/types",
        "unsupported_part_input",
        "part input must be a local typed command",
      ));
    }
    if (dispatcher["settings"]["input_mode"] == "delta"
      || dispatcher["settings"]["directions"]
        .as_object()
        .is_some_and(|axes| !axes.is_empty()))
      && (input["data_type"] != "joint_position_command@v0.2"
        || hardware["node_type"] != "eos.hardware.mock.arm@v0.2"
        || hardware.get("package").is_some())
    {
      return Err(problem(
        "/settings/input_mode",
        "unsupported_delta_input",
        "delta mode and axis directions require built-in mock arm joint position hardware",
      ));
    }
    let mut output = input.clone();
    output["name"] = part["port"].clone();
    outputs.insert(part["port"].as_str().unwrap().into(), output);
  }
  Ok(outputs)
}

fn definition<'a>(node: &Value, catalog: &'a Value) -> Option<&'a Value> {
  let mut found = catalog["types"].as_array()?.iter().filter(|entry| {
    entry["id"] == node["node_type"] && entry.get("package") == node.get("package")
  });
  let item = found.next()?;
  found.next().is_none().then_some(item)
}

const POOL_WRITER: &str = "eos.pool.ingest.writer@v0.2";

/// Resolve a writer through its sole graph source, retaining the registered contract.
fn writer_port(
  graph: &Value,
  path: &str,
  catalog: &Value,
  seen: &mut BTreeSet<String>,
) -> Result<Value, Diagnostic> {
  let fail = |message: &str| {
    problem(
      format!("/nodes/{}/inputs/data", pointer_segment(path)),
      "invalid_pool_ingest",
      message,
    )
  };
  if !seen.insert(path.into()) {
    return Err(fail("pool writer source cycle"));
  }
  let node = &graph["nodes"][path];
  if node["settings"]
    .as_object()
    .is_some_and(|settings| !settings.is_empty())
    || node.get("package").is_some()
  {
    return Err(fail(
      "built-in pool writers have no settings or package pin",
    ));
  }
  if definition(node, catalog).is_none() {
    return Err(fail("pool writer type is not registered"));
  }
  if node["resources"]
    .as_object()
    .is_some_and(|resources| !resources.is_empty())
  {
    return Err(fail("pool writers do not consume pool resources"));
  }
  let inputs = node["inputs"]
    .as_object()
    .ok_or_else(|| fail("writer requires one data input"))?;
  if inputs.len() != 1 || !inputs.contains_key("data") {
    return Err(fail("writer requires only data input"));
  }
  let sources = source_bindings(&inputs["data"]);
  if sources.len() != 1 {
    return Err(fail("writer requires exactly one source"));
  }
  let source = sources[0]["node"]
    .as_str()
    .ok_or_else(|| fail("missing source node"))?;
  let output = sources[0]["output"]
    .as_str()
    .ok_or_else(|| fail("missing source port"))?;
  if !path.starts_with("eos/") || !path.split('/').take(2).eq(source.split('/').take(2)) {
    return Err(fail("writer source must stay in one EOS instance"));
  }
  let mut port = if graph["nodes"][source]["node_type"] == POOL_WRITER {
    if output != "data" {
      return Err(fail("writer output must be data"));
    }
    writer_port(graph, source, catalog, seen)?
  } else {
    selected_port(graph, source, output, "outputs", catalog)?
  };
  if !matches!(
    port["data_class"].as_str(),
    Some("image" | "observation" | "state" | "event")
  ) || port["transport"] != "in_process"
    || port["delivery_mode"] == "declaration"
    || port.get("contract").is_none()
  {
    return Err(fail(
      "writer requires a local registered non-command data contract",
    ));
  }
  if !catalog["data_types"]
    .as_array()
    .is_some_and(|types| types.iter().any(|kind| kind["id"] == port["data_type"]))
  {
    return Err(fail("writer payload type is not registered"));
  }
  port["name"] = json!("data");
  port["required"] = json!(true);
  port["cardinality"] = json!("one");
  Ok(port)
}

fn selected_port(
  graph: &Value,
  path: &str,
  name: &str,
  direction: &str,
  catalog: &Value,
) -> Result<Value, Diagnostic> {
  let node = &graph["nodes"][path];
  if node["node_type"] == POOL_WRITER && name == "data" {
    return writer_port(graph, path, catalog, &mut BTreeSet::new());
  }
  if is_parts_dispatcher(node) {
    let outputs = derived_dispatcher_ports(graph, path, catalog)?;
    if let Some(port) = outputs.get(name) {
      let mut port = port.clone();
      if direction == "inputs" && node["settings"]["input_mode"] == "delta" {
        port["data_type"] = json!("joint_delta_command@v0.2");
        port["contract"] = json!({"owner":"isos","id":"joint_delta_command@v0.2","version":"1.0"});
      }
      return Ok(port);
    }
  }
  let kind = definition(node, catalog).ok_or_else(|| {
    problem(
      format!("/nodes/{}/node_type", pointer_segment(path)),
      "unsupported_node_type",
      "node type lacks an exact catalog entry",
    )
  })?;
  kind[direction]
    .as_array()
    .and_then(|ports| ports.iter().find(|port| port["name"] == name))
    .cloned()
    .ok_or_else(|| {
      problem(
        format!("/nodes/{}", pointer_segment(path)),
        "edge_unknown_port",
        format!("{direction} port {name} is not registered"),
      )
    })
}

fn pool_export_definition<'a>(node: &Value, catalog: &'a Value) -> Option<&'a Value> {
  definition(node, catalog).filter(|entry| {
    let implementation = &entry["implementation"];
    if implementation["kind"] == "built_in" {
      return entry.get("package").is_none()
        && entry["core"] == "eos"
        && entry["layer"] == "pool"
        && entry["capabilities"]
          .as_array()
          .is_some_and(|capabilities| {
            capabilities.iter().any(|capability| capability == "export")
          });
    }
    implementation["kind"] == "host_pool" && implementation["interface"] == "pool_export"
  })
}

fn binary_media_ancestry(graph: &Value, source: &str, catalog: &Value) -> bool {
  let mut pending = vec![source.to_owned()];
  let mut seen = BTreeSet::new();
  while let Some(path) = pending.pop() {
    if !seen.insert(path.clone()) {
      continue;
    }
    let node = &graph["nodes"][&path];
    if definition(node, catalog)
      .is_some_and(|entry| entry["implementation"]["abi"] == "isos_node_v3")
    {
      return true;
    }
    if node["node_type"] == POOL_WRITER {
      for binding in node["inputs"]
        .as_object()
        .into_iter()
        .flat_map(|inputs| inputs.values())
      {
        for source in source_bindings(binding) {
          if let Some(path) = source["node"].as_str() {
            pending.push(path.to_owned());
          }
        }
      }
    } else if pool_export_definition(node, catalog).is_some() {
      let owner = path.split('/').nth(1).unwrap_or("");
      for binding in node["resources"]
        .as_object()
        .into_iter()
        .flat_map(|resources| resources.values())
      {
        if let Some(source) = binding["pool"]
          .as_str()
          .and_then(|pool| graph["eos_instances"][owner]["pools"][pool]["source_node"].as_str())
        {
          pending.push(source.to_owned());
        }
      }
    }
  }
  false
}

/// Admit each saved edge against the same catalog identities used by the
/// single-owner graph. Dynamic dispatcher ports are derived from the exact
/// selected hardware command input; no graph-authored payload is trusted.
pub fn admit_multi_edges(graph: &Value, catalog: &Value) -> Result<Vec<Edge>, Diagnostic> {
  let saved = if graph.get("nodes").is_some() {
    graph.clone()
  } else {
    to_multi_flat(graph)?
  };
  to_multi_internal(&saved)?;
  let nodes = saved["nodes"].as_object().expect("validated nodes");
  let mut result = Vec::new();
  for (path, node) in nodes {
    if path.starts_with("isos/ui/") && !node["package"].is_null() {
      return Err(problem(
        format!("/nodes/{}/node_type", pointer_segment(path)),
        "owner_reader_unavailable",
        "IsOS UI nodes must select a server built-in without a package pin",
      ));
    }
    if definition(node, catalog)
      .is_some_and(|entry| entry["implementation"]["abi"] == "isos_node_v3")
      && (node["inputs"]
        .as_object()
        .is_some_and(|inputs| !inputs.is_empty())
        || node
          .get("movement")
          .is_some_and(|movement| !movement.is_null()))
    {
      return Err(problem(
        format!("/nodes/{}", pointer_segment(path)),
        "unsupported_native_media_route",
        "v3 nodes accept pool resources only and cannot advertise movement",
      ));
    }
    if pool_export_definition(node, catalog).is_some() {
      let owner = path.split('/').nth(1).unwrap_or("");
      for binding in node["resources"]
        .as_object()
        .into_iter()
        .flat_map(|resources| resources.values())
      {
        if binding["selection"] == "history"
          && let Some(source) = binding["pool"]
            .as_str()
            .and_then(|pool| saved["eos_instances"][owner]["pools"][pool]["source_node"].as_str())
          && binary_media_ancestry(&saved, source, catalog)
        {
          return Err(problem(
            format!("/nodes/{}/resources", pointer_segment(path)),
            "unsupported_native_media_history",
            "binary media exports support latest/newer only; history is not qualified",
          ));
        }
      }
    }
    if node["node_type"] == POOL_WRITER {
      writer_port(&saved, path, catalog, &mut BTreeSet::new())?;
    }
  }
  for (target_path, target) in nodes {
    let Some(inputs) = target["inputs"].as_object() else {
      continue;
    };
    for (input_name, binding) in inputs {
      let bindings = source_bindings(binding);
      let pointer = format!(
        "/nodes/{}/inputs/{}",
        pointer_segment(target_path),
        pointer_segment(input_name)
      );
      if binding.get("desired_rate_hz").is_some()
        || bindings
          .iter()
          .any(|source| source.get("frequency_hz").is_some())
      {
        return Err(problem(
          pointer,
          "port_rate_removed",
          "Ports use measured runtime rates",
        ));
      }
      let input = selected_port(&saved, target_path, input_name, "inputs", catalog)?;
      if input["cardinality"] == "one" && bindings.len() != 1 {
        return Err(problem(
          &pointer,
          "edge_cardinality",
          "input accepts only one source",
        ));
      }
      let mut sources = BTreeSet::new();
      for source_binding in bindings {
        let source_path = source_binding["node"].as_str().ok_or_else(|| {
          problem(
            format!(
              "/nodes/{}/inputs/{}",
              pointer_segment(target_path),
              pointer_segment(input_name)
            ),
            "invalid_edge",
            "source node is missing",
          )
        })?;
        let output_name = source_binding["output"].as_str().ok_or_else(|| {
          problem(
            format!(
              "/nodes/{}/inputs/{}",
              pointer_segment(target_path),
              pointer_segment(input_name)
            ),
            "invalid_edge",
            "source output is missing",
          )
        })?;
        let source = &nodes[source_path];
        if definition(source, catalog)
          .is_some_and(|entry| entry["implementation"]["abi"] == "isos_node_v3")
          && target["node_type"] != POOL_WRITER
        {
          return Err(problem(
            format!("/nodes/{}/inputs", pointer_segment(target_path)),
            "unsupported_native_media_route",
            "v3 source graph delivery requires a host pool writer",
          ));
        }
        let output = selected_port(&saved, source_path, output_name, "outputs", catalog)?;
        let pointer = format!(
          "/nodes/{}/inputs/{}",
          pointer_segment(target_path),
          pointer_segment(input_name)
        );
        if source_path == target_path {
          return Err(problem(
            &pointer,
            "edge_self_reference",
            "input cannot connect to an output on the same node",
          ));
        }
        if !sources.insert((source_path, output_name)) {
          return Err(problem(
            &pointer,
            "edge_duplicate_source",
            "input repeats the same source port",
          ));
        }
        let camera_route = definition(source, catalog)
          .zip(definition(target, catalog))
          .is_some_and(|(source, target)| {
            super::edge_admission::direct_camera_route(source, target, &output, &input)
          });
        for field in ["data_type", "transport", "delivery_mode"] {
          if (!camera_route || field == "data_type")
            && (output[field] != input[field] || output.get(field).is_none())
          {
            return Err(problem(
              &pointer,
              "edge_contract_mismatch",
              format!("{field} differs between source and target"),
            ));
          }
        }
        if !camera_route
          && (output.get("contract") != input.get("contract")
            || (output["delivery_mode"] != "declaration" && output.get("contract").is_none()))
        {
          return Err(problem(
            &pointer,
            "edge_contract_mismatch",
            "protocol contract differs between source and target",
          ));
        }
        if output.get("data_class").is_some()
          && input.get("data_class").is_some()
          && output["data_class"] != input["data_class"]
        {
          return Err(problem(
            &pointer,
            "edge_data_class",
            "source and target data classes differ",
          ));
        }
        if input["data_class"] == "command" && input["delivery_mode"] != "declaration" {
          let target_parts: Vec<_> = target_path.split('/').collect();
          let source_parts: Vec<_> = source_path.split('/').collect();
          if target_parts[0] == "eos"
            && target_parts[2] == "hardware"
            && !is_parts_dispatcher(source)
          {
            return Err(problem(
              &pointer,
              "edge_actuator_bypass",
              "hardware commands require their bound EOS Dispatcher part",
            ));
          }
          if target_parts[0] == "eos"
            && target_parts[2] == "dispatcher"
            && (source_parts[0] != "eos" || source_parts[2] != "skill")
          {
            return Err(problem(
              &pointer,
              "edge_dispatcher_source",
              "Dispatcher command links require an EOS Skill source",
            ));
          }
        }
        let source_parts: Vec<_> = source_path.split('/').collect();
        let pool_export = source["node_type"] == "eos.pool.vision.image_snapshot@v0.2"
          || source_parts.first() == Some(&"eos")
            && source_parts.get(2) == Some(&"pool")
            && pool_export_definition(source, catalog).is_some_and(|entry| {
              entry["implementation"]["kind"] == "built_in"
                || entry["implementation"]["version"] == "1"
            });
        if source["node_type"] == "eos.pool.status.status_snapshot@v0.2"
          && target_path.starts_with("ei/")
        {
          // The registered aggregate type itself bounds the whole JSON snapshot to 32 KiB.
          if source["resources"].as_object().is_none_or(|r| {
            r.is_empty()
              || r.len() > 16
              || r
                .values()
                .any(|b| b["selection"].as_str().is_some_and(|s| s != "latest"))
          }) {
            return Err(problem(
              &pointer,
              "snapshot_resources_invalid",
              "status snapshot requires 1–16 latest status resources",
            ));
          }
        }
        if pool_export
          && source["node_type"] != "eos.pool.status.status_snapshot@v0.2"
          && target_path.starts_with("ei/")
        {
          let resource = &source["resources"]["data"];
          if resource["selection"] == "history" {
            return Err(problem(
              &pointer,
              "pool_ei_history_unsupported",
              "pool export to EI supports latest/newer selection; history drainage is not qualified",
            ));
          }
          let pool_id = resource["pool"].as_str().unwrap_or("");
          let sample_limit =
            saved["eos_instances"][source_parts[1]]["pools"][pool_id]["max_sample_bytes"].as_u64();
          if !sample_limit.is_some_and(|bytes| {
            bytes > 0
              && (source["node_type"] == "eos.pool.vision.image_snapshot@v0.2"
                || bytes <= 32 * 1024)
          }) {
            return Err(problem(
              &pointer,
              "pool_ei_sample_limit",
              "pool export to EI requires a declared source pool with max_sample_bytes at most 32768 for the 64 KiB EI request transport",
            ));
          }
        }
        let writer_edge = source["node_type"] == POOL_WRITER || target["node_type"] == POOL_WRITER;
        // Static Dispatcher ports still require their declared owner route. Only
        // selected movement ports and the local request input derive routing.
        let dispatcher_request = target["node_type"] == "eos.dispatcher.parts.control_event@v0.2"
          && input_name == "request";
        let source_part = is_parts_dispatcher(source)
          && dispatcher_parts(source)
            .iter()
            .any(|part| part["port"] == output_name);
        let target_part = is_parts_dispatcher(target)
          && dispatcher_parts(target)
            .iter()
            .any(|part| part["port"] == *input_name);
        let dynamic = source_part || target_part || dispatcher_request || writer_edge;
        if dispatcher_request {
          let source_parts: Vec<_> = source_path.split('/').collect();
          if source_parts[0] != "eos" || source_parts[2] != "skill" {
            return Err(problem(
              &pointer,
              "edge_dispatcher_source",
              "Dispatcher requests require an EOS interface or skill source",
            ));
          }
        }
        if target["node_type"] == "eos.dispatcher.parts.control_remote@v0.2"
          && matches!(input_name.as_str(), "request" | "step")
        {
          let snapshots = source_bindings(&source["inputs"]["snapshot"]);
          if snapshots.len() != 1
            || snapshots[0]["node"].as_str().is_none_or(|snapshot| {
              !snapshot
                .split('/')
                .take(2)
                .eq(target_path.split('/').take(2))
            })
          {
            return Err(problem(
              &pointer,
              "edge_dispatcher_observation_owner",
              "Dispatcher input and the Execute snapshot must select the same EOS instance",
            ));
          }
        }
        let route = catalog["port_routes"].as_array().is_some_and(|routes| {
          routes.iter().any(|route| {
            route["source_type"] == source["node_type"]
              && route["output"] == output_name
              && route["target_type"] == target["node_type"]
              && route["input"] == *input_name
              && route["data_type"] == output["data_type"]
              && route["transport"] == output["transport"]
              && route["delivery_mode"] == output["delivery_mode"]
              && route["contract"] == output["contract"]
          })
        });
        let generic_publication = definition(source, catalog)
          .zip(definition(target, catalog))
          .is_some_and(|(source, target)| {
            super::edge_admission::generic_ei_publication(source, target, &output)
          });
        let generic_peer_event = definition(source, catalog)
          .zip(definition(target, catalog))
          .is_some_and(|(source, target)| {
            super::edge_admission::generic_peer_event_bridge(source, target, &output, &input)
              && super::edge_admission::declared_bridge_port(
                catalog,
                source,
                "outputs",
                output_name,
                "unix_socket",
              )
              && super::edge_admission::declared_bridge_port(
                catalog,
                target,
                "inputs",
                input_name,
                "unix_socket",
              )
          });
        if generic_publication
          && source_binding
            .get("priority")
            .is_some_and(|priority| priority != 0)
        {
          return Err(problem(
            &pointer,
            "edge_qos_unavailable",
            "EI publication FIFO does not support priority",
          ));
        }
        if !dynamic && !route && !generic_publication && !generic_peer_event && !camera_route {
          return Err(problem(
            &pointer,
            "edge_route_unavailable",
            "no owner-supported route matches the exact ports",
          ));
        }
        if writer_edge
          && (!source_path.starts_with("eos/")
            || !source_path
              .split('/')
              .take(2)
              .eq(target_path.split('/').take(2))
            || output["transport"] != "in_process"
            || output["delivery_mode"] == "declaration")
        {
          return Err(problem(
            &pointer,
            "invalid_pool_ingest",
            "writer edges require local EOS data delivery",
          ));
        }
        if dynamic && !writer_edge {
          let dispatcher_path = if is_parts_dispatcher(source) {
            source_path
          } else {
            target_path
          };
          let dispatcher = &nodes[dispatcher_path];
          if !dispatcher_path
            .split('/')
            .take(2)
            .eq(source_path.split('/').take(2))
            || !dispatcher_path
              .split('/')
              .take(2)
              .eq(target_path.split('/').take(2))
          {
            return Err(problem(
              &pointer,
              "cross_eos_edge",
              "dispatcher part edges must stay in one EOS instance",
            ));
          }
          if is_parts_dispatcher(source)
            && !dispatcher_parts(dispatcher).iter().any(|part| {
              part["port"] == output_name
                && part["hardware_node"] == *target_path
                && part["hardware_input"] == *input_name
            })
          {
            return Err(problem(
              &pointer,
              "part_route_mismatch",
              "dispatcher output is not assigned to this hardware input",
            ));
          }
        }
        let transport = if camera_route {
          "unix_socket"
        } else {
          output["transport"].as_str().unwrap_or("")
        };
        let delivery_mode = if camera_route {
          input["delivery_mode"].as_str().unwrap_or("")
        } else {
          output["delivery_mode"].as_str().unwrap_or("")
        };
        result.push(Edge {
          reference: EdgeReference {
            output: PortReference::new(
              source,
              source_path,
              PortDirection::Output,
              output["data_type"].as_str().unwrap_or(""),
              output_name,
            ),
            input: PortReference::new(
              target,
              target_path,
              PortDirection::Input,
              input["data_type"].as_str().unwrap_or(""),
              input_name,
            ),
          },
          path: pointer,
          source: source_path.into(),
          output: output_name.into(),
          target: target_path.into(),
          input: input_name.clone(),
          route_class: if generic_publication {
            "ei_local"
          } else if dynamic {
            "eos_local"
          } else {
            "owner_bridge"
          },
          fixed: output["data_class"] == "command",
          qos_eligible: false,
          routed: true,
          priority: 0,
          data_type: output["data_type"].as_str().unwrap_or("").into(),
          transport: transport.into(),
          delivery_mode: delivery_mode.into(),
        });
      }
    }
  }
  Ok(result)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn qualified_peer_event_routes_require_no_pair_catalog_entry() {
    let contract = json!({"owner":"eos","id":"example_event","version":"1"});
    let port = json!({"name":"data","data_type":"example_event","transport":"unix_socket",
      "delivery_mode":"event","data_class":"event","contract":contract});
    let graph = json!({"version":MULTI_VERSION,"robot":{"id":"test","name":"Test"},"eos_instances":{"primary":{}},"nodes":{
      "eos/primary/hardware/example/source":{"node_type":"eos.hardware.example.source@v0.2"},
      "ei/cognition/example/sink":{"node_type":"ei.cognition.example.sink@v0.2","inputs":{"data":{"node":"eos/primary/hardware/example/source","output":"data"}}}
    }});
    let mut catalog = json!({"types":[
      {"id":"eos.hardware.example.source@v0.2","core":"eos","layer":"hardware","group":"example","capabilities":["bridge","peer_event_bridge_v1"],"bridge":{"adapter":"unix_socket","inputs":[],"outputs":["data"]},"inputs":[],"outputs":[port]},
      {"id":"ei.cognition.example.sink@v0.2","core":"ei","layer":"cognition","group":"example","capabilities":["bridge","peer_event_bridge_v1"],"bridge":{"adapter":"unix_socket","inputs":["data"],"outputs":[]},"inputs":[port],"outputs":[]}
    ],"bridge_adapters":[
      {"core":"eos","adapter":"unix_socket","node_type":"eos.hardware.example.source@v0.2"},
      {"core":"ei","adapter":"unix_socket","node_type":"ei.cognition.example.sink@v0.2"}
    ],"port_routes":[]});
    let edges = admit_multi_edges(&graph, &catalog).unwrap();
    assert_eq!(edges[0].route_class, "owner_bridge");
    catalog["bridge_adapters"] = json!([]);
    assert_eq!(
      admit_multi_edges(&graph, &catalog).unwrap_err().code,
      "edge_route_unavailable"
    );
  }

  #[test]
  fn generic_publication_multi_graph_conforms_to_shared_fixture() {
    let fixture: Value = serde_json::from_str(include_str!(
      "../../../../../contract/foundation/fixtures/publication-router-v1.fixture.json"
    ))
    .unwrap();
    let edges = admit_multi_edges(&fixture["saved_graph"], &fixture["catalog"]).unwrap();
    assert_eq!(edges.len(), 4);
    assert!(edges.iter().all(|edge| edge.route_class == "ei_local"));
    let input = "/nodes/ei~1mission~1example~1c/inputs/data";
    let mut single_source = fixture["catalog"].clone();
    single_source["types"][2]["inputs"][0]["cardinality"] = json!("one");
    let rejected = admit_multi_edges(&fixture["saved_graph"], &single_source).unwrap_err();
    assert_eq!(rejected.code, "edge_cardinality");
    assert_eq!(rejected.path, input);

    let mut duplicate = fixture["saved_graph"].clone();
    let sources = duplicate
      .pointer_mut(input)
      .unwrap()
      .as_array_mut()
      .unwrap();
    sources.push(sources[0].clone());
    assert_eq!(
      admit_multi_edges(&duplicate, &fixture["catalog"])
        .unwrap_err()
        .code,
      "edge_duplicate_source"
    );
    let mut priority = fixture["saved_graph"].clone();
    priority.pointer_mut(input).unwrap()[0]["priority"] = json!(1);
    assert_eq!(
      admit_multi_edges(&priority, &fixture["catalog"])
        .unwrap_err()
        .code,
      "edge_qos_unavailable"
    );
    priority.pointer_mut(input).unwrap()[0]["priority"] = json!(0);
    assert!(admit_multi_edges(&priority, &fixture["catalog"]).is_ok());
    let mut capped = fixture["saved_graph"].clone();
    let sources = capped.pointer_mut(input).unwrap().take();
    *capped.pointer_mut(input).unwrap() = json!({"sources":sources,"desired_rate_hz":{"max":30}});
    assert_eq!(
      admit_multi_edges(&capped, &fixture["catalog"])
        .unwrap_err()
        .code,
      "port_rate_removed"
    );
    let mut changed = fixture["catalog"].clone();
    changed["types"][2]["capabilities"] = json!([]);
    assert_eq!(
      admit_multi_edges(&fixture["saved_graph"], &changed)
        .unwrap_err()
        .code,
      "edge_route_unavailable"
    );
  }

  fn graph() -> Value {
    json!({"version":"0.3.1","robot":{"id":"r1","name":"Robot"},
      "eos_instances":{"left":{},"right":{}},"nodes":{
      "eos/left/dispatcher/parts/control":{"node_type":"eos.dispatcher.parts.control_event@v0.2","settings":{"parts":[{"port":"arm","hardware_node":"eos/left/hardware/mock/arm","hardware_input":"command"}]},"inputs":{"arm":{"node":"eos/left/skill/demo/joint_position","output":"command"}}},
      "eos/left/skill/demo/joint_position":{"node_type":"eos.skill.demo.joint_position@v0.2"},
      "eos/left/hardware/mock/arm":{"node_type":"eos.hardware.mock.arm@v0.2","inputs":{"command":{"node":"eos/left/dispatcher/parts/control","output":"arm"}}},
      "eos/right/hardware/mock/arm":{"node_type":"eos.hardware.mock.arm@v0.2"}
    }})
  }

  #[test]
  fn media_admission_parity_rejects_history_inputs_and_movement() {
    let source = "eos/left/vision/media/source";
    let export = "eos/left/pool/vision/export";
    let mut saved = json!({"version":"0.3.1","robot":{"id":"r","name":"Robot"},
      "eos_instances":{"left":{"pools":{"frames":{"source_node":source,"source_port":"frame"}}}},
      "nodes":{source:{"node_type":"eos.vision.media.source@v0.2"},
        export:{"node_type":"eos.pool.vision.export@v0.2","resources":{"data":{"pool":"frames","selection":"history"}}}}});
    let mut catalog = json!({"types":[{"id":"eos.vision.media.source@v0.2","implementation":{"abi":"isos_node_v3"}},
      {"id":"eos.pool.vision.export@v0.2","core":"eos","layer":"pool","capabilities":["pool","export"],
        "implementation":{"kind":"built_in"}}]});
    assert_eq!(
      admit_multi_edges(&saved, &catalog).unwrap_err().code,
      "unsupported_native_media_history"
    );
    saved["nodes"][export]["resources"]["data"]["selection"] = json!("latest");
    assert!(admit_multi_edges(&saved, &catalog).is_ok());
    saved["nodes"][source]["movement"] = json!({});
    assert_eq!(
      admit_multi_edges(&saved, &catalog).unwrap_err().code,
      "unsupported_native_media_route"
    );
    saved["nodes"][source]
      .as_object_mut()
      .unwrap()
      .remove("movement");
    saved["nodes"][source]["inputs"] = json!({"frame":{"node":export,"output":"data"}});
    assert_eq!(
      admit_multi_edges(&saved, &catalog).unwrap_err().code,
      "unsupported_native_media_route"
    );
    saved["nodes"][source]
      .as_object_mut()
      .unwrap()
      .remove("inputs");
    saved["nodes"][export]["resources"]["data"]["selection"] = json!("history");
    catalog["types"][0]["implementation"]["abi"] = json!("isos_node_v1");
    assert!(admit_multi_edges(&saved, &catalog).is_ok());
  }

  #[test]
  fn pool_writer_derives_exact_local_ports_and_rejects_commands_cycles_and_unregistered_types() {
    let source = "eos/left/hardware/camera/front";
    let writer = "eos/left/pool/ingest/writer";
    let mut saved = json!({"version":"0.3.1","robot":{"id":"r1","name":"Robot"},"eos_instances":{"left":{}},"nodes":{
      source:{"node_type":"eos.hardware.camera.fixture@v0.2"},
      writer:{"node_type":POOL_WRITER,"inputs":{"data":{"node":source,"output":"frame"}}}
    }});
    let port = json!({"name":"frame","data_type":"image_frame@v0.2","data_class":"image","transport":"in_process","delivery_mode":"event","contract":{"owner":"isos","id":"image_frame@v0.2","version":"1.0"}});
    let mut catalog = json!({"types":[{"id":"eos.hardware.camera.fixture@v0.2","outputs":[port]},{"id":POOL_WRITER}],"data_types":[{"id":"image_frame@v0.2"}]});
    let mut with_vision = saved.clone();
    with_vision["nodes"]["isos/ui/monitor/vision"] = json!({"node_type":"isos.ui.monitor.camera@v0.2","inputs":{"frame":{"node":writer,"output":"data"}}});
    let mut vision_catalog = catalog.clone();
    let vision_input = vision_catalog["types"][0]["outputs"][0].clone();
    vision_catalog["types"]
      .as_array_mut()
      .unwrap()
      .push(json!({"id":"isos.ui.monitor.camera@v0.2","inputs":[vision_input]}));
    assert_eq!(
      admit_multi_edges(&with_vision, &vision_catalog)
        .unwrap_err()
        .code,
      "invalid_pool_ingest"
    );
    let edges = admit_multi_edges(&saved, &catalog).unwrap();
    assert_eq!(edges.len(), 1);
    assert!(edges[0].routed);
    assert_eq!(edges[0].data_type, "image_frame@v0.2");
    let effective = selected_port(&saved, writer, "data", "outputs", &catalog).unwrap();
    assert_eq!(
      effective["contract"],
      catalog["types"][0]["outputs"][0]["contract"]
    );
    catalog["types"][0]["outputs"][0]["data_class"] = json!("command");
    assert_eq!(
      admit_multi_edges(&saved, &catalog).unwrap_err().code,
      "invalid_pool_ingest"
    );
    catalog["types"][0]["outputs"][0]["data_class"] = json!("image");
    catalog["data_types"] = json!([]);
    assert_eq!(
      admit_multi_edges(&saved, &catalog).unwrap_err().code,
      "invalid_pool_ingest"
    );
    catalog["data_types"] = json!([{"id":"image_frame@v0.2"}]);
    saved["nodes"][writer]["inputs"]["data"] = json!({"node":writer,"output":"data"});
    assert_eq!(
      admit_multi_edges(&saved, &catalog).unwrap_err().code,
      "invalid_pool_ingest"
    );
    saved["nodes"][writer]["inputs"] = json!({});
    assert_eq!(
      admit_multi_edges(&saved, &catalog).unwrap_err().code,
      "invalid_pool_ingest"
    );
  }

  #[test]
  fn pool_export_ei_admission_bounds_payload_and_rejects_history() {
    let mut saved = json!({"version":"0.3.1","robot":{"id":"r1","name":"Robot"},"eos_instances":{"left":{"pools":{"frames":{"source_node":"eos/left/hardware/camera/front","source_port":"frame","type_id":"image_frame@v0.2","max_sample_bytes":32768,"capacity_bytes":65536}}}},"nodes":{
      "eos/left/hardware/camera/front":{"node_type":"eos.hardware.camera.fixture@v0.2"},
      "eos/left/pool/vision/export":{"node_type":"eos.pool.vision.export@v0.2","resources":{"data":{"pool":"frames","selection":"latest"}}},
      "ei/cognition/test/reader":{"node_type":"ei.cognition.test.reader@v0.2","inputs":{"frame":{"node":"eos/left/pool/vision/export","output":"data"}}}
    }});
    let port = json!({"name":"data","data_type":"image_frame@v0.2","transport":"in_process","delivery_mode":"event","data_class":"image","contract":{"owner":"eos","id":"image_frame@v0.2","version":"0.2"}});
    let mut input = port.clone();
    input["name"] = json!("frame");
    let mut catalog = json!({"types":[
      {"id":"eos.pool.vision.export@v0.2","core":"eos","layer":"pool","capabilities":["pool","export"],
        "implementation":{"kind":"built_in"},"outputs":[port.clone()]},
      {"id":"ei.cognition.test.reader@v0.2","inputs":[input]}
    ],"port_routes":[{"source_type":"eos.pool.vision.export@v0.2","output":"data","target_type":"ei.cognition.test.reader@v0.2","input":"frame","data_type":port["data_type"],"transport":port["transport"],"delivery_mode":port["delivery_mode"],"contract":port["contract"]}]});
    assert_eq!(admit_multi_edges(&saved, &catalog).unwrap().len(), 1);
    saved["nodes"]["eos/left/pool/vision/export"]["resources"]["data"]["selection"] =
      json!("newer");
    assert!(admit_multi_edges(&saved, &catalog).is_ok());
    saved["eos_instances"]["left"]["pools"]["frames"]["max_sample_bytes"] = json!(32769);
    assert_eq!(
      admit_multi_edges(&saved, &catalog).unwrap_err().code,
      "pool_ei_sample_limit"
    );
    saved["eos_instances"]["left"]["pools"]["frames"]["max_sample_bytes"] = json!(32768);
    saved["nodes"]["eos/left/pool/vision/export"]["resources"]["data"]["selection"] =
      json!("history");
    assert_eq!(
      admit_multi_edges(&saved, &catalog).unwrap_err().code,
      "pool_ei_history_unsupported"
    );
    let mut binary = saved.clone();
    let export = binary["nodes"]
      .as_object_mut()
      .unwrap()
      .remove("eos/left/pool/vision/export")
      .unwrap();
    binary["nodes"]["eos/left/pool/vision/agent"] = export;
    binary["nodes"]["ei/cognition/test/reader"]["inputs"]["frame"]["node"] =
      json!("eos/left/pool/vision/agent");
    binary["nodes"]["eos/left/pool/vision/agent"]["node_type"] =
      json!("eos.pool.vision.image_snapshot@v0.2");
    binary["nodes"]["eos/left/pool/vision/agent"]["resources"]["data"]["selection"] =
      json!("latest");
    binary["nodes"]["ei/cognition/test/reader"]["inputs"]["frame"]["output"] = json!("frame");
    binary["eos_instances"]["left"]["pools"]["frames"]["max_sample_bytes"] = json!(4194304);
    let mut media_catalog = catalog.clone();
    media_catalog["types"][0]["id"] = json!("eos.pool.vision.image_snapshot@v0.2");
    media_catalog["types"][0]["outputs"][0]["name"] = json!("frame");
    media_catalog["port_routes"][0]["source_type"] = json!("eos.pool.vision.image_snapshot@v0.2");
    media_catalog["port_routes"][0]["output"] = json!("frame");
    admit_multi_edges(&binary, &media_catalog).unwrap();
    binary["nodes"]["eos/left/pool/vision/agent"]["resources"]["data"]["selection"] =
      json!("history");
    assert_eq!(
      admit_multi_edges(&binary, &media_catalog).unwrap_err().code,
      "pool_ei_history_unsupported"
    );
    // The same export remains admissible to an EOS-local typed reader.
    let reader = saved["nodes"]
      .as_object_mut()
      .unwrap()
      .remove("ei/cognition/test/reader")
      .unwrap();
    saved["nodes"]["eos/left/perception/test/reader"] = reader;
    saved["nodes"]["eos/left/perception/test/reader"]["node_type"] =
      json!("eos.perception.test.reader@v0.2");
    catalog["types"][1]["id"] = json!("eos.perception.test.reader@v0.2");
    catalog["port_routes"][0]["target_type"] = json!("eos.perception.test.reader@v0.2");
    assert!(admit_multi_edges(&saved, &catalog).is_ok());
  }

  #[test]
  fn pool_resources_round_trip_and_project_only_their_owner() {
    let mut saved = graph();
    saved["eos_instances"]["left"]["pool_budget_bytes"] = json!(1024 * 1024);
    saved["eos_instances"]["left"]["pools"] = json!({"arm_state":{
      "kind":"status", "source_node":"eos/left/hardware/mock/arm", "source_port":"observation",
      "type_id":"arm_monitor_state@v0.2", "max_sample_bytes":4096, "capacity_bytes":65536
    }});
    saved["nodes"]["eos/left/skill/demo/joint_position"]["resources"] =
      json!({"state":{"pool":"arm_state","access":"copy"}});
    let internal = to_multi_internal(&saved).unwrap();
    assert_eq!(to_multi_flat(&internal).unwrap(), saved);
    let left = eos_owner_projection(&internal, "left").unwrap();
    assert_eq!(
      left["cores"]["eos"]["pools"]["arm_state"]["source_node"],
      "eos/hardware/mock/arm"
    );
    assert_eq!(left["cores"]["eos"]["pool_budget_bytes"], 1024 * 1024);
    assert_eq!(
      left["cores"]["eos"]["layers"]["skill"]["groups"]["demo"]["nodes"]["joint_position"]["resources"]
        ["state"]["pool"],
      "arm_state"
    );
    assert!(
      eos_owner_projection(&saved, "right").unwrap()["cores"]["eos"]
        .get("pools")
        .is_none()
    );
    saved["eos_instances"]["left"]["pools"]["arm_state"]["source_node"] =
      json!("eos/right/hardware/mock/arm");
    assert_eq!(
      to_multi_internal(&saved).unwrap_err().code,
      "invalid_pool_source"
    );
  }

  #[test]
  fn pool_resources_cannot_be_read_by_other_cores_or_hide_unknown_instance_fields() {
    let mut saved = graph();
    saved["nodes"]["ei/cognition/test/reader"] = json!({"node_type":"ei.cognition.test.reader@v0.2", "resources":{"data":{"pool":"arm_state"}}});
    assert_eq!(
      to_multi_internal(&saved).unwrap_err().code,
      "invalid_pool_access"
    );
    saved["nodes"]
      .as_object_mut()
      .unwrap()
      .remove("ei/cognition/test/reader");
    saved["eos_instances"]["left"]["pool_budget_bytes"] = json!(0);
    assert_eq!(
      to_multi_internal(&saved).unwrap_err().code,
      "invalid_pool_budget"
    );
    saved["eos_instances"]["left"]
      .as_object_mut()
      .unwrap()
      .remove("pool_budget_bytes");
    saved["eos_instances"]["left"]["unknown"] = json!(true);
    assert_eq!(
      to_multi_internal(&saved).unwrap_err().code,
      "invalid_eos_instance"
    );
  }

  fn command_catalog(layer: &str) -> Value {
    let command = json!({"name":"command","data_type":"joint_position_command@v0.2","data_class":"command","transport":"in_process","delivery_mode":"event","contract":{"owner":"eos","id":"joint_position_command@v0.2","version":"1"}});
    json!({"types":[
      {"id":"eos.hardware.mock.arm@v0.2","inputs":[command.clone()]},
      {"id":format!("eos.{layer}.test.command@v0.2"),"outputs":[command]}
    ]})
  }

  fn single_part_graph(mode: &str) -> Value {
    let mut saved = graph();
    saved["nodes"]["eos/left/dispatcher/parts/control"] = json!({"node_type":"eos.dispatcher.parts.part@v0.2","settings":{"hardware_node":"eos/left/hardware/mock/arm","hardware_input":"command","input_mode":mode},"inputs":{"command":{"node":"eos/left/skill/demo/joint_position","output":"command"}}});
    saved["nodes"]["eos/left/hardware/mock/arm"]["inputs"]["command"]["output"] = json!("command");
    saved
  }

  #[test]
  fn individual_part_admits_direct_and_delta_and_projects_binding() {
    for mode in ["direct", "delta"] {
      let mut saved = single_part_graph(mode);
      let mut catalog = command_catalog("skill");
      catalog["types"][1]["id"] = json!("eos.skill.demo.joint_position@v0.2");
      saved["nodes"]["eos/left/dispatcher/parts/control"]["settings"]["directions"] =
        json!({"joint_1":-1.0});
      if mode == "delta" {
        catalog["types"][1]["outputs"][0]["data_type"] = json!("joint_delta_command@v0.2");
        catalog["types"][1]["outputs"][0]["contract"] =
          json!({"owner":"isos","id":"joint_delta_command@v0.2","version":"1.0"});
      }
      assert_eq!(admit_multi_edges(&saved, &catalog).unwrap().len(), 2);
      let internal = to_multi_internal(&saved).unwrap();
      assert_eq!(to_multi_flat(&internal).unwrap(), saved);
      let projection = eos_owner_projection(&internal, "left").unwrap();
      let settings = &projection["cores"]["eos"]["layers"]["dispatcher"]["groups"]["parts"]["nodes"]
        ["control"]["settings"];
      assert_eq!(settings["hardware_node"], "eos/hardware/mock/arm");
      assert_eq!(settings["input_mode"], mode);
      assert_eq!(settings["directions"]["joint_1"].as_f64(), Some(-1.0));
    }
  }

  #[test]
  fn individual_parts_reject_unsupported_modes_directions_and_duplicate_owner() {
    let path = "eos/left/dispatcher/parts/control";
    for invalid in [
      json!({"input_mode":"velocity"}),
      json!({"input_mode":"delta","directions":{"j":0}}),
      json!({"input_mode":null}),
    ] {
      let mut saved = single_part_graph("direct");
      saved["nodes"][path]["settings"]
        .as_object_mut()
        .unwrap()
        .extend(invalid.as_object().unwrap().clone());
      assert_eq!(
        to_multi_internal(&saved).unwrap_err().code,
        "invalid_part_settings"
      );
    }
    let mut saved = single_part_graph("delta");
    saved["nodes"]["eos/left/hardware/mock/arm"]["package"] =
      json!({"id":"island/robot","version":"1.0.0"});
    let mut catalog = command_catalog("skill");
    catalog["types"][0]["package"] = json!({"id":"island/robot","version":"1.0.0"});
    assert_eq!(
      derived_dispatcher_ports(&saved, path, &catalog)
        .unwrap_err()
        .code,
      "unsupported_delta_input"
    );
    saved["nodes"][path]["settings"]["input_mode"] = json!("direct");
    assert_eq!(
      derived_dispatcher_ports(&saved, path, &catalog).unwrap()["command"]["data_type"],
      "joint_position_command@v0.2"
    );
    saved["nodes"][path]["settings"]["directions"] = json!({"joint_1":-1});
    assert_eq!(
      derived_dispatcher_ports(&saved, path, &catalog)
        .unwrap_err()
        .code,
      "unsupported_delta_input"
    );
    let mut saved = single_part_graph("direct");
    saved["nodes"]["eos/left/dispatcher/parts/second"] = graph()["nodes"][path].clone();
    assert_eq!(
      to_multi_internal(&saved).unwrap_err().code,
      "duplicate_part_owner"
    );
    let mut saved = single_part_graph("direct");
    saved["nodes"][path]["settings"]["hardware_node"] = json!("eos/right/hardware/mock/arm");
    assert_eq!(
      to_multi_internal(&saved).unwrap_err().code,
      "cross_eos_part"
    );
  }

  #[test]
  fn dispatcher_api_only_parts_keep_exact_hardware_routes() {
    let mut saved = graph();
    let dispatcher = "eos/left/dispatcher/parts/control";
    saved["nodes"][dispatcher]["inputs"] = json!({});
    assert!(to_multi_internal(&saved).is_ok());
    let mut catalog = command_catalog("skill");
    catalog["types"][1]["id"] = json!("eos.skill.demo.joint_position@v0.2");
    assert_eq!(admit_multi_edges(&saved, &catalog).unwrap().len(), 1);
    saved["nodes"][dispatcher]
      .as_object_mut()
      .unwrap()
      .remove("inputs");
    assert!(to_multi_internal(&saved).is_ok());
    saved["nodes"][dispatcher]["inputs"] =
      json!({"unknown":{"node":"eos/left/skill/demo/joint_position","output":"command"}});
    assert_eq!(
      to_multi_internal(&saved).unwrap_err().code,
      "invalid_dispatcher_inputs"
    );
    saved["nodes"][dispatcher]["inputs"] = json!({});
    saved["nodes"]["eos/left/hardware/mock/arm"]["inputs"]["command"]["output"] = json!("unknown");
    assert_eq!(
      to_multi_internal(&saved).unwrap_err().code,
      "part_route_mismatch"
    );
  }

  #[test]
  fn dispatcher_request_and_receipt_keep_static_contracts_without_reverse_link() {
    let mut saved = graph();
    let dispatcher = "eos/left/dispatcher/parts/control";
    let ingress = "eos/left/skill/test/command";
    saved["nodes"]
      .as_object_mut()
      .unwrap()
      .remove("eos/left/skill/demo/joint_position");
    saved["nodes"][ingress] = json!({"node_type":"eos.skill.test.command@v0.2"});
    saved["nodes"][dispatcher]["inputs"] = json!({"request":{"node":ingress,"output":"command"}});
    let request = json!({"name":"request","data_type":"robot_command@v0.2","data_class":"event","transport":"in_process","delivery_mode":"event","contract":{"owner":"eos","id":"robot_command@v0.2","version":"0.2"}});
    let receipt = json!({"name":"receipt","data_type":"command_receipt@v0.2","data_class":"event","transport":"unix_socket","delivery_mode":"event","contract":{"owner":"eos","id":"command_receipt@v0.2","version":"0.2"}});
    let mut catalog = command_catalog("skill");
    let mut command = request.clone();
    command["name"] = json!("command");
    catalog["types"][1]["outputs"] = json!([command]);
    catalog["types"].as_array_mut().unwrap().push(
      json!({"id":"eos.dispatcher.parts.control_event@v0.2","inputs":[request],"outputs":[receipt]})
    );
    let edges = admit_multi_edges(&saved, &catalog).unwrap();
    assert_eq!(edges.len(), 2);
    assert!(edges.iter().all(|edge| edge.output != "receipt"));
    assert_eq!(
      selected_port(&saved, dispatcher, "receipt", "outputs", &catalog).unwrap()["data_type"],
      "command_receipt@v0.2"
    );
    assert_eq!(
      selected_port(&saved, dispatcher, "request", "inputs", &catalog).unwrap()["data_type"],
      "robot_command@v0.2"
    );
    let mut invalid = catalog.clone();
    invalid["types"][1]["outputs"][0]["data_type"] = json!("text_message@v0.1");
    assert_eq!(
      admit_multi_edges(&saved, &invalid).unwrap_err().code,
      "edge_contract_mismatch"
    );
    for reserved in ["request", "receipt", "step", "step_receipt"] {
      let mut invalid = saved.clone();
      invalid["nodes"][dispatcher]["settings"]["parts"][0]["port"] = json!(reserved);
      invalid["nodes"]["eos/left/hardware/mock/arm"]["inputs"]["command"]["output"] =
        json!(reserved);
      assert_eq!(
        to_multi_internal(&invalid).unwrap_err().code,
        "invalid_part_port"
      );
    }
    let mut invalid = saved.clone();
    invalid["nodes"]["eos/left/hardware/mock/arm"]["inputs"]["command"]["output"] =
      json!("request");
    assert_eq!(
      to_multi_internal(&invalid).unwrap_err().code,
      "part_route_mismatch"
    );
    let mut invalid = single_part_graph("direct");
    invalid["nodes"][dispatcher]["inputs"] = json!({"request":{"node":ingress,"output":"command"}});
    invalid["nodes"][ingress] = saved["nodes"][ingress].clone();
    assert_eq!(
      to_multi_internal(&invalid).unwrap_err().code,
      "invalid_dispatcher_inputs"
    );
  }

  #[test]
  fn direct_dispatcher_edge_requires_the_declared_route_and_snapshot_owner() {
    let mut saved = graph();
    let dispatcher = "eos/left/dispatcher/parts/control";
    let snapshot = "eos/left/pool/status/status";
    let execute = "ei/mission/command/execute";
    let direct_type = "eos.dispatcher.parts.control_remote@v0.2";
    let execute_type = "ei.mission.command.execute@v0.2";
    let mut catalog = command_catalog("skill");
    let eos = crate::runtime::process::catalog::catalog_base().unwrap();
    let selected = |entries: &Value, key: &str, id: &str| {
      entries
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry[key] == id)
        .unwrap()
        .clone()
    };
    let direct = selected(&eos["types"], "id", direct_type);
    let route = selected(&eos["port_routes"], "target_type", direct_type);
    let status_type = "eos.pool.status.status_snapshot@v0.2";
    let profile_type = "eos.pool.status.robot_profile@v0.2";
    let profile_path = "eos/left/pool/status/profile";
    saved["robot"]["profile_node"] = json!(profile_path);
    saved["nodes"][profile_path] = json!({"node_type":profile_type});
    let status = selected(&eos["types"], "id", status_type);
    let snapshot_route = selected(&eos["port_routes"], "target_type", execute_type);
    let step = selected(&direct["inputs"], "name", "step");
    let executable = json!({"id":execute_type,"inputs":[status["outputs"][0]],"outputs":[step]});
    catalog["types"].as_array_mut().unwrap().extend([
      direct,
      status,
      executable,
      selected(&eos["types"], "id", profile_type),
    ]);
    catalog["port_routes"] = json!([route, snapshot_route]);
    saved["nodes"]
      .as_object_mut()
      .unwrap()
      .remove("eos/left/skill/demo/joint_position");
    saved["nodes"][snapshot] = json!({
      "node_type": status_type,
      "resources": {"arm": {"pool": "arm_state", "access": "copy"}}
    });
    saved["nodes"][execute] =
      json!({"node_type":execute_type,"inputs":{"snapshot":{"node":snapshot,"output":"snapshot"}}});
    saved["nodes"][dispatcher]["node_type"] = json!(direct_type);
    saved["nodes"][dispatcher]["inputs"] = json!({"step":{"node":execute,"output":"step"}});
    let edges = admit_multi_edges(&saved, &catalog).unwrap();
    assert!(
      edges
        .iter()
        .any(|edge| edge.source == execute && edge.target == dispatcher)
    );
    let mut missing_route = catalog.clone();
    missing_route["port_routes"]
      .as_array_mut()
      .unwrap()
      .remove(0);
    assert_eq!(
      admit_multi_edges(&saved, &missing_route).unwrap_err().code,
      "edge_route_unavailable"
    );
    let other_snapshot = "eos/right/pool/status/status";
    saved["nodes"][other_snapshot] = saved["nodes"][snapshot].clone();
    saved["nodes"][execute]["inputs"]["snapshot"]["node"] = json!(other_snapshot);
    assert_eq!(
      admit_multi_edges(&saved, &catalog).unwrap_err().code,
      "edge_dispatcher_observation_owner"
    );
  }

  #[test]
  fn dispatcher_command_sources_require_the_skill_chain() {
    for layer in ["interface", "skill", "perception", "hardware"] {
      let mut saved = graph();
      let path = format!("eos/left/{layer}/test/command");
      saved["nodes"]
        .as_object_mut()
        .unwrap()
        .remove("eos/left/skill/demo/joint_position");
      saved["nodes"][&path] = json!({"node_type":format!("eos.{layer}.test.command@v0.2")});
      saved["nodes"]["eos/left/dispatcher/parts/control"]["inputs"]["arm"] =
        json!({"node":path,"output":"command"});
      let result = admit_multi_edges(&saved, &command_catalog(layer));
      if layer == "skill" {
        assert_eq!(result.unwrap().len(), 2);
      } else {
        assert_eq!(result.unwrap_err().code, "edge_dispatcher_source");
      }
    }
  }

  #[test]
  fn registered_routes_cannot_bypass_dispatcher_for_hardware_commands() {
    for input_name in ["command", "mode"] {
      let mut saved = graph();
      saved["nodes"]
        .as_object_mut()
        .unwrap()
        .remove("eos/left/dispatcher/parts/control");
      saved["nodes"]["eos/left/hardware/mock/arm"]["inputs"] =
        json!({input_name:{"node":"eos/left/skill/demo/joint_position","output":"command"}});
      let mut catalog = command_catalog("skill");
      catalog["types"][0]["inputs"][0]["name"] = json!(input_name);
      catalog["types"][1]["id"] = json!("eos.skill.demo.joint_position@v0.2");
      let port = &catalog["types"][0]["inputs"][0];
      catalog["port_routes"] = json!([{
        "source_type":"eos.skill.demo.joint_position@v0.2","output":"command",
        "target_type":"eos.hardware.mock.arm@v0.2","input":input_name,
        "data_type":port["data_type"],"transport":port["transport"],
        "delivery_mode":port["delivery_mode"],"contract":port["contract"]
      }]);
      assert_eq!(
        admit_multi_edges(&saved, &catalog).unwrap_err().code,
        "edge_actuator_bypass"
      );
    }
  }

  #[test]
  fn same_robot_eos_instances_have_independent_projections() {
    let saved = graph();
    let internal = to_multi_internal(&saved).unwrap();
    assert_eq!(to_multi_flat(&internal).unwrap(), saved);
    let left = eos_owner_projection(&internal, "left").unwrap();
    assert_eq!(left["robot"]["id"], "r1");
    assert_eq!(left["cores"].as_object().unwrap().len(), 1);
    assert_eq!(
      left["cores"]["eos"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["arm"]["inputs"]["command"]
        ["node"],
      "eos/dispatcher/parts/control"
    );
    assert_eq!(
      left["cores"]["eos"]["layers"]["dispatcher"]["groups"]["parts"]["nodes"]["control"]["settings"]
        ["parts"][0]["hardware_node"],
      "eos/hardware/mock/arm"
    );
    let right = eos_owner_projection(&internal, "right").unwrap();
    assert!(right["cores"]["eos"]["layers"]["dispatcher"].is_null());
    assert_eq!(right["robot"]["id"], "r1");
  }

  #[test]
  fn rejects_cross_owner_and_duplicate_part() {
    let mut saved = graph();
    saved["nodes"]["eos/left/dispatcher/parts/control"]["settings"]["parts"][0]["hardware_node"] =
      json!("eos/right/hardware/mock/arm");
    assert_eq!(
      to_multi_internal(&saved).unwrap_err().code,
      "cross_eos_part"
    );
    let mut saved = graph();
    saved["nodes"]["eos/left/dispatcher/parts/second"] = json!({"node_type":"eos.dispatcher.parts.control_event@v0.2","settings":{"parts":[{"port":"arm","hardware_node":"eos/left/hardware/mock/arm","hardware_input":"command"}]},"inputs":{"arm":{"node":"eos/left/skill/demo/joint_position","output":"command"}}});
    assert_eq!(
      to_multi_internal(&saved).unwrap_err().code,
      "duplicate_part_owner"
    );
  }

  #[test]
  fn derives_named_ports_from_exact_package_hardware_contracts() {
    let mut saved = graph();
    saved["nodes"]["eos/left/hardware/robot/gripper"] = json!({
      "node_type":"eos.hardware.robot.gripper@v0.2",
      "package":{"id":"island/robot","version":"1.0.0"},
      "inputs":{"grip":{"node":"eos/left/dispatcher/parts/control","output":"gripper"}}
    });
    saved["nodes"]["eos/left/dispatcher/parts/control"]["settings"]["parts"]
      .as_array_mut().unwrap().push(json!({"port":"gripper","hardware_node":"eos/left/hardware/robot/gripper","hardware_input":"grip"}));
    saved["nodes"]["eos/left/dispatcher/parts/control"]["inputs"]["gripper"] =
      json!({"node":"eos/left/skill/demo/joint_position","output":"command"});
    let catalog = json!({"types":[
      {"id":"eos.hardware.mock.arm@v0.2","inputs":[{"name":"command","data_type":"arm_joint_position@v0.2","data_class":"command","transport":"in_process","delivery_mode":"event","contract":{"owner":"eos","id":"arm_joint_position@v0.2","version":"0.2"}}]},
      {"id":"eos.hardware.robot.gripper@v0.2","package":{"id":"island/robot","version":"1.0.0"},"inputs":[{"name":"grip","data_type":"gripper_target@v0.2","data_class":"command","transport":"in_process","delivery_mode":"event","contract":{"owner":"eos","id":"gripper_target@v0.2","version":"0.2"}}]}
    ]});
    let ports =
      derived_dispatcher_ports(&saved, "eos/left/dispatcher/parts/control", &catalog).unwrap();
    assert_eq!(ports["arm"]["data_type"], "arm_joint_position@v0.2");
    assert_eq!(ports["gripper"]["data_type"], "gripper_target@v0.2");
    assert_eq!(ports["gripper"]["name"], "gripper");
  }

  #[test]
  fn demo_owner_projection_preserves_selected_bridge_sources() {
    let mut saved = graph();
    let source = "ei/system/transfer/trigger";
    let ingress = "eos/left/skill/demo/trigger";
    saved["nodes"][source] = json!({"node_type":"ei.system.transfer.trigger@v0.2"});
    saved["nodes"][ingress] = json!({
      "node_type":"eos.skill.demo.joint_position@v0.2",
      "inputs":{"activation":{"node":source,"output":"activation"}}
    });
    let original = saved.clone();
    let projected = eos_owner_projection(&saved, "left").unwrap();
    let input = "/cores/eos/layers/skill/groups/demo/nodes/trigger/inputs/activation/node";
    assert_eq!(
      projected.pointer(input).unwrap(),
      "ei/system/transfer/trigger"
    );
    assert_eq!(
      eos_graph_projection(&saved, "left")
        .unwrap()
        .pointer(input)
        .unwrap(),
      source
    );
    assert_eq!(saved, original);
    assert_eq!(
      projected["cores"]["eos"]["layers"]["hardware"],
      eos_graph_projection(&saved, "left").unwrap()["cores"]["eos"]["layers"]["hardware"]
    );
    for wrong in [
      "ei.system.transfer.context@v0.2",
      "ei.system.transfer.custom@v0.2",
    ] {
      saved["nodes"][source]["node_type"] = json!(wrong);
      assert_eq!(
        eos_owner_projection(&saved, "left")
          .unwrap()
          .pointer(input)
          .unwrap(),
        source
      );
    }
    saved["nodes"][source]["node_type"] = json!("ei.system.transfer.trigger@v0.2");
    saved["nodes"][ingress]["inputs"]["activation"]["output"] = json!("snapshot");
    assert_eq!(
      eos_owner_projection(&saved, "left")
        .unwrap()
        .pointer(input)
        .unwrap(),
      source
    );
    saved["nodes"][ingress]["inputs"]["activation"]["output"] = json!("activation");
    saved["nodes"][ingress]["node_type"] = json!("eos.skill.demo.custom@v0.2");
    assert_eq!(
      eos_owner_projection(&saved, "left")
        .unwrap()
        .pointer(input)
        .unwrap(),
      source
    );
  }

  #[test]
  fn status_pool_source_stays_local_to_its_eos_owner() {
    let mut saved = graph();
    saved["nodes"]["eos/left/hardware/mock/arm_observer"] =
      json!({"node_type":"eos.hardware.mock.arm_observer@v0.2"});
    saved["nodes"]["eos/left/hardware/status/arm"] = json!({
      "node_type":"eos.hardware.status.pool@v0.2",
      "settings":{"source_node":"eos/left/hardware/mock/arm_observer","source_port":"observation","max_age_ms":100}
    });
    let projection = eos_owner_projection(&saved, "left").unwrap();
    assert_eq!(projection["cores"]["eos"]["instance_id"], "left");
    assert_eq!(
      projection["cores"]["eos"]["layers"]["hardware"]["groups"]["status"]["nodes"]["arm"]["settings"]
        ["source_node"],
      "eos/hardware/mock/arm_observer"
    );
    saved["nodes"]["eos/left/hardware/status/arm"]["settings"]["source_node"] =
      json!("eos/right/hardware/mock/arm");
    assert_eq!(
      to_multi_internal(&saved).unwrap_err().code,
      "invalid_status_source"
    );
  }
}
