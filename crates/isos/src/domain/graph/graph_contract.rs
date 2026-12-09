//! Exact-version inspection of saved deployment graph bytes.

use anyhow::{Result, bail, ensure};
use serde::Serialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};

pub const MAX_GRAPH_BYTES: usize = 1024 * 1024;
pub const SUPPORTED_VERSIONS: [&str; 2] = ["0.2.1", "0.3.1"];
pub const LEGACY_SAVED_VERSION: &str = "0.3.0";
pub const SAVED_VERSION: &str = "0.2.1";

/// Saved documents use flat nodes; owner-local 0.2.1 projections retain cores.
pub fn is_saved(graph: &Value) -> bool {
  graph["version"] == SAVED_VERSION
    && (graph.get("nodes").is_some()
      || graph.get("robots").is_some()
      || graph.get("requirements").is_some())
}

pub fn uses_revisioned_generation(graph: &Value) -> bool {
  matches!(graph["version"].as_str(), Some("0.2.1" | "0.3.1"))
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Diagnostic {
  pub path: String,
  pub code: &'static str,
  pub message: String,
  #[serde(flatten)]
  pub context: BTreeMap<String, Value>,
}

impl std::fmt::Display for Diagnostic {
  fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    if self.context.is_empty() {
      write!(formatter, "{}: {}: {}", self.path, self.code, self.message)
    } else {
      write!(
        formatter,
        "{}",
        serde_json::to_string(self).map_err(|_| std::fmt::Error)?
      )
    }
  }
}
impl std::error::Error for Diagnostic {}

#[derive(Debug)]
pub struct SavedGraph {
  pub value: Value,
  pub revision: String,
}

fn diagnostic(path: String, code: &'static str, message: String) -> Diagnostic {
  Diagnostic {
    path,
    code,
    message,
    context: BTreeMap::new(),
  }
}

pub(crate) fn pointer_segment(segment: &str) -> String {
  segment.replace('~', "~0").replace('/', "~1")
}

pub fn saved_pointer(pointer: &str) -> String {
  let parts: Vec<_> = pointer.split('/').collect();
  if parts.len() < 9
    || parts[1] != "cores"
    || parts[3] != "layers"
    || parts[5] != "groups"
    || parts[7] != "nodes"
  {
    return pointer.to_owned();
  }
  let key = format!("{}/{}/{}/{}", parts[2], parts[4], parts[6], parts[8]);
  let mut result = format!("/nodes/{}", pointer_segment(&key));
  for part in parts.iter().skip(9) {
    result.push('/');
    result.push_str(part);
  }
  result
}

/// Iterate saved instances at their authored placement without assuming a group name.
pub struct GraphInstance<'a> {
  pub path: String,
  pub pointer: String,
  pub node: &'a Value,
}

pub fn instances(graph: &Value) -> Vec<GraphInstance<'_>> {
  let mut result = Vec::new();
  for (core_id, core) in graph["cores"].as_object().into_iter().flatten() {
    for (layer_id, layer) in core["layers"].as_object().into_iter().flatten() {
      for (group_id, group) in layer["groups"].as_object().into_iter().flatten() {
        for (node_id, node) in group["nodes"].as_object().into_iter().flatten() {
          result.push(GraphInstance {
            path: format!("{core_id}/{layer_id}/{group_id}/{node_id}"),
            pointer: format!(
              "/cores/{}/layers/{}/groups/{}/nodes/{}",
              pointer_segment(core_id),
              pointer_segment(layer_id),
              pointer_segment(group_id),
              pointer_segment(node_id)
            ),
            node,
          });
        }
      }
    }
  }
  result
}

pub fn revision(bytes: &[u8]) -> String {
  hex::encode(Sha256::digest(bytes))
}

/// Expand the flat saved format at the IsOS boundary. Owner and runtime
/// contracts continue to receive the existing 0.2.1 projection.
pub fn to_internal(graph: &Value) -> Result<Value, Diagnostic> {
  if is_saved(graph) {
    if graph.get("cores").is_some() {
      return Err(diagnostic(
        "/cores".into(),
        "invalid_graph",
        "saved graph must use flat nodes".into(),
      ));
    }
    let mut projection = graph.clone();
    projection["version"] = json!(super::multi_eos::MULTI_VERSION);
    let internal = to_internal(&projection)?;
    super::requirements::validate(graph).map_err(|error| {
      diagnostic(
        "/requirements".into(),
        "invalid_requirements",
        error.to_string(),
      )
    })?;
    return Ok(internal);
  }
  if graph["version"] == super::multi_eos::MULTI_VERSION {
    if graph.get("cores").is_some() {
      super::multi_eos::to_multi_flat(graph)?;
      return Ok(graph.clone());
    }
    return super::multi_eos::to_multi_internal(graph);
  }
  if graph["version"] != LEGACY_SAVED_VERSION {
    return Err(diagnostic(
      "/version".into(),
      "unsupported_graph_version",
      format!("saved graph must use {SAVED_VERSION} or {LEGACY_SAVED_VERSION}"),
    ));
  }
  if graph.get("cores").is_some() {
    return Err(diagnostic(
      "/cores".into(),
      "invalid_graph",
      "flat graph must not contain cores".into(),
    ));
  }
  if let Some(other) = graph.as_object().and_then(|root| {
    root
      .keys()
      .find(|key| !matches!(key.as_str(), "version" | "robot" | "nodes"))
  }) {
    return Err(diagnostic(
      format!("/{}", pointer_segment(other)),
      "invalid_graph",
      "unknown graph field".into(),
    ));
  }
  if !graph["robot"].is_object() {
    return Err(diagnostic(
      "/robot".into(),
      "invalid_graph",
      "robot must be an object".into(),
    ));
  }
  let nodes = graph
    .get("nodes")
    .and_then(Value::as_object)
    .ok_or_else(|| {
      diagnostic(
        "/nodes".into(),
        "invalid_graph",
        "nodes must be an object".into(),
      )
    })?;
  let mut internal = json!({"version":"0.2.1","robot":graph["robot"],"cores":{
    "isos":{"layers":{}},"ei":{"layers":{}},"eos":{"layers":{}}
  }});
  for (path, node) in nodes {
    let pointer = format!("/nodes/{}", pointer_segment(path));
    let parts: Vec<_> = path.split('/').collect();
    if parts.len() != 4
      || parts.iter().any(|part| {
        part.is_empty()
          || !part
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
      })
    {
      return Err(diagnostic(
        pointer,
        "invalid_node_path",
        "node key must be a canonical four-part path".into(),
      ));
    }
    let [core, layer, group, id] = [parts[0], parts[1], parts[2], parts[3]];
    if !matches!(core, "isos" | "ei" | "eos") {
      return Err(diagnostic(
        pointer,
        "unsupported_core",
        "node owner must be isos, ei, or eos".into(),
      ));
    }
    let Some(object) = node.as_object() else {
      return Err(diagnostic(
        pointer,
        "invalid_node",
        "node must be an object".into(),
      ));
    };
    if object.contains_key("id") {
      return Err(diagnostic(
        format!("{pointer}/id"),
        "duplicate_node_identity",
        "instance id comes from the node key".into(),
      ));
    }
    let mut instance = object.clone();
    instance.insert("id".into(), Value::String(id.into()));
    internal["cores"][core]["layers"][layer]["groups"][group]["nodes"][id] =
      Value::Object(instance);
  }
  Ok(internal)
}

pub fn internal_if_flat(graph: Value) -> Result<Value, Diagnostic> {
  if is_saved(&graph) || matches!(graph["version"].as_str(), Some("0.3.0" | "0.3.1")) {
    to_internal(&graph)
  } else {
    Ok(graph)
  }
}

/// Convert a nested graph into a new saved draft without changing references.
pub fn to_flat(graph: &Value) -> Result<Value, Diagnostic> {
  if is_saved(graph) || graph["version"] == super::multi_eos::MULTI_VERSION {
    let mut projection = graph.clone();
    projection["version"] = json!(super::multi_eos::MULTI_VERSION);
    let mut saved = if projection.get("nodes").is_some() {
      projection
    } else {
      super::multi_eos::to_multi_flat(&projection)?
    };
    saved["version"] = json!(SAVED_VERSION);
    super::requirements::refresh(&mut saved).map_err(|error| {
      diagnostic(
        "/requirements".into(),
        "invalid_requirements",
        error.to_string(),
      )
    })?;
    return Ok(saved);
  }
  if graph["version"] != "0.2.1" {
    return Err(diagnostic(
      "/version".into(),
      "unsupported_graph_version",
      "conversion requires graph 0.2.1".into(),
    ));
  }
  if let Some(other) = graph.as_object().and_then(|root| {
    root
      .keys()
      .find(|key| !matches!(key.as_str(), "version" | "robot" | "cores"))
  }) {
    return Err(diagnostic(
      format!("/{}", pointer_segment(other)),
      "invalid_graph",
      "unknown legacy graph field".into(),
    ));
  }
  let cores = graph["cores"].as_object().ok_or_else(|| {
    diagnostic(
      "/cores".into(),
      "invalid_graph",
      "cores must be an object".into(),
    )
  })?;
  if cores.len() != 3
    || !["isos", "ei", "eos"]
      .iter()
      .all(|core| cores.contains_key(*core))
  {
    return Err(diagnostic(
      "/cores".into(),
      "invalid_graph",
      "conversion requires exactly three cores".into(),
    ));
  }
  let mut nodes = Map::new();
  for instance in instances(graph) {
    let id = instance.path.rsplit('/').next().unwrap_or_default();
    if instance.node["id"] != id {
      return Err(diagnostic(
        format!("{}/id", instance.pointer),
        "conflicting_node_identity",
        "instance id differs from its map key".into(),
      ));
    }
    let mut node = instance
      .node
      .as_object()
      .ok_or_else(|| {
        diagnostic(
          instance.pointer.clone(),
          "invalid_node",
          "node must be an object".into(),
        )
      })?
      .clone();
    node.remove("id");
    nodes.insert(instance.path, Value::Object(node));
  }
  let flat = json!({"version":LEGACY_SAVED_VERSION,"robot":graph["robot"],"nodes":nodes});
  if to_internal(&flat)? != *graph {
    return Err(diagnostic(
      "/cores".into(),
      "conversion_would_lose_data",
      "legacy graph contains data outside convertible node placements".into(),
    ));
  }
  let migrated = super::multi_eos::migrate_030(&flat)?;
  to_flat(&migrated)
}

pub fn read(path: &Path) -> Result<SavedGraph> {
  let bytes = fs::read(path)?;
  parse(&bytes)
}

pub fn parse(bytes: &[u8]) -> Result<SavedGraph> {
  ensure!(bytes.len() <= MAX_GRAPH_BYTES, "node graph exceeds 1 MiB");
  let mut value: Value = serde_json::from_slice(bytes)?;
  ensure!(value.is_object(), "node graph must be a JSON object");
  if is_saved(&value) || matches!(value["version"].as_str(), Some("0.3.0" | "0.3.1")) {
    value = to_internal(&value)?;
  }
  Ok(SavedGraph {
    revision: revision(bytes),
    value,
  })
}

pub fn convert_021(bytes: &[u8], expected_revision: &str) -> Result<Value> {
  let raw: Value = serde_json::from_slice(bytes)?;
  ensure!(raw["version"] == "0.2.1", "conversion requires graph 0.2.1");
  let saved = parse(bytes)?;
  ensure!(
    saved.revision == expected_revision,
    "graph revision changed; reload before conversion"
  );
  ensure!(
    saved.value["version"] == "0.2.1",
    "conversion requires graph 0.2.1"
  );
  to_flat(&saved.value).map_err(Into::into)
}

/// Convert exact saved 0.3.0 bytes into a 0.3.1 draft under the same
/// optimistic revision fence used by earlier graph conversions.
pub fn convert_030(bytes: &[u8], expected_revision: &str) -> Result<Value> {
  ensure!(
    revision(bytes) == expected_revision,
    "graph revision changed; reload before conversion"
  );
  let raw: Value = serde_json::from_slice(bytes)?;
  let migrated = super::multi_eos::migrate_030(&raw)?;
  to_flat(&migrated).map_err(Into::into)
}

/// Convert exact saved 0.2.0 bytes into a 0.2.1 draft. The caller must
/// compare the same revision again when saving the returned graph.
pub fn convert_020(bytes: &[u8], expected_revision: &str) -> Result<Value> {
  let saved = parse(bytes)?;
  ensure!(
    saved.revision == expected_revision,
    "graph revision changed; reload before conversion"
  );
  ensure!(
    saved.value["version"] == "0.2.0",
    "conversion requires graph 0.2.0"
  );
  let mut graph = saved.value;
  graph["version"] = Value::String("0.2.1".into());
  Ok(graph)
}

pub fn version_diagnostic(graph: &Value) -> Option<Diagnostic> {
  let version = graph.get("version").and_then(Value::as_str);
  if version.is_some_and(|version| SUPPORTED_VERSIONS.contains(&version)) {
    return None;
  }
  Some(Diagnostic {
    path: "/version".into(),
    code: "unsupported_graph_version",
    message: format!(
      "graph version {} is unsupported; supported graph versions: {}",
      version.unwrap_or("<missing or invalid>"),
      SUPPORTED_VERSIONS.join(", ")
    ),
    context: BTreeMap::new(),
  })
}

/// A contributed type is identified by both its ID and exact package pin.
/// An unpinned instance may select only a built-in type.
pub fn type_for_node<'a>(catalog: &'a Value, node: &Value) -> Option<&'a Value> {
  let types = catalog["types"].as_array()?;
  let selected = node.get("package");
  let mut matches = types
    .iter()
    .filter(|entry| entry["id"] == node["node_type"] && entry.get("package") == selected);
  let definition = matches.next()?;
  matches.next().is_none().then_some(definition)
}

pub fn admission_diagnostic(graph: &Value, catalog: Option<&Value>) -> Option<Diagnostic> {
  if let Some(problem) = version_diagnostic(graph) {
    return Some(problem);
  }
  if let Err(error) = super::requirements::check_isos(graph, env!("CARGO_PKG_VERSION")) {
    return Some(diagnostic(
      "/requirements".into(),
      "incompatible_requirements",
      error.to_string(),
    ));
  }
  if is_saved(graph) || graph["version"] == super::multi_eos::MULTI_VERSION {
    let projected;
    let graph = if is_saved(graph) {
      projected = match to_internal(graph) {
        Ok(value) => value,
        Err(error) => return Some(error),
      };
      &projected
    } else {
      graph
    };
    let saved = if graph.get("nodes").is_some() {
      super::multi_eos::to_multi_internal(graph).map(|_| graph.clone())
    } else {
      super::multi_eos::to_multi_flat(graph)
    };
    let saved = match saved {
      Ok(saved) => saved,
      Err(problem) => return Some(problem),
    };
    return catalog.and_then(|catalog| super::multi_eos::admit_multi_edges(&saved, catalog).err());
  }
  let Some(cores) = graph.get("cores").and_then(Value::as_object) else {
    return Some(diagnostic(
      "/cores".into(),
      "invalid_graph",
      "cores must be an object".into(),
    ));
  };
  for core_id in ["isos", "ei", "eos"] {
    if !cores.contains_key(core_id) {
      return Some(diagnostic(
        format!("/cores/{core_id}"),
        "invalid_graph",
        format!("graph requires the {core_id} core"),
      ));
    }
  }
  if let Some(other) = cores
    .keys()
    .find(|id| !matches!(id.as_str(), "isos" | "ei" | "eos"))
  {
    return Some(diagnostic(
      format!("/cores/{}", pointer_segment(other)),
      "unsupported_core",
      "graph permits only isos, ei, and eos cores".into(),
    ));
  }
  for (core_id, core) in cores {
    let Some(layers) = core["layers"].as_object() else {
      return Some(diagnostic(
        format!("/cores/{core_id}/layers"),
        "invalid_graph",
        "layers must be an object".into(),
      ));
    };
    for (layer_id, layer) in layers {
      let Some(groups) = layer["groups"].as_object() else {
        continue;
      };
      for (group_id, group) in groups {
        let Some(nodes) = group["nodes"].as_object() else {
          continue;
        };
        for (node_id, node) in nodes {
          let path = format!(
            "/cores/{core_id}/layers/{}/groups/{}/nodes/{}",
            pointer_segment(layer_id),
            pointer_segment(group_id),
            pointer_segment(node_id)
          );
          let node_type = node["node_type"].as_str().unwrap_or("");
          let prefix = format!("{core_id}.{layer_id}.{group_id}.");
          let builtin_process = core_id == "isos"
            && layer_id == "process"
            && group_id == "component"
            && node_type == "isos.process.component@v0.2";
          let definition = catalog.and_then(|catalog| type_for_node(catalog, node));
          let registered = builtin_process
            || (node_type.starts_with(&prefix)
              && node_type.ends_with("@v0.2")
              && definition.is_some_and(|entry| {
                entry["core"] == *core_id
                  && entry["layer"] == *layer_id
                  && entry["group"] == *group_id
              }));
          if !registered {
            return Some(diagnostic(
              format!("{path}/node_type"),
              "unsupported_node_type",
              format!(
                "node type {node_type} has no registered 0.2.1 placement for its exact package pin"
              ),
            ));
          }
          if core_id == "eos"
            && let Some(frequency) = node.pointer("/adapter/settings/frequency_hz")
            && !frequency
              .as_f64()
              .is_some_and(|hz| hz.is_finite() && hz > 0.0 && hz <= 1000.0)
          {
            return Some(diagnostic(
              format!("{path}/adapter/settings/frequency_hz"),
              "invalid_source_frequency",
              "source capture frequency_hz must be finite and within (0, 1000] Hz".into(),
            ));
          }
          if let Some(definition) = definition {
            if definition["implementation"]["abi"] == "isos_node_v3"
              && (node["inputs"]
                .as_object()
                .is_some_and(|inputs| !inputs.is_empty())
                || node
                  .get("movement")
                  .is_some_and(|movement| !movement.is_null()))
            {
              return Some(diagnostic(
                path.clone(),
                "unsupported_native_media_route",
                "v3 nodes accept pool resources only and cannot advertise movement".into(),
              ));
            }
            if core_id == "isos"
              && definition.get("package").is_some()
              && matches!(
                definition["implementation"]["kind"].as_str(),
                Some("external" | "native_plugin")
              )
              && definition["implementation"]
                != serde_json::json!({"kind":"external","interface":"isos.ui.external.v1","version":"1","lifecycle_adapter":"unix-socket-v1"})
            {
              return Some(diagnostic(
                format!("{path}/node_type"),
                "owner_reader_unavailable",
                format!("IsOS has no executable adapter for contributed node type {node_type}"),
              ));
            }
            if definition["settings"].is_array()
              && let Err(error) =
                crate::domain::registry::node_schema::validate_instance_settings(node, definition)
            {
              return Some(diagnostic(
                format!("{path}/settings"),
                "invalid_node_settings",
                error.to_string(),
              ));
            }
          }
          if let Some(inputs) = node["inputs"].as_object() {
            let external_isos = |value: &Value| {
              value.pointer("/package/id").is_some()
                && value["node_type"]
                  .as_str()
                  .is_some_and(|id| id.starts_with("isos."))
                && catalog
                  .and_then(|catalog| type_for_node(catalog, value))
                  .is_some_and(|definition| {
                    definition["implementation"]["interface"] == "isos.ui.external.v1"
                  })
            };
            if external_isos(node) && !inputs.is_empty() {
              return Some(diagnostic(format!("{path}/inputs"), "edge_route_unavailable", "IsOS external UI inputs are delivered through the run-fenced UI interface, not graph edges".into()));
            }
            for (input, binding) in inputs {
              let Some(source) = binding["node"].as_str() else {
                continue;
              };
              let segments: Vec<_> = source.split('/').collect();
              if segments.len() != 4 || segments[0] != "isos" {
                continue;
              }
              let pointer = format!(
                "/cores/{}/layers/{}/groups/{}/nodes/{}",
                segments[0], segments[1], segments[2], segments[3]
              );
              if graph.pointer(&pointer).is_some_and(&external_isos) {
                return Some(diagnostic(
                  format!("{path}/inputs/{}", pointer_segment(input)),
                  "edge_route_unavailable",
                  "IsOS external UI outputs have no owner-supported graph route".into(),
                ));
              }
            }
          }
          if layer_id == "process"
            && group_id == "component"
            && node.pointer("/settings/command").is_some()
          {
            return Some(diagnostic(
              format!("{path}/settings/command"),
              "unsafe_process_node",
              "settings.command cannot be admitted; use role and bounded args".into(),
            ));
          }
        }
      }
    }
  }
  None
}

pub fn admit(graph: &Value, catalog: Option<&Value>) -> Result<()> {
  if let Some(diagnostic) = admission_diagnostic(graph, catalog) {
    bail!(diagnostic);
  }
  Ok(())
}

pub(crate) fn ei_owner_selected(graph: &Value) -> bool {
  has_unified_ei_layers(graph)
    || (graph["version"] == "0.3.1"
      && graph
        .pointer("/cores/ei/layers")
        .and_then(Value::as_object)
        .is_some_and(|layers| !layers.is_empty()))
    || graph
      .pointer("/cores/isos/layers/process/groups/component/nodes/ei")
      .is_some_and(|node| node["enabled"] != false)
}

pub fn has_unified_ei_layers(graph: &Value) -> bool {
  graph["version"] == "0.2.1"
    && graph
      .pointer("/cores/ei/layers")
      .and_then(Value::as_object)
      .is_some_and(|layers| !layers.is_empty())
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  fn graph() -> Value {
    json!({"version":"0.2.1","robot":{"id":"r","name":"R"},"cores":{
      "isos":{"layers":{"ui":{"groups":{"workbench":{"nodes":{"panel":{
        "id":"panel","node_type":"isos.ui.workbench.panel@v0.2"}}}}}}},
      "ei":{"layers":{}},"eos":{"layers":{}}
    }})
  }
  fn catalog() -> Value {
    json!({"types":[{"id":"isos.ui.workbench.panel@v0.2","core":"isos","layer":"ui","group":"workbench","settings":[]}]})
  }

  #[test]
  fn v3_media_consumers_reject_graph_edges_and_movement_at_apply() {
    let mut catalog = catalog();
    catalog["types"].as_array_mut().unwrap().push(json!({
      "id":"eos.vision.media.target@v0.2","core":"eos","layer":"vision","group":"media",
      "kind":"software","settings":[],"inputs":[],"outputs":[],
      "implementation":{"kind":"native_plugin","abi":"isos_node_v3","library":"media.so"}
    }));
    let mut graph = graph();
    graph["cores"]["eos"]["layers"] = json!({"vision":{"groups":{"media":{"nodes":{"target":{
      "id":"target","node_type":"eos.vision.media.target@v0.2","settings":{},"resources":{}
    }}}}}});
    assert!(admission_diagnostic(&graph, Some(&catalog)).is_none());
    let node = "/cores/eos/layers/vision/groups/media/nodes/target";
    graph.pointer_mut(node).unwrap()["inputs"] =
      json!({"frame":{"node":"eos/vision/media/source","output":"frame"}});
    assert_eq!(
      admission_diagnostic(&graph, Some(&catalog)).unwrap().code,
      "unsupported_native_media_route"
    );
    graph.pointer_mut(node).unwrap()["inputs"] = json!({});
    graph.pointer_mut(node).unwrap()["movement"] = json!({"modes":["joint_positions"],"limits":{}});
    assert_eq!(
      admission_diagnostic(&graph, Some(&catalog)).unwrap().code,
      "unsupported_native_media_route"
    );
  }

  #[test]
  fn flat_graph_round_trip_preserves_placement_and_edges() {
    let legacy = json!({"version":"0.2.1","robot":{"id":"r","name":"R"},"cores":{
      "isos":{"layers":{"ui":{"groups":{"button":{"nodes":{"trigger":{"id":"trigger","node_type":"isos.ui.button.trigger@v0.2"}}}}}}},
      "ei":{"layers":{"bridge":{"groups":{"input":{"nodes":{"trigger":{"id":"trigger","node_type":"ei.bridge.input.trigger@v0.2","inputs":{"activation":{"node":"isos/ui/button/trigger","output":"activation"}}}}}}}}},
      "eos":{"layers":{}}
    }});
    let flat = to_flat(&legacy).unwrap();
    assert_eq!(flat["version"], SAVED_VERSION);
    assert!(flat.get("cores").is_none());
    assert!(flat["nodes"]["ei/bridge/input/trigger"].get("id").is_none());
    let internal = to_internal(&flat).unwrap();
    assert_eq!(internal["version"], super::super::multi_eos::MULTI_VERSION);
    assert_eq!(internal["eos_instances"]["primary"]["robot_id"], "r");
    assert_eq!(
      internal["cores"]["ei"]["layers"]["bridge"]["groups"]["input"]["nodes"]["trigger"]["inputs"]
        ["activation"]["node"],
      "isos/ui/button/trigger"
    );
  }

  #[test]
  fn flat_graph_rejects_ambiguous_identity_and_bad_path() {
    let mut graph = json!({"version":SAVED_VERSION,"robots":{"r":{"name":"Robot"}},"eos_instances":{"primary":{"robot_id":"r"}},"nodes":{"ei/bridge/input/trigger":{"node_type":"ei.bridge.input.trigger@v0.2"}}});
    graph["nodes"]["ei/bridge/input/trigger"]["id"] = json!("other");
    assert_eq!(to_internal(&graph).unwrap_err().code, "invalid_node");
    graph["nodes"]
      .as_object_mut()
      .unwrap()
      .remove("ei/bridge/input/trigger");
    graph["nodes"]["ei/bridge/trigger"] = json!({"node_type":"ei.bridge.input.trigger@v0.2"});
    assert_eq!(to_internal(&graph).unwrap_err().code, "invalid_node_path");
  }

  #[test]
  fn conversion_requires_exact_old_revision() {
    let bytes = serde_json::to_vec(&graph()).unwrap();
    assert!(convert_021(&bytes, &"0".repeat(64)).is_err());
    let converted = convert_021(&bytes, &revision(&bytes)).unwrap();
    assert_eq!(converted["version"], SAVED_VERSION);
    let new_bytes = serde_json::to_vec(&converted).unwrap();
    assert!(convert_021(&new_bytes, &revision(&new_bytes)).is_err());
  }

  #[test]
  fn saved_pointer_escapes_canonical_node_key() {
    assert_eq!(
      saved_pointer("/cores/ei/layers/bridge/groups/input/nodes/trigger/node_type"),
      "/nodes/ei~1bridge~1input~1trigger/node_type"
    );
  }

  #[test]
  fn accepts_only_graph_format_021() {
    assert!(version_diagnostic(&graph()).is_none());
    for version in ["0.1.0", "0.2.0", "1.0.0", "2.0.0"] {
      let diagnostic = version_diagnostic(&json!({"version":version})).unwrap();
      assert_eq!(diagnostic.path, "/version");
      assert_eq!(diagnostic.code, "unsupported_graph_version");
    }
  }

  #[test]
  fn requires_exactly_three_cores() {
    let mut missing = graph();
    missing["cores"].as_object_mut().unwrap().remove("ei");
    assert_eq!(
      admission_diagnostic(&missing, Some(&catalog()))
        .unwrap()
        .path,
      "/cores/ei"
    );
    let mut extra = graph();
    extra["cores"]["other"] = json!({"layers":{}});
    assert_eq!(
      admission_diagnostic(&extra, Some(&catalog())).unwrap().code,
      "unsupported_core"
    );
    assert!(admission_diagnostic(&graph(), Some(&catalog())).is_none());
  }

  #[test]
  fn rejects_out_of_range_instance_capture_frequency() {
    let mut value = graph();
    value["cores"]["eos"]["layers"]["hardware"]["groups"]["camera"]["nodes"]["front"] =
      json!({"id":"front","node_type":"eos.hardware.camera.device@v0.2"});
    let mut types = catalog();
    types["types"]
      .as_array_mut()
      .unwrap()
      .push(json!({"id":"eos.hardware.camera.device@v0.2",
      "core":"eos","layer":"hardware","group":"camera","settings":[]}));
    for invalid in [json!(0), json!(-1), json!(1000.1), json!("30")] {
      value["cores"]["eos"]["layers"]["hardware"]["groups"]["camera"]["nodes"]["front"]["adapter"]
        ["settings"]["frequency_hz"] = invalid;
      let issue = admission_diagnostic(&value, Some(&types)).unwrap();
      assert_eq!(issue.code, "invalid_source_frequency");
      assert!(issue.path.ends_with("/adapter/settings/frequency_hz"));
    }
    value["cores"]["eos"]["layers"]["hardware"]["groups"]["camera"]["nodes"]["front"]["adapter"]
      ["settings"]["frequency_hz"] = json!(1000.0);
    assert!(admission_diagnostic(&value, Some(&types)).is_none());
  }

  #[test]
  fn instance_paths_follow_authored_placement() {
    let value = json!({"cores":{"eos":{"layers":{"sensors":{"groups":{"front~rgb":{"nodes":{"camera_one":{"node_type":"eos.sensors.front~rgb.device@v0.2"}}}}}}}}});
    let entries = instances(&value);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, "eos/sensors/front~rgb/camera_one");
    assert_eq!(
      entries[0].pointer,
      "/cores/eos/layers/sensors/groups/front~0rgb/nodes/camera_one"
    );
  }

  #[test]
  fn admits_builtin_owner_process_without_eos_catalog_entry() {
    let mut value = graph();
    value["cores"]["isos"]["layers"]["process"] = json!({"groups":{"component":{"nodes":{"eos":{
      "id":"eos","node_type":"isos.process.component@v0.2","settings":{"role":"eos"}
    }}}}});
    assert!(admission_diagnostic(&value, Some(&catalog())).is_none());
  }

  #[test]
  fn rejects_legacy_type_and_wrong_core_placement() {
    let mut legacy = graph();
    legacy["cores"]["isos"]["layers"]["ui"]["groups"]["workbench"]["nodes"]["panel"]["node_type"] =
      json!("isos.ui.keyboard@v0.2");
    assert_eq!(
      admission_diagnostic(&legacy, Some(&catalog()))
        .unwrap()
        .code,
      "unsupported_node_type"
    );
    let mut misplaced = graph();
    let node =
      misplaced["cores"]["isos"]["layers"]["ui"]["groups"]["workbench"]["nodes"]["panel"].take();
    misplaced["cores"]["ei"]["layers"]["ui"]["groups"]["workbench"]["nodes"]["panel"] = node;
    misplaced["cores"]["isos"]["layers"]["ui"]["groups"]["workbench"]["nodes"]
      .as_object_mut()
      .unwrap()
      .remove("panel");
    assert_eq!(
      admission_diagnostic(&misplaced, Some(&catalog()))
        .unwrap()
        .code,
      "unsupported_node_type"
    );
  }

  #[test]
  fn detects_ei_layers_in_the_ei_core() {
    assert!(!has_unified_ei_layers(&graph()));
    let mut populated = graph();
    populated["cores"]["ei"]["layers"]["bridge"] = json!({"groups":{}});
    assert!(has_unified_ei_layers(&populated));
  }

  #[test]
  fn conversion_preserves_instances_edges_settings_and_pins() {
    let source = json!({"version":"0.2.0","robot":{"id":"r","name":"R"},"cores":{"isos":{"layers":{"ui":{"groups":{"x":{"nodes":{"a":{"id":"a","node_type":"isos.ui.x.a@v0.2","settings":{"n":7},"package":{"id":"x/y","version":"1"},"inputs":{"in":{"node":"ei/bridge/x/b","output":"out"}}}}}}}}},"ei":{"layers":{}},"eos":{"layers":{}}}});
    let bytes = serde_json::to_vec(&source).unwrap();
    assert!(convert_020(&bytes, &"0".repeat(64)).is_err());
    let converted = convert_020(&bytes, &revision(&bytes)).unwrap();
    let mut expected = source;
    expected["version"] = json!("0.2.1");
    assert_eq!(converted, expected);
  }

  #[test]
  fn contributed_isos_external_node_requires_an_executable_owner_adapter() {
    let mut graph = graph();
    graph["cores"]["isos"]["layers"]["ui"]["groups"]["workbench"]["nodes"]["panel"]["package"] =
      json!({"id":"community/panel","version":"1.0.0"});
    let mut catalog = catalog();
    catalog["types"][0]["package"] = json!({"id":"community/panel","version":"1.0.0"});
    catalog["types"][0]["implementation"] = json!({"kind":"external","interface":"community.panel.v1","version":"1","lifecycle_adapter":"process-v1"});
    let problem = admission_diagnostic(&graph, Some(&catalog)).unwrap();
    assert_eq!(problem.code, "owner_reader_unavailable");
    assert!(problem.path.ends_with("/node_type"));
    catalog["types"][0]["implementation"] = json!({"kind":"external","interface":"isos.ui.external.v1","version":"1","lifecycle_adapter":"unix-socket-v1"});
    assert!(admission_diagnostic(&graph, Some(&catalog)).is_none());
  }

  #[test]
  fn same_type_id_from_two_packages_resolves_only_by_exact_pin() {
    let mut graph = graph();
    let node_path = "/cores/isos/layers/ui/groups/workbench/nodes/panel";
    let mut catalog = catalog();
    let mut first = catalog["types"][0].clone();
    first["package"] = json!({"id":"vendor/one","version":"1.0.0"});
    first["settings"] = json!([{"name":"one","data_type":"string","required":true}]);
    first["implementation"] = json!({"kind":"external","interface":"isos.ui.external.v1","version":"1","lifecycle_adapter":"unix-socket-v1"});
    let mut second = first.clone();
    second["package"] = json!({"id":"vendor/two","version":"2.0.0"});
    second["settings"][0]["name"] = json!("two");
    catalog["types"] = json!([first, second]);

    assert_eq!(
      admission_diagnostic(&graph, Some(&catalog)).unwrap().code,
      "unsupported_node_type"
    );
    graph.pointer_mut(node_path).unwrap()["package"] = json!({"id":"vendor/two","version":"2.0.0"});
    graph.pointer_mut(node_path).unwrap()["settings"] = json!({"two":"selected"});
    assert!(admission_diagnostic(&graph, Some(&catalog)).is_none());
    graph.pointer_mut(node_path).unwrap()["package"]["version"] = json!("1.0.0");
    assert_eq!(
      admission_diagnostic(&graph, Some(&catalog)).unwrap().code,
      "unsupported_node_type"
    );
    graph.pointer_mut(node_path).unwrap()["package"] = json!({"id":"vendor/one","version":"1.0.0"});
    assert_eq!(
      admission_diagnostic(&graph, Some(&catalog)).unwrap().code,
      "invalid_node_settings"
    );
  }
}
