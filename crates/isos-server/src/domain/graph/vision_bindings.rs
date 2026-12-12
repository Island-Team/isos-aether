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
        frequency_hz: edge.frequency_hz,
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
      frequency_hz: None,
      data_type: "image_frame@v0.2".into(),
      transport: "unix_socket".into(),
      delivery_mode: "stream".into(),
    }
  }

  pub(crate) fn multi_fixture() -> (Value, Value) {
    let mut graph = json!({"version":"0.3.1", "robots":{"robot":{"name":"Robot"}},
      "eos_instances":{"primary":{"robot_id":"robot"},"secondary":{"robot_id":"robot"}}, "nodes":{}});
    for instance in ["primary", "secondary"] {
      let camera = format!("eos/{instance}/hardware/camera/front");
      let transfer = format!("eos/{instance}/interface/egress/out");
      graph["nodes"][&camera] =
        json!({"node_type":"eos.hardware.camera.device@v0.2", "label":"Camera"});
      graph["nodes"][&transfer] = json!({"node_type":"eos.interface.egress.camera_flow@v0.2", "label":"Transfer",
        "inputs":{"frame":{"node":camera,"output":"frame"}}});
      graph["nodes"][format!("isos/ui/monitor/{instance}")] = json!({"node_type":"isos.ui.monitor.camera@v0.2", "label":instance,
        "inputs":{"frame":{"sources":{"node":transfer,"output":"frame"},"desired_rate_hz":{"max":5}}}});
    }
    let port = json!({"name":"frame","data_type":"image_frame@v0.2","transport":"in_process", "delivery_mode":"event",
      "contract":{"owner":"eos","id":"image_frame@v0.2","version":"0.2"}});
    let camera = "eos.hardware.camera.device@v0.2";
    let transfer = "eos.interface.egress.camera_flow@v0.2";
    let monitor = "isos.ui.monitor.camera@v0.2";
    let catalog = json!({"types":[
    {"id":camera,"outputs":[port]},
    {"id":transfer,"inputs":[port],"outputs":[port]},
    {"id":monitor,"inputs":[port]}],
    "port_routes":[
      {"source_type":camera,"output":"frame","target_type":transfer,"input":"frame",
        "data_type":port["data_type"],"transport":port["transport"],"delivery_mode":port["delivery_mode"],"contract":port["contract"]},
      {"source_type":transfer,"output":"frame","target_type":monitor,"input":"frame",
        "data_type":port["data_type"],"transport":port["transport"],"delivery_mode":port["delivery_mode"],"contract":port["contract"]}
    ]});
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
      assert_eq!(binding.interval_ms, Some(200));
      let route = owner_route(binding).unwrap();
      assert_eq!(route.service, format!("eos-{instance}"));
      assert_eq!(route.source_path, "eos/hardware/camera/front");
      assert_eq!(route.transfer_path, "eos/interface/egress/out");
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
    saved["nodes"]["eos/primary/interface/egress/out"]["inputs"]["frame"] =
      json!({"node":export,"output":"data"});
    let mut definition = catalog["types"][0].clone();
    definition["id"] = json!("eos.pool.vision.export@v0.2");
    definition["outputs"][0]["name"] = json!("data");
    catalog["types"].as_array_mut().unwrap().push(definition);
    let mut route = catalog["port_routes"][0].clone();
    route["source_type"] = json!("eos.pool.vision.export@v0.2");
    route["output"] = json!("data");
    catalog["port_routes"].as_array_mut().unwrap().push(route);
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
  fn requires_complete_routed_camera_transfer_monitor_path() {
    let graph = json!({"cores":{"eos":{"layers":{"hardware":{"groups":{"camera":{"nodes":{"front":{"node_type":"eos.hardware.camera.device@v0.2"}}}}},
      "interface":{"groups":{"egress":{"nodes":{"out":{"node_type":"eos.interface.egress.camera_flow@v0.2","inputs":{"frame":{"node":"eos/hardware/camera/front","output":"frame"}}}}}}}}},
      "isos":{"layers":{"ui":{"groups":{"monitor":{"nodes":{"view":{"node_type":"isos.ui.monitor.camera@v0.2","label":"Front","inputs":{"frame":{"node":"eos/interface/egress/out","output":"frame"}}}}}}}}}}});
    let edges = vec![
      edge("eos/hardware/camera/front", "eos/interface/egress/out"),
      edge("eos/interface/egress/out", "isos/ui/monitor/view"),
    ];
    let catalog = json!({"types":[{"id":"eos.hardware.camera.device@v0.2","outputs":[{"name":"frame","frequency_hz":30.0}]}]});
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
    let mut capped = edges.clone();
    capped[1].frequency_hz = Some(1.0);
    assert_eq!(
      bindings(&graph, &catalog, &capped).unwrap()[0].interval_ms,
      Some(1000)
    );
    capped[1].frequency_hz = Some(f64::MIN_POSITIVE);
    assert_eq!(
      bindings(&graph, &catalog, &capped).unwrap()[0].interval_ms,
      None
    );
    assert!(bindings(&graph, &catalog, &capped).unwrap()[0].single_frame);
    assert!(bindings(&graph, &catalog, &edges[1..]).is_err());
  }
  #[test]
  fn free_camera_requires_an_explicit_admitted_control_chain() {
    let (saved, catalog) = multi_fixture();
    let mut graph = super::super::graph_contract::to_internal(&saved).unwrap();
    let mut edges = super::super::multi_eos::admit_multi_edges(&graph, &catalog).unwrap();
    let readonly = bindings(&graph, &catalog, &edges).unwrap();
    assert!(
      readonly
        .iter()
        .all(|binding| control_owner_route(binding).is_none())
    );
    let camera = "eos/primary/hardware/camera/front";
    let ingress = "eos/primary/interface/ingress/free";
    let ui = "isos/ui/control/free";
    graph["eos_instances"]["primary"]["layers"]["hardware"]["groups"]["camera"]["nodes"]["front"]
      ["inputs"]["control"] = json!({"node":ingress,"output":"control"});
    graph["eos_instances"]["primary"]["layers"]["interface"]["groups"]["ingress"]["nodes"]["free"] = json!({"node_type":"eos.interface.ingress.camera_control@v0.2","inputs":{"control":{"node":ui,"output":"control"}}});
    graph["cores"]["isos"]["layers"]["ui"]["groups"]["control"]["nodes"]["free"] =
      json!({"node_type":"isos.ui.control.camera@v0.2"});
    for (source, target) in [(ui, ingress), (ingress, camera)] {
      let mut edge = edge(source, target);
      edge.output = "control".into();
      edge.input = "control".into();
      edge.data_type = "camera_control@v0.1".into();
      edges.push(edge);
    }
    let bound = bindings(&graph, &catalog, &edges).unwrap();
    let control =
      control_owner_route(bound.iter().find(|b| b.source_path == camera).unwrap()).unwrap();
    assert_eq!(control.control_source_path, ui);
    assert_eq!(control.ingress_path, "eos/interface/ingress/free");
    assert_eq!(control.source_path, "eos/hardware/camera/front");
    assert_eq!(control.service, "eos-primary");
    assert!(bindings(&graph, &catalog, &edges[..edges.len() - 1]).is_err());
    let mut wrong_camera = graph.clone();
    wrong_camera["eos_instances"]["primary"]["layers"]["hardware"]["groups"]["camera"]["nodes"]["front"]
      ["inputs"]["control"]["output"] = json!("frame");
    assert!(bindings(&wrong_camera, &catalog, &edges).is_err());
    let mut wrong_ui = graph;
    wrong_ui["cores"]["isos"]["layers"]["ui"]["groups"]["control"]["nodes"]["free"]["node_type"] =
      json!("isos.ui.button.trigger@v0.2");
    assert!(bindings(&wrong_ui, &catalog, &edges).is_err());
  }
}
