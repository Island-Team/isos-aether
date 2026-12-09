//! Exact endpoint probe, graph permission and typed payload admission.

use super::super::software::{
  MAX_CASES, OwnerLane, TypedCase, admitted_graph, declarations, node_lane, optional_probe_bytes,
  validate_type_cases,
};
use super::super::{Paths, Release, digest};
use crate::domain::packages::{ISOS_UI_ENDPOINTS_PROBE_PATH, VerifiedPackage};
use anyhow::{Context, Result, ensure};
use node_sdk::EndpointRole;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::{collections::BTreeSet, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::domain::packages::replay) struct Probe {
  schema_version: u8,
  pub(in crate::domain::packages::replay) cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::domain::packages::replay) struct Case {
  pub(in crate::domain::packages::replay) node_type: String,
  pub(in crate::domain::packages::replay) endpoint: String,
  pub(in crate::domain::packages::replay) input: Value,
  pub(in crate::domain::packages::replay) expected_output: Value,
  pub(in crate::domain::packages::replay) invalid_input: Value,
  #[serde(default, deserialize_with = "present_value")]
  pub(in crate::domain::packages::replay) cancel_input: Option<Value>,
  #[serde(default, deserialize_with = "present_value")]
  pub(in crate::domain::packages::replay) expected_feedback: Option<Value>,
}

fn present_value<'de, D: Deserializer<'de>>(
  deserializer: D,
) -> std::result::Result<Option<Value>, D::Error> {
  Value::deserialize(deserializer).map(Some)
}

pub(in crate::domain::packages::replay) struct Target<'a> {
  pub(in crate::domain::packages::replay) path: &'a str,
  pub(in crate::domain::packages::replay) case: &'a Case,
  pub(in crate::domain::packages::replay) node: &'a Value,
  pub(in crate::domain::packages::replay) role: EndpointRole,
  descriptor: &'a Value,
}

fn endpoints(node: &Value) -> impl Iterator<Item = &Value> {
  node["endpoints"].as_array().into_iter().flatten()
}

fn role(descriptor: &Value) -> Result<EndpointRole> {
  Ok(serde_json::from_value(descriptor["role"].clone())?)
}

pub(in crate::domain::packages::replay) fn read_probe(
  root: &Path,
  release: &Release,
) -> Result<Option<(Probe, String)>> {
  let expected = declarations(release)?
    .node_types
    .iter()
    .filter(|node| node_lane(node) == Some(OwnerLane::IsosUi))
    .flat_map(|node| endpoints(node).map(move |endpoint| (&node["id"], endpoint)))
    .map(|(node, descriptor)| {
      Ok((
        node
          .as_str()
          .context("endpoint qualification node has no type ID")?,
        descriptor["name"]
          .as_str()
          .context("endpoint qualification declaration has no name")?,
        descriptor,
      ))
    })
    .collect::<Result<Vec<_>>>()?;
  let bytes = optional_probe_bytes(root, ISOS_UI_ENDPOINTS_PROBE_PATH)?;
  let Some(bytes) = bytes else {
    ensure!(
      expected.is_empty(),
      "IsOS endpoint qualification probe is missing"
    );
    return Ok(None);
  };
  let probe: Probe =
    serde_json::from_slice(&bytes).context("invalid IsOS endpoint qualification probe")?;
  ensure!(
    probe.schema_version == 1 && (1..=MAX_CASES).contains(&probe.cases.len()),
    "endpoint qualification probe requires schema 1 and between 1 and {MAX_CASES} cases"
  );
  let mut covered = BTreeSet::new();
  for case in &probe.cases {
    let (_, _, descriptor) = expected
      .iter()
      .find(|(node, name, _)| *node == case.node_type && *name == case.endpoint)
      .with_context(|| {
        format!(
          "IsOS endpoint qualification case selects an undeclared endpoint: {}/{}",
          case.node_type, case.endpoint
        )
      })?;
    ensure!(
      case.input != case.invalid_input,
      "endpoint qualification inputs must differ for {}/{}",
      case.node_type,
      case.endpoint
    );
    ensure!(
      case.cancel_input.is_some() == (role(descriptor)? == EndpointRole::Action),
      "endpoint qualification requires cancel_input for actions only: {}/{}",
      case.node_type,
      case.endpoint
    );
    ensure!(
      case.expected_feedback.is_some() == descriptor["feedback"].is_string(),
      "endpoint qualification requires expected_feedback exactly when feedback is declared: {}/{}",
      case.node_type,
      case.endpoint
    );
    ensure!(
      !case.expected_feedback.as_ref().is_some_and(Value::is_null),
      "endpoint qualification requires non-null expected_feedback to observe delivery: {}/{}",
      case.node_type,
      case.endpoint
    );
    covered.insert((case.node_type.as_str(), case.endpoint.as_str()));
  }
  for (node_type, name, _) in expected {
    ensure!(
      covered.contains(&(node_type, name)),
      "IsOS endpoint qualification probe must cover every declared endpoint: missing {node_type}/{name}"
    );
  }
  Ok(Some((probe, digest(&bytes))))
}

pub(in crate::domain::packages::replay) fn targets<'a>(
  flat: &'a Value,
  release: &'a Release,
  probe: &'a Probe,
) -> Result<Vec<Target<'a>>> {
  let mut result = Vec::new();
  for candidate in admitted_graph(flat, release)?
    .into_iter()
    .filter(|candidate| candidate.lane == OwnerLane::IsosUi)
  {
    for case in probe
      .cases
      .iter()
      .filter(|case| candidate.declared["id"] == case.node_type)
    {
      let descriptor = endpoints(candidate.declared)
        .find(|descriptor| descriptor["name"] == case.endpoint)
        .context("endpoint qualification case has no matching declaration")?;
      ensure!(
        candidate.configured["debug_endpoints"]
          .as_array()
          .is_some_and(|names| names.iter().any(|name| *name == case.endpoint)),
        "qualification graph does not admit the endpoint as a debug endpoint: {}/{}",
        candidate.path,
        case.endpoint
      );
      result.push(Target {
        path: candidate.path,
        case,
        node: candidate.declared,
        role: role(descriptor)?,
        descriptor,
      });
    }
  }
  ensure!(
    result.len() <= MAX_CASES,
    "software qualification graph must exercise at most {MAX_CASES} endpoint cases"
  );
  Ok(result)
}

pub(in crate::domain::packages::replay) fn validate_types(
  paths: &Paths,
  graph: &Value,
  candidate: &VerifiedPackage,
  targets: &[Target<'_>],
) -> Result<()> {
  let cases = targets
    .iter()
    .map(|target| {
      let input_port = target.descriptor["input"]
        .as_str()
        .context("endpoint qualification has no declared input port")?;
      let output_port = target.descriptor["output"]
        .as_str()
        .context("endpoint qualification has no declared output port")?;
      let expected_feedback = target
        .case
        .expected_feedback
        .as_ref()
        .map(|value| {
          Ok::<_, anyhow::Error>((
            target.descriptor["feedback"]
              .as_str()
              .context("endpoint qualification has no declared feedback port")?,
            value,
          ))
        })
        .transpose()?;
      Ok(TypedCase {
        path: target.path,
        node: target.node,
        input_port,
        output_port,
        input: &target.case.input,
        expected_output: &target.case.expected_output,
        invalid_input: &target.case.invalid_input,
        cancel_input: target.case.cancel_input.as_ref(),
        expected_feedback,
      })
    })
    .collect::<Result<Vec<_>>>()?;
  validate_type_cases(paths, graph, candidate, cases)
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;
  use std::fs;

  fn release() -> Release {
    serde_json::from_value(json!({
      "contract":"isos.package@v1","schema_version":"0.2.3","id":"vendor/device",
      "kind":"component","version":"0.2.0","source_commit":"a".repeat(40),
      "assets":[{"os":"linux","arch":"x86_64","url":"https://github.com/vendor/device/releases/download/v0.2.0/bundle.tar.gz","size_bytes":1,"sha256":"b".repeat(64)}],
      "node_contributions":{"node_types":[{
        "id":"scale","core":"isos","layer":"ui","kind":"software","lifecycle":"internal",
        "implementation":{"kind":"external","interface":"isos.ui.external.v1","version":"1","lifecycle_adapter":"unix-socket-v1"},
        "endpoints":[
          {"name":"call_scale","role":"service","input":"sample","output":"scaled"},
          {"name":"hold_scale","role":"action","input":"sample","output":"scaled","feedback":"progress"}
        ]
      }]}
    })).unwrap()
  }

  #[test]
  fn requires_coverage_and_distinguishes_null_from_absence() {
    let release = release();
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join(ISOS_UI_ENDPOINTS_PROBE_PATH);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    assert!(
      read_probe(root.path(), &release)
        .err()
        .unwrap()
        .to_string()
        .contains("missing")
    );
    let service = json!({
      "node_type":"scale","endpoint":"call_scale","input":{"value":3},
      "expected_output":{"value":6},"invalid_input":{"value":"invalid"}
    });
    let mut action = json!({
      "node_type":"scale","endpoint":"hold_scale","input":{"value":3},
      "expected_output":{"value":6},"invalid_input":{"value":"invalid"},
      "cancel_input":null,"expected_feedback":{"value":1}
    });
    let write = |cases: Vec<Value>| {
      fs::write(
        &file,
        serde_json::to_vec(&json!({"schema_version":1,"cases":cases})).unwrap(),
      )
      .unwrap();
    };

    write(vec![service.clone()]);
    assert!(
      read_probe(root.path(), &release)
        .err()
        .unwrap()
        .to_string()
        .contains("missing scale/hold_scale")
    );

    write(vec![service.clone(), action.clone()]);
    let (probe, _) = read_probe(root.path(), &release).unwrap().unwrap();
    assert_eq!(probe.cases[1].cancel_input, Some(Value::Null));
    assert_eq!(probe.cases[0].cancel_input, None);

    action["expected_feedback"] = Value::Null;
    write(vec![service, action]);
    assert!(
      read_probe(root.path(), &release)
        .err()
        .unwrap()
        .to_string()
        .contains("non-null expected_feedback")
    );
  }

  #[test]
  fn every_selected_instance_requires_its_exact_endpoint_permission() {
    const ACTIVE: &str = "isos/ui/example/scale";
    const OTHER: &str = "isos/ui/example/other";
    let release = release();
    let probe: Probe = serde_json::from_value(json!({
      "schema_version":1,"cases":[{
        "node_type":"scale","endpoint":"call_scale","input":{"value":3},
        "expected_output":{"value":6},"invalid_input":{"value":"invalid"}
      }]
    }))
    .unwrap();
    let mut graph = json!({"nodes":{
      "eos/primary/hardware/mock/arm":{
        "node_type":"eos.hardware.mock.arm@v0.2","adapter":{"type":"mock-arm"}
      },
      (ACTIVE):{"node_type":"scale","package":{"id":release.id,"version":release.version},"debug_endpoints":["call_scale"]},
      (OTHER):{"node_type":"scale","package":{"id":release.id,"version":release.version},"debug_endpoints":["hold_scale"]}
    }});
    let error = targets(&graph, &release, &probe).err().unwrap();
    assert!(error.to_string().contains(&format!("{OTHER}/call_scale")));
    graph["nodes"][OTHER]["debug_endpoints"] = json!(["call_scale"]);
    let selected = targets(&graph, &release, &probe).unwrap();
    assert_eq!(selected.len(), 2);
    assert!(
      selected
        .iter()
        .all(|target| target.role == EndpointRole::Service)
    );
  }
}
