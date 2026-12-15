//! Named graph operations over saved pool files.
use crate::{
  app::{config::Paths, server},
  domain::graph::{graph_apply, starter},
  runtime::process::validate_deployment_name,
};
use anyhow::{Context, Result};
use clap::Subcommand;
use reqwest::Method;
use serde_json::json;
use std::{io::ErrorKind, net::TcpStream, os::unix::net::UnixStream};
use super::invocation;

#[derive(Subcommand)]
pub(crate) enum GraphCommand {
  /// Create a saved graph without overwriting an existing file.
  New {
    name: String,
    #[arg(long, default_value = "demo", value_parser = super::demo_templates())]
    template: String,
  },
}

pub(crate) fn run(paths: &Paths, deployment: &str, command: GraphCommand) -> Result<()> {
  validate_deployment_name(deployment)?;
  let GraphCommand::New { name, template } = command;
  validate_deployment_name(&name)?;
  let pool = paths.graph_pool_path(&name);
  let revision = starter::create_named_draft(paths, deployment, &name, &template)
    .with_context(|| format!("create graph {}", pool.display()))?;
  println!(
    "Deployment  {deployment}\nGraph file  {}\nRevision    {revision}\nOutcome     saved",
    pool.display()
  );
  eprintln!(
    "Apply this draft: {}",
    invocation(deployment, &["apply", &name])?
  );
  Ok(())
}

pub(crate) fn apply(
  paths: &Paths,
  deployment: &str,
  name: &str,
  draft: Option<(&std::path::Path, &str)>,
) -> Result<()> {
  validate_deployment_name(deployment)?;
  validate_deployment_name(name)?;
  let pool = paths.graph_pool_path(name);
  let (graph, revision) = match draft {
    Some((file, revision)) => (
      serde_json::from_slice(&std::fs::read(file)?)?,
      revision.to_owned(),
    ),
    None => {
      let bytes = graph_apply::read_pool(paths, name)?;
      let revision = crate::domain::graph::graph_contract::revision(&bytes);
      (serde_json::from_slice(&bytes)?, revision)
    }
  };
  let revision = apply_revision(paths, deployment, name, &revision, graph)?;
  println!(
    "Deployment  {deployment}\nGraph file  {}\nRevision    {revision}\nOutcome     applied",
    pool.display()
  );
  eprintln!(
    "Launch this deployment: {}",
    invocation(deployment, &["launch"])?
  );
  Ok(())
}

pub(super) fn apply_revision(
  paths: &Paths,
  deployment: &str,
  name: &str,
  revision: &str,
  graph: serde_json::Value,
) -> Result<String> {
  let (revision, warnings) = if has_local_api(paths)? {
    let applied = crate::app::foreground::lifecycle_request(
      paths,
      deployment,
      Method::PUT,
      "/graph",
      &json!({"schema_version":"0.1.0","pool_name":name,"revision":revision,"graph":graph}),
    )?;
    (
      applied["revision"]
        .as_str()
        .context("Apply returned no revision")?
        .to_owned(),
      applied["warnings"].as_array().cloned().unwrap_or_default(),
    )
  } else {
    let proposal = graph_apply::apply_draft(paths, deployment, name, revision, graph)
      .inspect_err(|_| super::commands::log_apply_failure(paths, deployment))?;
    (
      proposal.revision,
      proposal
        .warnings
        .iter()
        .map(graph_apply::public_diagnostic)
        .collect(),
    )
  };
  for warning in warnings {
    eprintln!(
      "warning: {}: {}: {}",
      warning["path"].as_str().unwrap_or("/"),
      warning["code"].as_str().unwrap_or("warning"),
      warning["message"].as_str().unwrap_or("Apply warning"),
    );
  }
  Ok(revision)
}

fn has_local_api(paths: &Paths) -> Result<bool> {
  match UnixStream::connect(paths.socket()) {
    Ok(_) => {}
    Err(error)
      if matches!(
        error.kind(),
        ErrorKind::NotFound | ErrorKind::ConnectionRefused
      ) =>
    {
      return Ok(false);
    }
    Err(error) => return Err(error).context("connect to selected IsOS manager"),
  }
  // The standalone Unix-socket daemon has no HTTP listener.
  match TcpStream::connect(("127.0.0.1", server::local_port()?)) {
    Ok(_) => Ok(true),
    Err(error) if error.kind() == ErrorKind::ConnectionRefused => Ok(false),
    Err(error) => Err(error).context("connect to selected IsOS HTTP server"),
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::app::config;
  use std::fs;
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
      graph["nodes"]["ei/system/transfer/trigger"]["inputs"]["activation"]["node"],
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
}
