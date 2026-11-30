//! Graph-selected node diagnostics. Owners retain data and input authority.
use super::*;
use axum::body::Bytes;
use crate::{domain::graph::graph_contract, runtime::owners::owner_services};

struct DebugCatalog {
  graph_path: PathBuf,
  run_id: String,
  revision: String,
  value: Arc<Value>,
}

fn selected_catalog(
  paths: &Paths,
  deployment: &str,
  saved: &graph_contract::SavedGraph,
  status: &Value,
) -> anyhow::Result<Arc<Value>> {
  // The selected runtime catalog is immutable within a run. Keep one entry,
  // replacing it on run/revision/home changes rather than probing setup per sample.
  static CACHE: OnceLock<std::sync::Mutex<Option<DebugCatalog>>> = OnceLock::new();
  let run = status["run_id"].as_str().unwrap_or_default();
  if run.is_empty() || status["active_revision"] != saved.revision {
    return process::catalog_for_graph(paths, &saved.value).map(Arc::new);
  }
  let graph_path = paths.node_graph_path(deployment);
  let mut cache = CACHE
    .get_or_init(|| std::sync::Mutex::new(None))
    .lock()
    .map_err(|_| anyhow::anyhow!("debug catalog lock poisoned"))?;
  if let Some(entry) = cache.as_ref()
    && entry.graph_path == graph_path
    && entry.run_id == run
    && entry.revision == saved.revision
  {
    return Ok(entry.value.clone());
  }
  let value = Arc::new(process::catalog_for_graph(paths, &saved.value)?);
  *cache = Some(DebugCatalog {
    graph_path,
    run_id: run.into(),
    revision: saved.revision.clone(),
    value: value.clone(),
  });
  Ok(value)
}

fn connections(nodes: &serde_json::Map<String, Value>, selected: &str) -> Vec<Value> {
  fn sources<'a>(binding: &'a Value, result: &mut Vec<&'a Value>) {
    if let Some(items) = binding.as_array() {
      for item in items {
        sources(item, result);
      }
    } else if let Some(items) = binding.get("sources") {
      sources(items, result);
    } else if binding["node"].is_string() {
      result.push(binding);
    }
  }
  let mut result = Vec::new();
  for (target, instance) in nodes {
    for (input, binding) in instance["inputs"].as_object().into_iter().flatten() {
      let mut bindings = Vec::new();
      sources(binding, &mut bindings);
      for source in bindings {
        if target == selected || source["node"] == selected {
          result.push(json!({"source":source["node"],"output":source["output"],"target":target,"input":input}));
        }
      }
    }
  }
  result
}

fn used_data_types(definition: &Value, catalog: &Value) -> Vec<Value> {
  let mut used = std::collections::BTreeMap::<String, Vec<Value>>::new();
  for direction in ["inputs", "outputs"] {
    for port in definition[direction].as_array().into_iter().flatten() {
      if let Some(id) = port["data_type"].as_str() {
        used.entry(id.into()).or_default().push(json!({
          "direction":direction,"port":port["name"]
        }));
      }
    }
  }
  used.into_iter().map(|(id, ports)| {
    let registered = catalog["data_types"].as_array()
      .and_then(|types| types.iter().find(|descriptor| descriptor["id"] == id));
    let Some(registered) = registered else {
      return json!({"id":id,"available":false,"ports":ports});
    };
    let mut descriptor = registered.clone();
    let package = descriptor.as_object_mut().and_then(|object| object.remove("package"));
    let provenance = match package {
      Some(package) => json!({"origin":"package","package":package}),
      None => json!({"origin":"canonical"}),
    };
    json!({"id":id,"available":true,"descriptor":descriptor,"provenance":provenance,"ports":ports})
  }).collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
  schema_version: u32,
  op: String,
  #[serde(default)]
  node: Option<String>,
  #[serde(default)]
  port: Option<String>,
  #[serde(default)]
  owner: Option<String>,
  #[serde(default)]
  run_id: Option<String>,
  #[serde(default)]
  active_revision: Option<String>,
  #[serde(default)]
  after_sequence: u64,
  #[serde(default)]
  payload: Value,
}

pub(crate) async fn handle(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  body: Bytes,
) -> ApiResult {
  authorized(&app, &headers)?;
  static SLOTS: OnceLock<Arc<Semaphore>> = OnceLock::new();
  let permit = SLOTS
    .get_or_init(|| Arc::new(Semaphore::new(4)))
    .clone()
    .try_acquire_owned()
    .map_err(|_| err(StatusCode::SERVICE_UNAVAILABLE, "node debug is busy"))?;
  if body.len() > 131072 {
    return Err(err(
      StatusCode::PAYLOAD_TOO_LARGE,
      "debug request exceeds 128 KiB",
    ));
  }
  let request: Request = serde_json::from_slice(&body)
    .map_err(|_| err(StatusCode::BAD_REQUEST, "invalid debug request"))?;
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  tokio::task::spawn_blocking(move || {
    let _permit = permit;
    dispatch(&paths, &deployment, request)
  })
  .await
  .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?
}

fn owner(path: &str) -> Option<(String, String)> {
  let parts: Vec<_> = path.split('/').collect();
  if parts.iter().any(|part| {
    part.is_empty()
      || part.len() > 48
      || !part
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
  }) {
    return None;
  }
  match parts.as_slice() {
    ["eos", instance, layer, group, id] => Some((
      format!("eos-{instance}"),
      format!("eos/{layer}/{group}/{id}"),
    )),
    [core @ ("ei" | "isos"), ..] if parts.len() == 4 => Some((core.to_string(), path.into())),
    _ => None,
  }
}

fn debug_allowed(instance: &Value, definition: &Value, port: &str) -> bool {
  instance["debug_inputs"]
    .as_array()
    .is_some_and(|ports| ports.iter().any(|p| p == port))
    && (definition["kind"] == "software")
    && definition["layer"] != "dispatcher"
    && definition["safety_adapter_type"].is_null()
}

fn dispatch(paths: &Paths, deployment: &str, request: Request) -> ApiResult {
  if request.schema_version != 1
    || !matches!(request.op.as_str(), "list" | "info" | "echo" | "pub")
    || request
      .owner
      .as_deref()
      .is_some_and(|o| !matches!(o, "isos" | "ei" | "eos"))
    || (request.op != "pub" && !request.payload.is_null())
  {
    return Err(err(StatusCode::BAD_REQUEST, "invalid debug operation"));
  }
  let saved = graph_contract::read(&paths.node_graph_path(deployment))
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  let flat = graph_contract::to_flat(&saved.value)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  let nodes = flat["nodes"]
    .as_object()
    .ok_or_else(|| err(StatusCode::SERVICE_UNAVAILABLE, "graph nodes unavailable"))?;
  let status = crate::runtime::manager::manager_status_for_http(paths, deployment)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if request.op == "list" {
    let mut states = std::collections::BTreeMap::new();
    let mut entries = Vec::new();
    for (path, instance) in nodes {
      let Some((key, _)) = owner(path) else {
        continue;
      };
      let core = path.split('/').next().unwrap_or_default();
      if request
        .owner
        .as_deref()
        .is_some_and(|filter| filter != core)
      {
        continue;
      }
      let state = states.entry(key.clone()).or_insert_with(|| {
        if core == "isos" {
          status["state"].clone()
        } else {
          owner_services::selected_identity(paths, &key)
            .ok()
            .filter(|reply| {
              reply["run_id"] == status["run_id"] && reply["revision"] == status["active_revision"]
            })
            .map(|reply| reply["state"].clone())
            .unwrap_or(json!("unavailable"))
        }
      });
      entries.push(
        json!({"node":path,"node_type":instance["node_type"],"owner":key,"owner_state":state}),
      );
    }
    return ok(
      json!({"revision":saved.revision,"run_id":status["run_id"],"active_revision":status["active_revision"],"nodes":entries}),
    );
  }
  let path = request
    .node
    .as_deref()
    .ok_or_else(|| err(StatusCode::BAD_REQUEST, "node is required"))?;
  let (key, local) =
    owner(path).ok_or_else(|| err(StatusCode::BAD_REQUEST, "invalid node path"))?;
  let instance = nodes
    .get(path)
    .ok_or_else(|| err(StatusCode::NOT_FOUND, "node is absent"))?;
  let catalog = selected_catalog(paths, deployment, &saved, &status)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  let definition = catalog["types"]
    .as_array()
    .and_then(|types| {
      types
        .iter()
        .find(|t| t["id"] == instance["node_type"] && t["package"] == instance["package"])
    })
    .ok_or_else(|| err(StatusCode::UNPROCESSABLE_ENTITY, "node type is unavailable"))?;
  if request.op == "info" {
    let state = if key == "isos" {
      status["state"].clone()
    } else {
      owner_services::selected_identity(paths, &key)
        .ok()
        .filter(|reply| {
          reply["run_id"] == status["run_id"] && reply["revision"] == status["active_revision"]
        })
        .map(|reply| reply["state"].clone())
        .unwrap_or(json!("unavailable"))
    };
    return ok(
      json!({"node":path,"owner":key,"owner_state":state,"revision":saved.revision,"run_id":status["run_id"],"active_revision":status["active_revision"],"instance":instance,"definition":definition,"connections":connections(nodes,path),"data_types":used_data_types(definition,&catalog)}),
    );
  }
  let run = request
    .run_id
    .as_deref()
    .filter(|s| !s.is_empty())
    .ok_or_else(|| err(StatusCode::BAD_REQUEST, "run_id is required"))?;
  let revision = request
    .active_revision
    .as_deref()
    .filter(|s| s.len() == 64)
    .ok_or_else(|| err(StatusCode::BAD_REQUEST, "active_revision is required"))?;
  if status["run_id_state"] != "known"
    || !matches!(status["state"].as_str(), Some("running" | "degraded"))
    || status["run_id"] != run
    || status["active_revision"] != revision
    || saved.revision != revision
  {
    return Err(err(
      StatusCode::CONFLICT,
      "debug run or graph fence is stale",
    ));
  }
  let port = request
    .port
    .as_deref()
    .ok_or_else(|| err(StatusCode::BAD_REQUEST, "port is required"))?;
  let direction = if request.op == "pub" {
    "inputs"
  } else {
    "outputs"
  };
  let descriptor = definition[direction]
    .as_array()
    .and_then(|ports| ports.iter().find(|p| p["name"] == port))
    .ok_or_else(|| err(StatusCode::UNPROCESSABLE_ENTITY, "port is not registered"))?;
  let data_type = catalog["data_types"]
    .as_array()
    .and_then(|types| types.iter().find(|t| t["id"] == descriptor["data_type"]))
    .ok_or_else(|| err(StatusCode::UNPROCESSABLE_ENTITY, "data type is unavailable"))?;
  if request.op == "pub" {
    if status["state"] != "running" || !debug_allowed(instance, definition, port) {
      return Err(err(
        StatusCode::UNPROCESSABLE_ENTITY,
        "debug input is not admitted",
      ));
    }
    let bytes = serde_json::to_vec(&request.payload)
      .map_err(|_| err(StatusCode::BAD_REQUEST, "invalid payload"))?;
    if bytes.len() > 65536
      || bytes.len() as u64 > data_type["max_payload_bytes"].as_u64().unwrap_or(0)
    {
      return Err(err(
        StatusCode::PAYLOAD_TOO_LARGE,
        "debug payload exceeds its bound",
      ));
    }
    let validator = node_sdk::compiled_data_schema(&data_type["schema"])
      .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
    if !validator.is_valid(&request.payload) {
      return Err(err(
        StatusCode::UNPROCESSABLE_ENTITY,
        "debug payload does not match its type",
      ));
    }
  }
  let mut reply = if key == "isos" {
    if definition["implementation"]["interface"] != "isos.ui.external.v1" {
      return Err(err(
        StatusCode::UNPROCESSABLE_ENTITY,
        "node runtime does not support debug access",
      ));
    }
    let op = if request.op == "pub" { "input" } else { "read" };
    let reply = crate::runtime::manager::isos_external::request(
      paths,
      deployment,
      run,
      revision,
      path,
      op,
      json!({"port":port,"value":request.payload}),
    )
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
    if op == "read" {
      let validator = jsonschema::validator_for(&data_type["schema"])
        .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
      if !validator.is_valid(&reply["payload"]) {
        return Err(err(
          StatusCode::SERVICE_UNAVAILABLE,
          "external debug output type mismatch",
        ));
      }
    }
    json!({"ok":true,"run_id":run,"revision":revision,"sample":if op == "read" {json!({"sequence":null,"output":{"port":port,"payload":reply["payload"]}})} else {Value::Null}})
  } else {
    owner_services::setup(paths, &key, &json!({"core":if key == "ei" {"ei"} else {"eos"},"op":if request.op == "pub" {"debug-pub"} else {"debug-read"},"run_id":run,"revision":revision,"node":local,"port":port,"after_sequence":request.after_sequence,"payload":request.payload}))
      .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?
  };
  if reply["ok"] != true {
    return Err(fail(
      StatusCode::UNPROCESSABLE_ENTITY,
      "node_debug_rejected",
      reply["error"]
        .as_str()
        .unwrap_or("owner rejected debug operation"),
      Value::Null,
    ));
  }
  if reply["run_id"] != run || reply["revision"] != revision {
    return Err(err(
      StatusCode::SERVICE_UNAVAILABLE,
      "owner debug reply fence mismatch",
    ));
  }
  let current = crate::runtime::manager::manager_status_for_http(paths, deployment)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if current["run_id"] != run
    || current["active_revision"] != revision
    || !matches!(current["state"].as_str(), Some("running" | "degraded"))
    || graph_contract::read(&paths.node_graph_path(deployment))
      .ok()
      .is_none_or(|saved| saved.revision != revision)
  {
    return Err(err(
      StatusCode::CONFLICT,
      "debug run changed during request",
    ));
  }
  if request.op == "pub" {
    // Acknowledge input acceptance without exposing a potentially large batch
    // of downstream publications or private worker fields.
    reply =
      json!({"schema_version":1,"ok":true,"run_id":run,"revision":revision,"status":"accepted"});
  } else if !reply["sample"].is_null() {
    if reply["sample"]["output"]["port"] != port {
      return Err(err(
        StatusCode::SERVICE_UNAVAILABLE,
        "debug sample port mismatch",
      ));
    }
    reply["sample"]["node"] = json!(path);
    let bytes = serde_json::to_vec(&reply["sample"]["output"]["payload"])
      .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
    let media = data_type["media_type"].as_str().unwrap_or_default();
    if bytes.len() > 65536
      || (reply["sample"]["output"]["payload"]["summary"] != true
        && ["image/", "audio/", "video/"]
          .iter()
          .any(|prefix| media.starts_with(prefix)))
    {
      reply["sample"]["output"]["payload"] = json!({"summary":true,"encoded_bytes":bytes.len()});
    }
    if key == "isos" {
      reply["dropped"] = Value::Null;
    }
  }
  reply["node"] = json!(path);
  reply["port"] = json!(port);
  reply["data_type"] = descriptor["data_type"].clone();
  reply["node_type"] = instance["node_type"].clone();
  reply["origin"] = json!("debug");
  reply["received_at"] = json!(
    isos_foundation::time::utc_timestamp()
      .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &anyhow::Error::msg(error)))?
  );
  ok(reply)
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn eos_instance_is_resolved_without_accepting_ambiguous_paths() {
    assert_eq!(
      owner("eos/left/hardware/mock/arm"),
      Some(("eos-left".into(), "eos/hardware/mock/arm".into()))
    );
    assert!(owner("eos/hardware/mock/arm").is_none());
    assert!(owner("ei/../input/n").is_none());
  }
  #[test]
  fn debug_admission_requires_explicit_port_and_rejects_hardware_and_dispatcher() {
    let instance = json!({"debug_inputs":["sample"]});
    assert!(debug_allowed(
      &instance,
      &json!({"core":"eos","kind":"software","layer":"interface"}),
      "sample"
    ));
    assert!(!debug_allowed(
      &instance,
      &json!({"core":"eos","kind":"manipulator"}),
      "sample"
    ));
    assert!(!debug_allowed(
      &instance,
      &json!({"core":"eos","kind":"software","layer":"dispatcher"}),
      "sample"
    ));
    assert!(!debug_allowed(&json!({}), &json!({"core":"ei"}), "sample"));
  }
  #[test]
  fn info_connections_include_fan_in_and_outgoing_bindings() {
    let nodes = json!({
      "ei/bridge/test/source":{},
      "ei/bridge/test/target":{"inputs":{"sample":{"sources":[{"node":"ei/bridge/test/source","output":"sample"}]}}}
    });
    let incoming = connections(nodes.as_object().unwrap(), "ei/bridge/test/target");
    let outgoing = connections(nodes.as_object().unwrap(), "ei/bridge/test/source");
    assert_eq!(incoming, outgoing);
    assert_eq!(incoming[0]["input"], "sample");
  }

  #[test]
  fn info_datatypes_separate_provenance_and_report_missing_definitions() {
    let definition = json!({"inputs":[{"name":"a","data_type":"vendor.record@v0.1"}],
      "outputs":[{"name":"b","data_type":"vendor.record@v0.1"},{"name":"c","data_type":"missing@v0.1"}]});
    let descriptor = json!({"id":"vendor.record@v0.1","version":"0.1","purpose":"record",
      "media_type":"application/json","codec":"json_v1","schema":{"type":"object"},
      "max_payload_bytes":64,"package":{"id":"vendor/sample","version":"1.0.0"}});
    let types = used_data_types(&definition, &json!({"data_types":[descriptor]}));
    assert_eq!(types[0]["available"], false);
    assert_eq!(types[1]["ports"].as_array().unwrap().len(), 2);
    assert!(types[1]["descriptor"].get("package").is_none());
    assert_eq!(types[1]["provenance"]["origin"], "package");
    assert_eq!(types[1]["descriptor"]["max_payload_bytes"], 64);
  }
}
