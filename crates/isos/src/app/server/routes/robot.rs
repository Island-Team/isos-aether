//! Run-fenced operator intent and explicit session controls, delivered to EI.
use super::*;
use axum::body::Bytes;
use crate::runtime::{logs::node::NodeLog, owners::owner_services};
use isos_node::ui::text::input::{TextMessage, validate_text};
use std::os::fd::AsRawFd;

fn robot_controller(node: &Value) -> bool {
  matches!(
    node["node_type"].as_str(),
    Some(
      "ei.cognition.context.robot_event@v0.2"
        | "ei.cognition.context.robot@v0.2"
        | "ei.bridge.command.robot@v0.2"
    )
  )
}

fn goal_source(binding: &Value, source: &str) -> bool {
  if let Some(sources) = binding.get("sources") {
    return goal_source(sources, source);
  }
  if let Some(sources) = binding.as_array() {
    return sources.iter().any(|binding| goal_source(binding, source));
  }
  binding["node"] == source && binding["output"] == "text"
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireRequest {
  schema_version: u32,
  run_id: String,
  active_revision: String,
  node: String,
  op: String,
  #[serde(default, deserialize_with = "present_string")]
  request_id: Option<String>,
  #[serde(default, deserialize_with = "present_string")]
  event_id: Option<String>,
  #[serde(default)]
  text: Option<String>,
}

fn present_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
  D: serde::Deserializer<'de>,
{
  String::deserialize(deserializer).map(Some)
}

struct Request {
  schema_version: u32,
  run_id: String,
  active_revision: String,
  node: String,
  op: String,
  request_id: String,
  text: Option<String>,
}

impl WireRequest {
  fn normalize(self) -> Option<Request> {
    let request_id = match (self.schema_version, self.request_id, self.event_id) {
      (1, Some(id), None) if valid_token(&id) => id,
      (2, None, Some(id)) if isos_foundation::identity::Id::parse(&id).is_ok() => id,
      _ => return None,
    };
    Some(Request {
      schema_version: self.schema_version,
      run_id: self.run_id,
      active_revision: self.active_revision,
      node: self.node,
      op: self.op,
      request_id,
      text: self.text,
    })
  }
}

pub(crate) async fn input(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  body: Bytes,
) -> ApiResult {
  authorized(&app, &headers)?;
  if body.len() > 65536 {
    return Err(err(
      StatusCode::PAYLOAD_TOO_LARGE,
      "robot input exceeds 64 KiB",
    ));
  }
  let request = serde_json::from_slice::<WireRequest>(&body)
    .map_err(|_| err(StatusCode::BAD_REQUEST, "invalid robot input"))?
    .normalize()
    .ok_or_else(|| err(StatusCode::BAD_REQUEST, "invalid robot input identity"))?;
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  tokio::task::spawn_blocking(move || dispatch(paths, deployment, request))
    .await
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?
}

fn valid_token(value: &str) -> bool {
  !value.is_empty()
    && value.len() <= 128
    && value
      .bytes()
      .enumerate()
      .all(|(index, byte)| byte.is_ascii_alphanumeric() || index > 0 && b"._-".contains(&byte))
}

fn nodes(graph: &Value) -> Vec<(String, &Value)> {
  let mut result = Vec::new();
  for (core, value) in graph["cores"].as_object().into_iter().flatten() {
    for (layer, value) in value["layers"].as_object().into_iter().flatten() {
      for (group, value) in value["groups"].as_object().into_iter().flatten() {
        for (id, node) in value["nodes"].as_object().into_iter().flatten() {
          result.push((format!("{core}/{layer}/{group}/{id}"), node));
        }
      }
    }
  }
  result
}

fn goal_target(graph: &Value, source: &str) -> Option<String> {
  let all = nodes(graph);
  if !all
    .iter()
    .any(|(path, node)| path == source && node["node_type"] == isos_node::ui::text::input::TYPE)
  {
    return None;
  }
  let targets: Vec<_> = all
    .iter()
    .filter(|(_, node)| robot_controller(node) && goal_source(&node["inputs"]["goal"], source))
    .collect();
  (targets.len() == 1).then(|| targets[0].0.clone())
}

// Persist the first attribution before owner delivery. A retry reuses that exact
// payload even if the API process restarted or the first reply was lost.
fn attributed(paths: &Paths, deployment: &str, request: &Request) -> anyhow::Result<TextMessage> {
  let key = hex::encode(Sha256::digest(format!(
    "{deployment}:{}:{}:{}",
    request.run_id, request.active_revision, request.node
  )));
  let dir = paths.runtime.join("text-input");
  fs::create_dir_all(&dir)?;
  let lock = fs::OpenOptions::new()
    .create(true)
    .truncate(false)
    .write(true)
    .open(dir.join(format!("{key}.lock")))?;
  anyhow::ensure!(
    unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } == 0,
    "cannot lock text attribution"
  );
  let path = dir.join(format!("{key}.json"));
  let mut messages: Vec<TextMessage> = if path.exists() {
    serde_json::from_slice(&fs::read(&path)?)?
  } else {
    Vec::new()
  };
  let text = request.text.as_deref().unwrap_or_default();
  if let Some(previous) = messages
    .iter()
    .find(|message| message.message_id == request.request_id)
  {
    anyhow::ensure!(
      previous.text == text,
      "message ID conflicts with earlier text"
    );
    return Ok(previous.clone());
  }
  anyhow::ensure!(
    messages.len() < 256,
    "text source reached 256 messages in this run"
  );
  let now = isos_foundation::time::utc_timestamp().map_err(anyhow::Error::msg)?;
  let source_time = messages
    .last()
    .map_or(now.clone(), |last| now.max(last.source_time.clone()));
  let payload = TextMessage {
    message_id: request.request_id.clone(),
    source_id: request.node.clone(),
    source_time,
    sequence: messages.len() as u64,
    text: text.into(),
  };
  anyhow::ensure!(
    serde_json::to_vec(&payload)?.len() <= 65536,
    "encoded text payload exceeds 64 KiB"
  );
  messages.push(payload.clone());
  crate::app::config::atomic_write(&path, &serde_json::to_vec(&messages)?)?;
  Ok(payload)
}

fn dispatch(paths: Paths, deployment: String, request: Request) -> ApiResult {
  if !matches!(request.op.as_str(), "goal" | "start" | "stop" | "status")
    || request.node.len() > 196
    || !request.node.is_ascii()
    || (request.op == "goal" && validate_text(request.text.as_deref().unwrap_or_default()).is_err())
    || (request.op != "goal" && request.text.is_some())
  {
    return Err(err(StatusCode::BAD_REQUEST, "invalid robot input fields"));
  }
  let status = crate::runtime::manager::manager_status_for_http(&paths, &deployment)
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if status["run_id_state"] != "known"
    || status["run_id"] != request.run_id
    || status["active_revision"] != request.active_revision
    || !matches!(status["state"].as_str(), Some("running" | "degraded"))
  {
    return Err(err(StatusCode::CONFLICT, "robot input run fence is stale"));
  }
  let saved = graph_contract::read(&paths.node_graph_path(&deployment))
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if saved.revision != request.active_revision {
    return Err(err(
      StatusCode::CONFLICT,
      "robot input graph fence is stale",
    ));
  }
  let target = if request.op == "goal" {
    goal_target(&saved.value, &request.node)
  } else {
    nodes(&saved.value)
      .iter()
      .find(|(path, node)| *path == request.node && robot_controller(node))
      .map(|(path, _)| path.clone())
  }
  .ok_or_else(|| {
    err(
      StatusCode::UNPROCESSABLE_ENTITY,
      "robot input route is not declared",
    )
  })?;
  let payload = if request.op == "goal" {
    serde_json::to_value(
      attributed(&paths, &deployment, &request)
        .map_err(|error| internal_err(StatusCode::CONFLICT, &error))?,
    )
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?
  } else {
    json!({"request_id":request.request_id})
  };
  let op = if request.op == "status" {
    "robot-status"
  } else {
    "robot-input"
  };
  let mut message = json!({"core":"ei","op":op,"run_id":request.run_id,"revision":request.active_revision,"node":target});
  if request.op != "status" {
    message["port"] = json!(request.op);
    message["payload"] = payload;
  }
  let node_log = (request.op == "goal")
    .then(|| NodeLog::open(&paths, &deployment, &request.run_id, &request.node))
    .flatten();
  let record = |level, code, message| {
    if let Some(log) = &node_log {
      log.record(
        level,
        code,
        message,
        json!({"request_id":request.request_id}),
      );
    }
  };
  let mut reply =
    owner_services::setup_active(&paths, &deployment, "ei", &message).map_err(|error| {
      record(
        "warn",
        "text_delivery_unknown",
        "EI did not confirm text delivery",
      );
      internal_err(StatusCode::SERVICE_UNAVAILABLE, &error)
    })?;
  if reply["ok"] != true {
    record("warn", "text_input_rejected", "EI rejected the text input");
    return Err(fail(
      StatusCode::UNPROCESSABLE_ENTITY,
      "robot_input_rejected",
      "EI rejected robot input",
      reply,
    ));
  }
  if reply["run_id"] != request.run_id || reply["revision"] != request.active_revision {
    record(
      "warn",
      "text_delivery_unknown",
      "EI replied outside the text input run",
    );
    return Err(err(
      StatusCode::SERVICE_UNAVAILABLE,
      "robot input reply fence is invalid",
    ));
  }
  record("info", "text_input_accepted", "EI accepted the text input");
  if request.schema_version == 2 {
    reply["event_id"] = json!(request.request_id);
  }
  ok(reply)
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn operator_versions_normalize_only_their_own_identity_field() {
    let event_id = "id1_0123456789abcdef0123456789abcdef_1";
    for (version, field, id, valid) in [
      (1, "request_id", "ui-old", true),
      (1, "event_id", event_id, false),
      (2, "event_id", event_id, true),
      (2, "event_id", "ui-old", false),
      (2, "request_id", event_id, false),
      (3, "event_id", event_id, false),
    ] {
      let mut body = json!({"schema_version":version,"run_id":"run","active_revision":"rev","node":"node","op":"status"});
      body[field] = json!(id);
      let request = serde_json::from_value::<WireRequest>(body.clone())
        .unwrap()
        .normalize();
      assert_eq!(
        request.as_ref().map(|request| request.request_id.as_str()),
        valid.then_some(id)
      );
      body["event_id"] = Value::Null;
      assert!(serde_json::from_value::<WireRequest>(body).is_err());
    }
  }

  #[test]
  fn goal_targets_support_explicit_and_legacy_controllers_without_ambiguous_delivery() {
    let mut graph = json!({"cores": {}});
    graph["cores"]["isos"]["layers"]["ui"]["groups"]["text"]["nodes"]["goal"] =
      json!({"node_type":isos_node::ui::text::input::TYPE});
    graph["cores"]["ei"]["layers"]["cognition"]["groups"]["context"]["nodes"]["robot"] = json!({
      "node_type":"ei.cognition.context.robot@v0.2",
      "inputs":{"goal":{"sources":[{"node":"isos/ui/text/goal","output":"text"}],"desired_rate_hz":{"max":1}}}
    });
    assert!(!robot_controller(
      &json!({"node_type":"ei.cognition.model.llama@v0.2"})
    ));
    assert_eq!(
      goal_target(&graph, "isos/ui/text/goal").as_deref(),
      Some("ei/cognition/context/robot")
    );
    assert!(goal_target(&graph, "isos/ui/text/missing").is_none());
    graph["cores"]["ei"]["layers"]["bridge"] = json!({"groups":{"command":{"nodes":{"legacy":{
      "node_type":"ei.bridge.command.robot@v0.2",
      "inputs":{"goal":{"node":"isos/ui/text/goal","output":"text"}}
    }}}}});
    assert!(goal_target(&graph, "isos/ui/text/goal").is_none());
    graph["cores"]["ei"]["layers"]["cognition"] = json!({"groups":{}});
    assert_eq!(
      goal_target(&graph, "isos/ui/text/goal").as_deref(),
      Some("ei/bridge/command/legacy")
    );
  }

  #[test]
  fn text_retry_keeps_order_and_rejects_conflicting_unicode_text() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let mut request = Request {
      schema_version: 1,
      run_id: "run".into(),
      active_revision: "revision".into(),
      node: "isos/ui/text/goal".into(),
      op: "goal".into(),
      request_id: "id1_0123456789abcdef0123456789abcdef".into(),
      text: Some("打开冰箱 🦾".into()),
    };
    let first = attributed(&paths, "demo", &request).unwrap();
    request.schema_version = 2;
    assert_eq!(
      serde_json::to_value(&first).unwrap(),
      serde_json::to_value(attributed(&paths, "demo", &request).unwrap()).unwrap()
    );
    request.text = Some("different".into());
    assert!(attributed(&paths, "demo", &request).is_err());
    request.request_id = "message-2".into();
    assert_eq!(attributed(&paths, "demo", &request).unwrap().sequence, 1);
    assert!(validate_text(" \n ").is_err());
    assert!(validate_text(&"🦾".repeat(16385)).is_err());
  }
}
