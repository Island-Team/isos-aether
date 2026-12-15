//! Read-only owner views for the three-core graph.

use super::graph_contract::Diagnostic;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn diagnostic(
  path: impl Into<String>,
  code: &'static str,
  message: impl Into<String>,
) -> Diagnostic {
  Diagnostic {
    path: path.into(),
    code,
    message: message.into(),
    context: BTreeMap::new(),
  }
}

/// Return only the layers owned by the requested process.
pub fn owner_projection(graph: &Value, role: &str) -> Result<Value, Diagnostic> {
  if graph["version"] != "0.2.1" {
    return Err(diagnostic(
      "/version",
      "unsupported_graph_version",
      "owner projection requires graph 0.2.1",
    ));
  }
  match role {
    "eos" | "ei" => (),
    _ => {
      return Err(diagnostic(
        "/owner",
        "unsupported_owner",
        format!("unknown owner {role}"),
      ));
    }
  }
  let layers = graph
    .pointer(&format!("/cores/{role}/layers"))
    .and_then(Value::as_object)
    .ok_or_else(|| {
      diagnostic(
        format!("/cores/{role}/layers"),
        "invalid_graph",
        "owner layers must be an object",
      )
    })?;
  let mut projection =
    json!({"version":graph["version"],"robot":graph["robot"],"cores":{(role):{"layers":layers}}});
  if role == "eos" {
    let sources: BTreeMap<_, _> = graph
      .pointer("/cores/isos/layers/ui/groups/monitor/nodes")
      .and_then(Value::as_object)
      .into_iter()
      .flat_map(|nodes| nodes.values())
      .filter(|node| node["node_type"] == "isos.ui.monitor.camera@v0.2")
      .filter_map(|node| {
        let [input]: [&Value; 1] = super::multi_eos::source_bindings(&node["inputs"]["frame"])
          .try_into()
          .ok()?;
        let path = input["node"].as_str()?;
        path
          .starts_with("eos/")
          .then(|| (path, input["output"].as_str().unwrap_or_default()))
      })
      .collect();
    if !sources.is_empty() {
      projection["cores"]["eos"]["vision_sources"] = json!(sources);
    }
  }
  Ok(projection)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn demo_owner_projection_preserves_the_authored_activation_source() {
    let graph = json!({"version":"0.2.1","robot":{"id":"r","name":"R"},"cores":{
      "ei":{"layers":{"system":{"groups":{"transfer":{"nodes":{"trigger":{"node_type":"ei.system.transfer.trigger@v0.2"}}}}}}},
      "eos":{"layers":{"skill":{"groups":{"demo":{"nodes":{"trigger":{
        "node_type":"eos.skill.demo.joint_position@v0.2",
        "inputs":{"activation":{"node":"ei/system/transfer/trigger","output":"activation"}}
      }}}}}}}
    }});
    let original = graph.clone();
    let projected = owner_projection(&graph, "eos").unwrap();
    assert_eq!(
      projected["cores"]["eos"]["layers"]["skill"]["groups"]["demo"]["nodes"]["trigger"]["inputs"]
        ["activation"]["node"],
      "ei/system/transfer/trigger"
    );
    assert_eq!(graph, original);
  }

  #[test]
  fn owner_projection_contains_only_its_own_core() {
    let graph = json!({"version":"0.2.1","robot":{"id":"r","name":"R"},"cores":{
      "isos":{"layers":{"ui":{"groups":{}}}},
      "ei":{"layers":{"bridge":{"groups":{}}}},
      "eos":{"layers":{"hardware":{"groups":{}}}}
    }});
    let ei = owner_projection(&graph, "ei").unwrap();
    let eos = owner_projection(&graph, "eos").unwrap();
    assert_eq!(
      ei["cores"].as_object().unwrap().keys().collect::<Vec<_>>(),
      vec!["ei"]
    );
    assert_eq!(
      eos["cores"].as_object().unwrap().keys().collect::<Vec<_>>(),
      vec!["eos"]
    );
    assert!(ei.pointer("/cores/ei/layers/bridge").is_some());
    assert!(eos.pointer("/cores/eos/layers/hardware").is_some());
    assert_eq!(ei["robot"], graph["robot"]);
    assert_eq!(
      owner_projection(&graph, "other").unwrap_err().code,
      "unsupported_owner"
    );
  }

  #[test]
  fn missing_owner_core_is_rejected() {
    let graph =
      json!({"version":"0.2.1","robot":{"id":"r","name":"R"},"cores":{"isos":{"layers":{}}}});
    assert_eq!(
      owner_projection(&graph, "ei").unwrap_err().path,
      "/cores/ei/layers"
    );
  }

  #[test]
  fn owner_projection_preserves_every_node_value_and_connection() {
    let mut graph = json!({"version":"0.2.1","robot":{"id":"r","name":"R"},"cores":{}});
    graph["cores"]["isos"]["layers"]["ui"]["groups"]["monitor"]["nodes"]["view"] = json!({
      "id":"view","node_type":"isos.ui.monitor.camera@v0.2","settings":{"note":"keep this"},
      "inputs":{"frame":{"node":"eos/hardware/camera/front","output":"frame"}}
    });
    graph["cores"]["ei"]["layers"]["cognition"]["groups"]["input"]["nodes"]["first"] = json!({
      "id":"first","node_type":"ei.cognition.input.arm_status@v0.2","settings":{"forward_rate_hz":37},
      "inputs":{"observation":{"node":"eos/hardware/mock/arm_observer","output":"observation"}}
    });
    graph["cores"]["eos"]["layers"]["hardware"]["groups"]["camera"]["nodes"]["front"] = json!({
      "id":"front","node_type":"eos.hardware.camera.device@v0.2","settings":{"width_px":1280,"height_px":720,"fps":60},
      "adapter":{"settings":{"frequency_hz":60,"device_id":"cam"}},
      "observation":{"max_rate_hz":60,"max_payload_bytes":12000000}
    });
    assert_eq!(
      owner_projection(&graph, "eos").unwrap()["cores"]["eos"]["vision_sources"],
      json!({"eos/hardware/camera/front":"frame"})
    );
    for role in ["ei", "eos"] {
      let projected = owner_projection(&graph, role).unwrap();
      assert_eq!(
        projected["cores"][role]["layers"],
        graph["cores"][role]["layers"]
      );
    }
  }
}
