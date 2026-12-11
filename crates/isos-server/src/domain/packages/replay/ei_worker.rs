//! Typed qualification probes for verified EI Python worker packages.

use super::super::EI_WORKER_PROBE_PATH;
use super::software::{
  OwnerLane, Target, exchange_evidence, mixed, port_type, read_graph, read_probe, supports,
  targets, validate_types,
};
use super::{Paths, Release, ReplayRun, StopProof, verify};
use crate::{domain::graph::generated, runtime::owners::owner_services};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
  collections::BTreeSet,
  path::{Path, PathBuf},
  time::Duration,
};

const RESPONSE_LIMIT: usize = 1024 * 1024;

pub(in crate::domain::packages) fn ei_evidence(
  paths: &Paths,
  release: &Release,
  graphs: &[PathBuf],
) -> Result<Option<Value>> {
  if !supports(release, OwnerLane::Ei) {
    return Ok(None);
  }
  let package = verify(paths, &release.id, &release.version)?;
  let (probe, probe_sha256) =
    read_probe(&package.root, release, EI_WORKER_PROBE_PATH, OwnerLane::Ei)?;
  let mut covered = BTreeSet::new();
  let mut chain = Vec::with_capacity(graphs.len());
  for path in graphs {
    let graph = read_graph(path)?;
    let flat = super::qualification_graph(&graph)?;
    let items = targets(&flat, release, &probe, OwnerLane::Ei)?;
    if items.is_empty() {
      ensure!(
        mixed(release),
        "EI qualification graph does not select a worker"
      );
      // Keep the digest positions aligned with the attested graph order.
      chain.push(None);
      continue;
    }
    validate_types(paths, &graph, &package, &items)?;
    covered.extend(items.iter().map(|target| target.case.node_type.clone()));
    chain.push(Some(generated::ei_chain_digest(&graph)?));
  }
  ensure!(
    probe
      .cases
      .iter()
      .all(|case| covered.contains(case.node_type.as_str())),
    "EI qualification graphs must cover every declared worker"
  );
  Ok(Some(
    json!({"schema_version":1,"profile":"ei-python-worker-v1","probe_sha256":probe_sha256,"ei_chain_sha256":chain}),
  ))
}

struct Owner<'a> {
  socket: PathBuf,
  run_id: &'a str,
  revision: &'a str,
  session: &'a str,
}

impl Owner<'_> {
  fn request(&self, method: &str, route: &str, request: Option<Value>) -> Result<(u16, Value)> {
    let bytes = request
      .map(|body| serde_json::to_vec(&body))
      .transpose()?
      .unwrap_or_default();
    let reply = island_foundation::http::request(
      &self.socket,
      method,
      route,
      &bytes,
      RESPONSE_LIMIT,
      Duration::from_secs(6),
    )?;
    Ok((reply.status, serde_json::from_slice(&reply.body)?))
  }

  fn input(&self, target: &Target<'_>, revision: &str, payload: &Value) -> Result<(u16, Value)> {
    self.request(
      "POST",
      "/v1/node-input",
      Some(json!({
        "schema_version":1,"core":"ei","op":"node-input","run_id":self.run_id,
        "revision":revision,"core_session_id":self.session,"node":target.path,
        "data":{"port":target.case.input_port,"payload":payload}
      })),
    )
  }

  fn status(&self) -> Result<(u16, Value)> {
    self.request(
      "POST",
      "/v1/status",
      Some(json!({
        "schema_version":1,"core":"ei","op":"status","run_id":self.run_id,
        "revision":self.revision,"session_id":self.session
      })),
    )
  }
}

fn assert_output(owner: &Owner<'_>, target: &Target<'_>, response: &(u16, Value)) -> Result<()> {
  let (code, reply) = response;
  let matches = reply["outputs"].as_array().is_some_and(|outputs| {
    let mut selected = outputs
      .iter()
      .filter(|output| output["port"] == target.case.output_port);
    selected
      .next()
      .is_some_and(|output| output.get("payload") == Some(&target.case.expected_output))
      && selected.next().is_none()
      && outputs.iter().all(|output| {
        output.get("payload").is_some()
          && output["port"]
            .as_str()
            .is_some_and(|port| port_type(target.node, "outputs", port).is_some())
      })
  });
  ensure!(
    *code == 200
      && reply["ok"] == true
      && reply["schema_version"] == 1
      && reply["core"] == "ei"
      && reply["run_id"] == owner.run_id
      && reply["revision"] == owner.revision
      && reply["core_session_id"] == owner.session
      && matches,
    "EI worker returned unexpected output for {}",
    target.path
  );
  Ok(())
}

fn assert_processes(
  owner: &Owner<'_>,
  root: &Path,
  targets: &[Target<'_>],
  stopped: bool,
) -> Result<()> {
  let response = owner.request("GET", "/v1/processes", None)?;
  let name = if stopped {
    "stopped-processes.json"
  } else {
    "running-processes.json"
  };
  exchange_evidence(root, name, &response)?;
  ensure!(
    response.0 == 200 && response.1["core"] == "ei",
    "EI process inventory unavailable"
  );
  let processes = response.1["processes"]
    .as_array()
    .context("EI processes missing")?;
  for target in targets {
    ensure!(
      processes.iter().any(|worker| worker["id"] == target.path
        && worker["kind"] == "process"
        && if stopped {
          worker["state"] == "stopped" && worker["pid"].is_null()
        } else {
          worker["state"] == "ready" && worker["pid"].as_u64().is_some_and(|pid| pid > 0)
        }),
      "EI worker inventory did not confirm the expected lifecycle for {}",
      target.path
    );
  }
  Ok(())
}

pub(super) fn exercise<'a>(run: &'a ReplayRun<'_>, root: &'a Path) -> Result<StopProof<'a>> {
  let release = &run.verified.release;
  let (probe, _) = read_probe(
    &run.verified.root,
    release,
    EI_WORKER_PROBE_PATH,
    OwnerLane::Ei,
  )?;
  let items = targets(run.flat, release, &probe, OwnerLane::Ei)?;
  ensure!(
    !items.is_empty(),
    "EI qualification graph does not select a worker"
  );
  validate_types(run.paths, run.graph, &run.verified, &items)?;
  let revision = run.revision.as_str();
  let run_id = run.run_id.as_str();
  let owner = Owner {
    socket: owner_services::socket(run.paths, "ei"),
    run_id,
    revision,
    session: run.selected["core_sessions"]["ei"]
      .as_str()
      .context("manager replay receipt has no EI core session")?,
  };
  let status = owner.status()?;
  exchange_evidence(root, "status.json", &status)?;
  ensure!(
    status.0 == 200
      && status.1["ok"] == true
      && status.1["state"] == "running"
      && status.1["run_id"] == run_id
      && status.1["revision"] == revision
      && status.1["session_id"] == owner.session,
    "EI qualification owner is not ready for the selected run"
  );
  assert_processes(&owner, root, &items, false)?;
  let stale = if revision == "0".repeat(64) {
    "1".repeat(64)
  } else {
    "0".repeat(64)
  };
  for (index, target) in items.iter().enumerate() {
    let valid = owner.input(target, revision, &target.case.input)?;
    exchange_evidence(root, &format!("probe-{index}-output.json"), &valid)?;
    assert_output(&owner, target, &valid)?;
    let invalid = owner.input(target, revision, &target.case.invalid_input)?;
    exchange_evidence(root, &format!("probe-{index}-invalid.json"), &invalid)?;
    ensure!(
      invalid.0 == 503
        && invalid.1["error"] == "node_input_failed"
        && invalid.1["outputs"].is_null(),
      "EI owner did not reject the invalid input for {}",
      target.path
    );
    let expired = owner.input(target, &stale, &target.case.input)?;
    exchange_evidence(root, &format!("probe-{index}-stale.json"), &expired)?;
    ensure!(
      expired.0 == 409 && expired.1["error"] == "run_identity_mismatch",
      "EI owner did not fence the stale revision"
    );
    let recovered = owner.input(target, revision, &target.case.input)?;
    exchange_evidence(root, &format!("probe-{index}-recovered.json"), &recovered)?;
    assert_output(&owner, target, &recovered)?;
  }
  Ok(Box::new(move |stop| {
    ensure!(
      stop["stopped"]
        .as_array()
        .is_some_and(|owners| owners.iter().any(|core| core == "ei")),
      "IsOS manager did not confirm EI qualification Stop"
    );
    let items = targets(run.flat, release, &probe, OwnerLane::Ei)?;
    assert_processes(&owner, root, &items, true)?;
    for (index, target) in items.iter().enumerate() {
      let expired = owner.input(target, revision, &target.case.input)?;
      exchange_evidence(root, &format!("probe-{index}-after-stop.json"), &expired)?;
      ensure!(
        expired.0 == 409
          && matches!(
            expired.1["error"].as_str(),
            Some("core_session_mismatch" | "run_identity_mismatch")
          ),
        "EI owner did not fence input after confirmed Stop"
      );
    }
    Ok(())
  }))
}

#[cfg(test)]
mod tests {
  use super::*;
  use super::super::software::Case;

  #[test]
  fn output_proof_requires_one_matching_value_and_declared_extra_ports() {
    let owner = Owner {
      socket: PathBuf::from("unused"),
      run_id: "qualification-run",
      revision: "selected-revision",
      session: "selected-session",
    };
    let node = json!({"outputs":[{"name":"result","data_type":"sample"},{"name":"diagnostic","data_type":"sample"}]});
    let case = Case {
      node_type: "sample".into(),
      input_port: "input".into(),
      input: json!({}),
      output_port: "result".into(),
      expected_output: json!({"ok":true}),
      invalid_input: Value::Null,
    };
    let target = Target {
      path: "ei/cognition/pkg_test/example",
      case: &case,
      node: &node,
    };
    let reply = |outputs: Value| {
      (
        200,
        json!({
          "schema_version":1,"core":"ei","ok":true,"run_id":owner.run_id,
          "revision":owner.revision,"core_session_id":owner.session,"outputs":outputs
        }),
      )
    };
    let expected = json!({"port":"result","payload":{"ok":true}});
    assert!(
      assert_output(
        &owner,
        &target,
        &reply(json!([
          {"port":"diagnostic","payload":{}}, expected.clone()
        ]))
      )
      .is_ok()
    );
    assert!(
      assert_output(
        &owner,
        &target,
        &reply(json!([expected.clone(), expected.clone()]))
      )
      .is_err()
    );
    assert!(
      assert_output(
        &owner,
        &target,
        &reply(json!([expected, {"port":"undeclared","payload":{}}]))
      )
      .is_err()
    );
  }
}
