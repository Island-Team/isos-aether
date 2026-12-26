//! Complete graph-declared EOS source to IsOS monitor paths.

/// Admitted graph-edge projection; admission and graph ownership stay in IsOS.
#[derive(Clone, Debug)]
pub struct Edge {
  pub source: String,
  pub target: String,
  pub output: String,
  pub input: String,
  pub routed: bool,
  pub data_type: String,
}
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Binding {
  pub monitor_path: String,
  pub frame_connected: bool,
  pub transfer_path: String,
  pub source_path: String,
  pub label: String,
  pub interval_ms: Option<u64>,
  pub single_frame: bool,
  pub encoding: Encoding,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub control_node: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub ingress_path: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Encoding {
  #[default]
  Any,
  Jpeg,
  Rgb8,
}

impl Encoding {
  pub fn accepts(self, encoding: &str) -> bool {
    matches!(
      (self, encoding),
      (Self::Any | Self::Jpeg, "jpeg") | (Self::Any | Self::Rgb8, "rgb8")
    )
  }
}

fn node<'a>(graph: &'a Value, path: &str) -> Option<&'a Value> {
  let parts: Vec<_> = path.split('/').collect();
  if let ["eos", instance, layer, group, id] = parts.as_slice() {
    return graph.pointer(&format!(
      "/eos_instances/{instance}/layers/{layer}/groups/{group}/nodes/{id}"
    ));
  }
  let [core, layer, group, id] = <[&str; 4]>::try_from(path.split('/').collect::<Vec<_>>()).ok()?;
  graph.pointer(&format!(
    "/cores/{core}/layers/{layer}/groups/{group}/nodes/{id}"
  ))
}

/// The owner and worker use local paths; API bindings keep saved graph identities.
#[derive(Debug, PartialEq, Eq)]
pub struct OwnerRoute {
  pub service: String,
  pub transfer_path: String,
  pub source_path: String,
}

fn local(path: &str) -> Option<(String, String)> {
  let pieces: Vec<_> = path.split('/').collect();
  if pieces.iter().any(|piece| piece.is_empty()) {
    return None;
  }
  match pieces.as_slice() {
    ["eos", layer, group, id] => Some(("eos".into(), format!("eos/{layer}/{group}/{id}"))),
    ["eos", instance, layer, group, id] => Some((
      format!("eos-{instance}"),
      format!("eos/{layer}/{group}/{id}"),
    )),
    _ => None,
  }
}
pub fn owner_route(binding: &Binding) -> Option<OwnerRoute> {
  if !binding.frame_connected || binding.transfer_path != binding.source_path {
    return None;
  }
  let (service, source_path) = local(&binding.source_path)?;
  Some(OwnerRoute {
    service,
    transfer_path: source_path.clone(),
    source_path,
  })
}

#[derive(Debug, PartialEq, Eq)]
pub struct ControlRoute {
  pub service: String,
  pub source_path: String,
  pub transfer_path: String,
  pub control_source_path: String,
  pub ingress_path: String,
}
pub fn control_owner_route(binding: &Binding) -> Option<ControlRoute> {
  let (service, ingress_path) = local(binding.ingress_path.as_deref()?)?;
  Some(ControlRoute {
    service,
    transfer_path: ingress_path.clone(),
    source_path: ingress_path.clone(),
    control_source_path: binding.control_node.clone()?,
    ingress_path,
  })
}

fn source(input: &Value) -> &Value {
  let binding = input.get("sources").unwrap_or(input);
  match binding.as_array().map(Vec::as_slice) {
    Some([only]) => only,
    Some(_) => &Value::Null,
    None => binding,
  }
}

const CONTROL_TYPE: &str = "eos.hardware.camera.control@v0.2";
const VISION_EXPORT: &str = "eos.pool.vision.image_snapshot@v0.2";
const POOL_INGEST: &str = "eos.pool.ingest.writer@v0.2";

fn same_owner(a: &str, b: &str) -> bool {
  matches!((local(a), local(b)), (Some((a, _)), Some((b, _))) if a == b)
}

fn capture_behind_export<'a>(
  graph: &'a Value,
  export: &str,
  producer: &Value,
) -> Option<&'a Value> {
  let pool = producer["resources"]["data"]["pool"].as_str()?;
  let parts = export.split('/').collect::<Vec<_>>();
  let pools = match parts.as_slice() {
    ["eos", instance, ..] if parts.len() == 5 => &graph["eos_instances"][*instance]["pools"],
    ["eos", ..] => &graph["cores"]["eos"]["pools"],
    _ => return None,
  };
  let source_path = pools[pool]["source_node"].as_str()?;
  let producer = node(graph, source_path)?;
  if !same_owner(export, source_path) {
    return None;
  }
  if producer["node_type"] == POOL_INGEST {
    let input = source(&producer["inputs"]["data"]);
    let capture_path = input["node"].as_str()?;
    return same_owner(export, capture_path)
      .then(|| node(graph, capture_path))
      .flatten();
  }
  Some(producer)
}

fn device_identity<'a>(graph: &'a Value, node: &'a Value) -> Option<(&'a str, &'a str, &'a Value)> {
  let settings = &node["adapter"]["settings"];
  let service = settings["service_instance"].as_str()?;
  let device = settings["device_id"]
    .as_str()
    .or_else(|| settings["simulator_node"].as_str())
    .or_else(|| {
      node["hardware_id"]
        .as_str()
        .and_then(|id| graph["robot"]["hardware"][id]["device_id"].as_str())
    })?;
  Some((
    service,
    device,
    node.get("package").unwrap_or(&node["adapter"]["package"]),
  ))
}

pub fn bindings(graph: &Value, _catalog: &Value, edges: &[Edge]) -> Result<Vec<Binding>, String> {
  let mut result = Vec::new();
  let Some(monitors) = graph
    .pointer("/cores/isos/layers/ui/groups/monitor/nodes")
    .and_then(Value::as_object)
  else {
    return Ok(result);
  };
  for (id, monitor) in monitors {
    if crate::workbench_host(monitor) != Some(crate::Host::Camera) {
      continue;
    }
    let monitor_path = format!("isos/ui/monitor/{id}");
    let control_edge = edges.iter().find(|edge| {
      edge.source == monitor_path
        && edge.output == "control"
        && edge.input == "control"
        && edge.data_type == "camera_control@v0.1"
        && edge.routed
        && node(graph, &edge.target).is_some_and(|target| target["node_type"] == CONTROL_TYPE)
    });
    if control_edge.is_some()
      && edges
        .iter()
        .filter(|edge| edge.source == monitor_path && edge.output == "control")
        .count()
        != 1
    {
      return Err(format!(
        "{monitor_path}: control connects to at most one free camera"
      ));
    }
    let monitor_input = source(&monitor["inputs"]["frame"]);
    let frame = monitor_input["node"].as_str();
    if frame.is_none() && !monitor_input.is_null() {
      return Err(format!("{monitor_path}: frame requires one EOS source"));
    }
    let empty = serde_json::json!({});
    let settings = crate::resolve_workbench_settings(
      monitor,
      monitor.get("settings").unwrap_or(&empty),
    )
    .map_err(|error| format!("{monitor_path}: invalid monitor settings: {error}"))?;
    let encoding: Encoding = serde_json::from_value(settings["encoding"].clone())
      .map_err(|error| format!("{monitor_path}: invalid monitor encoding: {error}"))?;
    let mut capture = None;
    let control_node = control_edge.map(|_| monitor_path.clone());
    let ingress_path = control_edge.map(|edge| edge.target.clone());
    let source_path = if let Some(source_path) = frame {
      let output = monitor_input["output"]
        .as_str()
        .ok_or_else(|| format!("{monitor_path}: image source output is missing"))?;
      let producer = node(graph, source_path)
        .ok_or_else(|| format!("{monitor_path}: image source is missing"))?;
      if local(source_path).is_none()
        || !edges.iter().any(|edge| {
          edge.source == source_path
            && edge.target == monitor_path
            && edge.output == output
            && edge.input == "frame"
            && edge.data_type == "image_frame@v0.2"
            && edge.routed
        })
      {
        return Err(format!(
          "{monitor_path}: camera monitor requires an admitted EOS image route"
        ));
      }
      capture = if matches!(
        producer["node_type"].as_str(),
        Some(VISION_EXPORT | "eos.pool.vision.export@v0.2")
      ) {
        capture_behind_export(graph, source_path, producer)
      } else {
        Some(producer)
      };
      if capture.unwrap_or(producer)["settings"]["frame_encoding"]
        .as_str()
        .is_some_and(|source_encoding| !encoding.accepts(source_encoding))
      {
        return Err(format!(
          "{monitor_path}: camera encoding does not match the monitor input"
        ));
      }
      source_path
    } else if let Some(edge) = control_edge {
      // The binding still identifies the independent target for camera leases.
      edge.target.as_str()
    } else {
      continue;
    };
    if let Some(edge) = control_edge {
      let target = node(graph, &edge.target).expect("checked control target");
      if frame.is_some()
        && (!same_owner(source_path, &edge.target)
          || capture
            .and_then(|camera| device_identity(graph, camera))
            .zip(device_identity(graph, target))
            .is_none_or(|(capture, controller)| capture != controller))
      {
        return Err(format!(
          "{monitor_path}: frame and control must select the same free camera"
        ));
      }
    }
    result.push(Binding {
      frame_connected: frame.is_some(),
      monitor_path,
      transfer_path: source_path.into(),
      source_path: source_path.into(),
      label: monitor["label"]
        .as_str()
        .filter(|value| !value.is_empty())
        .unwrap_or(id)
        .into(),
      interval_ms: None,
      encoding,
      single_frame: false,
      control_node,
      ingress_path,
    });
  }
  Ok(result)
}
