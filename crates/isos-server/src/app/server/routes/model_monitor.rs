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

/// Resolve one model that supplies both monitor inputs directly.
fn inference_source<'a>(
  transfer_path: &str,
  transfer: &'a Value,
  edges: &[edge_admission::Edge],
) -> Option<&'a str> {
  let path = source(&transfer["inputs"]["info"])["node"].as_str()?;
  ["result", "info"]
    .iter()
    .all(|port| {
      let binding = source(&transfer["inputs"][port]);
      binding["node"] == path
        && edges.iter().any(|edge| {
          edge.source == path
            && edge.target == transfer_path
            && binding["output"] == edge.output
            && edge.input == *port
            && edge.routed
            && edge.data_type == "model_result@v0.2"
            && edge.transport == "in_process"
            && edge.delivery_mode == "event"
        })
    })
    .then_some(path)
}

#[derive(Deserialize)]
pub(crate) struct MonitorTraceQuery {
  trace_monitor: Option<String>,
  request_id: Option<String>,
}

pub(crate) async fn snapshots(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<MonitorTraceQuery>,
) -> ApiResult {
  if query.trace_monitor.is_some() != query.request_id.is_some() {
    return Err(err(
      StatusCode::BAD_REQUEST,
      "Model trace needs a monitor and request ID",
    ));
  }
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
      let infer_path = inference_source(transfer_path, transfer, &edges).ok_or_else(|| {
        err(
          StatusCode::UNPROCESSABLE_ENTITY,
          "Model monitor requires admitted result and info routes from one EI source",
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
      let mut request = json!({"core":"ei","op":"model-monitor","run_id":run_id,"revision":revision,"node":transfer_path});
      let trace_requested = query.trace_monitor.as_deref() == Some(&monitor_path);
      if trace_requested {
        request["trace_request_id"] = json!(query.request_id);
      }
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
      let trace = reply
        .as_ref()
        .and_then(|reply| reply.get("request"))
        .cloned();
      let (result, info) = reply.map_or_else(
        || {
          (
            Value::Null,
            json!({"status":"unavailable","error_code":"model_monitor_unavailable"}),
          )
        },
        |reply| (reply["result"].clone(), reply["info"].clone()),
      );
      let mut entry = json!({"monitor_path":monitor_path,"source_path":infer_path,"label":monitor["label"].as_str().unwrap_or(id),"result":result,"info":info});
      if trace_requested {
        entry["request"] = trace.unwrap_or(Value::Null);
      }
      monitors.push(entry);
    }
  }
  ok(json!({"run_id":run_id,"revision":revision,"monitors":monitors}))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn model_monitor_requires_result_and_info_from_one_model() {
    use edge_admission::{Edge, EdgeReference, NodeReference, PortDirection, PortReference};

    let path = "ei/cognition/model/openai";
    let carrier = "ei/system/transfer/model_monitor";
    let edges = ["result", "info"].map(|port| {
      let reference = |path: &str, node_type: &str, direction| PortReference {
        node: NodeReference {
          path: path.into(),
          node_type: node_type.into(),
        },
        direction,
        port: port.into(),
        data_type: "model_result@v0.2".into(),
      };
      Edge {
        reference: EdgeReference {
          output: reference(
            path,
            "ei.cognition.model.openai@v0.2",
            PortDirection::Output,
          ),
          input: reference(
            carrier,
            "ei.system.transfer.model_monitor@v0.2",
            PortDirection::Input,
          ),
        },
        path: port.into(),
        source: path.into(),
        output: port.into(),
        target: carrier.into(),
        input: port.into(),
        route_class: "ei_local",
        fixed: false,
        qos_eligible: false,
        routed: true,
        priority: 0,
        data_type: "model_result@v0.2".into(),
        transport: "in_process".into(),
        delivery_mode: "event".into(),
      }
    });
    let direct = json!({"node":path, "output":"result"});
    let mut transfer = json!({"inputs":{"info":{"node":path,"output":"info"},"result":direct}});
    assert_eq!(inference_source(carrier, &transfer, &edges), Some(path));
    assert!(inference_source(carrier, &transfer, &edges[..1]).is_none());
    let mut wrong_datatype = edges.clone();
    wrong_datatype[0].data_type = "text_message@v0.1".into();
    assert!(inference_source(carrier, &transfer, &wrong_datatype).is_none());
    let mut renamed_output = edges.clone();
    renamed_output[0].output = "completion".into();
    transfer["inputs"]["result"]["output"] = json!("completion");
    assert_eq!(
      inference_source(carrier, &transfer, &renamed_output),
      Some(path)
    );
    for invalid in [
      json!({"node":path,"output":"info"}),
      json!({"node":"ei/cognition/model/other","output":"result"}),
      json!([direct, direct]),
    ] {
      transfer["inputs"]["result"] = invalid;
      assert!(inference_source(carrier, &transfer, &edges).is_none());
    }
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
