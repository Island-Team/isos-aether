#[path = "../../../crates/isos-server/src/domain/graph/edge_admission.rs"]
mod edge_admission;

use edge_admission::{admit, missing_input_warnings};
use serde_json::json;

#[test]
fn generic_publication_admission_conforms_to_shared_fixture() {
  let fixture: serde_json::Value = serde_json::from_str(include_str!(
    "../../../contract/foundation/fixtures/publication-router-v1.fixture.json"
  ))
  .unwrap();
  let graph = &fixture["graph"];
  let catalog = &fixture["catalog"];
  let edges = admit(graph, catalog).unwrap();
  assert_eq!(
    edges.len(),
    fixture["expected_edges"].as_u64().unwrap() as usize
  );
  assert!(
    edges
      .iter()
      .all(|edge| edge.route_class == "ei_local" && edge.routed)
  );
  let input = "/cores/ei/layers/mission/groups/example/nodes/c/inputs/data";
  let mut priority = graph.clone();
  priority.pointer_mut(input).unwrap()[0]["priority"] = json!(1);
  assert_eq!(
    admit(&priority, catalog).unwrap_err().code,
    "edge_qos_unavailable"
  );
  priority.pointer_mut(input).unwrap()[0]["priority"] = json!(0);
  assert!(admit(&priority, catalog).is_ok());
  let mut capped = graph.clone();
  let sources = capped.pointer_mut(input).unwrap().take();
  *capped.pointer_mut(input).unwrap() = json!({"sources":sources,"desired_rate_hz":{"max":30}});
  assert_eq!(
    admit(&capped, catalog).unwrap_err().code,
    "port_rate_removed"
  );

  let mut changed = catalog.clone();
  changed["types"][2]["capabilities"] = json!([]);
  assert_eq!(
    admit(graph, &changed).unwrap_err().code,
    "edge_route_unavailable"
  );
  changed = catalog.clone();
  changed["types"][2]["inputs"][0]["contract"]["version"] = json!("2");
  assert_eq!(admit(graph, &changed).unwrap_err().code, "edge_protocol");
  changed = catalog.clone();
  changed["types"][2]["inputs"][0]["cardinality"] = json!("one");
  assert_eq!(admit(graph, &changed).unwrap_err().code, "edge_cardinality");
  changed = catalog.clone();
  for definition in changed["types"].as_array_mut().unwrap() {
    for direction in ["inputs", "outputs"] {
      for port in definition[direction].as_array_mut().unwrap() {
        port["delivery_mode"] = json!("stream");
      }
    }
  }
  assert_eq!(
    admit(graph, &changed).unwrap_err().code,
    "edge_route_unavailable"
  );
}

#[test]
fn trusted_ei_feedback_latches_break_only_their_own_cycle() {
  let fixture: serde_json::Value = serde_json::from_str(include_str!(
    "../../../contract/foundation/fixtures/publication-router-v1.fixture.json"
  ))
  .unwrap();
  let mut graph = fixture["graph"].clone();
  let mut catalog = fixture["catalog"].clone();
  let receiver = "/cores/ei/layers/mission/groups/example/nodes/a";
  graph.pointer_mut(receiver).unwrap()["inputs"] =
    json!({"data":{"node":"ei/mission/example/c","output":"data"}});
  catalog["types"][0]["inputs"] = catalog["types"][2]["inputs"].clone();
  catalog["types"][2]["outputs"] = catalog["types"][0]["outputs"].clone();
  assert_eq!(admit(&graph, &catalog).unwrap_err().code, "edge_cycle");

  catalog["types"][0]["capabilities"] =
    json!(["publication_router_v1", "stateful_feedback_v1:data"]);
  assert_eq!(admit(&graph, &catalog).unwrap().len(), 5);

  let package = json!({"id":"test/feedback", "version":"0.2.0"});
  graph.pointer_mut(receiver).unwrap()["package"] = package.clone();
  catalog["types"][0]["package"] = package;
  assert_eq!(admit(&graph, &catalog).unwrap_err().code, "edge_cycle");
}

#[test]
fn publication_router_capability_does_not_authorize_other_owners_or_carriers() {
  let definition = json!({"core":"ei","capabilities":["publication_router_v1"]});
  let output = json!({"transport":"in_process","delivery_mode":"event"});
  assert!(edge_admission::generic_ei_publication(
    &definition,
    &definition,
    &output
  ));
  let mut other = definition.clone();
  other["core"] = json!("eos");
  assert!(!edge_admission::generic_ei_publication(
    &other,
    &definition,
    &output
  ));
  assert!(!edge_admission::generic_ei_publication(
    &definition,
    &other,
    &output
  ));
  let mut socket = output.clone();
  socket["transport"] = json!("unix_socket");
  assert!(!edge_admission::generic_ei_publication(
    &definition,
    &definition,
    &socket
  ));
}

#[test]
fn current_graph_admits_matching_typed_edge() {
  let graph = json!({"version":"0.2.1","cores":{"isos":{"layers":{"eos_process":{"groups":{"source":{"nodes":{"a":{"id":"a","node_type":"isos.eos_process.source@v0.2"}}},"sink":{"nodes":{"b":{"id":"b","node_type":"isos.eos_process.sink@v0.2","inputs":{"data":{"node":"isos/eos_process/source/a","output":"data"}}}}}}}}}}});
  let mut catalog = json!({"types":[
    {"id":"isos.eos_process.source@v0.2","core":"isos","layer":"eos_process","group":"source","inputs":[],"outputs":[{"name":"data","data_type":"topology_link","transport":"none","delivery_mode":"declaration"}]},
    {"id":"isos.eos_process.sink@v0.2","core":"isos","layer":"eos_process","group":"sink","inputs":[{"name":"data","data_type":"topology_link","transport":"none","delivery_mode":"declaration"}],"outputs":[]}
  ],"data_types":[{"id":"topology_link","version":"1.0","purpose":"Static topology","media_type":"application/json","codec":"json_v1","schema":{"type":"object"},"max_payload_bytes":1}]});
  let edges = admit(&graph, &catalog).unwrap();
  assert_eq!(edges.len(), 1);
  assert_eq!(edges[0].source, "isos/eos_process/source/a");
  assert_eq!(edges[0].route_class, "declaration");
  let reference = serde_json::to_value(&edges[0].reference).unwrap();
  assert_eq!(
    reference,
    json!({
      "output": {
        "node": {"node_type":"isos.eos_process.source@v0.2","path":"isos/eos_process/source/a"},
        "direction":"output","data_type":"topology_link","port":"data",
      },
      "input": {
        "node": {"node_type":"isos.eos_process.sink@v0.2","path":"isos/eos_process/sink/b"},
        "direction":"input","data_type":"topology_link","port":"data",
      },
    })
  );
  catalog["types"][0]["outputs"]
    .as_array_mut()
    .unwrap()
    .insert(
      0,
      json!({"name":"other","data_type":"topology_link","transport":"none","delivery_mode":"declaration"}),
    );
  let reordered = admit(&graph, &catalog).unwrap();
  assert_eq!(reordered[0].reference, edges[0].reference);
  catalog["types"][1]["inputs"][0]["data_type"] = json!("other");
  assert_eq!(
    admit(&graph, &catalog).unwrap_err().code,
    "edge_type_mismatch"
  );
}

#[test]
fn unsupported_graph_version_is_rejected() {
  let graph = json!({"version":"0.1.0","cores":{}});
  let catalog = json!({"types":[],"data_types":[]});
  assert_eq!(
    admit(&graph, &catalog).unwrap_err().code,
    "unsupported_graph_version"
  );
}

fn bridge_route() -> (serde_json::Value, serde_json::Value) {
  let graph = json!({"version":"0.2.1","cores":{"isos":{"layers":{"ui":{"groups":{"source":{"nodes":{"front":{"id":"front","node_type":"isos.ui.source@v0.2"}}}}}}},"ei":{"layers":{"bridge":{"groups":{"sink":{"nodes":{"preview":{"id":"preview","node_type":"ei.bridge.sink@v0.2","inputs":{"frame":{"node":"isos/ui/source/front","output":"frame"}}}}}}}}}}});
  let protocol = json!({"owner":"isos","id":"frame-http","version":"1.0"});
  let port = json!({"name":"frame","data_type":"camera_frame","transport":"http","delivery_mode":"stream","data_class":"image","contract":protocol});
  let catalog = json!({"types":[
    {"id":"isos.ui.source@v0.2","core":"isos","layer":"ui","group":"source","capabilities":["bridge"],"bridge":{"adapter":"http","inputs":[],"outputs":["frame"]},"inputs":[],"outputs":[port]},
    {"id":"ei.bridge.sink@v0.2","core":"ei","layer":"bridge","group":"sink","capabilities":["bridge"],"bridge":{"adapter":"http","inputs":["frame"],"outputs":[]},"inputs":[port],"outputs":[]}
  ],"bridge_adapters":[{"core":"isos","adapter":"http","node_type":"isos.ui.source@v0.2"},{"core":"ei","adapter":"http","node_type":"ei.bridge.sink@v0.2"}],"port_routes":[{"source_type":"isos.ui.source@v0.2","output":"frame","target_type":"ei.bridge.sink@v0.2","input":"frame","transport":"http","delivery_mode":"stream","data_type":"camera_frame","contract":protocol}],"data_types":[{"id":"camera_frame","version":"1.0","purpose":"Camera frame","media_type":"application/json","codec":"json_v1","schema":{"type":"object","properties":{"width":{"type":"integer","x-unit":"px"}}},"max_payload_bytes":1024}]});
  (graph, catalog)
}

#[test]
fn live_route_requires_exact_payload_channel_and_protocol() {
  let (graph, catalog) = bridge_route();
  assert_eq!(
    admit(&graph, &catalog).unwrap()[0].route_class,
    "owner_bridge"
  );
  let mut changed = catalog.clone();
  changed["types"][1]["inputs"][0]["contract"]["version"] = json!("2.0");
  assert_eq!(admit(&graph, &changed).unwrap_err().code, "edge_protocol");
  changed = catalog.clone();
  changed["types"][1]["inputs"][0]["transport"] = json!("unix_socket");
  assert_eq!(admit(&graph, &changed).unwrap_err().code, "edge_transport");
  changed = catalog.clone();
  changed["types"][1]["inputs"][0]["data_type"] = json!("other");
  assert_eq!(
    admit(&graph, &changed).unwrap_err().code,
    "edge_type_mismatch"
  );
  changed = catalog.clone();
  changed["types"][1]["inputs"][0]["delivery_mode"] = json!("event");
  assert_eq!(
    admit(&graph, &changed).unwrap_err().code,
    "edge_delivery_mode"
  );
}

#[test]
fn catalog_rejects_duplicate_and_incomplete_payloads() {
  let (graph, mut catalog) = bridge_route();
  let repeated = catalog["data_types"][0].clone();
  catalog["data_types"].as_array_mut().unwrap().push(repeated);
  assert_eq!(
    admit(&graph, &catalog).unwrap_err().code,
    "data_type_duplicate"
  );
  catalog["data_types"].as_array_mut().unwrap().pop();
  catalog["data_types"][0]
    .as_object_mut()
    .unwrap()
    .remove("codec");
  assert_eq!(
    admit(&graph, &catalog).unwrap_err().code,
    "data_type_invalid"
  );
}

#[test]
fn catalog_rejects_incoherent_json_payload_metadata() {
  let (graph, mut catalog) = bridge_route();
  catalog["data_types"][0]["media_type"] = json!("image/jpeg");
  assert_eq!(
    admit(&graph, &catalog).unwrap_err().code,
    "data_type_invalid"
  );
  catalog["data_types"][0]["media_type"] = json!("application/json");
  catalog["data_types"][0]["purpose"] = json!("  ");
  assert_eq!(
    admit(&graph, &catalog).unwrap_err().code,
    "data_type_invalid"
  );
}

#[test]
fn matching_payload_without_owner_route_is_rejected() {
  let (graph, mut catalog) = bridge_route();
  catalog["bridge_adapters"] = json!([]);
  assert_eq!(
    admit(&graph, &catalog).unwrap_err().code,
    "edge_bridge_undeclared"
  );
  let (_, mut catalog) = bridge_route();
  catalog["port_routes"] = json!([]);
  assert_eq!(
    admit(&graph, &catalog).unwrap_err().code,
    "edge_bridge_undeclared"
  );
}

#[test]
fn generic_peer_events_admit_declared_typed_ports_without_a_node_pair_route() {
  let contract = json!({"owner":"eos","id":"sample-event","version":"1"});
  let port = json!({"name":"data","data_type":"sample_event","transport":"unix_socket",
    "delivery_mode":"event","data_class":"event","contract":contract});
  let graph = json!({"version":"0.2.1","cores":{
    "eos":{"layers":{"hardware":{"groups":{"example":{"nodes":{"source":{"id":"source","node_type":"eos.hardware.example.source@v0.2"}}}}}}},
    "ei":{"layers":{"cognition":{"groups":{"example":{"nodes":{"sink":{"id":"sink","node_type":"ei.cognition.example.sink@v0.2","inputs":{"data":{"node":"eos/hardware/example/source","output":"data"}}}}}}}}}
  }});
  let mut catalog = json!({"types":[
    {"id":"eos.hardware.example.source@v0.2","core":"eos","layer":"hardware","group":"example","capabilities":["bridge","peer_event_bridge_v1"],"bridge":{"adapter":"unix_socket","inputs":[],"outputs":["data"]},"inputs":[],"outputs":[port]},
    {"id":"ei.cognition.example.sink@v0.2","core":"ei","layer":"cognition","group":"example","capabilities":["bridge","peer_event_bridge_v1"],"bridge":{"adapter":"unix_socket","inputs":["data"],"outputs":[]},"inputs":[port],"outputs":[]}
  ],"bridge_adapters":[
    {"core":"eos","adapter":"unix_socket","node_type":"eos.hardware.example.source@v0.2"},
    {"core":"ei","adapter":"unix_socket","node_type":"ei.cognition.example.sink@v0.2"}
  ],"port_routes":[],"data_types":[{"id":"sample_event","version":"1.0","purpose":"Example event","media_type":"application/json","codec":"json_v1","schema":{"type":"object"},"max_payload_bytes":1024}]});
  assert_eq!(
    admit(&graph, &catalog).unwrap()[0].route_class,
    "owner_bridge"
  );
  let mut command = catalog.clone();
  command["types"][0]["outputs"][0]["data_class"] = json!("command");
  command["types"][1]["inputs"][0]["data_class"] = json!("command");
  assert_eq!(
    admit(&graph, &command).unwrap_err().code,
    "edge_bridge_undeclared"
  );
  catalog["types"][1]["capabilities"] = json!(["bridge"]);
  assert_eq!(
    admit(&graph, &catalog).unwrap_err().code,
    "edge_bridge_undeclared"
  );
}

#[test]
fn missing_required_inputs_are_apply_warnings() {
  let (graph, mut catalog) = bridge_route();
  let other = json!({"name":"other","data_type":"camera_frame","transport":"http","delivery_mode":"stream","data_class":"image","contract":{"owner":"isos","id":"frame-http","version":"1.0"},"required":true});
  catalog["types"][1]["inputs"]
    .as_array_mut()
    .unwrap()
    .push(other);
  assert_eq!(admit(&graph, &catalog).unwrap().len(), 1);
  let warnings = missing_input_warnings(&graph, &catalog);
  assert_eq!(warnings.len(), 1);
  assert_eq!(warnings[0].code, "edge_required_input");
  assert_eq!(
    warnings[0].target.as_deref(),
    Some("ei/bridge/sink/preview")
  );
}

#[test]
fn graph_inputs_reject_authored_port_rates() {
  let (mut graph, catalog) = bridge_route();
  let path = "/cores/ei/layers/bridge/groups/sink/nodes/preview/inputs/frame";
  let source = graph.pointer_mut(path).unwrap().take();
  *graph.pointer_mut(path).unwrap() =
    json!({"sources":source,"desired_rate_hz":{"min":10.0,"max":24.0}});
  assert_eq!(
    admit(&graph, &catalog).unwrap_err().code,
    "port_rate_removed"
  );
  *graph.pointer_mut(path).unwrap() = json!({"sources":source});
  assert_eq!(
    admit(&graph, &catalog).unwrap()[0].path,
    format!("{path}/sources")
  );
  graph.pointer_mut(path).unwrap()["sources"]["frequency_hz"] = json!(12.0);
  assert_eq!(
    admit(&graph, &catalog).unwrap_err().code,
    "edge_source_field"
  );
}
