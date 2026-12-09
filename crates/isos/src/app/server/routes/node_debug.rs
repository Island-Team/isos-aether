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
  id: Option<String>,
  deadline_ms: Option<u64>,
}

pub(crate) async fn handle(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  body: Bytes,
) -> ApiResult {
  authorized(&app, &headers)?;
  let request = debug_request(&body)?;
  // Bounded service calls may occupy every data slot. Reserve independent
  // capacity for cancellation and status while those calls are outstanding.
  static SLOTS: OnceLock<Arc<Semaphore>> = OnceLock::new();
  static CONTROL: OnceLock<Arc<Semaphore>> = OnceLock::new();
  let slots = if matches!(request.op.as_str(), "action_cancel" | "action_status") {
    CONTROL.get_or_init(|| Arc::new(Semaphore::new(2)))
  } else {
    SLOTS.get_or_init(|| Arc::new(Semaphore::new(4)))
  };
  let permit = slots
    .clone()
    .try_acquire_owned()
    .map_err(|_| err(StatusCode::SERVICE_UNAVAILABLE, "node debug is busy"))?;
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  tokio::task::spawn_blocking(move || {
    let _permit = permit;
    dispatch(
      &paths,
      &deployment,
      request,
      false,
      crate::runtime::manager::manager_status_for_http,
    )
  })
  .await
  .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?
}

fn debug_request(body: &[u8]) -> Checked<Request> {
  if body.len() > 131072 {
    return Err(err(
      StatusCode::PAYLOAD_TOO_LARGE,
      "debug request exceeds 128 KiB",
    ));
  }
  serde_json::from_slice(body).map_err(|_| err(StatusCode::BAD_REQUEST, "invalid debug request"))
}

pub(crate) fn replay_debug_endpoint(paths: &Paths, deployment: &str, body: &[u8]) -> (u16, Value) {
  replay_reply(debug_request(body).and_then(|request| {
    if endpoint_role(&request.op).is_none()
      || !request
        .node
        .as_deref()
        .is_some_and(|path| path.starts_with("isos/ui/"))
    {
      return Err(err(
        StatusCode::BAD_REQUEST,
        "invalid IsOS endpoint operation",
      ));
    }
    dispatch(
      paths,
      deployment,
      request,
      false,
      crate::runtime::manager::owner_deployment::status,
    )
  }))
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

type ApiError = (StatusCode, Json<Value>);
type Checked<T> = std::result::Result<T, ApiError>;

fn external(definition: &Value) -> bool {
  definition["implementation"]["interface"] == "isos.ui.external.v1"
}

fn button_output(definition: &Value, port: &str) -> bool {
  port == "activation"
    && isos_node::hosts()
      .iter()
      .any(|(id, host)| definition["id"] == *id && *host == isos_node::Host::Button)
}

// Workbench publications carry a run identity. Keeping only the latest bounded button
// event per graph node means a debug reader never drives the UI or actuates a button.
type SnapshotKey = (PathBuf, String, String, String);
fn button_snapshots() -> &'static std::sync::Mutex<std::collections::BTreeMap<SnapshotKey, Value>> {
  static CACHE: OnceLock<std::sync::Mutex<std::collections::BTreeMap<SnapshotKey, Value>>> =
    OnceLock::new();
  CACHE.get_or_init(Default::default)
}

pub(super) fn record_button(
  paths: &Paths,
  deployment: &str,
  run: &str,
  revision: &str,
  node: &str,
  value: Value,
) {
  if let Ok(mut cache) = button_snapshots().lock() {
    let graph_path = paths.node_graph_path(deployment);
    cache.retain(|(path, r, v, _), _| *path != graph_path || (r == run && v == revision));
    cache.insert(
      (graph_path, run.into(), revision.into(), node.into()),
      value,
    );
  }
}

fn endpoint_role(op: &str) -> Option<&'static str> {
  match op {
    "call" => Some("service"),
    "action_send" | "action_status" | "action_cancel" => Some("action"),
    _ => None,
  }
}
fn endpoint_allowed(instance: &Value, name: &str) -> bool {
  instance["debug_endpoints"]
    .as_array()
    .is_some_and(|list| list.iter().any(|v| v == name))
}
fn endpoint_runtime(definition: &Value, role: &str) -> bool {
  match definition["core"].as_str() {
    Some("isos") => {
      external(definition)
        && definition["kind"] == "software"
        && definition["safety_adapter_type"].is_null()
    }
    Some("ei") => {
      definition["kind"] == "software"
        && definition["implementation"]["interface"] == "ei.owner.stage.v1"
        && definition["safety_adapter_type"].is_null()
    }
    Some("eos") => role == "service" && definition["safety_adapter_type"].is_string(),
    _ => false,
  }
}

fn port_descriptor<'a>(definition: &'a Value, direction: &str, name: &str) -> Checked<&'a Value> {
  definition[direction]
    .as_array()
    .and_then(|ports| ports.iter().find(|p| p["name"] == name))
    .ok_or_else(|| err(StatusCode::UNPROCESSABLE_ENTITY, "port is not registered"))
}
fn datatype<'a>(catalog: &'a Value, descriptor: &Value) -> Checked<&'a Value> {
  catalog["data_types"]
    .as_array()
    .and_then(|types| types.iter().find(|t| t["id"] == descriptor["data_type"]))
    .ok_or_else(|| err(StatusCode::UNPROCESSABLE_ENTITY, "data type is unavailable"))
}
fn check_value(data_type: &Value, payload: &Value, is_response: bool) -> Checked<()> {
  let size = serde_json::to_vec(payload)
    .map_err(|error| internal_err(StatusCode::BAD_REQUEST, &error))?
    .len();
  if size > 65536 || size as u64 > data_type["max_payload_bytes"].as_u64().unwrap_or(0) {
    return Err(err(
      if is_response {
        StatusCode::SERVICE_UNAVAILABLE
      } else {
        StatusCode::PAYLOAD_TOO_LARGE
      },
      "debug payload exceeds its bound",
    ));
  }
  let validator = node_sdk::compiled_data_schema(&data_type["schema"])
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if !validator.is_valid(payload) {
    return Err(err(
      if is_response {
        StatusCode::SERVICE_UNAVAILABLE
      } else {
        StatusCode::UNPROCESSABLE_ENTITY
      },
      "debug payload does not match its type",
    ));
  }
  Ok(())
}

fn capabilities(
  instance: &Value,
  definition: &Value,
  active: bool,
  running: bool,
  owner_available: bool,
) -> Vec<Value> {
  node_sdk::declared_operations(definition)
    .into_iter()
    .map(|mut capability| {
      let op = capability["op"].as_str().unwrap_or_default();
      let name = capability["name"].as_str().unwrap_or_default();
      let endpoint = endpoint_role(op);
      let reason = if let Some(role) = endpoint {
        if !endpoint_runtime(definition, role) {
          Some("runtime_unsupported")
        } else if !endpoint_allowed(instance, name) {
          Some("debug_endpoint_not_admitted")
        } else {
          None
        }
      } else if op == "pub" && !debug_allowed(instance, definition, name) {
        Some("debug_input_not_admitted")
      } else if definition["core"] == "isos"
        && !external(definition)
        && !(op == "echo" && button_output(definition, name))
      {
        Some("runtime_unsupported")
      } else {
        None
      };
      let reason = reason.or({
        if !active {
          Some("run_or_revision_inactive")
        } else if !owner_available {
          Some("owner_unavailable")
        } else if !running && matches!(op, "pub" | "call" | "action_send") {
          Some("run_not_running")
        } else {
          None
        }
      });
      if op == "echo" {
        capability["delivery"] = json!("latest_snapshot");
      }
      capability["available"] = json!(reason.is_none());
      capability["reason"] = json!(reason);
      capability["owner_admission_required"] = json!(true);
      capability
    })
    .collect()
}

fn apply_owner_grants(ops: &mut [Value], reply: Option<&Value>) {
  let grants = reply.and_then(|r| r["operations"].as_array());
  for op in ops.iter_mut().filter(|op| op["available"] == true) {
    if !grants.is_some_and(|entries| {
      entries
        .iter()
        .any(|entry| entry["op"] == op["op"] && entry["port"] == op["name"])
    }) {
      op["available"] = json!(false);
      op["reason"] = json!(if grants.is_none() {
        "owner_unavailable"
      } else {
        "runtime_unsupported"
      });
    }
  }
}

fn dispatch(
  paths: &Paths,
  deployment: &str,
  request: Request,
  workbench: bool,
  manager_status: fn(&Paths, &str) -> Result<Value>,
) -> ApiResult {
  let ep_role = endpoint_role(&request.op);
  let submission = matches!(request.op.as_str(), "pub" | "call" | "action_send");
  if request.schema_version != 1
    || (ep_role.is_none() && !matches!(request.op.as_str(), "list" | "info" | "echo" | "pub"))
    || (ep_role.is_some() != request.id.is_some())
    || request
      .id
      .as_deref()
      .is_some_and(|id| !super::nodes::valid_id(id, 128))
    || (request.op == "call"
      && !request
        .deadline_ms
        .is_some_and(|v| (1..=60000).contains(&v)))
    || (request.op != "call" && request.deadline_ms.is_some())
    || request
      .owner
      .as_deref()
      .is_some_and(|o| !matches!(o, "isos" | "ei" | "eos"))
    || (!submission && !request.payload.is_null())
  {
    return Err(err(StatusCode::BAD_REQUEST, "invalid debug operation"));
  }
  let deadline = request
    .deadline_ms
    .map(|ms| {
      isos_foundation::time::monotonic_now_ns()
        .map(|now| now.saturating_add(ms * 1_000_000))
        .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))
    })
    .transpose()?;
  let saved = graph_contract::read(&paths.node_graph_path(deployment))
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  let flat = graph_contract::to_flat(&saved.value)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  let nodes = flat["nodes"]
    .as_object()
    .ok_or_else(|| err(StatusCode::SERVICE_UNAVAILABLE, "graph nodes unavailable"))?;
  let status = manager_status(paths, deployment)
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
    let active = status["run_id_state"] == "known"
      && matches!(status["state"].as_str(), Some("running" | "degraded"))
      && status["active_revision"] == saved.revision;
    let mut ops = capabilities(
      instance,
      definition,
      active,
      status["state"] == "running",
      state != "unavailable",
    );
    // Only the owner knows which adapters actually started and which Dispatcher
    // binding the active graph admitted. Inspection must never open an input.
    if active && key != "isos" && ops.iter().any(|op| op["available"] == true) {
      let grants = owner_services::setup_active(paths, deployment, &key,&json!({"core":if key == "ei" {"ei"} else {"eos"},
        "op":"debug-capabilities","node":local,"run_id":status["run_id"],"revision":saved.revision})).ok()
        .filter(|reply| reply["ok"] == true && reply["run_id"] == status["run_id"] && reply["revision"] == saved.revision);
      apply_owner_grants(&mut ops, grants.as_ref());
    }
    if active
      && key == "isos"
      && external(definition)
      && ops.iter().any(|op| op["available"] == true)
    {
      let probe = |op| {
        crate::runtime::manager::isos_external::request(
          paths,
          deployment,
          status["run_id"].as_str().unwrap_or_default(),
          &saved.revision,
          path,
          op,
          Value::Null,
        )
      };
      let response = probe("capabilities").ok();
      if let Some(grants) = response
        .as_ref()
        .map(|v| &v["payload"])
        .filter(|v| v["operations"].is_array())
      {
        apply_owner_grants(&mut ops, Some(grants));
      } else {
        // Original v1 workers implement health/read/input. A successful health
        // check qualifies this compatibility surface only.
        let healthy = probe("health").is_ok();
        let legacy = healthy.then(|| {
          json!({"operations":ops.iter().filter(|op| matches!(op["op"].as_str(),Some("pub"|"echo")))
          .map(|op|json!({"op":op["op"],"port":op["name"]})).collect::<Vec<_>>() })
        });
        apply_owner_grants(&mut ops, legacy.as_ref());
      }
    }
    let hardware_binding = crate::domain::graph::hardware_bindings::inventory(&flat)
      .map_err(|error| err(StatusCode::UNPROCESSABLE_ENTITY, &error.message))?
      .values()
      .find(|binding| binding.contains_node(path))
      .map(|binding| binding.inspection());
    let mut data = json!({"debug_capabilities":ops,"node":path,"owner":key,"owner_state":state,"revision":saved.revision,"run_id":status["run_id"],"active_revision":status["active_revision"],"instance":instance,"definition":definition,"connections":connections(nodes,path),"data_types":used_data_types(definition,&catalog)});
    if let Some(binding) = hardware_binding {
      data["hardware_binding"] = binding;
    }
    return ok(data);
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
  if workbench && !(key == "isos" && external(definition)) {
    return Err(err(
      StatusCode::UNPROCESSABLE_ENTITY,
      "external node interface is unsupported",
    ));
  }
  if !workbench
    && !node_sdk::declared_operations(definition)
      .iter()
      .any(|op| op["op"] == request.op && op["name"] == port)
  {
    return Err(err(
      StatusCode::UNPROCESSABLE_ENTITY,
      "debug operation is not declared on this endpoint",
    ));
  }
  let endpoint = if let Some(role) = ep_role {
    let endpoint = definition["endpoints"]
      .as_array()
      .and_then(|values| {
        values
          .iter()
          .find(|e| e["name"] == port && e["role"] == role)
      })
      .ok_or_else(|| {
        err(
          StatusCode::UNPROCESSABLE_ENTITY,
          "endpoint is not declared for this operation",
        )
      })?;
    if !endpoint_allowed(instance, port) || !endpoint_runtime(definition, role) {
      return Err(err(
        StatusCode::UNPROCESSABLE_ENTITY,
        "debug endpoint is not admitted",
      ));
    }
    Some(endpoint)
  } else {
    None
  };
  let (direction, name) = match endpoint {
    Some(endpoint) => ("inputs", endpoint["input"].as_str().unwrap_or_default()),
    None if request.op == "pub" => ("inputs", port),
    None => ("outputs", port),
  };
  let descriptor = port_descriptor(definition, direction, name)?;
  let data_type = datatype(&catalog, descriptor)?;
  if submission {
    if status["state"] != "running"
      || (request.op == "pub" && !workbench && !debug_allowed(instance, definition, port))
    {
      return Err(err(
        StatusCode::UNPROCESSABLE_ENTITY,
        "debug input is not admitted",
      ));
    }
    check_value(data_type, &request.payload, false)?;
  }
  let mut reply = if key == "isos" && !external(definition) {
    if request.op != "echo" || !button_output(definition, port) {
      return Err(err(
        StatusCode::UNPROCESSABLE_ENTITY,
        "node runtime does not support debug access",
      ));
    }
    let cache = button_snapshots()
      .lock()
      .map_err(|_| err(StatusCode::SERVICE_UNAVAILABLE, "snapshot unavailable"))?;
    let value = cache.get(&(
      paths.node_graph_path(deployment),
      run.into(),
      revision.into(),
      path.into(),
    ));
    json!({"ok":true,"run_id":run,"revision":revision,"sample":value.map(|value| json!({"sequence":null,"output":{"port":port,"payload":value}}))})
  } else if key == "isos" {
    let op = match request.op.as_str() {
      "pub" => "input",
      "echo" => "read",
      op => op,
    };
    let mut payload = json!({"port":port,"value":request.payload});
    if let Some(id) = &request.id {
      payload["id"] = json!(id);
    }
    if let Some(ms) = request.deadline_ms {
      payload["deadline_ms"] = json!(ms);
    }
    let reply = crate::runtime::manager::isos_external::request(
      paths, deployment, run, revision, path, op, payload,
    )
    .map_err(|error| {
      if error.is::<crate::runtime::manager::isos_external::WorkerRejected>() {
        err(
          StatusCode::UNPROCESSABLE_ENTITY,
          "external worker rejected operation",
        )
      } else {
        internal_err(StatusCode::SERVICE_UNAVAILABLE, &error)
      }
    })?;
    if op == "read" {
      check_value(data_type, &reply["payload"], true)?;
    }
    if workbench {
      // Compatibility clients receive the worker's original typed exchange.
      json!({"ok":true,"run_id":run,"revision":revision,"payload":reply["payload"]})
    } else if endpoint.is_some() {
      let mut outcome = reply["payload"].clone();
      if !outcome.is_object() {
        return Err(err(
          StatusCode::SERVICE_UNAVAILABLE,
          "invalid endpoint response",
        ));
      }
      outcome["ok"] = json!(true);
      outcome["run_id"] = json!(run);
      outcome["revision"] = json!(revision);
      outcome
    } else {
      json!({"ok":true,"run_id":run,"revision":revision,"sample":if op == "read" {json!({"sequence":null,"output":{"port":port,"payload":reply["payload"]}})} else {Value::Null}})
    }
  } else if endpoint.is_some() {
    owner_services::setup_active(paths, deployment, &key,&json!({"core":if key == "ei" {"ei"} else {"eos"},"op":"debug-endpoint","operation":request.op,
      "run_id":run,"revision":revision,"node":local,"port":port,"id":request.id,"payload":request.payload,"deadline_ms":request.deadline_ms,"deadline_monotonic_ns":deadline}))
      .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE,&error))?
  } else {
    owner_services::setup_active(paths, deployment, &key, &json!({"core":if key == "ei" {"ei"} else {"eos"},"op":if request.op == "pub" {"debug-pub"} else {"debug-read"},"run_id":run,"revision":revision,"node":local,"port":port,"after_sequence":request.after_sequence,"payload":request.payload}))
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
  let current = manager_status(paths, deployment)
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
  if workbench {
    return ok(
      json!({"node_path":path,"port":port,"payload":reply["payload"],"run_id":run,"active_revision":revision}),
    );
  }
  if let Some(endpoint) = endpoint {
    let status = reply["status"].as_str();
    if reply["id"].as_str() != request.id.as_deref()
      || !matches!(
        status,
        Some(
          "running"
            | "cancel_requested"
            | "succeeded"
            | "cancelled"
            | "failed"
            | "timed_out"
            | "outcome_unknown"
        )
      )
    {
      return Err(err(
        StatusCode::SERVICE_UNAVAILABLE,
        "invalid endpoint correlation or status",
      ));
    }
    let terminal = matches!(
      status,
      Some("succeeded" | "failed" | "cancelled" | "timed_out" | "outcome_unknown")
    );
    if request.op == "call" && !terminal {
      return Err(err(
        StatusCode::SERVICE_UNAVAILABLE,
        "service returned a nonterminal status",
      ));
    }
    if status == Some("succeeded") || (terminal && !reply["result"].is_null()) {
      let output = port_descriptor(
        definition,
        "outputs",
        endpoint["output"].as_str().unwrap_or_default(),
      )?;
      check_value(datatype(&catalog, output)?, &reply["result"], true)?;
    } else if !reply["result"].is_null() {
      return Err(err(
        StatusCode::SERVICE_UNAVAILABLE,
        "unfinished endpoint returned a result",
      ));
    }
    if let Some(value) = reply.get("feedback").filter(|v| !v.is_null()) {
      let feedback = port_descriptor(
        definition,
        "outputs",
        endpoint["feedback"].as_str().unwrap_or_default(),
      )?;
      check_value(datatype(&catalog, feedback)?, value, true)?;
    }
    reply = json!({"schema_version":1,"run_id":run,"revision":revision,"id":request.id,"status":status,"result":reply["result"],"feedback":reply["feedback"]});
  } else if request.op == "pub" {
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

const MAX_EXTERNAL_BYTES: usize = 65536;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExternalRequest {
  schema_version: u32,
  node_path: String,
  run_id: String,
  active_revision: String,
  op: String,
  port: String,
  payload: Value,
}

pub(crate) async fn external_node(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  body: Bytes,
) -> ApiResult {
  authorized(&app, &headers)?;
  let request = external_request(&body)?;
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  tokio::task::spawn_blocking(move || {
    external_node_sync(
      &paths,
      &deployment,
      request,
      crate::runtime::manager::manager_status_for_http,
    )
  })
  .await
  .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?
}

pub(crate) fn replay_external_node(paths: &Paths, deployment: &str, body: &[u8]) -> (u16, Value) {
  let result = external_request(body).and_then(|request| {
    external_node_sync(
      paths,
      deployment,
      request,
      crate::runtime::manager::owner_deployment::status,
    )
  });
  replay_reply(result)
}

fn replay_reply(result: ApiResult) -> (u16, Value) {
  match result {
    Ok(Json(reply)) => (StatusCode::OK.as_u16(), reply),
    Err((status, Json(reply))) => (status.as_u16(), reply),
  }
}

fn external_request(body: &[u8]) -> Checked<ExternalRequest> {
  if body.len() > MAX_EXTERNAL_BYTES {
    return Err(err(
      StatusCode::PAYLOAD_TOO_LARGE,
      "external node request exceeds 64 KiB",
    ));
  }
  serde_json::from_slice(body)
    .map_err(|_| err(StatusCode::BAD_REQUEST, "invalid external node request"))
}

fn external_node_sync(
  paths: &Paths,
  deployment: &str,
  request: ExternalRequest,
  manager_status: fn(&Paths, &str) -> Result<Value>,
) -> ApiResult {
  if request.schema_version != 1
    || !request.node_path.starts_with("isos/")
    || request.port.is_empty()
    || request.port.len() > 48
    || !request
      .port
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
  {
    return Err(err(
      StatusCode::BAD_REQUEST,
      "invalid external node operation",
    ));
  }
  let operation = match request.op.as_str() {
    "input" => "pub",
    "read" => "echo",
    _ => return Err(err(StatusCode::BAD_REQUEST, "invalid external operation")),
  };
  dispatch(
    paths,
    deployment,
    Request {
      schema_version: 1,
      op: operation.into(),
      node: Some(request.node_path),
      port: Some(request.port),
      owner: None,
      run_id: Some(request.run_id),
      active_revision: Some(request.active_revision),
      after_sequence: 0,
      payload: request.payload,
      id: None,
      deadline_ms: None,
    },
    true,
    manager_status,
  )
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
  fn endpoint_operations_require_their_own_admission_and_supported_owner() {
    let definition = json!({"core":"isos","kind":"software","implementation":{"interface":"isos.ui.external.v1"},
      "endpoints":[{"name":"compute","role":"action","input":"args","output":"result"}]});
    let instance = json!({"debug_inputs":["args"]});
    let entries = capabilities(&instance, &definition, true, true, true);
    assert_eq!(entries.len(), 3);
    assert!(
      entries
        .iter()
        .all(|op| op["reason"] == "debug_endpoint_not_admitted")
    );
    let allowed = json!({"debug_endpoints":["compute"]});
    assert!(
      capabilities(&allowed, &definition, true, true, true)
        .iter()
        .all(|op| op["available"] == true)
    );
    assert!(
      capabilities(&allowed, &definition, false, false, false)
        .iter()
        .all(|op| op["available"] == false)
    );
    assert!(!endpoint_runtime(
      &json!({"core":"eos","safety_adapter_type":"arm"}),
      "action"
    ));
  }
  #[test]
  fn service_only_inputs_and_receipt_outputs_are_not_publication_endpoints() {
    let definition = json!({"core":"eos","kind":"manipulator","safety_adapter_type":"arm",
      "interaction_roles":["publisher","service"],
      "inputs":[{"name":"command","transport":"in_process","delivery_mode":"event"}],
      "outputs":[{"name":"state","transport":"in_process","delivery_mode":"event"},
        {"name":"receipt","transport":"none","delivery_mode":"declaration"}],
      "endpoints":[{"name":"move","role":"service","input":"command","output":"receipt"}]});
    let mut ops = capabilities(
      &json!({"debug_endpoints":["move"]}),
      &definition,
      true,
      true,
      true,
    );
    assert_eq!(
      ops
        .iter()
        .map(|o| o["op"].as_str().unwrap())
        .collect::<Vec<_>>(),
      ["echo", "call"]
    );
    apply_owner_grants(
      &mut ops,
      Some(&json!({"operations":[{"op":"echo","port":"state"}]})),
    );
    assert_eq!(ops[0]["available"], true);
    assert_eq!(ops[1]["reason"], "runtime_unsupported");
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
