//! Run-fenced projection of graph-declared EI model transfer snapshots.
use super::*;
use crate::domain::graph::{edge_admission, multi_eos};
use crate::runtime::{logs::node::NodeLog, owners::owner_services};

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

pub(crate) async fn snapshots(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  authorized(&app, &headers)?;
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
      "Model monitor run is unavailable",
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
      let infer_path = source(&transfer["inputs"]["result"])["node"]
        .as_str()
        .unwrap_or("");
      let infer = node(&graph.value, infer_path).ok_or_else(|| {
        err(
          StatusCode::UNPROCESSABLE_ENTITY,
          "Inference source is missing",
        )
      })?;
      let valid = transfer["node_type"] == "ei.bridge.output.model_monitor@v0.2"
        && matches!(
          infer["node_type"].as_str(),
          Some("ei.cognition.model.infer@v0.2" | "ei.cognition.model.llama@v0.2")
        )
        && ["result", "info"].iter().all(|port| {
          let input = source(&monitor["inputs"][port]);
          let origin = source(&transfer["inputs"][port]);
          input["node"] == transfer_path
            && input["output"] == *port
            && origin["node"] == infer_path
            && origin["output"] == *port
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
  fn accepts_equivalent_single_source_forms_and_rejects_fan_in() {
    let edge = json!({"node":"ei/cognition/model/infer","output":"result"});
    for binding in [
      edge.clone(),
      json!([edge]),
      json!({"sources":edge,"desired_rate_hz":{"max":1}}),
      json!({"sources":[edge],"desired_rate_hz":{"max":1}}),
    ] {
      assert_eq!(source(&binding), &edge);
    }
    assert!(source(&json!([edge, edge])).is_null());
    assert!(source(&json!([])).is_null());
  }
}
