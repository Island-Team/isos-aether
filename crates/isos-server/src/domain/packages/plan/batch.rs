//! Review exact acquisitions across graphs without combining their version selections.

use super::*;
use serde_json::Value;
use crate::domain::graph::{graph_apply, graph_contract, requirements};

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Slot {
  Named(String, String),
  Uuid(String, String),
}

fn slot(graph: &Value, plan: &InstallPlan, package: &PlannedPackage) -> Result<Slot> {
  if plan.uuid_store {
    let bindings = requirements::uuid_store_bindings(graph)?.context("missing UUID bindings")?;
    let binding = bindings
      .get(&package.id)
      .context("missing package UUID binding")?;
    return Ok(Slot::Uuid(binding.uuid.clone(), package.version.clone()));
  }
  Ok(Slot::Named(package.id.clone(), package.version.clone()))
}

fn action(plan: &InstallPlan, package: &PlannedPackage) -> Result<Value> {
  Ok(serde_json::to_value((&plan.center, package))?)
}

#[derive(Debug, Default)]
pub(crate) struct Space {
  pub download: u64,
  pub payload: u64,
  pub peak: u64,
  pub incomplete: bool,
}

pub(crate) struct GraphPlan {
  pub name: String,
  pub saved: graph_contract::SavedGraph,
  pub plan: InstallPlan,
}

pub(crate) fn space(graphs: &[GraphPlan]) -> Result<Space> {
  let mut pending = BTreeMap::new();
  let mut space = Space::default();
  for graph in graphs {
    for package in graph
      .plan
      .packages
      .iter()
      .filter(|package| !package.installed)
    {
      let action = action(&graph.plan, package)?;
      let target = slot(&graph.saved.value, &graph.plan, package)?;
      if let Some(previous) = pending.insert(target, action.clone()) {
        ensure!(
          previous == action,
          "graphs disagree on acquisition for {}@{}",
          package.id,
          package.version
        );
        continue;
      }
      if let Some(release) = &package.release {
        let asset = release.select_asset(&release::Platform::current())?;
        space.download = space
          .download
          .checked_add(asset.size_bytes)
          .context("download size overflow")?;
        if let Some(bytes) = asset.unpacked_size_bytes {
          space.payload = space
            .payload
            .checked_add(bytes)
            .context("installed size overflow")?;
        } else {
          space.incomplete = true;
        }
      } else {
        space.incomplete = true;
      }
    }
  }
  space.peak = space
    .payload
    .checked_mul(2)
    .and_then(|payload| payload.checked_add(space.download))
    .context("peak size overflow")?;
  Ok(space)
}

pub(crate) fn execute_batch(
  paths: &Paths,
  graphs: &[GraphPlan],
  mut resolve: impl FnMut(&str, &str) -> Result<Release>,
) -> Result<()> {
  let available = available_bytes(paths)?;
  let required = space(graphs)?.peak;
  ensure!(
    required <= available,
    "insufficient package disk space: need at least {required} bytes, available {available} bytes"
  );

  // Check every saved revision before starting any acquisition.
  let recheck = |graph: &GraphPlan| -> Result<()> {
    let bytes = graph_apply::read_pool(paths, &graph.name)?;
    ensure!(
      graph_contract::revision(&bytes) == graph.saved.revision,
      "saved graph {} changed; run Build again to review its packages",
      graph.name
    );
    Ok(())
  };
  for graph in graphs {
    recheck(graph)?;
  }

  let mut completed = BTreeMap::new();
  for graph in graphs {
    if graph.plan.packages.iter().all(|package| package.installed) {
      continue;
    }
    recheck(graph)?;
    let current = plan_graph(paths, &graph.saved.value, &mut resolve)?;
    let approved: BTreeMap<_, _> = graph
      .plan
      .packages
      .iter()
      .map(|package| {
        Ok((
          slot(&graph.saved.value, &graph.plan, package)?,
          action(&graph.plan, package)?,
        ))
      })
      .collect::<Result<_>>()?;
    ensure!(
      approved.len() == current.packages.len(),
      "package closure changed for {}; review Build again",
      graph.name
    );
    for package in &current.packages {
      let target = slot(&graph.saved.value, &current, package)?;
      let reviewed = approved
        .get(&target)
        .context("package slot changed after approval")?;
      let current_action = action(&current, package)?;
      let previously_installed = completed
        .get(&target)
        .is_some_and(|(original, installed)| original == reviewed && installed == &current_action);
      ensure!(
        reviewed == &current_action || previously_installed,
        "package plan changed for {}@{}; review Build again",
        package.id,
        package.version
      );
    }

    execute_graph(paths, &graph.saved.value, &current, &current.approval)?;
    let installed = plan_graph(paths, &graph.saved.value, &mut resolve)?;
    for package in &installed.packages {
      let target = slot(&graph.saved.value, &installed, package)?;
      let reviewed = approved
        .get(&target)
        .context("installed package was outside the reviewed closure")?;
      ensure!(
        package.installed,
        "approved package is missing after installation"
      );
      if reviewed[1]["installed"] == false {
        completed.insert(target, (reviewed.clone(), action(&installed, package)?));
      }
    }
  }
  Ok(())
}
