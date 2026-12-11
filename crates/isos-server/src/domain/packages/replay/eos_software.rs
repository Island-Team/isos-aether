//! Checked native software replay through the selected EOS owner.

use super::eos_pool_route::{self, contract as routed};
use super::software::{
  OwnerLane, Probe, Target, eos_direct_targets, exchange_evidence, mixed, read_graph,
  read_optional_eos_probe, supports, validate_types,
};
use super::{Paths, Release, ReplayRun, StopProof, core_bins, digest, service_owner, verify};
use crate::runtime::owners::owner_services;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
  collections::BTreeSet,
  fs,
  path::{Path, PathBuf},
  thread,
  time::{Duration, Instant},
};

fn instance(graph: &Value) -> Result<String> {
  let (owner, _) = service_owner(graph)?;
  Ok(
    owner
      .strip_prefix("eos-")
      .context("missing EOS software instance")?
      .to_owned(),
  )
}

pub(in crate::domain::packages) fn eos_software_evidence(
  paths: &Paths,
  release: &Release,
  graphs: &[PathBuf],
) -> Result<Option<Value>> {
  if !supports(release, OwnerLane::EosSoftware) {
    return Ok(None);
  }
  let candidate = verify(paths, &release.id, &release.version)?;
  let probes = Probes::read(&candidate)?;
  let mut direct_types = BTreeSet::new();
  let mut routed_cases = BTreeSet::new();
  for path in graphs {
    let graph = read_graph(path)?;
    let flat = super::qualification_graph(&graph)?;
    let selected = probes.select(paths, &graph, &flat, &candidate)?;
    ensure!(
      mixed(release) || !selected.is_empty(),
      "EOS qualification graph does not select a software node"
    );
    direct_types.extend(
      selected
        .direct
        .iter()
        .map(|entry| entry.case.node_type.clone()),
    );
    routed_cases.extend(
      selected
        .routed
        .iter()
        .map(|entry| (entry.case.node_type.clone(), entry.case.input_port.clone())),
    );
  }
  ensure!(
    probes.direct.as_ref().is_none_or(|(probe, _)| {
      probe
        .cases
        .iter()
        .all(|case| direct_types.contains(&case.node_type))
    }),
    "EOS qualification graphs must cover every declared direct software probe"
  );
  ensure!(
    probes.routed.as_ref().is_none_or(|(probe, _)| {
      probe
        .cases
        .iter()
        .all(|case| routed_cases.contains(&(case.node_type.clone(), case.input_port.clone())))
    }),
    "EOS qualification graphs must cover every declared routed software probe"
  );
  let owner_sha256 = digest(&fs::read(core_bins::resolve("aether-profile")?)?);
  let runtime_sha256 = digest(&fs::read(core_bins::resolve("aether-runtime")?)?);
  let mut evidence = json!({
    "schema_version":1,"profile":"eos-native-software-v1",
    "eos_profile_sha256":owner_sha256,"eos_runtime_sha256":runtime_sha256,
  });
  if let Some((_, digest)) = probes.direct {
    evidence["probe_sha256"] = json!(digest);
  }
  if let Some((_, digest)) = probes.routed {
    evidence["routed_probe_sha256"] = json!(digest);
  }
  Ok(Some(evidence))
}

struct Probes {
  direct: Option<(Probe, String)>,
  routed: Option<(routed::Probe, String)>,
}

struct Cases<'a> {
  direct: Vec<Target<'a>>,
  routed: Vec<routed::Target<'a>>,
}

impl Cases<'_> {
  fn is_empty(&self) -> bool {
    self.direct.is_empty() && self.routed.is_empty()
  }
}

impl Probes {
  fn read(candidate: &super::super::VerifiedPackage) -> Result<Self> {
    let routed = routed::read_probe(&candidate.root, &candidate.release)?;
    let direct = read_optional_eos_probe(&candidate.root, &candidate.release, routed.is_some())?;
    let direct_types = direct
      .iter()
      .flat_map(|(probe, _)| &probe.cases)
      .map(|case| case.node_type.as_str());
    let routed_types = routed
      .iter()
      .flat_map(|(probe, _)| &probe.cases)
      .map(|case| case.node_type.as_str());
    let covered = direct_types.chain(routed_types).collect::<BTreeSet<_>>();
    ensure!(
      super::software::declarations(&candidate.release)?
        .node_types
        .iter()
        .filter(|node| node["core"] == "eos" && node["layer"] == "software")
        .all(|node| node["id"].as_str().is_some_and(|id| covered.contains(id))),
      "EOS qualification probes must cover every declared software type"
    );
    Ok(Self { direct, routed })
  }

  fn select<'a>(
    &'a self,
    paths: &Paths,
    graph: &Value,
    flat: &'a Value,
    candidate: &'a super::super::VerifiedPackage,
  ) -> Result<Cases<'a>> {
    let direct = eos_direct_targets(
      flat,
      &candidate.release,
      self.direct.as_ref().map(|(probe, _)| probe),
    )?;
    let routed = routed::targets(
      flat,
      &candidate.release,
      self.routed.as_ref().map(|(probe, _)| probe),
    )?;
    if !direct.is_empty() {
      validate_types(paths, graph, candidate, &direct)?;
    }
    if !routed.is_empty() {
      routed::validate_types(paths, graph, candidate, &routed)?;
    }
    Ok(Cases { direct, routed })
  }
}

pub(super) struct Owner<'a> {
  socket: PathBuf,
  pub(super) instance: String,
  pub(super) run_id: &'a str,
  pub(super) revision: &'a str,
  pub(super) session: &'a str,
}

impl Owner<'_> {
  pub(super) fn local_path(&self, path: &str) -> Result<String> {
    let local = path
      .strip_prefix(&format!("eos/{}/", self.instance))
      .context("EOS replay target belongs to another instance")?;
    Ok(format!("eos/{local}"))
  }

  fn request(&self, method: &str, route: &str, body: &[u8]) -> Result<(u16, Value)> {
    self.request_bounded(method, route, body, Duration::from_secs(6))
  }

  pub(super) fn request_bounded(
    &self,
    method: &str,
    route: &str,
    body: &[u8],
    timeout: Duration,
  ) -> Result<(u16, Value)> {
    let reply =
      island_foundation::http::request(&self.socket, method, route, body, 1024 * 1024, timeout)?;
    Ok((reply.status, serde_json::from_slice(&reply.body)?))
  }

  fn debug(
    &self,
    op: &str,
    target: &Target<'_>,
    revision: &str,
    after_sequence: u64,
  ) -> Result<(u16, Value)> {
    let (port, payload) = if op == "debug-pub" {
      (&target.case.input_port, &target.case.input)
    } else {
      (&target.case.output_port, &Value::Null)
    };
    self.data(
      op,
      revision,
      &self.local_path(target.path)?,
      port,
      payload,
      after_sequence,
    )
  }

  fn invalid(&self, target: &Target<'_>) -> Result<(u16, Value)> {
    self.data(
      "debug-pub",
      self.revision,
      &self.local_path(target.path)?,
      &target.case.input_port,
      &target.case.invalid_input,
      0,
    )
  }

  fn data(
    &self,
    op: &str,
    revision: &str,
    node: &str,
    port: &str,
    payload: &Value,
    after_sequence: u64,
  ) -> Result<(u16, Value)> {
    let request = json!({
      "schema_version":1,"core":"eos","op":op,"run_id":self.run_id,
      "revision":revision,"core_session_id":self.session,"node":node,
      "port":port,"payload":payload,"after_sequence":after_sequence,
    });
    self.request("POST", &format!("/v1/{op}"), &serde_json::to_vec(&request)?)
  }

  pub(super) fn assert_live(&self, reply: &(u16, Value)) -> Result<()> {
    ensure!(
      reply.0 == 200
        && reply.1["ok"] == true
        && reply.1["core"] == "eos"
        && reply.1["run_id"] == self.run_id
        && reply.1["revision"] == self.revision
        && reply.1["core_session_id"] == self.session,
      "EOS software replay reply does not match the active owner session"
    );
    Ok(())
  }

  fn health(&self) -> Result<(u16, Value)> {
    self.request("GET", "/v1/health", b"")
  }
}

fn probe_case(owner: &Owner<'_>, target: &Target<'_>, root: &Path, index: usize) -> Result<()> {
  let read = |after| owner.debug("debug-read", target, owner.revision, after);
  let before = read(0)?;
  owner.assert_live(&before)?;
  let sequence = before.1["sample"]["sequence"].as_u64().unwrap_or(0);

  let sent = owner.debug("debug-pub", target, owner.revision, 0)?;
  exchange_evidence(root, &format!("probe-{index}-input.json"), &sent)?;
  owner.assert_live(&sent)?;
  let node = owner.local_path(target.path)?;
  let mut emitted = sent.1["outputs"]
    .as_array()
    .into_iter()
    .flatten()
    .filter(|output| output["node"] == node && output["output"]["port"] == target.case.output_port);
  ensure!(
    emitted
      .next()
      .and_then(|output| output["output"].get("payload"))
      == Some(&target.case.expected_output)
      && emitted.next().is_none(),
    "EOS software input did not emit the expected output for {}",
    target.path
  );

  let deadline = Instant::now() + Duration::from_secs(3);
  let output = loop {
    let reply = read(sequence)?;
    owner.assert_live(&reply)?;
    if !reply.1["sample"].is_null() {
      break reply;
    }
    ensure!(
      Instant::now() < deadline,
      "EOS software probe did not produce output for {}",
      target.path
    );
    thread::sleep(Duration::from_millis(10));
  };
  exchange_evidence(root, &format!("probe-{index}-output.json"), &output)?;
  let sample = &output.1["sample"];
  ensure!(
    sample["output"]["port"] == target.case.output_port
      && sample["output"].get("payload") == Some(&target.case.expected_output),
    "EOS software returned unexpected output for {}",
    target.path
  );
  let sequence = sample["sequence"]
    .as_u64()
    .filter(|value| *value > sequence)
    .context("EOS software output sequence did not advance")?;

  let invalid = owner.invalid(target)?;
  exchange_evidence(root, &format!("probe-{index}-invalid.json"), &invalid)?;
  ensure!(
    invalid.0 == 422 && invalid.1["error"] == "invalid_debug_payload",
    "EOS owner did not reject invalid software probe input"
  );

  let stale_revision = if owner.revision == "0".repeat(64) {
    "1".repeat(64)
  } else {
    "0".repeat(64)
  };
  let stale = owner.debug("debug-pub", target, &stale_revision, 0)?;
  exchange_evidence(root, &format!("probe-{index}-stale.json"), &stale)?;
  ensure!(
    stale.0 == 422 && stale.1["error"] == "stale_or_missing_run",
    "EOS owner did not fence the stale software probe"
  );
  let after = read(sequence)?;
  owner.assert_live(&after)?;
  exchange_evidence(root, &format!("probe-{index}-after-rejection.json"), &after)?;
  ensure!(
    after.1["sample"].is_null(),
    "EOS software emitted output after a rejected probe"
  );
  Ok(())
}

pub(super) fn exercise<'a>(run: &'a ReplayRun<'_>, root: &'a Path) -> Result<StopProof<'a>> {
  let probes = Probes::read(&run.verified)?;
  let selected = probes.select(run.paths, run.graph, run.flat, &run.verified)?;
  ensure!(
    !selected.is_empty(),
    "EOS qualification graph does not select a software node"
  );
  let instance = instance(run.graph)?;
  let owner_key = format!("eos-{instance}");
  let revision = run.revision.as_str();
  let run_id = run.run_id.as_str();
  let owner = Owner {
    socket: owner_services::socket(run.paths, &owner_key),
    instance,
    run_id,
    revision,
    session: run.selected["core_sessions"][&owner_key]
      .as_str()
      .context("missing selected EOS software session")?,
  };
  let status = owner.health()?;
  exchange_evidence(root, "status.json", &status)?;
  ensure!(
    status.0 == 200
      && status.1["core"] == "eos"
      && status.1["state"] == "ready"
      && status.1["data_admission_open"] == true
      && status.1["run_id"] == run_id
      && status.1["revision"] == revision
      && status.1["session_id"] == owner.session,
    "EOS software owner is not ready for the selected run"
  );
  for (index, target) in selected.direct.iter().enumerate() {
    probe_case(&owner, target, root, index)?;
  }
  for (index, target) in selected.routed.iter().enumerate() {
    eos_pool_route::replay(&owner, target, root, index)?;
  }
  Ok(Box::new(move |stop| {
    ensure!(
      stop["stopped"]
        .as_array()
        .is_some_and(|owners| owners.contains(&json!(owner_key))),
      "IsOS manager did not confirm EOS software Stop"
    );
    let selected = probes.select(run.paths, run.graph, run.flat, &run.verified)?;
    let status = owner.health()?;
    exchange_evidence(root, "stopped-status.json", &status)?;
    ensure!(
      status.0 == 200
        && status.1["core"] == "eos"
        && status.1["state"] == "idle"
        && status.1["run_id"].is_null()
        && status.1["session_id"].is_null()
        && status.1["data_admission_open"] == false
        && status.1["processes"].as_array().is_some_and(|processes| {
          processes.iter().any(|process| {
            process["id"] == "eos-runtime"
              && process["state"] == "stopped"
              && process["pid"].is_null()
          })
        }),
      "EOS software owner did not retire the worker after confirmed Stop"
    );
    for (index, target) in selected.direct.iter().enumerate() {
      let fenced = owner.debug("debug-pub", target, revision, 0)?;
      exchange_evidence(root, &format!("probe-{index}-after-stop.json"), &fenced)?;
      ensure!(
        fenced.0 == 409 && fenced.1["error"] == "core_session_mismatch",
        "EOS owner did not fence software probe after confirmed Stop"
      );
    }
    for (index, target) in selected.routed.iter().enumerate() {
      eos_pool_route::confirm_stopped(&owner, target, root, index)?;
    }
    Ok(())
  }))
}
