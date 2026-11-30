//! Run-fenced button activation ingress. The browser supplies an event, never a movement target.

use super::*;
use axum::body::Bytes;
use crate::domain::graph::{edge_admission, graph_contract, multi_eos::source_bindings};
use crate::runtime::owners::owner_services;

use isos_node::ui::button::trigger::{Activation, ACTIVATION_TYPE};
#[cfg(test)]
use isos_node::ui::button::trigger::TYPE as BUTTON_TYPE;
const MAX_EVENT_BYTES: usize = 2048;
const MONITOR_TYPE: &str = "arm_monitor_state@v0.2";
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
  if body.len() > MAX_EXTERNAL_BYTES {
    return Err(err(
      StatusCode::PAYLOAD_TOO_LARGE,
      "external node request exceeds 64 KiB",
    ));
  }
  let request: ExternalRequest = serde_json::from_slice(&body)
    .map_err(|_| err(StatusCode::BAD_REQUEST, "invalid external node request"))?;
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  tokio::task::spawn_blocking(move || external_node_sync(paths, deployment, request))
    .await
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?
}

fn external_node_sync(paths: Paths, deployment: String, request: ExternalRequest) -> ApiResult {
  if request.schema_version != 1
    || !matches!(request.op.as_str(), "input" | "read")
    || !valid_node_path(&request.node_path)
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
  let status = crate::runtime::manager::manager_status_for_http(&paths, &deployment)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if status["run_id"] != request.run_id
    || status["active_revision"] != request.active_revision
    || status["run_id_state"] != "known"
    || (request.op == "input" && status["state"] != "running")
    || !matches!(status["state"].as_str(), Some("running" | "degraded"))
  {
    return Err(err(
      StatusCode::CONFLICT,
      "external node run fence is stale",
    ));
  }
  let bytes = fs::read(paths.node_graph_path(&deployment))
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if graph_contract::revision(&bytes) != request.active_revision {
    return Err(err(
      StatusCode::CONFLICT,
      "external node graph fence is stale",
    ));
  }
  let graph: Value = graph_contract::parse(&bytes)
    .map(|saved| saved.value)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  let instance = node(&graph, &request.node_path).ok_or_else(|| {
    err(
      StatusCode::UNPROCESSABLE_ENTITY,
      "external node instance is absent",
    )
  })?;
  let catalog = process::catalog_for_graph(&paths, &graph)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  let definition = catalog["types"]
    .as_array()
    .and_then(|types| {
      types.iter().find(|entry| {
        entry["id"] == instance["node_type"] && entry["package"] == instance["package"]
      })
    })
    .ok_or_else(|| {
      err(
        StatusCode::UNPROCESSABLE_ENTITY,
        "external node type is not selected",
      )
    })?;
  if definition["implementation"]
    != json!({"kind":"external","interface":"isos.ui.external.v1","version":"1","lifecycle_adapter":"unix-socket-v1"})
  {
    return Err(err(
      StatusCode::UNPROCESSABLE_ENTITY,
      "external node interface is unsupported",
    ));
  }
  let direction = if request.op == "input" {
    "inputs"
  } else {
    "outputs"
  };
  let port = definition[direction]
    .as_array()
    .and_then(|ports| ports.iter().find(|port| port["name"] == request.port))
    .ok_or_else(|| {
      err(
        StatusCode::UNPROCESSABLE_ENTITY,
        "external node port is not registered",
      )
    })?;
  if request.op == "read" && !request.payload.is_null() {
    return Err(err(StatusCode::BAD_REQUEST, "read payload must be null"));
  }
  let data_type = catalog["data_types"]
    .as_array()
    .and_then(|types| types.iter().find(|entry| entry["id"] == port["data_type"]))
    .ok_or_else(|| {
      err(
        StatusCode::UNPROCESSABLE_ENTITY,
        "external node data type is unavailable",
      )
    })?;
  let validator = jsonschema::validator_for(&data_type["schema"])
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if request.op == "input" && !validator.is_valid(&request.payload) {
    return Err(err(
      StatusCode::UNPROCESSABLE_ENTITY,
      "external node input does not match its registered data type",
    ));
  }
  let reply = crate::runtime::manager::isos_external::request(
    &paths,
    &deployment,
    &request.run_id,
    &request.active_revision,
    &request.node_path,
    &request.op,
    json!({"port":request.port,"value":request.payload}),
  )
  .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if request.op == "read" && !validator.is_valid(&reply["payload"]) {
    return Err(err(
      StatusCode::SERVICE_UNAVAILABLE,
      "external node output does not match its registered data type",
    ));
  }
  ok(
    json!({"node_path":request.node_path,"port":request.port,"payload":reply["payload"],"run_id":request.run_id,"active_revision":request.active_revision}),
  )
}

const CHAIN: [(&str, &str, &str); 6] = [
  ("ei.bridge.input.trigger@v0.2", "activation", "activation"),
  (
    "ei.bridge.output.forwarder@v0.2",
    "activation",
    "activation",
  ),
  (
    "eos.interface.ingress.trigger@v0.2",
    "activation",
    "activation",
  ),
  (
    "eos.skill.demo.joint_position@v0.2",
    "command",
    "activation",
  ),
  ("eos.dispatcher.parts.control@v0.2", "arm", "arm"),
  ("eos.hardware.mock.arm@v0.2", "observation", "command"),
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EventRequest {
  schema_version: String,
  source_node: String,
  output: String,
  data_type: String,
  run_id: String,
  active_revision: String,
  payload: Activation,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EventResultRequest {
  schema_version: String,
  source_node: String,
  run_id: String,
  active_revision: String,
  event_id: String,
}

fn valid_id(value: &str, max: usize) -> bool {
  !value.is_empty()
    && value.len() <= max
    && value
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

fn valid_node_path(path: &str) -> bool {
  path.split('/').count() == 4
    && path.split('/').all(|part| {
      !part.is_empty()
        && part.len() <= 48
        && part
          .bytes()
          .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    })
}

fn node<'a>(graph: &'a Value, path: &str) -> Option<&'a Value> {
  let parts: Vec<_> = path.split('/').collect();
  if !valid_node_path(path) {
    return None;
  }
  graph.pointer(&format!(
    "/cores/{}/layers/{}/groups/{}/nodes/{}",
    parts[0], parts[1], parts[2], parts[3]
  ))
}

// The built-in button and monitor endpoints address the single starter robot.
// Keep their four-part route check scoped to the migrated primary EOS owner.
fn primary_demo_projection(graph: &Value) -> Option<Value> {
  if graph["version"] != "0.3.1" {
    return None;
  }
  let mut legacy = crate::domain::graph::multi_eos::eos_graph_projection(graph, "primary").ok()?;
  legacy["cores"]["isos"] = graph["cores"]["isos"].clone();
  legacy["cores"]["ei"] = graph["cores"]["ei"].clone();
  fn rewrite(value: &mut Value) {
    match value {
      Value::Object(fields) => {
        if let Some(path) = fields.get_mut("node")
          && let Some(source) = path
            .as_str()
            .and_then(|source| source.strip_prefix("eos/primary/"))
        {
          *path = json!(format!("eos/{source}"));
        }
        for child in fields.values_mut() {
          rewrite(child);
        }
      }
      Value::Array(items) => {
        for item in items {
          rewrite(item);
        }
      }
      _ => {}
    }
  }
  rewrite(&mut legacy);
  Some(legacy)
}

fn next_node(graph: &Value, source: &str, output: &str, input: &str, kind: &str) -> Option<String> {
  let mut matches = Vec::new();
  for (core_id, core) in graph["cores"].as_object()? {
    for (layer_id, layer) in core["layers"].as_object()? {
      for (group_id, group) in layer["groups"].as_object()? {
        for (node_id, candidate) in group["nodes"].as_object()? {
          let path = format!("{core_id}/{layer_id}/{group_id}/{node_id}");
          let incoming = source_bindings(&candidate["inputs"][input]);
          if candidate["node_type"] == kind
            && incoming.len() == 1
            && incoming[0]["node"] == source
            && incoming[0]["output"] == output
          {
            matches.push(path);
          }
        }
      }
    }
  }
  (matches.len() == 1).then(|| matches.remove(0))
}

fn chain_is_declared(graph: &Value, source: &str) -> bool {
  if graph["version"] == "0.3.1" {
    return primary_demo_projection(graph)
      .is_some_and(|projection| chain_is_declared(&projection, source));
  }
  if node(graph, source).is_none_or(|entry| {
    !isos_node::hosts()
      .iter()
      .any(|(id, host)| entry["node_type"] == *id && *host == isos_node::Host::Button)
  }) {
    return false;
  }
  let chain = &CHAIN;
  let mut previous = source.to_owned();
  for (index, (kind, output, input)) in chain.iter().enumerate() {
    let source_output = if index == 0 {
      "activation"
    } else if index == 5
      && node(graph, &previous)
        .is_some_and(|node| node["node_type"] == "eos.dispatcher.parts.part@v0.2")
    {
      "command"
    } else {
      chain[index - 1].1
    };
    let next = if index == 4 {
      let legacy = next_node(graph, &previous, source_output, input, kind);
      let part = next_node(
        graph,
        &previous,
        source_output,
        "command",
        "eos.dispatcher.parts.part@v0.2",
      );
      match (legacy, part) {
        (Some(path), None) | (None, Some(path)) => Some(path),
        _ => None,
      }
    } else {
      next_node(graph, &previous, source_output, input, kind)
    };
    let Some(next) = next else {
      return false;
    };
    previous = next;
    let _ = output;
  }
  true
}

fn monitor_source_node(graph: &Value) -> Option<&'static str> {
  let source = "eos/hardware/mock/arm_observer";
  if let Some(first) = node(graph, source) {
    if first["node_type"] == "eos.hardware.mock.arm_observer@v0.2"
      && first
        .get("inputs")
        .is_none_or(|inputs| inputs.as_object().is_some_and(|map| map.is_empty()))
    {
      return Some(source);
    }
    return None;
  }
  None
}

fn monitor_pool_is_declared(graph: &Value) -> bool {
  if graph["version"] != "0.3.1" {
    return false;
  }
  let pool =
    &graph["eos_instances"]["primary"]["layers"]["hardware"]["groups"]["status"]["nodes"]["arm"];
  let source = &graph["eos_instances"]["primary"]["layers"]["hardware"]["groups"]["mock"]["nodes"]
    ["arm_observer"];
  pool["node_type"] == "eos.hardware.status.pool@v0.2"
    && pool["settings"]["source_node"] == "eos/primary/hardware/mock/arm_observer"
    && pool["settings"]["source_port"] == "observation"
    && pool["settings"]["max_age_ms"]
      .as_u64()
      .is_some_and(|age| age > 0)
    && pool
      .get("inputs")
      .is_none_or(|inputs| inputs.as_object().is_some_and(|map| map.is_empty()))
    && source["node_type"] == "eos.hardware.mock.arm_observer@v0.2"
    && source
      .get("inputs")
      .is_none_or(|inputs| inputs.as_object().is_some_and(|map| map.is_empty()))
}

fn valid_monitor_observation(value: &Value, run_id: &str, revision: &str, graph: &Value) -> bool {
  if graph["version"] == "0.3.1" {
    return primary_demo_projection(graph)
      .is_some_and(|projection| valid_monitor_observation(value, run_id, revision, &projection));
  }
  let expected_names =
    &graph["cores"]["eos"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["arm"]["joint_names"];
  let state = value["state"].as_str();
  let positions = &value["joint_positions_rad"];
  let positions_valid = positions.as_array().is_some_and(|joints| {
    joints.len() == 6
      && joints
        .iter()
        .all(|joint| joint.as_f64().is_some_and(f64::is_finite))
  });
  value["run_id"] == run_id
    && value["revision"] == revision
    && monitor_source_node(graph).is_some_and(|source| value["source_node"] == source)
    && value["sequence"].as_u64().is_some()
    && value["sampled_at_monotonic_ns"].as_u64().is_some()
    && value["joint_names"] == *expected_names
    && value["joint_names"]
      .as_array()
      .is_some_and(|names| names.len() == 6)
    && (value["reason_code"].is_null() || value["reason_code"].is_string())
    && match state {
      Some("ready") => positions_valid && value["reason_code"].is_null(),
      Some("degraded" | "stale" | "stopped") => positions.is_null(),
      _ => false,
    }
}

fn monitor_snapshot(paths: Paths, deployment: String) -> ApiResult {
  let status = crate::runtime::manager::manager_status_for_poll(&paths, &deployment)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if status["state"] == "stopped" {
    return ok(json!({"state":"stopped","data_type":MONITOR_TYPE,
      "run_id":null,"active_revision":null,"observation":null}));
  }
  if !super::graph_vision::active_identity(&status) {
    return Err(fail(
      StatusCode::SERVICE_UNAVAILABLE,
      "run_identity_unknown",
      "active run identity is unavailable",
      Value::Null,
    ));
  }
  let run_id = status["run_id"].as_str().ok_or_else(|| {
    fail(
      StatusCode::SERVICE_UNAVAILABLE,
      "run_identity_unknown",
      "active run identity is unavailable",
      Value::Null,
    )
  })?;
  let revision = status["active_revision"].as_str().ok_or_else(|| {
    fail(
      StatusCode::SERVICE_UNAVAILABLE,
      "run_identity_unknown",
      "active revision is unavailable",
      Value::Null,
    )
  })?;
  let saved = graph_contract::read(&paths.node_graph_path(&deployment))
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if saved.revision != revision {
    return Err(fail(
      StatusCode::CONFLICT,
      "graph_fence_stale",
      "active graph changed",
      Value::Null,
    ));
  }
  if !monitor_pool_is_declared(&saved.value) {
    return Err(fail(
      StatusCode::UNPROCESSABLE_ENTITY,
      "status_pool_invalid",
      "arm status pool is incomplete",
      Value::Null,
    ));
  }
  let reply = owner_services::setup(
    &paths,
    "eos-primary",
    &json!({
      "core":"eos", "op":"status_snapshot", "run_id":run_id, "revision":revision,
      "node":"eos/hardware/status/arm", "port":"observation"
    }),
  )
  .map_err(|_| {
    fail(
      StatusCode::SERVICE_UNAVAILABLE,
      "owner_unavailable",
      "EOS status pool is unavailable",
      Value::Null,
    )
  })?;
  if reply["ok"] != true
    || reply["run_id"] != run_id
    || reply["revision"] != revision
    || reply["node"] != "eos/hardware/status/arm"
    || reply["port"] != "observation"
    || !valid_monitor_observation(&reply["observation"], run_id, revision, &saved.value)
  {
    return Err(fail(
      StatusCode::SERVICE_UNAVAILABLE,
      "monitor_state_invalid",
      "EOS status pool observation is unavailable",
      Value::Null,
    ));
  }
  let observation = reply["observation"].clone();
  let current = crate::runtime::manager::manager_status_for_http(&paths, &deployment)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if !super::graph_vision::active_identity(&current)
    || current["run_id"] != run_id
    || current["active_revision"] != revision
  {
    return Err(fail(
      StatusCode::CONFLICT,
      "run_fence_stale",
      "monitor run changed",
      Value::Null,
    ));
  }
  ok(json!({"state":"running","data_type":MONITOR_TYPE,
    "run_id":run_id,"active_revision":revision,"observation":observation}))
}

pub(crate) async fn node_monitor(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  authorized(&app, &headers)?;
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  tokio::task::spawn_blocking(move || monitor_snapshot(paths, deployment))
    .await
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?
}

fn uncertain_owner_reply(reply: &Value) -> bool {
  matches!(
    reply["error"].as_str(),
    Some("outcome_unknown" | "eos_outcome_unknown" | "eos_result_fence_mismatch")
  )
}

fn dispatch(paths: Paths, deployment: String, event: EventRequest) -> ApiResult {
  if event.schema_version != "0.2.0"
    || event.output != "activation"
    || event.data_type != ACTIVATION_TYPE
    || event.payload.validate().is_err()
    || !valid_id(&event.run_id, 128)
    || event.active_revision.len() != 64
    || !event
      .active_revision
      .bytes()
      .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    || !valid_node_path(&event.source_node)
  {
    return Err(fail(
      StatusCode::BAD_REQUEST,
      "node_event_invalid",
      "button event is invalid",
      Value::Null,
    ));
  }
  let status = crate::runtime::manager::manager_status_for_http(&paths, &deployment)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if status["state"] != "running"
    || status["run_id_state"] != "known"
    || status["run_id"] != event.run_id
    || status["active_revision"] != event.active_revision
  {
    return Err(fail(
      StatusCode::CONFLICT,
      "run_fence_stale",
      "button event run is stale",
      Value::Null,
    ));
  }
  let bytes = fs::read(paths.node_graph_path(&deployment))
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if bytes.len() > graph_contract::MAX_GRAPH_BYTES
    || hex::encode(Sha256::digest(&bytes)) != event.active_revision
  {
    return Err(fail(
      StatusCode::CONFLICT,
      "graph_fence_stale",
      "active graph changed",
      Value::Null,
    ));
  }
  let graph: Value = graph_contract::parse(&bytes)
    .map(|saved| saved.value)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  let catalog = process::catalog_for_graph(&paths, &graph)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  let edge_check = if graph["version"] == "0.3.1" {
    crate::domain::graph::multi_eos::admit_multi_edges(&graph, &catalog)
      .map(|_| ())
      .map_err(|issue| issue.message)
  } else {
    edge_admission::admit(&graph, &catalog)
      .map(|_| ())
      .map_err(|issue| issue.message)
  };
  edge_check.map_err(|message| {
    fail(
      StatusCode::UNPROCESSABLE_ENTITY,
      "node_edges_invalid",
      message,
      Value::Null,
    )
  })?;
  if !chain_is_declared(&graph, &event.source_node) {
    return Err(fail(
      StatusCode::UNPROCESSABLE_ENTITY,
      "node_route_invalid",
      "button chain is incomplete",
      Value::Null,
    ));
  }
  let reply = owner_services::setup(
    &paths,
    "ei",
    &json!({
      "core":"ei", "op":"activate", "run_id":event.run_id,
      "revision":event.active_revision, "source_node":event.source_node,
      "event_id":event.payload.event_id, "kind":"activate"
    }),
  )
  .map_err(|_| {
    fail(
      StatusCode::SERVICE_UNAVAILABLE,
      "owner_outcome_unknown",
      "button outcome is unknown",
      Value::Null,
    )
  })?;
  if uncertain_owner_reply(&reply) {
    return Err(fail(
      StatusCode::SERVICE_UNAVAILABLE,
      "owner_outcome_unknown",
      "button outcome is unknown",
      Value::Null,
    ));
  }
  if reply["ok"] != true
    || reply["run_id"] != event.run_id
    || reply["revision"] != event.active_revision
    || reply["event_id"] != event.payload.event_id
    || !matches!(
      reply["status"].as_str(),
      Some("accepted" | "running" | "succeeded")
    )
    || reply["command_id"].as_str().is_none_or(str::is_empty)
  {
    return Err(fail(
      StatusCode::UNPROCESSABLE_ENTITY,
      "owner_event_rejected",
      "EI rejected button event",
      Value::Null,
    ));
  }
  ok(reply)
}

fn dispatch_result(paths: Paths, deployment: String, request: EventResultRequest) -> ApiResult {
  if request.schema_version != "0.2.0"
    || !valid_node_path(&request.source_node)
    || !valid_id(&request.event_id, 64)
    || !valid_id(&request.run_id, 128)
    || request.active_revision.len() != 64
    || !request
      .active_revision
      .bytes()
      .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
  {
    return Err(fail(
      StatusCode::BAD_REQUEST,
      "node_result_invalid",
      "button result request is invalid",
      Value::Null,
    ));
  }
  let status = crate::runtime::manager::manager_status_for_http(&paths, &deployment)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if !super::graph_vision::active_identity(&status)
    || status["run_id"] != request.run_id
    || status["active_revision"] != request.active_revision
  {
    return Err(fail(
      StatusCode::CONFLICT,
      "run_fence_stale",
      "button result run is stale",
      Value::Null,
    ));
  }
  let saved = graph_contract::read(&paths.node_graph_path(&deployment))
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if saved.revision != request.active_revision {
    return Err(fail(
      StatusCode::CONFLICT,
      "graph_fence_stale",
      "active graph changed",
      Value::Null,
    ));
  }
  if !chain_is_declared(&saved.value, &request.source_node) {
    return Err(fail(
      StatusCode::UNPROCESSABLE_ENTITY,
      "node_route_invalid",
      "button chain is incomplete",
      Value::Null,
    ));
  }
  let reply = owner_services::setup(
    &paths,
    "ei",
    &json!({"core":"ei","op":"result","run_id":request.run_id,
      "revision":request.active_revision,"event_id":request.event_id}),
  )
  .map_err(|_| {
    fail(
      StatusCode::SERVICE_UNAVAILABLE,
      "owner_result_unavailable",
      "button result is unavailable",
      Value::Null,
    )
  })?;
  if reply["ok"] != true
    || reply["run_id"] != request.run_id
    || reply["revision"] != request.active_revision
    || reply["event_id"] != request.event_id
    || reply["command_id"].as_str().is_none_or(str::is_empty)
    || !matches!(
      reply["status"].as_str(),
      Some("accepted" | "running" | "succeeded" | "failed" | "cancelled" | "outcome_unknown")
    )
    || (reply["status"] == "succeeded"
      && !reply["joint_positions_rad"]
        .as_array()
        .is_some_and(|joints| {
          joints.len() == 6
            && joints
              .iter()
              .all(|joint| joint.as_f64().is_some_and(f64::is_finite))
        }))
  {
    return Err(fail(
      StatusCode::SERVICE_UNAVAILABLE,
      "owner_result_invalid",
      "EI button result is unavailable",
      Value::Null,
    ));
  }
  let current = crate::runtime::manager::manager_status_for_http(&paths, &deployment)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if current["run_id"] != request.run_id || current["active_revision"] != request.active_revision {
    return Err(fail(
      StatusCode::CONFLICT,
      "run_fence_stale",
      "button result run changed",
      Value::Null,
    ));
  }
  ok(reply)
}

pub(crate) async fn node_event_result(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  bytes: Bytes,
) -> ApiResult {
  authorized(&app, &headers)?;
  if bytes.len() > MAX_EVENT_BYTES {
    return Err(fail(
      StatusCode::PAYLOAD_TOO_LARGE,
      "node_result_oversized",
      "button result request exceeds 2048 bytes",
      Value::Null,
    ));
  }
  let request: EventResultRequest = serde_json::from_slice(&bytes).map_err(|_| {
    fail(
      StatusCode::BAD_REQUEST,
      "node_result_invalid",
      "button result request is invalid",
      Value::Null,
    )
  })?;
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  tokio::task::spawn_blocking(move || dispatch_result(paths, deployment, request))
    .await
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?
}

pub(crate) async fn node_event(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  bytes: Bytes,
) -> ApiResult {
  authorized(&app, &headers)?;
  if bytes.len() > MAX_EVENT_BYTES {
    return Err(fail(
      StatusCode::PAYLOAD_TOO_LARGE,
      "node_event_oversized",
      "button event exceeds 2048 bytes",
      Value::Null,
    ));
  }
  let request: EventRequest = serde_json::from_slice(&bytes).map_err(|_| {
    fail(
      StatusCode::BAD_REQUEST,
      "node_event_invalid",
      "button event is invalid",
      Value::Null,
    )
  })?;
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  tokio::task::spawn_blocking(move || dispatch(paths, deployment, request))
    .await
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?
}

#[cfg(test)]
mod tests {
  use super::*;

  fn graph() -> Value {
    let mut graph = json!({"cores":{}});
    let nodes = [
      ("isos", "ui", "button", "trigger", BUTTON_TYPE, None),
      (
        "ei",
        "bridge",
        "input",
        "trigger",
        CHAIN[0].0,
        Some("isos/ui/button/trigger"),
      ),
      (
        "ei",
        "bridge",
        "output",
        "forwarder",
        CHAIN[1].0,
        Some("ei/bridge/input/trigger"),
      ),
      (
        "eos",
        "interface",
        "ingress",
        "trigger",
        CHAIN[2].0,
        Some("ei/bridge/output/forwarder"),
      ),
      (
        "eos",
        "skill",
        "demo",
        "joint_position",
        CHAIN[3].0,
        Some("eos/interface/ingress/trigger"),
      ),
      (
        "eos",
        "dispatcher",
        "parts",
        "control",
        CHAIN[4].0,
        Some("eos/skill/demo/joint_position"),
      ),
      (
        "eos",
        "hardware",
        "mock",
        "arm",
        CHAIN[5].0,
        Some("eos/dispatcher/parts/control"),
      ),
    ];
    for (index, (core, layer, group, id, kind, source)) in nodes.into_iter().enumerate() {
      let (input_name, output_name) = match index {
        0..=4 => ("activation", "activation"),
        5 => ("arm", "command"),
        _ => ("command", "arm"),
      };
      graph["cores"][core]["layers"][layer]["groups"][group]["nodes"][id] = json!({"node_type":kind,"inputs":source.map(|source| json!({input_name:{"node":source,"output":output_name}})).unwrap_or_else(|| json!({}))});
    }
    graph["cores"]["eos"]["layers"]["dispatcher"]["groups"]["parts"]["nodes"]["control"]["inputs"] =
      json!({"arm":{"node":"eos/skill/demo/joint_position","output":"command"}});
    graph
  }

  #[test]
  fn button_route_requires_all_seven_nodes() {
    let mut graph = graph();
    assert!(chain_is_declared(&graph, "isos/ui/button/trigger"));
    graph["cores"]["eos"]["layers"]["skill"]["groups"]["demo"]["nodes"]["joint_position"]["inputs"] =
      json!({});
    assert!(!chain_is_declared(&graph, "isos/ui/button/trigger"));
  }

  #[test]
  fn starter_button_route_uses_independent_part_command_port() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
    };
    let graph = crate::domain::graph::starter::test_draft(&paths, "demo").unwrap();
    assert!(chain_is_declared(&graph, "isos/ui/button/trigger"));
  }

  #[test]
  fn button_route_rejects_ambiguous_stage() {
    let mut graph = graph();
    graph["cores"]["ei"]["layers"]["bridge"]["groups"]["input"]["nodes"]["second"] = json!({"node_type":CHAIN[0].0,"inputs":{"activation":{"node":"isos/ui/button/trigger","output":"activation"}}});
    assert!(!chain_is_declared(&graph, "isos/ui/button/trigger"));
  }

  #[test]
  fn button_route_accepts_wrapped_and_array_single_sources() {
    for shape in 0..3 {
      let mut graph = graph();
      for core in graph["cores"].as_object_mut().unwrap().values_mut() {
        for layer in core["layers"].as_object_mut().unwrap().values_mut() {
          for group in layer["groups"].as_object_mut().unwrap().values_mut() {
            for node in group["nodes"].as_object_mut().unwrap().values_mut() {
              for binding in node["inputs"].as_object_mut().unwrap().values_mut() {
                let source = binding.take();
                *binding = match shape {
                  0 => json!({"sources":source,"desired_rate_hz":{"min":1}}),
                  1 => json!([source]),
                  _ => json!({"sources":[source],"desired_rate_hz":{"min":1}}),
                };
              }
            }
          }
        }
      }
      assert!(chain_is_declared(&graph, "isos/ui/button/trigger"));
    }
  }

  #[test]
  fn button_route_rejects_multiple_sources_on_a_single_activation_input() {
    let mut graph = graph();
    let sources = json!([
      {"node":"isos/ui/button/trigger","output":"activation"},
      {"node":"isos/ui/button/second","output":"activation"}
    ]);
    graph["cores"]["isos"]["layers"]["ui"]["groups"]["button"]["nodes"]["second"] =
      json!({"node_type":BUTTON_TYPE});
    for binding in [sources.clone(), json!({"sources":sources})] {
      graph["cores"]["ei"]["layers"]["bridge"]["groups"]["input"]["nodes"]["trigger"]["inputs"]["activation"] =
        binding;
      assert!(!chain_is_declared(&graph, "isos/ui/button/trigger"));
      assert!(!chain_is_declared(&graph, "isos/ui/button/second"));
    }
  }

  #[test]
  fn button_route_accepts_another_declared_button_instance() {
    let mut graph = graph();
    graph["cores"]["isos"]["layers"]["ui"]["groups"]["button"]["nodes"]["second"] =
      json!({"node_type":BUTTON_TYPE});
    graph["cores"]["ei"]["layers"]["bridge"]["groups"]["input"]["nodes"]["trigger"]["inputs"]["activation"]
      ["node"] = json!("isos/ui/button/second");
    assert!(chain_is_declared(&graph, "isos/ui/button/second"));
    assert!(!chain_is_declared(&graph, "isos/ui/button/trigger"));
  }

  #[test]
  fn ambiguous_owner_outcome_is_not_a_definite_rejection() {
    assert!(uncertain_owner_reply(&json!({"error":"outcome_unknown"})));
    assert!(uncertain_owner_reply(
      &json!({"error":"eos_outcome_unknown"})
    ));
    assert!(!uncertain_owner_reply(
      &json!({"error":"activation_path_invalid"})
    ));
  }

  #[test]
  fn event_id_is_bounded_ascii() {
    assert!(valid_id("click-1", 64));
    assert!(!valid_id("", 64));
    assert!(!valid_id("click/1", 64));
    assert!(!valid_id("点", 64));
    assert!(!valid_id(&"a".repeat(65), 64));
  }

  #[test]
  fn monitor_requires_independent_status_pool_source() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
    };
    let flat = crate::domain::graph::starter::test_draft_flat(&paths, "demo").unwrap();
    let mut graph = graph_contract::to_internal(&flat).unwrap();
    assert!(monitor_pool_is_declared(&graph));
    graph["eos_instances"]["primary"]["layers"]["hardware"]["groups"]["status"]["nodes"]["arm"]["settings"]
      ["source_port"] = json!("wrong");
    assert!(!monitor_pool_is_declared(&graph));
    graph["eos_instances"]["primary"]["layers"]["hardware"]["groups"]["status"]["nodes"]["arm"]["settings"]
      ["source_port"] = json!("observation");
    graph["eos_instances"]["primary"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["arm_observer"]
      ["inputs"] =
      json!({"observation": {"node":"eos/primary/hardware/mock/arm","output":"observation"}});
    assert!(!monitor_pool_is_declared(&graph));
  }

  #[test]
  fn monitor_observation_rejects_invalid_or_stale_joint_data() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
    };
    let graph = crate::domain::graph::starter::test_draft(&paths, "demo").unwrap();
    let mut sample = json!({
      "run_id":"run-1", "revision":"a".repeat(64),
      "source_node":"eos/hardware/mock/arm_observer", "sequence":1,
      "sampled_at_monotonic_ns":1234,
      "joint_names":["joint_1","joint_2","joint_3","joint_4","joint_5","joint_6"],
      "joint_positions_rad":[0.0,0.0,0.0,0.0,0.0,0.0],
      "state":"ready", "reason_code":null
    });
    assert!(valid_monitor_observation(
      &sample,
      "run-1",
      &"a".repeat(64),
      &graph
    ));
    sample["source_node"] = json!("eos/hardware/mock/arm");
    assert!(!valid_monitor_observation(
      &sample,
      "run-1",
      &"a".repeat(64),
      &graph
    ));
    sample["source_node"] = json!("eos/hardware/mock/arm_observer");
    sample["joint_positions_rad"] = Value::Null;
    assert!(!valid_monitor_observation(
      &sample,
      "run-1",
      &"a".repeat(64),
      &graph
    ));
    sample["state"] = json!("stale");
    assert!(valid_monitor_observation(
      &sample,
      "run-1",
      &"a".repeat(64),
      &graph
    ));
    sample["run_id"] = json!("old-run");
    assert!(!valid_monitor_observation(
      &sample,
      "run-1",
      &"a".repeat(64),
      &graph
    ));
  }
}
