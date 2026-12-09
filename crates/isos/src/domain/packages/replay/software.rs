//! Shared exact-archive and typed probe admission for isolated software replays.

use super::super::{
  EOS_SOFTWARE_PROBE_PATH, ISOS_UI_PROBE_PATH, SOFTWARE_PROBE_MAX_BYTES, checked_file, read_bounded,
};
use super::eos_pool_route::contract::{Route, STATUS_EXPORT, admit_route};
use super::{Paths, Release, config, digest};
use crate::{
  domain::registry::release::{
    EI_PYTHON_WORKER, ISOS_UI_WORKER, NodeContributions, is_isos_ui_worker,
  },
  runtime::process,
};
use anyhow::{Context, Result, ensure};
use node_sdk::{DataTypeDescriptor, DataTypeOrigin, DataTypeRegistry, validate_data_payload};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeSet, io::ErrorKind, path::Path};

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(super) enum OwnerLane {
  Ei,
  EosSoftware,
  IsosUi,
}

pub(super) fn node_lane(node: &Value) -> Option<OwnerLane> {
  let implementation = &node["implementation"];
  if node["core"] == "ei"
    && *implementation
      == json!({
        "kind":"external","interface":"ei.owner.stage.v1","version":"1","lifecycle_adapter":EI_PYTHON_WORKER
      })
  {
    return Some(OwnerLane::Ei);
  }
  if node["core"] == "eos"
    && node["layer"] == "software"
    && node["kind"] == "software"
    && implementation["kind"] == "native_plugin"
    && implementation["abi"] == "isos_node_v1"
  {
    return Some(OwnerLane::EosSoftware);
  }
  if node["core"] == "isos"
    && node["layer"] == "ui"
    && matches!(node["kind"].as_str(), Some("software" | "ui"))
    && node["lifecycle"] == "internal"
    && is_isos_ui_worker(implementation)
  {
    return Some(OwnerLane::IsosUi);
  }
  None
}

pub(super) fn declares_isos_ui(release: &Release) -> bool {
  release.node_contributions.as_ref().is_some_and(|declared| {
    declared.node_types.iter().any(|node| {
      node["core"] == "isos" && node["implementation"]["interface"] == "isos.ui.external.v1"
    })
  })
}

/// All contributions must be exercised through one of the supported software owners.
fn profiles(release: &Release, composed: bool) -> Option<BTreeSet<OwnerLane>> {
  if !super::super::uses_managed_qualification(release)
    || (!composed && !release.adapters.is_empty())
  {
    return None;
  }
  let declared = release.node_contributions.as_ref()?;
  if !declared.port_routes.is_empty()
    || !declared.bridge_adapters.is_empty()
    || (!composed
      && (!declared.safety_adapters.is_empty()
        || !declared.adapter_families.is_empty()
        || !declared.runtime_services.is_empty()))
  {
    return None;
  }
  let mut lanes = BTreeSet::new();
  let mut process_count = 0;
  for node in declared
    .node_types
    .iter()
    .filter(|node| !composed || !super::composition::is_hardware_type(node))
  {
    let lane = node_lane(node)?;
    match lane {
      OwnerLane::Ei => {
        process_count += 1;
        if !declared.processes.iter().any(|process| {
          process.lifecycle_adapter == EI_PYTHON_WORKER && node["id"] == process.node_type
        }) {
          return None;
        }
      }
      OwnerLane::IsosUi => {
        process_count += 1;
        if (has_endpoints(node)
          && (node["kind"] != "software" || !node["safety_adapter_type"].is_null()))
          || !declared.processes.iter().any(|process| {
            process.lifecycle_adapter == ISOS_UI_WORKER
              && node["id"] == process.node_type
              && process.args.is_empty()
              && process.resources.is_empty()
              && process.host_inputs.is_empty()
          })
        {
          return None;
        }
      }
      OwnerLane::EosSoftware => {
        if !declared
          .libraries
          .iter()
          .any(|library| node["implementation"]["library"] == library.path)
        {
          return None;
        }
      }
    }
    lanes.insert(lane);
  }
  if lanes.is_empty()
    || process_count != declared.processes.len()
    || (!composed && !lanes.contains(&OwnerLane::EosSoftware) && !declared.libraries.is_empty())
  {
    return None;
  }
  Some(lanes)
}

pub(super) fn supported(release: &Release) -> bool {
  profiles(release, false).is_some()
}

pub(super) fn composed_lanes(release: &Release) -> Option<BTreeSet<OwnerLane>> {
  profiles(release, true)
}

pub(super) fn supports(release: &Release, lane: OwnerLane) -> bool {
  profiles(release, super::composition::required(release))
    .is_some_and(|lanes| lanes.contains(&lane))
}

pub(super) fn mixed(release: &Release) -> bool {
  let composed = super::composition::required(release);
  profiles(release, composed).is_some_and(|lanes| composed || lanes.len() > 1)
}

pub(super) fn declarations(release: &Release) -> Result<&NodeContributions> {
  release
    .node_contributions
    .as_ref()
    .context("missing software declarations")
}

pub(super) const MAX_CASES: usize = 64;

fn has_endpoints(node: &Value) -> bool {
  node["endpoints"]
    .as_array()
    .is_some_and(|endpoints| !endpoints.is_empty())
}

fn requires_value_probe(node: &Value, lane: OwnerLane) -> bool {
  if lane != OwnerLane::IsosUi || !has_endpoints(node) {
    return true;
  }
  let operations = node_sdk::declared_operations(node);
  ["pub", "echo"]
    .iter()
    .all(|op| operations.iter().any(|entry| entry["op"] == *op))
}

fn has_value_probes(release: &Release) -> bool {
  release.node_contributions.as_ref().is_some_and(|declared| {
    declared.node_types.iter().any(|node| {
      node_lane(node) == Some(OwnerLane::IsosUi) && requires_value_probe(node, OwnerLane::IsosUi)
    })
  })
}

pub(super) fn optional_probe_bytes(root: &Path, relative: &str) -> Result<Option<Vec<u8>>> {
  match checked_file(root, relative, false) {
    Ok(path) => Ok(Some(read_bounded(&path, SOFTWARE_PROBE_MAX_BYTES)?)),
    Err(error)
      if error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|error| error.kind() == ErrorKind::NotFound) =>
    {
      Ok(None)
    }
    Err(error) => Err(error).with_context(|| format!("verify qualification probe {relative}")),
  }
}

const MOCK_GRAPH: &str =
  include_str!("../../../../../../tests/fixtures/graph/mock-control.nodes.json");

pub(super) fn shipped_mock_nodes() -> Result<serde_json::Map<String, Value>> {
  let mut mock: Value = serde_json::from_str(MOCK_GRAPH)?;
  match mock["nodes"].take() {
    Value::Object(nodes) => Ok(nodes),
    _ => anyhow::bail!("invalid shipped Mock graph"),
  }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Probe {
  schema_version: u8,
  pub(super) cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Case {
  pub(super) node_type: String,
  pub(super) input_port: String,
  pub(super) input: Value,
  pub(super) output_port: String,
  pub(super) expected_output: Value,
  pub(super) invalid_input: Value,
}

pub(super) struct Target<'a> {
  pub(super) path: &'a str,
  pub(super) case: &'a Case,
  pub(super) node: &'a Value,
}

pub(super) fn read_probe(
  root: &Path,
  release: &Release,
  relative: &str,
  lane: OwnerLane,
) -> Result<(Probe, String)> {
  let bytes =
    optional_probe_bytes(root, relative)?.context("software qualification probe is missing")?;
  parse_probe(&bytes, release, lane, true)
}

pub(super) fn read_optional_isos_probe(
  root: &Path,
  release: &Release,
) -> Result<Option<(Probe, String)>> {
  let bytes = optional_probe_bytes(root, ISOS_UI_PROBE_PATH)?;
  ensure!(
    bytes.is_some() || !has_value_probes(release),
    "software qualification probe is missing"
  );
  bytes
    .as_deref()
    .map(|bytes| parse_probe(bytes, release, OwnerLane::IsosUi, true))
    .transpose()
}

pub(super) fn read_optional_eos_probe(
  root: &Path,
  release: &Release,
  routed: bool,
) -> Result<Option<(Probe, String)>> {
  let bytes = optional_probe_bytes(root, EOS_SOFTWARE_PROBE_PATH)?;
  ensure!(
    bytes.is_some() || routed,
    "software qualification probe is missing"
  );
  bytes
    .as_deref()
    .map(|bytes| parse_probe(bytes, release, OwnerLane::EosSoftware, !routed))
    .transpose()
}

fn parse_probe(
  bytes: &[u8],
  release: &Release,
  lane: OwnerLane,
  require_complete: bool,
) -> Result<(Probe, String)> {
  let probe: Probe =
    serde_json::from_slice(bytes).context("invalid software qualification probe")?;
  ensure!(
    probe.schema_version == 1 && (1..=MAX_CASES).contains(&probe.cases.len()),
    "software qualification probe requires schema 1 and between 1 and {MAX_CASES} cases"
  );
  let nodes = &declarations(release)?.node_types;
  for case in &probe.cases {
    let node = nodes
      .iter()
      .find(|node| node["id"] == case.node_type && node_lane(node) == Some(lane))
      .context("software qualification case selects an undeclared software node")?;
    let port = |direction: &str, name: &str| {
      node[direction]
        .as_array()
        .is_some_and(|ports| ports.iter().any(|p| p["name"] == name))
    };
    ensure!(
      port("inputs", &case.input_port) && port("outputs", &case.output_port),
      "software qualification case uses an undeclared port on {}",
      case.node_type
    );
    ensure!(
      case.input != case.invalid_input,
      "software qualification inputs must differ"
    );
  }
  ensure!(
    !require_complete
      || nodes
        .iter()
        .filter(|node| node_lane(node) == Some(lane) && requires_value_probe(node, lane))
        .all(|node| probe.cases.iter().any(|case| node["id"] == case.node_type)),
    "software qualification probe must cover every declared software node"
  );
  Ok((probe, digest(bytes)))
}

pub(super) fn read_graph(path: &Path) -> Result<Value> {
  let bytes = read_bounded(path, 1024 * 1024)?;
  process::normalize_source(std::str::from_utf8(&bytes)?)
}

pub(super) struct Candidate<'a> {
  pub(super) path: &'a str,
  pub(super) configured: &'a Value,
  pub(super) declared: &'a Value,
  pub(super) lane: OwnerLane,
  pub(super) route: Option<Route<'a>>,
}

pub(super) fn graph_lanes(graph: &Value, release: &Release) -> Result<BTreeSet<OwnerLane>> {
  Ok(
    admitted_graph(graph, release)?
      .into_iter()
      .map(|candidate| candidate.lane)
      .collect(),
  )
}

pub(super) fn admitted_graph<'a>(
  graph: &'a Value,
  release: &'a Release,
) -> Result<Vec<Candidate<'a>>> {
  let shared_hardware = super::composition::required(release)
    && super::composition::graph_role(graph, release)? == super::composition::GraphRole::Shared;
  let mock_nodes = shipped_mock_nodes()?;
  let nodes = graph["nodes"]
    .as_object()
    .context("software qualification requires a saved flat graph")?;
  let mut candidates = Vec::new();
  let mut paths = BTreeSet::new();
  let mut mock_hardware = false;
  let mut mock_exports = BTreeSet::new();
  let declarations = &declarations(release)?.node_types;
  for (path, node) in nodes {
    if shared_hardware && !node["adapter"]["package"].is_null() {
      // The composition plan verifies service admission and exact device presets.
      // These hardware nodes are never selected as software probe targets.
      continue;
    }
    if path.starts_with("eos/") && node["node_type"] == "eos.hardware.mock.arm@v0.2" {
      ensure!(
        node["adapter"]["type"] == "mock-arm",
        "software qualification requires Mock hardware"
      );
      mock_hardware = true;
    }
    if node["package"].is_null() {
      if !shared_hardware && node["node_type"] == STATUS_EXPORT {
        mock_exports.insert(path.as_str());
      }
      ensure!(
        node["adapter"]["package"].is_null()
          && (shared_hardware
            || mock_exports.contains(path.as_str())
            || mock_nodes
              .values()
              .any(|preset| preset["node_type"] == node["node_type"])),
        "software qualification only admits shipped Mock graph node types and candidate software nodes: {path}"
      );
      continue;
    }
    ensure!(
      node["package"]["id"] == release.id
        && node["package"]["version"] == release.version
        && node["adapter"]["package"].is_null()
        && (!shared_hardware
          || node
            .get("resources")
            .is_none_or(|bindings| bindings.as_object().is_some_and(serde_json::Map::is_empty))),
      "software qualification requires an isolated exact candidate software node: {path}"
    );
    let declared = declarations
      .iter()
      .find(|declaration| declaration["id"] == node["node_type"])
      .context("software qualification graph selects an undeclared software node")?;
    let lane = node_lane(declared).context("software qualification selects an unsupported node")?;
    let owner_path = match lane {
      OwnerLane::Ei => path.starts_with("ei/"),
      OwnerLane::IsosUi => path.starts_with("isos/ui/"),
      OwnerLane::EosSoftware => graph["eos_instances"]
        .as_object()
        .filter(|instances| instances.len() == 1)
        .and_then(|instances| instances.keys().next())
        .is_some_and(|instance| path.starts_with(&format!("eos/{instance}/software/"))),
    };
    ensure!(
      owner_path,
      "software qualification node is outside its owner: {path}"
    );
    let has_input = !node
      .get("inputs")
      .is_none_or(|bindings| bindings.as_object().is_some_and(serde_json::Map::is_empty));
    let route = if has_input {
      ensure!(
        lane == OwnerLane::EosSoftware,
        "software qualification requires an isolated exact candidate software node: {path}"
      );
      Some(admit_route(
        graph,
        release,
        path,
        node,
        declared,
        shared_hardware,
      )?)
    } else {
      None
    };
    candidates.push(Candidate {
      path,
      configured: node,
      declared,
      lane,
      route,
    });
    paths.insert(path.as_str());
  }
  ensure!(
    mock_hardware || shared_hardware,
    "software qualification requires a Mock EOS graph or an admitted shared hardware graph"
  );
  ensure!(
    !candidates.is_empty(),
    "software qualification graph must exercise a candidate node"
  );
  let routed_exports = candidates
    .iter()
    .filter_map(|candidate| candidate.route.map(|route| route.export))
    .collect::<BTreeSet<_>>();
  ensure!(
    mock_exports.is_subset(&routed_exports),
    "software qualification requires every Mock status export to serve a routed candidate probe"
  );
  fn connects(value: &Value, paths: &BTreeSet<&str>) -> bool {
    match value {
      Value::Object(fields) => {
        fields
          .get("node")
          .and_then(Value::as_str)
          .is_some_and(|path| paths.contains(path))
          || fields.values().any(|field| connects(field, paths))
      }
      Value::Array(values) => values.iter().any(|field| connects(field, paths)),
      _ => false,
    }
  }
  ensure!(
    nodes
      .values()
      .all(|node| !connects(&node["inputs"], &paths)),
    "software qualification nodes must not deliver probe data to another graph node"
  );
  if shared_hardware || !routed_exports.is_empty() {
    let mut pools = graph["eos_instances"]
      .as_object()
      .into_iter()
      .flat_map(serde_json::Map::values)
      .flat_map(|instance| instance["pools"].as_object())
      .flat_map(serde_json::Map::values);
    ensure!(
      !pools.any(|pool| pool["source_node"]
        .as_str()
        .is_some_and(|source| paths.contains(source))),
      "software qualification nodes must not publish probe data into a graph pool"
    );
  }
  Ok(candidates)
}

pub(super) fn targets<'a>(
  graph: &'a Value,
  release: &'a Release,
  probe: &'a Probe,
  lane: OwnerLane,
) -> Result<Vec<Target<'a>>> {
  let mut targets = Vec::new();
  for candidate in admitted_graph(graph, release)?
    .into_iter()
    .filter(|candidate| candidate.lane == lane && candidate.route.is_none())
  {
    let Candidate {
      path,
      declared,
      configured,
      ..
    } = candidate;
    let before = targets.len();
    for case in probe
      .cases
      .iter()
      .filter(|case| declared["id"] == case.node_type)
    {
      ensure!(
        lane != OwnerLane::EosSoftware
          || configured["debug_inputs"]
            .as_array()
            .is_some_and(|ports| ports.iter().any(|port| port == &case.input_port)),
        "qualification graph does not admit the probe as a debug input: {path}/{}",
        case.input_port
      );
      targets.push(Target {
        path,
        case,
        node: declared,
      });
    }
    ensure!(
      targets.len() > before || !requires_value_probe(declared, lane),
      "software qualification has no probe case for {path}"
    );
  }
  ensure!(
    targets.len() <= MAX_CASES
      && (!targets.is_empty() || mixed(release) || lane == OwnerLane::IsosUi),
    "software qualification graph must exercise between 1 and {MAX_CASES} software cases per selected owner"
  );
  Ok(targets)
}

pub(super) fn eos_direct_targets<'a>(
  graph: &'a Value,
  release: &'a Release,
  probe: Option<&'a Probe>,
) -> Result<Vec<Target<'a>>> {
  match probe {
    Some(probe) => targets(graph, release, probe, OwnerLane::EosSoftware),
    None => {
      ensure!(
        admitted_graph(graph, release)?.iter().all(|candidate| {
          candidate.lane != OwnerLane::EosSoftware || candidate.route.is_some()
        }),
        "EOS qualification requires the ordinary archive probe for an isolated software instance"
      );
      Ok(Vec::new())
    }
  }
}

pub(super) fn port_type<'a>(node: &'a Value, direction: &str, port: &str) -> Option<&'a str> {
  node[direction]
    .as_array()?
    .iter()
    .find(|definition| definition["name"] == port)?["data_type"]
    .as_str()
}

pub(super) struct TypedCase<'a> {
  pub(super) path: &'a str,
  pub(super) node: &'a Value,
  pub(super) input_port: &'a str,
  pub(super) output_port: &'a str,
  pub(super) input: &'a Value,
  pub(super) expected_output: &'a Value,
  pub(super) invalid_input: &'a Value,
  pub(super) cancel_input: Option<&'a Value>,
  pub(super) expected_feedback: Option<(&'a str, &'a Value)>,
}

pub(super) fn validate_types(
  paths: &Paths,
  graph: &Value,
  candidate: &super::super::VerifiedPackage,
  targets: &[Target<'_>],
) -> Result<()> {
  validate_type_cases(
    paths,
    graph,
    candidate,
    targets.iter().map(|target| TypedCase {
      path: target.path,
      node: target.node,
      input_port: &target.case.input_port,
      output_port: &target.case.output_port,
      input: &target.case.input,
      expected_output: &target.case.expected_output,
      invalid_input: &target.case.invalid_input,
      cancel_input: None,
      expected_feedback: None,
    }),
  )
}

pub(super) fn verified_graph_packages(
  paths: &Paths,
  graph: &Value,
  candidate: &super::super::VerifiedPackage,
) -> Result<Vec<super::super::VerifiedPackage>> {
  let packages = crate::domain::packages::verify_graph_packages(paths, graph)?;
  let selected = packages
    .iter()
    .find(|package| {
      package.release.id == candidate.release.id
        && package.release.version == candidate.release.version
    })
    .context("qualification graph does not select the candidate package")?;
  ensure!(
    selected.store == candidate.store
      && selected.receipt_digest()? == candidate.receipt_digest()?,
    "qualification graph selects a different candidate receipt"
  );

  Ok(packages)
}

pub(super) fn validate_type_cases<'a>(
  paths: &Paths,
  graph: &Value,
  candidate: &super::super::VerifiedPackage,
  cases: impl IntoIterator<Item = TypedCase<'a>>,
) -> Result<()> {
  let packages = verified_graph_packages(paths, graph, candidate)?;
  let mut registry = DataTypeRegistry::new();
  for package in packages {
    if let Some(contributions) = package.release.node_contributions {
      for descriptor in contributions.data_types {
        registry.insert(descriptor, DataTypeOrigin::Contributed)?;
      }
    }
  }
  let descriptor = |id: &str| -> Result<DataTypeDescriptor> {
    if let Some(canonical) = node_sdk::contracts::data_type(id) {
      ensure!(
        registry.get(id).is_none(),
        "software qualification found a contributed canonical payload ID"
      );
      Ok(serde_json::from_value(canonical)?)
    } else {
      registry
        .get(id)
        .cloned()
        .context("software qualification cannot resolve the declared payload type")
    }
  };
  for case in cases {
    let input = port_type(case.node, "inputs", case.input_port)
      .context("software qualification input has no payload type")?;
    let output = port_type(case.node, "outputs", case.output_port)
      .context("software qualification output has no payload type")?;
    let input = descriptor(input)?;
    let output = descriptor(output)?;
    ensure!(
      input.codec == "json_v1" && output.codec == "json_v1",
      "software qualification requires JSON payload descriptors"
    );
    validate_data_payload(&input, case.input, input.max_payload_bytes).with_context(|| {
      format!(
        "invalid positive software qualification input for {}",
        case.path
      )
    })?;
    validate_data_payload(&output, case.expected_output, output.max_payload_bytes).with_context(
      || {
        format!(
          "invalid expected software qualification output for {}",
          case.path
        )
      },
    )?;
    ensure!(
      validate_data_payload(&input, case.invalid_input, input.max_payload_bytes).is_err(),
      "software qualification negative input conforms to the declared payload for {}",
      case.path
    );
    if let Some(payload) = case.cancel_input {
      validate_data_payload(&input, payload, input.max_payload_bytes)
        .with_context(|| format!("invalid cancellation qualification input for {}", case.path))?;
    }
    if let Some((port, payload)) = case.expected_feedback {
      let id = port_type(case.node, "outputs", port)
        .context("endpoint qualification feedback has no payload type")?;
      let feedback = descriptor(id)?;
      ensure!(
        feedback.codec == "json_v1",
        "endpoint qualification requires a JSON feedback payload descriptor"
      );
      validate_data_payload(&feedback, payload, feedback.max_payload_bytes)
        .with_context(|| format!("invalid expected endpoint feedback for {}", case.path))?;
    }
  }
  Ok(())
}

pub(super) fn write_evidence(root: &Path, name: &str, value: &Value) -> Result<()> {
  config::atomic_write(&root.join(name), &serde_json::to_vec_pretty(value)?)
}

pub(super) fn exchange_evidence(root: &Path, name: &str, reply: &(u16, Value)) -> Result<()> {
  write_evidence(root, name, &json!({"status":reply.0,"reply":reply.1}))
}

#[cfg(test)]
mod tests {
  use super::*;

  const EI_PATH: &str = "ei/cognition/package/echo";
  const EOS_PATH: &str = "eos/primary/software/package/counter";

  fn mixed_release() -> Release {
    let mut release: Release = serde_json::from_value(json!({
      "contract":"isos.package@v1","schema_version":"0.2.3","id":"vendor/device",
      "kind":"component","version":"0.2.0","source_commit":"a".repeat(40),
      "assets":[{"os":"linux","arch":"x86_64","url":"https://github.com/vendor/device/releases/download/v0.2.0/bundle.tar.gz","size_bytes":1,"sha256":"b".repeat(64)}]
    })).unwrap();
    release.node_contributions = Some(serde_json::from_value(json!({
      "node_types": [
        {"id":"worker","core":"ei","implementation":{
          "kind":"external","interface":"ei.owner.stage.v1","version":"1","lifecycle_adapter":EI_PYTHON_WORKER
        }},
        {"id":"counter","core":"eos","layer":"software","kind":"software","implementation":{
          "kind":"native_plugin","abi":"isos_node_v1","library":"lib/counter.so"
        }}
      ],
      "processes":[{"node_type":"worker","entrypoint":"bin/worker","lifecycle_adapter":EI_PYTHON_WORKER,"resources":[]}],
      "libraries":[{"path":"lib/counter.so","sha256":"a".repeat(64)}]
    })).unwrap());
    release
  }

  #[test]
  fn mixed_profile_requires_both_declared_implementations_and_no_extra_route() {
    let release = mixed_release();
    assert!(mixed(&release));
    assert!(supports(&release, OwnerLane::Ei));
    assert!(supports(&release, OwnerLane::EosSoftware));

    let mut missing_process = release.clone();
    missing_process
      .node_contributions
      .as_mut()
      .unwrap()
      .processes
      .clear();
    assert!(!supported(&missing_process));

    let mut bad_abi = release.clone();
    bad_abi.node_contributions.as_mut().unwrap().node_types[1]["implementation"]["abi"] =
      json!("custom_v2");
    assert!(!supported(&bad_abi));

    let mut with_route = release;
    with_route
      .node_contributions
      .as_mut()
      .unwrap()
      .port_routes
      .push(json!({}));
    assert!(!supported(&with_route));
  }

  #[test]
  fn isos_ui_is_a_third_lane_with_endpoint_host_restrictions() {
    const UI_PATH: &str = "isos/ui/package/scale";
    let mut release = mixed_release();
    let declared = release.node_contributions.as_mut().unwrap();
    declared.node_types.push(json!({
      "id":"scale","core":"isos","layer":"ui","kind":"software","lifecycle":"internal",
      "implementation":{"kind":"external","interface":"isos.ui.external.v1","version":"1","lifecycle_adapter":"unix-socket-v1"}
    }));
    declared.processes.push(serde_json::from_value(json!({
      "node_type":"scale","entrypoint":"bin/scale","lifecycle_adapter":"unix-socket-v1","resources":[]
    })).unwrap());
    assert!(supports(&release, OwnerLane::IsosUi));
    release.node_contributions.as_mut().unwrap().node_types[2]["kind"] = json!("ui");
    assert!(supports(&release, OwnerLane::IsosUi));
    assert!(mixed(&release));

    let mut graph: Value = serde_json::from_str(MOCK_GRAPH).unwrap();
    let pin = json!({"id":release.id,"version":release.version});
    graph["nodes"][UI_PATH] = json!({"node_type":"scale","package":pin});
    assert_eq!(
      graph_lanes(&graph, &release).unwrap(),
      BTreeSet::from([OwnerLane::IsosUi])
    );
    graph["nodes"][EI_PATH] = json!({"node_type":"worker","package":pin});
    graph["nodes"][EOS_PATH] = json!({"node_type":"counter","package":pin});
    assert_eq!(
      graph_lanes(&graph, &release).unwrap(),
      BTreeSet::from([OwnerLane::Ei, OwnerLane::EosSoftware, OwnerLane::IsosUi])
    );

    graph["nodes"]["isos/process/package/scale"] = graph["nodes"]
      .as_object_mut()
      .unwrap()
      .remove(UI_PATH)
      .unwrap();
    assert!(
      graph_lanes(&graph, &release)
        .unwrap_err()
        .to_string()
        .contains("outside its owner")
    );

    let declared = release.node_contributions.as_mut().unwrap();
    declared.node_types[2]["endpoints"] = json!([{"role":"service","name":"call_scale"}]);
    assert!(!supported(&release));
    assert!(declares_isos_ui(&release));
    release.node_contributions.as_mut().unwrap().node_types[2]["kind"] = json!("software");
    assert!(supports(&release, OwnerLane::IsosUi));
    assert!(!has_value_probes(&release));
  }

  #[test]
  fn mixed_graph_selects_each_lane_and_verifies_sibling_isolation() {
    let release = mixed_release();
    let mut graph: Value = serde_json::from_str(MOCK_GRAPH).unwrap();
    let pin = json!({"id":release.id,"version":release.version});
    graph["nodes"][EI_PATH] = json!({"node_type":"worker","package":pin});
    graph["nodes"][EOS_PATH] = json!({"node_type":"counter","package":pin});
    let both = graph_lanes(&graph, &release).unwrap();
    assert_eq!(
      both,
      BTreeSet::from([OwnerLane::Ei, OwnerLane::EosSoftware])
    );

    let mut wired = graph.clone();
    wired["nodes"]["ei/bridge/output/forwarder"]["inputs"]["extra"] =
      json!({"node":EOS_PATH,"output":"count"});
    assert!(
      graph_lanes(&wired, &release)
        .unwrap_err()
        .to_string()
        .contains("must not deliver")
    );

    let mut stale = graph.clone();
    stale["nodes"][EI_PATH]["package"]["version"] = json!("0.2.1");
    assert!(
      graph_lanes(&stale, &release)
        .unwrap_err()
        .to_string()
        .contains("exact candidate")
    );

    let nodes = graph["nodes"].as_object_mut().unwrap();
    nodes.remove(EOS_PATH);
    assert_eq!(
      graph_lanes(&graph, &release).unwrap(),
      BTreeSet::from([OwnerLane::Ei])
    );
    graph["nodes"].as_object_mut().unwrap().remove(EI_PATH);
    assert!(
      graph_lanes(&graph, &release)
        .unwrap_err()
        .to_string()
        .contains("must exercise")
    );
  }
}
