//! Graph-admission adapter for the node-owned camera binding policy.
use super::edge_admission;
use serde_json::Value;
pub use isos_builtin_nodes::ui::monitor::camera::bindings::{
  Binding, OwnerRoute, owner_route, control_owner_route,
};

pub fn bindings(
  graph: &Value,
  catalog: &Value,
  edges: &[edge_admission::Edge],
) -> Result<Vec<Binding>, String> {
  let projected = edges
    .iter()
    .map(
      |edge| isos_builtin_nodes::ui::monitor::camera::bindings::Edge {
        source: edge.source.clone(),
        target: edge.target.clone(),
        output: edge.output.clone(),
        input: edge.input.clone(),
        routed: edge.routed,
        data_type: edge.data_type.clone(),
      },
    )
    .collect::<Vec<_>>();
  isos_builtin_nodes::ui::monitor::camera::bindings::bindings(graph, catalog, &projected)
}

#[cfg(test)]
pub(crate) mod tests {
  use super::*;
  use super::edge_admission::{Edge, EdgeReference, PortDirection, PortReference};
  use serde_json::json;

  fn edge(source: &str, target: &str) -> Edge {
    Edge {
      reference: EdgeReference {
        output: PortReference::new(
          &json!({"node_type":"eos.hardware.camera.device@v0.2"}),
          source,
          PortDirection::Output,
          "image_frame@v0.2",
          "frame",
        ),
        input: PortReference::new(
          &json!({"node_type":"isos.ui.monitor.camera@v0.2"}),
          target,
          PortDirection::Input,
          "image_frame@v0.2",
          "frame",
        ),
      },
      path: String::new(),
      source: source.into(),
      output: "frame".into(),
      target: target.into(),
      input: "frame".into(),
      route_class: "owner_bridge",
      fixed: false,
      qos_eligible: false,
      routed: true,
      priority: 0,
      data_type: "image_frame@v0.2".into(),
      transport: "unix_socket".into(),
      delivery_mode: "stream".into(),
    }
  }

  pub(crate) fn multi_fixture() -> (Value, Value) {
    let mut graph = json!({"version":"0.3.1", "robot":{"id":"robot","name":"Robot"},
      "eos_instances":{"primary":{},"secondary":{}}, "nodes":{}});
    for instance in ["primary", "secondary"] {
      let camera = format!("eos/{instance}/hardware/camera/front");
      graph["nodes"][&camera] =
        json!({"node_type":"eos.hardware.camera.device@v0.2", "label":"Camera"});
      graph["nodes"][format!("isos/ui/monitor/{instance}")] = json!({"node_type":"isos.ui.monitor.camera@v0.2", "label":instance,
        "inputs":{"frame":{"sources":{"node":camera,"output":"frame"}}}});
    }
    let output = json!({"name":"frame","data_type":"image_frame@v0.2","data_class":"image","transport":"in_process", "delivery_mode":"event",
      "contract":{"owner":"eos","id":"image_frame@v0.2","version":"0.2"}});
    let input = json!({"name":"frame","data_type":"image_frame@v0.2","data_class":"image","transport":"unix_socket", "delivery_mode":"stream",
      "contract":{"owner":"eos","id":"camera-flow-to-isos","version":"1"}});
    let catalog = json!({"types":[
      {"id":"eos.hardware.camera.device@v0.2","core":"eos","kind":"camera","outputs":[output]},
      {"id":"isos.ui.monitor.camera@v0.2","core":"isos","inputs":[input]}]});
    (graph, catalog)
  }

  #[test]
  fn multiple_eos_bindings_preserve_saved_paths_and_isolate_owner_routes() {
    let (saved, catalog) = multi_fixture();
    let graph = super::super::multi_eos::to_multi_internal(&saved).unwrap();
    let edges = super::super::multi_eos::admit_multi_edges(&graph, &catalog).unwrap();
    let bound = bindings(&graph, &catalog, &edges).unwrap();
    assert_eq!(bound.len(), 2);
    for (binding, instance) in bound.iter().zip(["primary", "secondary"]) {
      assert_eq!(
        binding.source_path,
        format!("eos/{instance}/hardware/camera/front")
      );
      assert_eq!(binding.interval_ms, None);
      let route = owner_route(binding).unwrap();
      assert_eq!(route.service, format!("eos-{instance}"));
      assert_eq!(route.source_path, "eos/hardware/camera/front");
      assert_eq!(route.transfer_path, "eos/hardware/camera/front");
    }
    let mut wrong = bound[0].clone();
    wrong.source_path = bound[1].source_path.clone();
    assert!(owner_route(&wrong).is_none());
    wrong.source_path = "eos/hardware/camera/front".into();
    assert!(owner_route(&wrong).is_none());
  }

  #[test]
  fn pool_vision_export_binds_its_exact_data_output() {
    let (mut saved, mut catalog) = multi_fixture();
    let export = "eos/primary/pool/vision/front";
    saved["nodes"][export] = json!({"node_type":"eos.pool.vision.export@v0.2","label":"Export"});
    saved["nodes"]["isos/ui/monitor/primary"]["inputs"]["frame"] =
      json!({"node":export,"output":"data"});
    let mut definition = catalog["types"][0].clone();
    definition["id"] = json!("eos.pool.vision.export@v0.2");
    definition["outputs"][0]["name"] = json!("data");
    catalog["types"].as_array_mut().unwrap().push(definition);
    let internal = super::super::multi_eos::to_multi_internal(&saved).unwrap();
    let edges = super::super::multi_eos::admit_multi_edges(&saved, &catalog).unwrap();
    let result = bindings(&internal, &catalog, &edges).unwrap();
    assert_eq!(result[0].source_path, export);
    assert_eq!(
      owner_route(&result[0]).unwrap().source_path,
      "eos/pool/vision/front"
    );
    let mut unrouted = edges;
    unrouted.retain(|edge| edge.source != export);
    assert!(bindings(&internal, &catalog, &unrouted).is_err());
  }

  #[test]
  fn requires_complete_routed_camera_monitor_path() {
    let mut graph = json!({"cores":{}});
    graph["cores"]["eos"]["layers"]["hardware"]["groups"]["camera"]["nodes"]["front"] =
      json!({"node_type":"eos.hardware.camera.device@v0.2"});
    graph["cores"]["isos"]["layers"]["ui"]["groups"]["monitor"]["nodes"]["view"] = json!({"node_type":"isos.ui.monitor.camera@v0.2","label":"Front","inputs":{"frame":{"node":"eos/hardware/camera/front","output":"frame"}}});
    let edges = vec![edge("eos/hardware/camera/front", "isos/ui/monitor/view")];
    let catalog = json!({"types":[]});
    let bound = bindings(&graph, &catalog, &edges).unwrap();
    assert_eq!(bound[0].label, "Front");
    assert_eq!(bound[0].source_path, "eos/hardware/camera/front");
    assert_eq!(owner_route(&bound[0]).unwrap().service, "eos");
    assert_eq!(bound[0].interval_ms, None);
    assert!(!bound[0].single_frame);
    assert_eq!(
      bindings(&graph, &json!({"types":[]}), &edges).unwrap(),
      bound
    );
    assert!(bindings(&graph, &catalog, &edges[1..]).is_err());
  }
  #[test]
  fn combined_monitor_admits_frame_and_control_independently() {
    let (saved, catalog) = multi_fixture();
    let mut graph = super::super::graph_contract::to_internal(&saved).unwrap();
    let ui = "isos/ui/monitor/primary";
    let capture = "eos/primary/hardware/camera/front";
    let controller = "eos/primary/hardware/camera/control";
    let export = "eos/primary/pool/vision/free";
    let owner = &mut graph["eos_instances"]["primary"];
    owner["layers"]["hardware"]["groups"]["camera"]["nodes"]["front"]["adapter"] =
      json!({"settings":{"service_instance":"robocasa"}});
    owner["layers"]["hardware"]["groups"]["camera"]["nodes"]["front"]["hardware_id"] =
      json!("free");
    owner["layers"]["hardware"]["groups"]["camera"]["nodes"]["control"] = json!({"node_type":"eos.hardware.camera.control@v0.2",
        "adapter":{"settings":{"service_instance":"robocasa","device_id":"robocasa/camera/free"}},
        "inputs":{"control":{"node":ui,"output":"control"}}});
    owner["pools"]["free"] = json!({"source_node":capture,"source_port":"frame"});
    owner["layers"]["pool"]["groups"]["vision"]["nodes"]["free"] = json!({"node_type":"eos.pool.vision.image_snapshot@v0.2","resources":{"data":{"pool":"free"}}});
    graph["cores"]["isos"]["layers"]["ui"]["groups"]["monitor"]["nodes"] = json!({"primary":{"node_type":"isos.ui.monitor.camera@v0.2",
        "inputs":{"frame":{"node":export,"output":"frame"}}}});
    graph["robot"]["hardware"]["free"]["device_id"] = json!("robocasa/camera/free");
    let mut control_edge = edge(ui, controller);
    control_edge.input = "control".into();
    control_edge.output = "control".into();
    control_edge.data_type = "camera_control@v0.1".into();
    let frame_edge = edge(export, ui);
    let bound = bindings(
      &graph,
      &catalog,
      &[frame_edge.clone(), control_edge.clone()],
    )
    .unwrap();
    assert_eq!(
      owner_route(&bound[0]).unwrap().source_path,
      "eos/pool/vision/free"
    );
    let control = control_owner_route(&bound[0]).unwrap();
    assert_eq!(control.source_path, "eos/hardware/camera/control");
    assert_eq!(control.control_source_path, ui);
    let bound = bindings(&graph, &catalog, &[frame_edge.clone()]).unwrap();
    assert!(owner_route(&bound[0]).is_some() && control_owner_route(&bound[0]).is_none());
    let control_node = &mut graph["eos_instances"]["primary"]["layers"]["hardware"]["groups"]["camera"]
      ["nodes"]["control"];
    control_node["adapter"]["settings"]["device_id"] = json!("wrong_camera");
    assert!(bindings(&graph, &catalog, &[frame_edge, control_edge.clone()]).is_err());
    graph["cores"]["isos"]["layers"]["ui"]["groups"]["monitor"]["nodes"]["primary"]
      .as_object_mut()
      .unwrap()
      .remove("inputs");
    let bound = bindings(&graph, &catalog, &[control_edge]).unwrap();
    assert!(owner_route(&bound[0]).is_none() && control_owner_route(&bound[0]).is_some());
    assert!(bindings(&graph, &catalog, &[]).unwrap().is_empty());
  }
}
