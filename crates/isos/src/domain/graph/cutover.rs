//! Stage an identical UUID-bound deployment before switching its saved graph binding.

mod profile;

use super::{generated, graph_apply, graph_contract, requirements};
use std::path::PathBuf;
use crate::{
  app::config::{self, Paths},
  domain::{
    packages::{
      self, PackagePin, VerifiedPackage,
      package_config::{CutoverConfig, cutover_config, require_matching_archives},
    },
    profiles,
  },
  runtime::{lock, process::validate_deployment_name},
};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::{Value, json};
use std::{fs, io::ErrorKind};

#[derive(Serialize)]
struct PackageChange {
  id: String,
  version: String,
  uuid: String,
  source_receipt: String,
  target_receipt: String,
  config_revision: Option<String>,
}

#[derive(Serialize)]
struct Plan {
  contract: &'static str,
  deployment: String,
  deployment_scope_sha256: String,
  source: String,
  source_revision: String,
  source_generation: String,
  target: String,
  target_revision: String,
  packages: Vec<PackageChange>,
}

impl Plan {
  fn approval(&self) -> Result<String> {
    Ok(graph_contract::revision(&serde_json::to_vec(self)?))
  }

  fn response(&self, state: &str, approval: &str) -> Result<Value> {
    let mut value = serde_json::to_value(self)?;
    value["state"] = json!(state);
    value["approval"] = json!(approval);
    Ok(value)
  }
}

struct StagedInputs {
  plan: Plan,
  packages: Vec<VerifiedPackage>,
  configs: Vec<CutoverConfig>,
}

fn graph_without_lineage(proposal: &graph_apply::Proposal) -> Result<Value> {
  let mut result: Value = serde_json::from_slice(&proposal.bytes)?;
  if let Some(requirements) = result
    .get_mut("requirements")
    .and_then(Value::as_object_mut)
  {
    requirements.remove("package_lineage");
  }
  Ok(result)
}

fn ensure_deployment_stopped(paths: &Paths, deployment: &str) -> Result<()> {
  match fs::symlink_metadata(paths.runtime.join(format!("{deployment}.owner-run.json"))) {
    Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
    Ok(_) => {
      anyhow::bail!("deployment has an active or interrupted owner run; complete Stop first")
    }
    Err(error) => Err(error.into()),
  }
}

fn inspect(
  paths: &Paths,
  deployment: &str,
  target_name: &str,
  target: &graph_apply::Proposal,
  selection: Option<&profiles::CutoverSelection>,
) -> Result<StagedInputs> {
  let source_name = paths.bound_graph_name(deployment);
  let source = graph_apply::pool_proposal(paths, &source_name, None)?;
  ensure!(
    requirements::uuid_store_bindings(&source.graph)?.is_none()
      && requirements::uuid_store_bindings(&target.graph)?.is_some()
      && graph_without_lineage(&source)? == graph_without_lineage(target)?,
    "cutover requires the applied named graph and a UUID-bound copy with identical graph content"
  );
  let previous =
    generated::selected_for_cutover(paths, deployment, &source.graph, &source.revision)?
      .context("apply the named graph before cutting over to UUID storage")?;
  let previous_generation = previous
    .file_name()
    .and_then(|name| name.to_str())
    .context("applied generation has no identity")?;
  let from = packages::resolve_verified_graph_packages(paths, &source.graph)?;
  let to = packages::resolve_verified_graph_packages(paths, &target.graph)?;
  ensure!(
    !from.is_empty() && from.len() == to.len(),
    "cutover requires matching nonempty package closures"
  );
  let mut changes = Vec::with_capacity(from.len());
  let mut configs = Vec::new();
  for (pin, before) in &from {
    let (_, after) = find_exact(&to, pin)?;
    require_matching_archives(before, after)?;
    let config = cutover_config(paths, deployment, before, after)?;
    changes.push(PackageChange {
      id: pin.id.clone(),
      version: pin.version.clone(),
      uuid: after
        .store_uuid()
        .context("UUID slot missing lineage")?
        .to_owned(),
      source_receipt: before.receipt_digest()?,
      target_receipt: after.receipt_digest()?,
      config_revision: config.as_ref().map(|config| config.revision.clone()),
    });
    configs.extend(config);
  }
  if selection.is_none() {
    profiles::check_cutover_pins(paths, &to, deployment, &source.revision)?;
  }
  let packages: Vec<_> = to.into_iter().map(|(_, package)| package).collect();
  if let Some(selection) = selection {
    selection.verify_packages(&packages)?;
  }
  Ok(StagedInputs {
    plan: Plan {
      contract: "isos.uuid-graph-cutover@v1",
      deployment: deployment.into(),
      deployment_scope_sha256: graph_contract::revision(
        fs::canonicalize(&paths.data)?
          .as_os_str()
          .as_encoded_bytes(),
      ),
      source: source_name,
      source_revision: source.revision,
      source_generation: previous_generation.to_owned(),
      target: target_name.into(),
      target_revision: target.revision.clone(),
      packages: changes,
    },
    packages,
    configs,
  })
}

fn find_exact<'a>(
  packages: &'a [(PackagePin, VerifiedPackage)],
  pin: &PackagePin,
) -> Result<&'a (PackagePin, VerifiedPackage)> {
  packages
    .iter()
    .find(|(next, _)| next.id == pin.id && next.version == pin.version)
    .with_context(|| format!("cutover removes {}@{}", pin.id, pin.version))
}

fn prepare_target(
  paths: &Paths,
  deployment: &str,
  target: &graph_apply::Proposal,
  staged: &StagedInputs,
) -> Result<PathBuf> {
  for config in &staged.configs {
    config.stage(paths)?;
  }
  let prepared =
    graph_apply::prepare_with_packages(paths, deployment, target, Some(&staged.packages))?;
  Ok(generated::publish_with_verified_packages(
    paths,
    deployment,
    &target.graph,
    &target.revision,
    &prepared.files,
    &staged.packages,
  )?)
}

pub(crate) fn switch(
  paths: &Paths,
  deployment: &str,
  target_name: &str,
  expected_revision: Option<&str>,
  approval: Option<&str>,
  also: &[String],
) -> Result<Value> {
  validate_deployment_name(deployment)?;
  validate_deployment_name(target_name)?;
  let _manager = lock::Lock::take_cutover(paths)?;
  let _store = profiles::StoreLock::take(paths)?;
  if let Some(profile) = profiles::metadata(paths)? {
    return profile::switch(
      paths,
      &profile,
      deployment,
      target_name,
      expected_revision,
      approval,
      also,
    );
  }
  profiles::ensure_no_cutover(paths)?;
  ensure!(
    also.is_empty(),
    "--also is available for named-profile cutovers"
  );

  let target = graph_apply::pool_proposal(paths, target_name, expected_revision)?;
  let expected_revision = target.revision.as_str();
  let binding = paths.graph_binding_path(deployment);
  if paths.bound_graph_name(deployment) == target_name {
    let record: Value = serde_json::from_slice(&fs::read(&binding)?)?;
    let applied = record["cutover_approval"]
      .as_str()
      .context("target is already bound")?;
    ensure!(
      record["revision"] == expected_revision,
      "active graph has a different revision"
    );
    ensure!(
      approval.is_none_or(|provided| provided == applied),
      "cutover approval does not match active binding"
    );
    generated::selected_for_cutover(paths, deployment, &target.graph, &target.revision)?
      .context("active cutover generation is unavailable")?;
    if approval.is_some() {
      graph_apply::sync_graph_parent(&binding)?;
    }
    return Ok(json!({
      "contract": "isos.uuid-graph-cutover@v1",
      "deployment": deployment,
      "target": target_name,
      "target_revision": target.revision,
      "state": "active",
      "approval": applied
    }));
  }

  ensure_deployment_stopped(paths, deployment)?;
  let staged = inspect(paths, deployment, target_name, &target, None)?;
  let digest = staged.plan.approval()?;
  let Some(approval) = approval else {
    return staged.plan.response("preview", &digest);
  };
  ensure!(
    approval == digest,
    "cutover approval does not match current inputs"
  );
  paths.preflight_graph_binding(deployment)?;
  fs::File::open(&paths.config)?.sync_all()?;
  prepare_target(paths, deployment, &target, &staged)?;
  let current = graph_apply::pool_proposal(paths, target_name, Some(expected_revision))?;
  let current = inspect(paths, deployment, target_name, &current, None)?;
  ensure!(
    current.plan.approval()? == digest && !current.configs.iter().any(CutoverConfig::needs_copy),
    "cutover inputs changed during preparation"
  );
  ensure_deployment_stopped(paths, deployment)?;
  config::atomic_write(
    &binding,
    &serde_json::to_vec(&json!({
      "pool_name": target_name,
      "revision": expected_revision,
      "cutover_approval": digest
    }))?,
  )?;
  graph_apply::sync_graph_parent(&binding)?;
  staged.plan.response("active", &digest)
}
