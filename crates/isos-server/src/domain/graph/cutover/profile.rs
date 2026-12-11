//! Prepare all affected deployments before changing the profile's shared selection.

use super::{StagedInputs, generated, graph_apply, graph_contract, inspect, prepare_target};
use crate::{
  app::config::Paths,
  domain::{
    packages,
    profiles::{
      self, CutoverSelection, Profile,
      cutover_journal::{self, Binding, Journal},
    },
  },
  runtime::process::validate_deployment_name,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
  collections::{BTreeMap, BTreeSet},
  fs,
  io::ErrorKind,
};

const CONTRACT: &str = "isos.uuid-profile-cutover@v1";

struct Deployment {
  name: String,
  binding_before: Option<String>,
  target: graph_apply::Proposal,
  staged: StagedInputs,
}

fn target_map(deployment: &str, pool: &str, also: &[String]) -> Result<BTreeMap<String, String>> {
  let mut targets = BTreeMap::from([(deployment.into(), pool.into())]);
  for mapping in also {
    let (name, pool) = mapping
      .split_once('=')
      .context("--also requires DEPLOYMENT=GRAPH")?;
    validate_deployment_name(name)?;
    validate_deployment_name(pool)?;
    ensure!(
      targets.insert(name.into(), pool.into()).is_none(),
      "duplicate cutover deployment {name}"
    );
  }
  Ok(targets)
}

fn affected_deployments(paths: &Paths) -> Result<BTreeSet<String>> {
  let mut affected = BTreeSet::new();
  let dirs = match fs::read_dir(paths.data.join("state/generated")) {
    Ok(dirs) => dirs,
    Err(error) if error.kind() == ErrorKind::NotFound => return Ok(affected),
    Err(error) => return Err(error.into()),
  };
  for entry in dirs {
    let entry = entry?;
    match fs::symlink_metadata(entry.path().join("selection.json")) {
      Ok(_) => {}
      Err(error) if error.kind() == ErrorKind::NotFound => continue,
      Err(error) => return Err(error.into()),
    }
    let deployment = entry
      .file_name()
      .into_string()
      .map_err(|_| anyhow::anyhow!("invalid applied deployment name"))?;
    validate_deployment_name(&deployment)?;
    let bound = paths.bound_graph_name(&deployment);
    let source = graph_apply::pool_proposal(paths, &bound, None)?;
    if generated::has_applied_revision(paths, &deployment, &source.revision)?
      && !packages::collect_pins(&source.graph)?.is_empty()
    {
      affected.insert(deployment);
    }
  }
  Ok(affected)
}

fn inspect_deployments(
  paths: &Paths,
  primary: &str,
  revision: Option<&str>,
  targets: &BTreeMap<String, String>,
  selection: &CutoverSelection,
) -> Result<Vec<Deployment>> {
  let affected = affected_deployments(paths)?;
  let requested = targets.keys().cloned().collect();
  let missing: Vec<_> = affected.difference(&requested).cloned().collect();
  ensure!(
    missing.is_empty(),
    "supply --also DEPLOYMENT=GRAPH targets for applied deployments: {}",
    missing.join(", ")
  );
  ensure!(
    affected == requested,
    "every cutover target must replace an applied deployment using the profile's packages"
  );
  targets
    .iter()
    .map(|(name, pool)| {
      let expected = if name == primary { revision } else { None };
      let target = graph_apply::pool_proposal(paths, pool, expected)?;
      let staged = inspect(paths, name, pool, &target, Some(selection))
        .with_context(|| format!("inspect cutover for deployment {name}"))?;
      Ok(Deployment {
        name: name.clone(),
        binding_before: cutover_journal::binding_digest(paths, name)?,
        target,
        staged,
      })
    })
    .collect()
}

fn preview(profile: &Profile, selection: &CutoverSelection, deployments: &[Deployment]) -> Value {
  let plans: Vec<_> = deployments.iter().map(|deployment| {
    json!({"binding_before_sha256": deployment.binding_before, "plan": deployment.staged.plan})
  }).collect();
  json!({
    "contract": CONTRACT,
    "profile": profile.name,
    "selection_before_sha256": selection.before_sha256,
    "selection_after_sha256": graph_contract::revision(selection.after.as_bytes()),
    "deployments": plans
  })
}

fn respond(mut plan: Value, state: &str, approval: &str) -> Value {
  plan["state"] = json!(state);
  plan["approval"] = json!(approval);
  plan
}

fn check_binding(
  paths: &Paths,
  deployment: &str,
  target: &str,
  revision: Option<&str>,
  approval: Option<&str>,
) -> Result<Value> {
  ensure!(
    paths.bound_graph_name(deployment) == target,
    "profile cutover target is not selected for {deployment}"
  );
  let graph = graph_apply::pool_proposal(paths, target, revision)?;
  let record: Value = serde_json::from_slice(&fs::read(paths.graph_binding_path(deployment))?)?;
  let approved = record["cutover_approval"]
    .as_str()
    .context("target is already bound")?;
  ensure!(
    record["revision"] == graph.revision && approval.is_none_or(|approval| approved == approval),
    "cutover approval or revision does not match the active binding for {deployment}"
  );
  generated::selected_for_cutover(paths, deployment, &graph.graph, &graph.revision)?
    .context("active cutover generation is unavailable")?;
  Ok(record)
}

fn verify_targets(paths: &Paths, journal: &Journal) -> Result<()> {
  let selection = profiles::recover_cutover_selection(paths, &journal.selection_after)?;
  for binding in &journal.bindings {
    let target = graph_apply::pool_proposal(paths, &binding.pool, Some(&binding.revision))?;
    let packages: Vec<_> = packages::resolve_verified_graph_packages(paths, &target.graph)?
      .into_iter()
      .map(|(_, package)| package)
      .collect();
    selection.verify_packages(&packages)?;
    generated::verify_staged_cutover(
      paths,
      &binding.deployment,
      &target.graph,
      &target.revision,
      &binding.generation,
    )?;
  }
  Ok(())
}

fn resume(
  paths: &Paths,
  profile: &Profile,
  journal: &Journal,
  targets: &BTreeMap<String, String>,
  primary: &str,
  revision: Option<&str>,
  approval: Option<&str>,
) -> Result<Value> {
  let approval = approval.with_context(|| {
    format!(
      "profile cutover is pending; retry with the original --approve-plan {}",
      journal.approval
    )
  })?;
  ensure!(
    approval == journal.approval,
    "cutover approval does not match the pending intent"
  );
  for (deployment, pool) in targets {
    let binding = journal
      .bindings
      .iter()
      .find(|binding| &binding.deployment == deployment)
      .with_context(|| format!("{deployment} is outside the pending profile cutover"))?;
    ensure!(
      &binding.pool == pool
        && (deployment != primary || revision.is_none_or(|r| r == binding.revision)),
      "target does not match the pending profile cutover for {deployment}"
    );
  }
  // The journal fences actors using the profile while its bindings and shared
  // selection are between states. Reverify all prepared inputs before resuming.
  profiles::ensure_stopped(paths)?;
  verify_targets(paths, journal)?;
  activate(paths, profile, journal)
}

fn activate(paths: &Paths, profile: &Profile, journal: &Journal) -> Result<Value> {
  cutover_journal::finish(paths, journal, &journal.approval)?;
  Ok(respond(
    json!({
      "contract": CONTRACT,
      "profile": profile.name,
      "deployments": journal.bindings.iter().map(|binding| json!({
        "deployment": binding.deployment, "pool_name": binding.pool, "revision": binding.revision
      })).collect::<Vec<_>>()
    }),
    "active",
    &journal.approval,
  ))
}

pub(super) fn switch(
  paths: &Paths,
  profile: &Profile,
  deployment: &str,
  target_name: &str,
  revision: Option<&str>,
  approval: Option<&str>,
  also: &[String],
) -> Result<Value> {
  let targets = target_map(deployment, target_name, also)?;
  if let Some(journal) = cutover_journal::read(paths)? {
    return resume(
      paths, profile, &journal, &targets, deployment, revision, approval,
    );
  }

  if paths.bound_graph_name(deployment) == target_name {
    let primary = check_binding(paths, deployment, target_name, revision, approval)?;
    let approved = primary["cutover_approval"]
      .as_str()
      .context("active cutover lacks approval")?;
    let bindings: Result<Vec<_>> = targets.iter().map(|(name, target)| {
      let record = if name == deployment {
        primary.clone()
      } else {
        check_binding(paths, name, target, None, Some(approved))?
      };
      Ok(json!({"deployment": name, "pool_name": record["pool_name"], "revision": record["revision"]}))
    }).collect();
    return Ok(respond(
      json!({"contract": CONTRACT, "profile": profile.name, "deployments": bindings?}),
      "active",
      approved,
    ));
  }

  profiles::ensure_stopped(paths)?;
  let selection = profiles::prepare_cutover_selection(paths)?;
  let deployments = inspect_deployments(paths, deployment, revision, &targets, &selection)?;
  let plan = preview(profile, &selection, &deployments);
  let digest = graph_contract::revision(&serde_json::to_vec(&plan)?);
  let Some(approval) = approval else {
    return Ok(respond(plan, "preview", &digest));
  };
  ensure!(
    approval == digest,
    "cutover approval does not match current inputs"
  );

  let mut bindings = Vec::with_capacity(deployments.len());
  for entry in &deployments {
    let generation = prepare_target(paths, &entry.name, &entry.target, &entry.staged)?;
    bindings.push(Binding {
      deployment: entry.name.clone(),
      pool: entry.staged.plan.target.clone(),
      revision: entry.target.revision.clone(),
      generation: generation
        .file_name()
        .and_then(|name| name.to_str())
        .context("prepared cutover generation lacks an identity")?
        .into(),
      before_sha256: entry.binding_before.clone(),
    });
  }

  let current_selection = profiles::prepare_cutover_selection(paths)?;
  let current = inspect_deployments(paths, deployment, revision, &targets, &current_selection)?;
  ensure!(
    preview(profile, &current_selection, &current) == plan
      && current.iter().all(|entry| !entry
        .staged
        .configs
        .iter()
        .any(|config| config.needs_copy())),
    "profile cutover inputs changed during preparation"
  );
  profiles::ensure_stopped(paths)?;
  let journal = Journal {
    approval: digest,
    selection_before_sha256: selection.before_sha256,
    selection_after: selection.after,
    bindings,
  };
  verify_targets(paths, &journal)?;
  cutover_journal::begin(paths, &journal)?;
  activate(paths, profile, &journal)
}
