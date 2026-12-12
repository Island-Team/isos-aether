//! Complete graph-declared camera to EOS transfer to IsOS monitor paths.

/// Admitted graph-edge projection; admission and graph ownership stay in IsOS.
#[derive(Clone, Debug)]
pub struct Edge {
  pub source: String,
  pub target: String,
  pub output: String,
  pub input: String,
  pub routed: bool,
  pub frequency_hz: Option<f64>,
  pub data_type: String,
}
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Binding {
  pub monitor_path: String,
  pub transfer_path: String,
  pub source_path: String,
  pub label: String,
  pub interval_ms: Option<u64>,
  #[serde(skip_serializing)]
  pub single_frame: bool,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub control_node: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub ingress_path: Option<String>,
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
  let (service, transfer_path) = local(&binding.transfer_path)?;
  let (source_service, source_path) = local(&binding.source_path)?;
  (service == source_service).then_some(OwnerRoute {
    service,
    transfer_path,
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
  let route = owner_route(binding)?;
  let (service, ingress_path) = local(binding.ingress_path.as_deref()?)?;
  (route.service == service).then_some(ControlRoute { service, source_path:route.source_path, transfer_path:route.transfer_path, control_source_path:binding.control_node.clone()?, ingress_path })
}

fn source(input: &Value) -> &Value {
  input.get("sources").unwrap_or(input)
}

pub fn bindings(graph: &Value, catalog: &Value, edges: &[Edge]) -> Result<Vec<Binding>, String> {
  let mut result = Vec::new();
  let Some(monitors) = graph
    .pointer("/cores/isos/layers/ui/groups/monitor/nodes")
    .and_then(Value::as_object)
  else {
    return Ok(result);
  };
  for (id, monitor) in monitors {
    if monitor["node_type"] != "isos.ui.monitor.camera@v0.2" {
      continue;
    }
    let monitor_path = format!("isos/ui/monitor/{id}");
    let monitor_input = source(&monitor["inputs"]["frame"]);
    let transfer_path = monitor_input["node"]
      .as_str()
      .ok_or_else(|| format!("{monitor_path}: camera monitor requires a transfer frame input"))?;
    let transfer = node(graph, transfer_path)
      .ok_or_else(|| format!("{monitor_path}: transfer node is missing"))?;
    if transfer["node_type"] != "eos.interface.egress.camera_flow@v0.2"
      || monitor_input["output"] != "frame"
      || !edges.iter().any(|edge| {
        edge.source == transfer_path
          && edge.target == monitor_path
          && edge.output == "frame"
          && edge.input == "frame"
          && edge.routed
      })
    {
      return Err(format!(
        "{monitor_path}: camera monitor requires a routed EOS transfer"
      ));
    }
    let transfer_input = source(&transfer["inputs"]["frame"]);
    let source_path = transfer_input["node"]
      .as_str()
      .ok_or_else(|| format!("{transfer_path}: camera transfer requires a camera frame input"))?;
    let producer = node(graph, source_path)
      .ok_or_else(|| format!("{transfer_path}: image source is missing"))?;
    let pool_export = producer["node_type"] == "eos.pool.vision.export@v0.2"
      || catalog["types"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|definition| {
          definition["id"] == producer["node_type"]
            && definition.get("package") == producer.get("package")
            && definition["core"] == "eos"
            && definition["layer"] == "pool"
            && definition["group"] == "custom"
            && definition["implementation"]["kind"] == "host_pool"
            && definition["implementation"]["interface"] == "pool_export"
            && definition["implementation"]["version"] == "1"
        });
    let output = if pool_export { "data" } else { "frame" };
    if !source_path.starts_with("eos/")
      || transfer_input["output"] != output
      || !edges.iter().any(|edge| {
        edge.source == source_path
          && edge.target == transfer_path
          && edge.output == output
          && edge.input == "frame"
          && edge.data_type == "image_frame@v0.2"
          && edge.routed
      })
    {
      return Err(format!(
        "{transfer_path}: camera transfer requires a routed camera frame"
      ));
    }
    let edge_rate = edges
      .iter()
      .filter(|edge| {
        (edge.source == source_path && edge.target == transfer_path)
          || (edge.source == transfer_path && edge.target == monitor_path)
      })
      .filter_map(|edge| edge.frequency_hz)
      .chain(
        [&monitor["inputs"]["frame"], &transfer["inputs"]["frame"]]
          .into_iter()
          .filter_map(|input| {
            input
              .pointer("/desired_rate_hz/max")
              .and_then(Value::as_f64)
          }),
      )
      .reduce(f64::min);
    // Only a downstream delivery cap controls this interval. The package's
    // optional official frequency does not schedule or throttle capture.
    let interval_ms = edge_rate.and_then(|rate| {
      let period_ms = (1000.0 / rate).ceil();
      (period_ms.is_finite() && period_ms <= 31_536_000_000.0).then(|| period_ms.max(1.0) as u64)
    });
    let single_frame = edge_rate.is_some() && interval_ms.is_none();
    let mut control_node = None;
    let mut ingress_path = None;
    if let Some(control) = producer.pointer("/inputs/control") {
      let input = source(control);
      let ingress = input["node"].as_str().ok_or_else(|| format!("{source_path}: camera control requires an ingress"))?;
      let declaration = node(graph, ingress).ok_or_else(|| format!("{ingress}: control ingress is missing"))?;
      let ingress_input = source(&declaration["inputs"]["control"]);
      let ui = ingress_input["node"].as_str().ok_or_else(|| format!("{ingress}: UI control source is missing"))?;
      let ui_declaration = node(graph, ui).ok_or_else(|| format!("{ui}: UI control node is missing"))?;
      if input["output"] != "control" || ingress_input["output"] != "control"
        || declaration["node_type"] != "eos.interface.ingress.camera_control@v0.2"
        || ui_declaration["node_type"] != "isos.ui.control.camera@v0.2"
        || ![(ui, ingress), (ingress, source_path)].iter().all(|(from, to)| edges.iter().any(|edge| edge.source == *from && edge.target == *to && edge.output == "control" && edge.input == "control" && edge.data_type == "camera_control@v0.1" && edge.routed))
      { return Err(format!("{source_path}: camera control requires the exact admitted UI control to ingress to camera chain")); }
      if local(ingress).map(|(owner,_)| owner) != local(source_path).map(|(owner,_)| owner) { return Err(format!("{ingress}: camera control crosses EOS owners")); }
      control_node = Some(ui.into());
      ingress_path = Some(ingress.into());
    }
    let binding = Binding {
      monitor_path,
      transfer_path: transfer_path.into(),
      source_path: source_path.into(),
      label: monitor["label"]
        .as_str()
        .filter(|value| !value.is_empty())
        .unwrap_or(id)
        .into(),
      interval_ms,
      single_frame,
      control_node,
      ingress_path,
    };
    if owner_route(&binding).is_none() {
      return Err(format!(
        "{transfer_path}: camera source is outside the transfer owner"
      ));
    }
    result.push(binding);
  }
  Ok(result)
}
