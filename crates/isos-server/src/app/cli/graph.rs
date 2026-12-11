//! Named graph operations over saved pool files.
use crate::{
  app::config::{self, Paths},
  domain::{
    graph::{graph_apply, graph_contract, starter},
    packages,
  },
  runtime::process::validate_deployment_name,
};
use anyhow::{Context, Result};
use clap::Subcommand;
use super::invocation;
use std::fs;

#[derive(Subcommand)]
pub(crate) enum GraphCommand {
  /// Create a saved graph without overwriting an existing file.
  New {
    name: String,
    #[arg(long, default_value = "demo", value_parser = super::demo_templates())]
    template: String,
  },
  /// Validate the exact saved revision for this deployment.
  Check { name: String },
  /// Apply the revision most recently checked for this deployment.
  Apply { name: String },
  /// Preview or activate an identical graph using its verified UUID slots.
  Cutover {
    name: String,
    #[arg(long)]
    revision: Option<String>,
    #[arg(long)]
    approve_plan: Option<String>,
    /// Additional deployment and target graph, as DEPLOYMENT=GRAPH.
    #[arg(long, value_name = "DEPLOYMENT=GRAPH")]
    also: Vec<String>,
  },
}

pub(crate) fn run(paths: &Paths, deployment: &str, command: GraphCommand) -> Result<()> {
  validate_deployment_name(deployment)?;
  let name = match &command {
    GraphCommand::New { name, .. }
    | GraphCommand::Check { name }
    | GraphCommand::Apply { name }
    | GraphCommand::Cutover { name, .. } => name,
  };
  validate_deployment_name(name)?;
  let pool = paths.graph_pool_path(name);
  let receipt = paths
    .data
    .join("state/checked-graphs")
    .join(deployment)
    .join(name);
  let check = invocation(deployment, &["graph", "check", name])?;
  let (action, revision, tip) = match &command {
    GraphCommand::Cutover {
      revision,
      approve_plan,
      also,
      ..
    } => {
      let response = crate::domain::graph::cutover::switch(
        paths,
        deployment,
        name,
        revision.as_deref(),
        approve_plan.as_deref(),
        also,
      )?;
      println!("{}", serde_json::to_string_pretty(&response)?);
      return Ok(());
    }
    GraphCommand::New { template, .. } => {
      let draft = match template.as_str() {
        "mock" => starter::mock_draft(deployment)?,
        "demo-mujoco" => starter::mujoco_draft(paths, deployment)?,
        _ => starter::draft(paths, deployment)?,
      };
      let bytes = serde_json::to_vec_pretty(&graph_contract::to_flat(&draft)?)?;
      packages::graphs::import(paths, name, &bytes)
        .with_context(|| format!("create graph {}", pool.display()))?;
      ("saved", graph_contract::revision(&bytes), check)
    }
    GraphCommand::Check { .. } => {
      let proposal = graph_apply::pool_proposal(paths, name, None)
        .map_err(|error| anyhow::anyhow!("{error}"))
        .with_context(|| format!("read graph {}", pool.display()))?;
      let prepared = graph_apply::prepare(paths, deployment, &proposal).inspect_err(|error| {
        if error.code == "package_missing_file"
          && let Some(file) = pool.to_str()
          && let Ok(command) = invocation(deployment, &["pkg", "install", "--graph", file])
        {
          eprintln!("Prepare the graph’s required packages with {command}");
        }
      })?;
      let revision = proposal.revision;
      config::atomic_write(&receipt, revision.as_bytes())?;
      for warning in prepared.warnings {
        eprintln!(
          "warning: {}: {}: {}",
          warning.path, warning.code, warning.message
        );
      }
      (
        "checked",
        revision,
        invocation(deployment, &["graph", "apply", name])?,
      )
    }
    GraphCommand::Apply { .. } => {
      let revision = apply_checked(paths, deployment, name, &receipt, &check)
        .inspect_err(|_| super::commands::log_apply_failure(paths, deployment))?;
      (
        "applied",
        revision,
        invocation(deployment, &["deployment", "start"])?,
      )
    }
  };
  println!(
    "Deployment  {deployment}\nGraph file  {}\nRevision    {revision}\nOutcome     {action}",
    pool.display()
  );
  eprintln!(
    "{}: {tip}",
    match action {
      "saved" => "Check this graph",
      "checked" => "Apply the checked revision",
      _ => "Start this deployment",
    }
  );
  Ok(())
}

fn apply_checked(
  paths: &Paths,
  deployment: &str,
  name: &str,
  receipt: &std::path::Path,
  check: &str,
) -> Result<String> {
  let revision = fs::read_to_string(receipt).with_context(|| {
        format!(
          "no readable check for graph {name} in deployment {deployment}; check the saved revision with {check}"
        )
      })?;
  graph_apply::apply_pool(paths, deployment, name, &revision)
    .map_err(|error| anyhow::anyhow!("{error}"))
    .with_context(|| {
      format!("apply checked graph {name} in deployment {deployment}; recheck changes with {check}")
    })?;
  Ok(revision)
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn temporary_demo_has_only_the_software_activation_edge() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    run(
      &paths,
      "default",
      GraphCommand::New {
        name: "demo".into(),
        template: "demo".into(),
      },
    )
    .unwrap();
    let graph: serde_json::Value =
      serde_json::from_slice(&fs::read(paths.graph_pool_path("demo")).unwrap()).unwrap();
    assert_eq!(graph["nodes"].as_object().unwrap().len(), 2);
    assert_eq!(
      graph["nodes"]["ei/bridge/input/trigger"]["inputs"]["activation"]["node"],
      "isos/ui/button/trigger"
    );
    assert_eq!(graph["requirements"]["packages"], serde_json::json!({}));
    assert_eq!(paths.default_graph_name(), "demo");
  }

  #[test]
  fn named_mujoco_template_ignores_the_legacy_default_graph() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    config::atomic_write(&paths.graph_pool_path("demo"), b"legacy demo").unwrap();
    run(
      &paths,
      "default",
      GraphCommand::New {
        name: "demo-mujoco".into(),
        template: "demo-mujoco".into(),
      },
    )
    .unwrap();
    let graph: serde_json::Value =
      serde_json::from_slice(&fs::read(paths.graph_pool_path("demo-mujoco")).unwrap()).unwrap();
    assert_eq!(
      graph["requirements"]["packages"]["island/mujoco-sim"],
      "source"
    );
    assert_eq!(
      fs::read(paths.graph_pool_path("demo")).unwrap(),
      b"legacy demo"
    );
  }

  #[test]
  fn named_graph_requires_a_matching_deployment_check_and_preserves_edits() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let name = "first-run".to_owned();
    let create = || GraphCommand::New {
      name: name.clone(),
      template: "mock".into(),
    };
    let apply = || GraphCommand::Apply { name: name.clone() };
    run(&paths, "default", create()).unwrap();
    assert!(run(&paths, "default", create()).is_err());
    assert!(run(&paths, "default", apply()).is_err());
    let path = paths.graph_pool_path(&name);
    // Seed the receipt to isolate revision fencing from owner/package readiness.
    config::atomic_write(
      &paths.data.join("state/checked-graphs/default").join(&name),
      starter::revision(&path).unwrap().as_bytes(),
    )
    .unwrap();
    assert!(run(&paths, "other", apply()).is_err());
    let mut bytes = fs::read(&path).unwrap();
    bytes.push(b'\n');
    fs::write(&path, &bytes).unwrap();
    let error = run(&paths, "default", apply()).unwrap_err();
    assert!(format!("{error:#}").contains("revision changed"));
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert!(!paths.graph_binding_path("default").exists());
  }
}
