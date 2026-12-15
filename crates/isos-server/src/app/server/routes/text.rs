//! Deliver plain text to the Environment selected by the running graph.
use super::*;
use axum::body::Bytes;
use crate::runtime::{logs::node::NodeLog, owners::owner_services};
use isos_builtin_nodes::{Host, ui::text::validate_text, workbench_host};
use std::os::fd::AsRawFd;

fn text_source(binding: &Value, source: &str) -> bool {
  crate::domain::graph::multi_eos::source_bindings(binding)
    .iter()
    .any(|binding| binding["node"] == source && binding["output"] == "text")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
  schema_version: u32,
  run_id: String,
  active_revision: String,
  node: String,
  event_id: String,
  text: String,
}

fn parse_request(body: &[u8]) -> std::result::Result<Request, (StatusCode, Json<Value>)> {
  let request: Request =
    serde_json::from_slice(body).map_err(|_| err(StatusCode::BAD_REQUEST, "invalid text input"))?;
  if request.schema_version != 1
    || island_foundation::identity::Id::parse(&request.event_id).is_err()
  {
    return Err(err(StatusCode::BAD_REQUEST, "invalid text input identity"));
  }
  Ok(request)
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
      "text input exceeds 64 KiB",
    ));
  }
  let request = parse_request(&body)?;
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  tokio::task::spawn_blocking(move || dispatch(paths, deployment, request))
    .await
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?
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

struct TextRoute<'a> {
  instance: &'a Value,
  target: String,
}

fn text_route<'a>(graph: &'a Value, source: &str) -> Option<TextRoute<'a>> {
  let all = nodes(graph);
  let (_, instance) = all.iter().find(|(path, _)| path == source)?;
  if workbench_host(instance)? != Host::SpeakText {
    return None;
  }
  let mut targets = all.iter().filter(|(_, node)| {
    node["package"].is_null()
      && node["node_type"] == "ei.cognition.context.environment@v0.2"
      && text_source(&node["inputs"]["hear_text"], source)
  });
  let target = targets.next()?.0.clone();
  targets
    .next()
    .is_none()
    .then_some(TextRoute { instance, target })
}

// Private delivery ledger. The graph carries only the submitted string.
#[derive(serde::Serialize, Deserialize, Clone)]
struct TextMessage {
  message_id: String,
  source_id: String,
  source_time: String,
  sequence: u64,
  text: String,
}

fn attributed(
  paths: &Paths,
  deployment: &str,
  request: &Request,
  instance: &Value,
) -> anyhow::Result<TextMessage> {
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
  let text = request.text.as_str();
  if let Some(previous) = messages
    .iter()
    .find(|message| message.message_id == request.event_id)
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
  let now = island_foundation::time::utc_timestamp().map_err(anyhow::Error::msg)?;
  let source_time = messages
    .last()
    .map_or(now.clone(), |last| now.max(last.source_time.clone()));
  let payload = TextMessage {
    text: serde_json::from_value(isos_builtin_nodes::dispatch_ui_event(
      instance,
      "submit",
      json!(text),
    )?)?,
    message_id: request.event_id.clone(),
    source_id: request.node.clone(),
    source_time,
    sequence: messages.len() as u64,
  };
  messages.push(payload.clone());
  crate::app::config::atomic_write(&path, &serde_json::to_vec(&messages)?)?;
  Ok(payload)
}

fn owner_request(
  paths: &Paths,
  deployment: &str,
  request: &Request,
  graph: &Value,
) -> std::result::Result<Value, (StatusCode, Json<Value>)> {
  let missing_route = || {
    err(
      StatusCode::UNPROCESSABLE_ENTITY,
      "text input route is not declared",
    )
  };
  let route = text_route(graph, &request.node).ok_or_else(missing_route)?;
  let event = attributed(paths, deployment, request, route.instance)
    .map_err(|error| internal_err(StatusCode::CONFLICT, &error))?;
  Ok(json!({
    "core":"ei","op":"text-input","run_id":request.run_id,"revision":request.active_revision,
    "node":route.target,"port":"hear_text","payload":event.text,
    "source_id":event.source_id,"event_id":event.message_id
  }))
}

fn dispatch(paths: Paths, deployment: String, request: Request) -> ApiResult {
  if request.node.len() > 196 || !request.node.is_ascii() || validate_text(&request.text).is_err() {
    return Err(err(StatusCode::BAD_REQUEST, "invalid text input fields"));
  }
  let admitted = crate::runtime::manager::owner_deployment::data_admitted(
    &paths,
    &deployment,
    &request.run_id,
    &request.active_revision,
  )
  .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if !admitted {
    return Err(err(StatusCode::CONFLICT, "text input run fence is stale"));
  }
  let saved = graph_contract::read(&paths.node_graph_path(&deployment))
    .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
  if saved.revision != request.active_revision {
    return Err(err(StatusCode::CONFLICT, "text input graph fence is stale"));
  }
  let message = owner_request(&paths, &deployment, &request, &saved.value)?;
  let node_log = NodeLog::open(&paths, &deployment, &request.run_id, &request.node);
  let record = |level, code, message| {
    if let Some(log) = &node_log {
      log.record(level, code, message, json!({"request_id":request.event_id}));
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
      "text_input_rejected",
      "EI rejected text input",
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
      "text input reply fence is invalid",
    ));
  }
  record("info", "text_input_accepted", "EI accepted the text input");
  if let Some(log) = &node_log {
    log.count_port(
      &paths,
      &deployment,
      &request.active_revision,
      "output",
      "text",
      None,
    );
  }
  reply["event_id"] = json!(request.event_id);
  ok(reply)
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn text_input_accepts_only_v1_event_identity() {
    let event_id = "id1_0123456789abcdef0123456789abcdef_1";
    for (version, field, id, valid) in [
      (1, "request_id", event_id, false),
      (1, "event_id", event_id, true),
      (1, "event_id", "ui-old", false),
      (2, "event_id", event_id, false),
    ] {
      let mut body = json!({"schema_version":version,"run_id":"run","active_revision":"rev","node":"node","text":"hello"});
      body[field] = json!(id);
      let request = parse_request(&serde_json::to_vec(&body).unwrap()).ok();
      assert_eq!(
        request.as_ref().map(|request| request.event_id.as_str()),
        valid.then_some(id)
      );
      body["event_id"] = Value::Null;
      assert!(parse_request(&serde_json::to_vec(&body).unwrap()).is_err());
    }
  }

  #[test]
  fn speak_text_preserves_plain_strings_and_fences_duplicates_and_misrouting() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let source = "isos/ui/text/send";
    let mut graph = json!({"cores":{}});
    graph["cores"]["isos"]["layers"]["ui"]["groups"]["text"]["nodes"]["send"] =
      json!({"node_type":isos_builtin_nodes::ui::text::speak_text::TYPE});
    let context = json!({
      "node_type":"ei.cognition.context.environment@v0.2",
      "inputs":{"hear_text":{"sources":[{"node":source,"output":"text"}]}}
    });
    graph["cores"]["ei"]["layers"]["cognition"]["groups"]["context"]["nodes"]["world"] =
      context.clone();
    let mut request = Request {
      schema_version: 1,
      run_id: "run".into(),
      active_revision: "revision".into(),
      node: source.into(),
      event_id: "id1_0123456789abcdef0123456789abcdef".into(),
      text: r#"{"text":"你好"}"#.into(),
    };
    let deliver = |graph: &Value, request: &Request| owner_request(&paths, "demo", request, graph);
    let message = deliver(&graph, &request).unwrap();
    assert_eq!(
      message,
      json!({"core":"ei","op":"text-input","run_id":"run","revision":"revision",
      "node":"ei/cognition/context/world","port":"hear_text","payload":request.text,"source_id":source,"event_id":request.event_id})
    );
    assert_eq!(deliver(&graph, &request).unwrap(), message);
    request.text = "conflict".into();
    assert_eq!(
      deliver(&graph, &request).unwrap_err().0,
      StatusCode::CONFLICT
    );
    let contexts = &mut graph["cores"]["ei"]["layers"]["cognition"]["groups"]["context"]["nodes"];
    contexts["other"] = context;
    assert!(text_route(&graph, source).is_none());
    graph["cores"]["ei"]["layers"]["cognition"]["groups"]["context"]["nodes"] = json!({});
    graph["cores"]["ei"]["layers"]["mission"] = json!({"groups":{"decision":{"nodes":{"mission":{
      "node_type":"ei.mission.decision.mission@v0.2",
      "inputs":{"hear_text":{"node":source,"output":"text"}}
    }}}}});
    assert!(text_route(&graph, source).is_none());
    request.node = "ei/mission/decision/mission".into();
    assert_eq!(
      deliver(&graph, &request).unwrap_err().0,
      StatusCode::UNPROCESSABLE_ENTITY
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
      node: "isos/ui/text/send".into(),
      event_id: "id1_0123456789abcdef0123456789abcdef".into(),
      text: "打开冰箱 🦾".into(),
    };
    let instance = json!({"node_type":isos_builtin_nodes::ui::text::speak_text::TYPE});
    let first = attributed(&paths, "demo", &request, &instance).unwrap();
    assert_eq!(
      serde_json::to_value(&first).unwrap(),
      serde_json::to_value(attributed(&paths, "demo", &request, &instance).unwrap()).unwrap()
    );
    request.text = "different".into();
    assert!(attributed(&paths, "demo", &request, &instance).is_err());
    request.event_id = "id1_0123456789abcdef0123456789abcdef_2".into();
    assert_eq!(
      attributed(&paths, "demo", &request, &instance)
        .unwrap()
        .sequence,
      1
    );
    assert!(validate_text(" \n ").is_err());
    assert!(validate_text(&"🦾".repeat(16385)).is_err());
  }
}
