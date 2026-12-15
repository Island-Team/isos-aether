//! Run-fenced projection of graph-declared EOS speech and EI model transfer snapshots.
use super::*;
use crate::domain::graph::{edge_admission, multi_eos};
use crate::runtime::{
  logs::node::{NodeLog, PortObservation},
  owners::owner_services,
};

fn source(binding: &Value) -> &Value {
  match multi_eos::source_bindings(binding).as_slice() {
    [source] => source,
    _ => &Value::Null,
  }
}
fn node<'a>(graph: &'a Value, path: &str) -> Option<&'a Value> {
  let parts: Vec<_> = path.split('/').collect();
  let [core, layer, group, id] = parts.as_slice() else {
    return None;
  };
  graph.pointer(&format!(
    "/cores/{core}/layers/{layer}/groups/{group}/nodes/{id}"
  ))
}

struct MonitorRun {
  run_id: String,
  revision: String,
  graph: graph_contract::SavedGraph,
  edges: Vec<edge_admission::Edge>,
}

async fn active_run(
  app: &Arc<App>,
  headers: HeaderMap,
) -> std::result::Result<MonitorRun, (StatusCode, Json<Value>)> {
  authorized(app, &headers)?;
  let paths = app.paths.clone();
  let deployment = app.deployment.clone();
  let status = tokio::task::spawn_blocking(move || {
    crate::runtime::manager::manager_status_for_http(&paths, &deployment)
  })
  .await
  .map_err(|e| internal_err(StatusCode::SERVICE_UNAVAILABLE, &e))?
  .map_err(|e| internal_err(StatusCode::SERVICE_UNAVAILABLE, &e))?;
  if !super::graph_vision::active_identity(&status) {
    return Err(err(
      StatusCode::SERVICE_UNAVAILABLE,
      "Monitor run is unavailable",
    ));
  }
  let run_id = status["run_id"].as_str().unwrap().to_owned();
  let revision = status["active_revision"].as_str().unwrap().to_owned();
  let graph =
    crate::domain::graph::graph_contract::read(&app.paths.node_graph_path(&app.deployment))
      .map_err(|e| internal_err(StatusCode::SERVICE_UNAVAILABLE, &e))?;
  if graph.revision != revision {
    return Err(err(StatusCode::CONFLICT, "Active graph revision is stale"));
  }
  let catalog = crate::runtime::process::catalog_for_graph(&app.paths, &graph.value)
    .map_err(|e| internal_err(StatusCode::SERVICE_UNAVAILABLE, &e))?;
  let edges = if graph.value["version"] == multi_eos::MULTI_VERSION {
    multi_eos::admit_multi_edges(&graph.value, &catalog).map_err(|e| e.message)
  } else {
    edge_admission::admit(&graph.value, &catalog).map_err(|e| e.message)
  }
  .map_err(|e| err(StatusCode::UNPROCESSABLE_ENTITY, &e))?;
  Ok(MonitorRun {
    run_id,
    revision,
    graph,
    edges,
  })
}

fn speech_messages(mut reply: Value, run_id: &str, revision: &str, speaker: &str) -> Option<Value> {
  (reply["ok"] == true
    && reply["run_id"] == run_id
    && reply["revision"] == revision
    && reply["node"] == speaker
    && isos_builtin_nodes::ui::text::valid_speech(&reply["messages"]))
  .then(|| reply["messages"].take())
}

fn speech_owner(speaker: &str) -> Option<(String, String)> {
  let pieces: Vec<_> = speaker.split('/').collect();
  let ["eos", instance, "hardware", "speech", id] = pieces.as_slice() else {
    return None;
  };
  if instance.is_empty() || id.is_empty() {
    return None;
  }
  Some((
    format!("eos-{instance}"),
    format!("eos/hardware/speech/{id}"),
  ))
}

fn speech_link(graph: &Value, receiver: &str, speaker: &str) -> bool {
  let Some(monitor) = node(graph, receiver) else {
    return false;
  };
  let binding = source(&monitor["inputs"]["text"]);
  isos_builtin_nodes::workbench_host(monitor) == Some(isos_builtin_nodes::Host::HearText)
    && binding["node"] == speaker
    && binding["output"] == "speak_text"
    && match speaker.split('/').collect::<Vec<_>>().as_slice() {
      ["eos", instance, "hardware", "speech", id] => {
        let speech =
          &graph["eos_instances"][instance]["layers"]["hardware"]["groups"]["speech"]["nodes"][id];
        speech["node_type"] == "eos.hardware.speech.speak@v0.2" && speech["package"].is_null()
      }
      _ => false,
    }
}

pub(crate) async fn text(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  let MonitorRun {
    run_id,
    revision,
    graph,
    edges,
  } = active_run(&app, headers).await?;
  let mut monitors = Vec::new();
  for edge in edges
    .iter()
    .filter(|edge| edge.input == "text" && edge.output == "speak_text" && edge.routed)
  {
    if !speech_link(&graph.value, &edge.target, &edge.source) {
      continue;
    }
    let paths = app.paths.clone();
    let deployment = app.deployment.clone();
    let Some((service, local_node)) = speech_owner(&edge.source) else {
      continue;
    };
    let request = json!({"core":"eos","op":"text-monitor","run_id":run_id,"revision":revision,"node":local_node});
    let messages = tokio::task::spawn_blocking(move || {
      owner_services::setup_active(&paths, &deployment, &service, &request)
    })
    .await
    .ok()
    .and_then(Result::ok)
    .and_then(|reply| speech_messages(reply, &run_id, &revision, &local_node));
    if let Some(messages) = messages.as_ref().and_then(Value::as_array)
      && let Some(log) = NodeLog::open(&app.paths, &app.deployment, &run_id, &edge.target)
    {
      for message in messages {
        if let Some(sequence) = message["sequence"].as_u64() {
          log.count_port(
            &app.paths,
            &app.deployment,
            &revision,
            "input",
            "text",
            Some(PortObservation::Sequence(sequence)),
          );
        }
      }
    }
    monitors
      .push(json!({"monitor_path":edge.target,"source_path":edge.source,"messages":messages}));
  }
  ok(json!({"run_id":run_id,"revision":revision,"monitors":monitors}))
}

/// Resolve exactly one inference origin. Bridge Parse relays result unchanged while
/// info always arrives directly from the originating model.
fn inference_source<'a>(graph: &'a Value, transfer: &'a Value) -> Option<&'a str> {
  let info = source(&transfer["inputs"]["info"]);
  let path = info["node"].as_str()?;
  let model = node(graph, path)?;
  if info["output"] != "info"
    || !model["package"].is_null()
    || !matches!(
      model["node_type"].as_str(),
      Some("ei.cognition.model.infer@v0.2" | "ei.cognition.model.llama@v0.2")
    )
  {
    return None;
  }
  let mut result = source(&transfer["inputs"]["result"]);
  if result["output"] != "result" {
    return None;
  }
  if result["node"] != path {
    let relay = node(graph, result["node"].as_str()?)?;
    if relay["node_type"] != "ei.cognition.model.parse@v0.2" || !relay["package"].is_null() {
      return None;
    }
    result = source(&relay["inputs"]["result"]);
  }
  (result["node"] == path && result["output"] == "result").then_some(path)
}

pub(crate) async fn snapshots(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  let MonitorRun {
    run_id,
    revision,
    graph,
    edges,
  } = active_run(&app, headers).await?;
  let mut monitors = Vec::new();
  if let Some(nodes) = graph
    .value
    .pointer("/cores/isos/layers/ui/groups/model/nodes")
    .and_then(Value::as_object)
  {
    for (id, monitor) in nodes {
      if monitor["node_type"] != "isos.ui.model.monitor@v0.2" {
        continue;
      }
      let monitor_path = format!("isos/ui/model/{id}");
      let result = source(&monitor["inputs"]["result"]);
      let transfer_path = result["node"].as_str().ok_or_else(|| {
        err(
          StatusCode::UNPROCESSABLE_ENTITY,
          "Model monitor requires a transfer",
        )
      })?;
      let transfer = node(&graph.value, transfer_path).ok_or_else(|| {
        err(
          StatusCode::UNPROCESSABLE_ENTITY,
          "Model transfer is missing",
        )
      })?;
      let infer_path = inference_source(&graph.value, transfer).ok_or_else(|| {
        err(
          StatusCode::UNPROCESSABLE_ENTITY,
          "Model monitor requires result and info from one inference source",
        )
      })?;
      let valid = transfer["node_type"] == "ei.system.transfer.model_monitor@v0.2"
        && transfer["package"].is_null()
        && ["result", "info"].iter().all(|port| {
          let input = source(&monitor["inputs"][port]);
          input["node"] == transfer_path
            && input["output"] == *port
            && edges.iter().any(|edge| {
              edge.source == transfer_path
                && edge.target == monitor_path
                && edge.output == *port
                && edge.input == *port
                && edge.routed
            })
        });
      if !valid {
        return Err(err(
          StatusCode::UNPROCESSABLE_ENTITY,
          "Model monitor requires result and info from one EI infer through one declared transfer",
        ));
      }
      let paths = app.paths.clone();
      let deployment = app.deployment.clone();
      let log_path = monitor_path.clone();
      let requested_run = run_id.clone();
      let requested_revision = revision.clone();
      let request = json!({"core":"ei","op":"model-monitor","run_id":run_id,"revision":revision,"node":transfer_path});
      let reply = tokio::task::spawn_blocking(move || {
        let reply = owner_services::setup_active(&paths, &deployment, "ei", &request)
          .ok()
          .filter(|reply| {
            reply["ok"] == true
              && reply["run_id"] == requested_run
              && reply["revision"] == requested_revision
          });
        if let Some(log) = NodeLog::open(&paths, &deployment, &requested_run, &log_path) {
          if let Some(reply) = &reply {
            for port in ["result", "info"] {
              if let (Some(id), Some(status)) = (
                reply[port]["request_id"].as_str(),
                reply[port]["status"].as_str(),
              ) {
                log.count_port(
                  &paths,
                  &deployment,
                  &requested_revision,
                  "input",
                  port,
                  Some(PortObservation::Snapshot(format!("{id}:{status}"))),
                );
              }
            }
          }
          log.observe(
            "model_monitor",
            reply.is_some(),
            "EI model monitor reply is unavailable or stale",
          );
        }
        reply
      })
      .await
      .ok()
      .flatten();
      let (result, info) = reply.map_or_else(
        || {
          (
            Value::Null,
            json!({"status":"unavailable","error_code":"model_monitor_unavailable"}),
          )
        },
        |reply| (reply["result"].clone(), reply["info"].clone()),
      );
      monitors.push(json!({"monitor_path":monitor_path,"source_path":infer_path,"label":monitor["label"].as_str().unwrap_or(id),"result":result,"info":info}));
    }
  }
  ok(json!({"run_id":run_id,"revision":revision,"monitors":monitors}))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn model_monitor_accepts_direct_and_speak_results_from_the_info_origin_only() {
    let path = "ei/cognition/model/test";
    let relay = "ei/cognition/model/parse";
    let mut graph = json!({"cores":{}});
    graph["cores"]["ei"]["layers"]["cognition"]["groups"]["model"]["nodes"]["test"] =
      json!({"node_type":"ei.cognition.model.llama@v0.2"});
    let direct = json!({"node":path, "output":"result"});
    let mut transfer = json!({"inputs":{"info":{"node":path,"output":"info"},"result":direct}});
    assert_eq!(inference_source(&graph, &transfer), Some(path));
    transfer["inputs"]["result"] = json!({"node":relay,"output":"result"});
    assert!(inference_source(&graph, &transfer).is_none());
    graph["cores"]["ei"]["layers"]["cognition"]["groups"]["model"]["nodes"]["parse"] =
      json!({"node_type":"ei.cognition.model.parse@v0.2","inputs":{"result":{"sources":[direct]}}});
    assert_eq!(inference_source(&graph, &transfer), Some(path));
    let voice = "/cores/ei/layers/cognition/groups/model/nodes/parse";
    for invalid in [
      json!({"node":path,"output":"info"}),
      json!({"node":"ei/cognition/model/other","output":"result"}),
      json!([direct, direct]),
      json!({"node":relay,"output":"result"}),
    ] {
      graph.pointer_mut(voice).unwrap()["inputs"]["result"] = invalid;
      assert!(inference_source(&graph, &transfer).is_none());
    }
    graph.pointer_mut(voice).unwrap()["inputs"]["result"] = direct;
    graph.pointer_mut(voice).unwrap()["node_type"] = json!("ei.system.transfer.trigger@v0.2");
    assert!(inference_source(&graph, &transfer).is_none());
  }

  #[test]
  fn receive_only_monitor_requires_one_bound_speech_bridge() {
    let speaker = "eos/primary/hardware/speech/voice";
    let receiver = "isos/ui/text/listener";
    let mut graph = json!({"cores":{}});
    graph["eos_instances"]["primary"]["layers"]["hardware"]["groups"]["speech"]["nodes"]["voice"] =
      json!({"node_type":"eos.hardware.speech.speak@v0.2"});
    let binding = json!({"node":speaker,"output":"speak_text"});
    graph["cores"]["isos"]["layers"]["ui"]["groups"]["text"]["nodes"]["listener"] = json!({"node_type":isos_builtin_nodes::ui::text::hear_text::TYPE,"inputs":{"text":{"sources":[binding]}}});
    assert!(speech_link(&graph, receiver, speaker));
    assert!(!speech_link(
      &graph,
      receiver,
      "eos/other/hardware/speech/voice"
    ));
    let path = "/cores/isos/layers/ui/groups/text/nodes/listener/inputs/text";
    for invalid in [
      json!([binding, binding]),
      json!({"node":speaker,"output":"text"}),
      Value::Null,
    ] {
      *graph.pointer_mut(path).unwrap() = invalid;
      assert!(!speech_link(&graph, receiver, speaker));
    }
  }

  #[test]
  fn text_monitor_checks_owner_identity_and_typed_payloads() {
    let message = json!({"source_id":"speaker","message_id":"one","sequence":0,"source_time":"2026-12-13T00:00:00Z","text":"Hello"});
    let mut reply =
      json!({"ok":true,"node":"speaker","run_id":"run","revision":"rev","messages":[message]});
    let read = |reply: Value| speech_messages(reply, "run", "rev", "speaker");
    assert_eq!(read(reply.clone()), Some(json!([message])));
    for key in ["ok", "node", "run_id", "revision", "messages"] {
      let mut stale = reply.clone();
      stale[key] = Value::Null;
      assert!(read(stale).is_none());
    }
    reply["messages"][0]["text"] = json!(123);
    assert!(read(reply).is_none());
  }

  #[test]
  fn accepts_equivalent_single_source_forms_and_rejects_fan_in() {
    let edge = json!({"node":"ei/cognition/model/infer","output":"result"});
    for binding in [
      edge.clone(),
      json!([edge]),
      json!({"sources":edge}),
      json!({"sources":[edge]}),
    ] {
      assert_eq!(source(&binding), &edge);
    }
    assert!(source(&json!([edge, edge])).is_null());
    assert!(source(&json!([])).is_null());
  }
}
