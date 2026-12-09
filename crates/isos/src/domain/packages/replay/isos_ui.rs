//! Checked Rust UI worker replay through IsOS's typed Workbench boundary.

use super::isos_endpoints;
use super::software::{
  OwnerLane, Probe, Target, exchange_evidence, read_graph, read_optional_isos_probe, supports,
  targets, validate_types, write_evidence,
};
use super::{Paths, Release, ReplayRun, StopProof, verify};
use crate::{
  app::server::replay_external_node,
  runtime::manager::{isos_external, owner_deployment},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
  collections::{BTreeMap, BTreeSet},
  path::{Path, PathBuf},
};

pub(in crate::domain::packages) fn isos_ui_evidence(
  paths: &Paths,
  release: &Release,
  graphs: &[PathBuf],
) -> Result<Option<Value>> {
  if !supports(release, OwnerLane::IsosUi) {
    return Ok(None);
  }
  let candidate = verify(paths, &release.id, &release.version)?;
  let probes = Probes::read(&candidate)?;
  let mut covered_ports = BTreeSet::new();
  let mut covered_endpoints = BTreeSet::new();
  for path in graphs {
    let graph = read_graph(path)?;
    let flat = super::qualification_graph(&graph)?;
    let selected = probes.select(paths, &graph, &flat, &candidate)?;
    covered_ports.extend(
      selected
        .ports
        .iter()
        .map(|entry| entry.case.node_type.clone()),
    );
    covered_endpoints.extend(
      selected
        .endpoints
        .iter()
        .map(|entry| (entry.case.node_type.clone(), entry.case.endpoint.clone())),
    );
  }
  ensure!(
    probes.ports.as_ref().is_none_or(|(probe, _)| {
      probe
        .cases
        .iter()
        .all(|case| covered_ports.contains(case.node_type.as_str()))
    }),
    "IsOS qualification graphs must cover every declared UI worker"
  );
  ensure!(
    probes.endpoints.as_ref().is_none_or(|(probe, _)| {
      probe
        .cases
        .iter()
        .all(|case| covered_endpoints.contains(&(case.node_type.clone(), case.endpoint.clone())))
    }),
    "IsOS qualification graphs must cover every declared UI endpoint"
  );
  let mut evidence = json!({"schema_version":1,"profile":"isos-ui-external-v1"});
  if let Some((_, digest)) = probes.ports {
    evidence["probe_sha256"] = json!(digest);
  }
  if let Some((_, digest)) = probes.endpoints {
    evidence["endpoint_probe_sha256"] = json!(digest);
  }
  Ok(Some(evidence))
}

struct Probes {
  ports: Option<(Probe, String)>,
  endpoints: Option<(isos_endpoints::Probe, String)>,
}

struct Cases<'a> {
  ports: Vec<Target<'a>>,
  endpoints: Vec<isos_endpoints::Target<'a>>,
}

impl Probes {
  fn read(candidate: &super::super::VerifiedPackage) -> Result<Self> {
    Ok(Self {
      ports: read_optional_isos_probe(&candidate.root, &candidate.release)?,
      endpoints: isos_endpoints::read_probe(&candidate.root, &candidate.release)?,
    })
  }

  fn select<'a>(
    &'a self,
    paths: &Paths,
    graph: &Value,
    flat: &'a Value,
    candidate: &'a super::super::VerifiedPackage,
  ) -> Result<Cases<'a>> {
    let ports = match &self.ports {
      Some((probe, _)) => targets(flat, &candidate.release, probe, OwnerLane::IsosUi)?,
      None => Vec::new(),
    };
    let endpoints = match &self.endpoints {
      Some((probe, _)) => isos_endpoints::targets(flat, &candidate.release, probe)?,
      None => Vec::new(),
    };
    if !ports.is_empty() {
      validate_types(paths, graph, candidate, &ports)?;
    }
    if !endpoints.is_empty() {
      isos_endpoints::validate_types(paths, graph, candidate, &endpoints)?;
    }
    Ok(Cases { ports, endpoints })
  }
}

struct Owner<'a> {
  paths: &'a Paths,
  name: &'a str,
  run_id: &'a str,
  revision: &'a str,
}

impl Owner<'_> {
  fn input(
    &self,
    target: &Target<'_>,
    run_id: &str,
    revision: &str,
    payload: &Value,
  ) -> Result<(u16, Value)> {
    let request = json!({
      "schema_version":1,"node_path":target.path,"op":"input","port":target.case.input_port,
      "run_id":run_id,"active_revision":revision,"payload":payload,
    });
    Ok(replay_external_node(
      self.paths,
      self.name,
      &serde_json::to_vec(&request)?,
    ))
  }

  fn read(&self, target: &Target<'_>) -> Result<(u16, Value)> {
    let request = json!({
      "schema_version":1,"node_path":target.path,"op":"read","port":target.case.output_port,
      "run_id":self.run_id,"active_revision":self.revision,"payload":null,
    });
    Ok(replay_external_node(
      self.paths,
      self.name,
      &serde_json::to_vec(&request)?,
    ))
  }

  fn confirm_reply(&self, target: &Target<'_>, port: &str, reply: &(u16, Value)) -> Result<()> {
    let data = &reply.1["data"];
    ensure!(
      reply.0 == 200
        && reply.1["ok"] == true
        && data["run_id"] == self.run_id
        && data["active_revision"] == self.revision
        && data["node_path"] == target.path
        && data["port"] == port,
      "IsOS Workbench did not accept the probe for {}: status {}, {}",
      target.path,
      reply.0,
      reply.1["error"]["code"],
    );
    Ok(())
  }

  fn confirm_baseline(&self, target: &Target<'_>, reply: &(u16, Value)) -> Result<()> {
    if reply.0 == 200 {
      self.confirm_reply(target, &target.case.output_port, reply)?;
      ensure!(
        reply.1["data"].get("payload") != Some(&target.case.expected_output),
        "IsOS UI worker already returned the expected output before input for {}",
        target.path
      );
    } else {
      ensure!(
        reply.0 == 422
          && reply.1["ok"] == false
          && reply.1["error"]["code"] == "admission_rejected"
          && reply.1["error"]["message"] == "external worker rejected operation",
        "IsOS Workbench could not inspect the initial output for {}",
        target.path
      );
    }
    Ok(())
  }

  fn confirm_output(&self, target: &Target<'_>, reply: &(u16, Value)) -> Result<()> {
    self.confirm_reply(target, &target.case.output_port, reply)?;
    ensure!(
      reply.1["data"].get("payload") == Some(&target.case.expected_output),
      "IsOS UI worker returned unexpected output for {}",
      target.path
    );
    Ok(())
  }
}

fn fenced(reply: &(u16, Value)) -> bool {
  reply.0 == 409 && reply.1["ok"] == false && reply.1["error"]["code"] == "revision_conflict"
}

fn probe_case(owner: &Owner<'_>, target: &Target<'_>, root: &Path, index: usize) -> Result<()> {
  let valid = owner.input(target, owner.run_id, owner.revision, &target.case.input)?;
  exchange_evidence(root, &format!("probe-{index}-input.json"), &valid)?;
  owner.confirm_reply(target, &target.case.input_port, &valid)?;

  let output = owner.read(target)?;
  exchange_evidence(root, &format!("probe-{index}-output.json"), &output)?;
  owner.confirm_output(target, &output)?;

  let invalid = owner.input(
    target,
    owner.run_id,
    owner.revision,
    &target.case.invalid_input,
  )?;
  exchange_evidence(root, &format!("probe-{index}-invalid.json"), &invalid)?;
  ensure!(
    invalid.1["ok"] == false
      && matches!(
        (invalid.0, invalid.1["error"]["code"].as_str()),
        (422, Some("admission_rejected")) | (413, Some("request_failed"))
      ),
    "IsOS Workbench did not reject the invalid input for {}",
    target.path
  );

  let stale_revision = if owner.revision == "0".repeat(64) {
    "1".repeat(64)
  } else {
    "0".repeat(64)
  };
  let stale = owner.input(target, owner.run_id, &stale_revision, &target.case.input)?;
  exchange_evidence(root, &format!("probe-{index}-stale.json"), &stale)?;
  ensure!(
    fenced(&stale),
    "IsOS Workbench did not fence the stale revision"
  );

  let stale_run = format!("stale-{}", owner.run_id);
  let stale = owner.input(target, &stale_run, owner.revision, &target.case.input)?;
  exchange_evidence(root, &format!("probe-{index}-stale-run.json"), &stale)?;
  ensure!(fenced(&stale), "IsOS Workbench did not fence the stale run");

  let retained = owner.read(target)?;
  exchange_evidence(
    root,
    &format!("probe-{index}-after-rejection.json"),
    &retained,
  )?;
  owner.confirm_output(target, &retained)
}

pub(super) fn exercise<'a>(run: &'a ReplayRun<'_>, root: &'a Path) -> Result<StopProof<'a>> {
  let paths = run.paths;
  let name = run.name.as_str();
  let revision = run.revision.as_str();
  let run_id = run.run_id.as_str();
  let probes = Probes::read(&run.verified)?;
  let cases = probes.select(paths, run.graph, run.flat, &run.verified)?;
  ensure!(
    !cases.ports.is_empty() || !cases.endpoints.is_empty(),
    "IsOS qualification graph does not select a UI worker"
  );
  let owner = Owner {
    paths,
    name,
    run_id,
    revision,
  };
  let endpoint_owner = isos_endpoints::Owner {
    paths,
    name,
    run_id,
    revision,
  };
  let mut children = BTreeMap::new();
  let status = owner_deployment::status(paths, name)?;
  write_evidence(root, "status.json", &status)?;
  ensure!(
    status["state"] == "running"
      && status["run_id_state"] == "known"
      && status["run_id"] == run_id
      && status["active_revision"] == revision,
    "IsOS manager is not ready for the selected qualification run"
  );
  let processes = status["processes"]
    .as_array()
    .context("IsOS status has no processes")?;
  let workers = cases
    .ports
    .iter()
    .map(|target| (target.path, target.case.node_type.as_str()))
    .chain(
      cases
        .endpoints
        .iter()
        .map(|target| (target.path, target.case.node_type.as_str())),
    );
  for (path, node_type) in workers {
    if let std::collections::btree_map::Entry::Vacant(entry) = children.entry(path.to_owned()) {
      let child = isos_external::worker_exit_witness(paths, name, run_id, revision, path)?;
      ensure!(
        processes.iter().any(|process| process["core"] == "isos"
          && process["node_path"] == path
          && process["node_type"] == node_type
          && process["pid"] == child.pid()
          && process["state"] == "running"
          && process["ready"] == true),
        "IsOS manager did not confirm a live UI worker for {path}"
      );
      entry.insert(child);
    }
  }
  let mut observed_ports = BTreeSet::new();
  for (index, target) in cases.ports.iter().enumerate() {
    if observed_ports.insert((target.path, target.case.output_port.as_str())) {
      let baseline = owner.read(target)?;
      exchange_evidence(root, &format!("probe-{index}-before-input.json"), &baseline)?;
      owner.confirm_baseline(target, &baseline)?;
    }
    probe_case(&owner, target, root, index)?;
  }

  isos_endpoints::replay(&endpoint_owner, &cases.endpoints, root)?;
  Ok(Box::new(move |stop| {
    let cases = probes.select(paths, run.graph, run.flat, &run.verified)?;
    let exits = children
      .into_values()
      .map(isos_external::WorkerExitWitness::confirm_exit)
      .collect::<Result<Vec<_>>>()?;
    write_evidence(root, "child-exit.json", &json!({"children":exits}))?;
    let status = owner_deployment::status(paths, name)?;
    write_evidence(root, "stopped-status.json", &status)?;
    ensure!(
      status["state"] == "stopped"
        && status["run_id"].is_null()
        && status["active_revision"].is_null()
        && status["terminal"] == stop["terminal"]
        && status["processes"].as_array().is_some_and(Vec::is_empty),
      "IsOS manager retained an active run after confirmed UI worker Stop"
    );
    for (index, target) in cases.ports.iter().enumerate() {
      let rejected = owner.input(target, run_id, revision, &target.case.input)?;
      exchange_evidence(root, &format!("probe-{index}-after-stop.json"), &rejected)?;
      ensure!(
        fenced(&rejected),
        "IsOS Workbench did not fence input after confirmed Stop"
      );
    }
    isos_endpoints::confirm_stopped(&endpoint_owner, &cases.endpoints, root)
  }))
}
