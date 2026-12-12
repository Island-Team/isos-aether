use super::{ConfigCommand, LibraryCommand, ServiceCommand, package};
use crate::{
  app::config,
  runtime::owners::core_setup,
  domain::graph::{graph_apply, graph_contract, starter},
  runtime::logs as log_store,
  domain::services,
  runtime::manager::{manager_session_id, next_correlation_id, service_call},
};
use anyhow::{Context, Result, ensure};
use serde_json::json;
use std::{fs, os::unix::net::UnixStream};

pub(crate) fn config_command(paths: &config::Paths, name: &str, cmd: ConfigCommand) -> Result<()> {
  match cmd {
    ConfigCommand::Init { output, template } => {
      let default = starter::init_template(paths, name, &template)?;
      if let Some(output) = output {
        ensure!(!output.exists(), "{} already exists", output.display());
        config::atomic_write(&output, &fs::read(default)?)?;
        println!("created {}", output.display());
      } else {
        if default == paths.node_graph_path(name)
          && let Some(revision) = core_setup::refresh_after_init(paths, name)?
        {
          println!(
            "refreshed core launch inputs for graph {revision}; Run or Restart to use the configured build"
          );
          if let Err(error) = clear_saved_setup_error(paths, name) {
            eprintln!("core inputs refreshed, but could not clear prior setup error: {error}");
          }
        }
        println!("editable graph: {}", default.display());
      }
    }
    ConfigCommand::Validate { file } => {
      let prepared = graph_apply::validate_source_file(paths, name, &file)?;
      println!("valid node graph");
      for warning in prepared.warnings {
        println!(
          "warning: {}: {}: {}",
          warning.path, warning.code, warning.message
        );
      }
    }
    ConfigCommand::Apply { file, revision } => {
      let pool_name = graph_apply::pool_name_for_file(paths, &file)?;
      let revision = revision
        .as_deref()
        .context("graph Apply requires --revision")?;
      super::graph::apply_revision(paths, name, &pool_name, revision)?;
      println!("applied node graph");
    }
    ConfigCommand::Show => {
      println!("{}", fs::read_to_string(paths.node_graph_path(name))?);
    }
  }
  Ok(())
}

pub(super) fn log_apply_failure(paths: &config::Paths, name: &str) {
  if let Ok(logs) = log_store::LogStore::new(paths, name) {
    let correlation = next_correlation_id();
    let manager = logs
      .manager_scope_id()
      .unwrap_or_else(|| manager_session_id().to_owned());
    let _ = logs.append_event_context(
      "isos",
      "error",
      "deployment_preflight_failed",
      "Graph Apply failed; inspect the command diagnostic",
      log_store::LogContext {
        run_id: Some(&manager),
        correlation_id: correlation.as_deref(),
        node_path: None,
        fields: json!({}),
      },
    );
  }
}

pub(crate) fn clear_saved_setup_error(paths: &config::Paths, name: &str) -> Result<()> {
  let path = paths.runtime.join(format!("{name}.last-error"));
  match fs::remove_file(path) {
    Ok(()) => Ok(()),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
    Err(error) => Err(error.into()),
  }
}

pub(crate) fn library(
  paths: &config::Paths,
  name: &str,
  kind: &str,
  command: LibraryCommand,
) -> Result<()> {
  let expected_kind = match kind {
    "skills" => "skill",
    "services" => "service",
    "backends" => "backend",
    _ => unreachable!(),
  };
  match command {
    LibraryCommand::Install(args) => {
      return package::install_package(paths, name, args, Some(expected_kind));
    }
    LibraryCommand::Remove { id, version } => {
      return package::remove_kind(paths, &id, &version, expected_kind);
    }
    _ => {}
  }
  let graph = graph_contract::read(&paths.node_graph_path(name))?;
  let nodes = graph_contract::nodes_in_group(&graph.value, expected_kind)?;
  match command {
    LibraryCommand::List { json } => {
      if json {
        println!("{}", serde_json::to_string_pretty(&nodes)?);
      } else if nodes.is_empty() {
        println!("no {kind} in deployment {name}");
      } else {
        for node in nodes {
          println!(
            "{:<20} {}",
            node["id"].as_str().unwrap_or(""),
            if node["enabled"] == true {
              "enabled"
            } else {
              "disabled"
            }
          );
        }
      }
    }
    LibraryCommand::Info { node } => {
      let selected = nodes
        .iter()
        .find(|entry| entry["id"] == node)
        .with_context(|| format!("{node} is not a {expected_kind} node in deployment {name}"))?;
      println!("{}", serde_json::to_string_pretty(selected)?);
    }
    LibraryCommand::Status { node, json } => {
      let selected = nodes
        .iter()
        .find(|entry| entry["id"] == node)
        .with_context(|| format!("{node} is not a {expected_kind} node in deployment {name}"))?;
      let deployment = if UnixStream::connect(paths.socket()).is_ok() {
        crate::runtime::manager::manager_call(paths, name, "deployment_status")?
      } else {
        json!({"state":"stopped"})
      };
      let status = json!({"node":selected,"deployment_state":deployment["state"]});
      if json {
        println!("{}", serde_json::to_string_pretty(&status)?);
      } else {
        println!(
          "{node}: {} in {} deployment",
          if selected["enabled"] == true {
            "enabled"
          } else {
            "disabled"
          },
          deployment["state"].as_str().unwrap_or("unknown")
        );
      }
    }
    LibraryCommand::Install(_) | LibraryCommand::Remove { .. } => unreachable!(),
  }
  Ok(())
}

pub(crate) fn services_command(
  paths: &config::Paths,
  name: &str,
  command: ServiceCommand,
) -> Result<()> {
  let result = match command {
    ServiceCommand::List => {
      json!({"services":services::load_specs(paths)?.into_keys().collect::<Vec<_>>()})
    }
    ServiceCommand::Validate => json!({"services":services::validate_all(paths)?}),
    ServiceCommand::Start { id } => service_call(paths, name, "services_start", Some(id), None)?,
    ServiceCommand::Stop { id } => {
      if UnixStream::connect(paths.socket()).is_err() {
        json!({"stopped":[]})
      } else {
        service_call(paths, name, "services_stop", Some(id), None)?
      }
    }
    ServiceCommand::Restart { id } => {
      service_call(paths, name, "services_restart", Some(id), None)?
    }
    ServiceCommand::Status { id } => {
      let status = if UnixStream::connect(paths.socket()).is_ok() {
        service_call(paths, name, "services_status", None, None)?
      } else {
        json!({"services":[]})
      };
      if let Some(id) = id {
        let entries = status["services"]
          .as_array()
          .context("invalid services status")?;
        json!({"services":entries.iter().filter(|entry| entry["id"] == id).collect::<Vec<_>>()})
      } else {
        status
      }
    }
    ServiceCommand::Logs { id, lines } => {
      service_call(paths, name, "services_logs", Some(id), Some(lines))?
    }
    ServiceCommand::Adapter {
      provider,
      repo,
      alias,
    } => {
      let command = services::island_models_adapter(&repo, &alias)?;
      json!({"provider":provider,"alias":alias,"managed_command":command})
    }
    ServiceCommand::Install(args) => {
      return library(paths, name, "services", LibraryCommand::Install(args));
    }
    ServiceCommand::Remove { id, version } => {
      return library(
        paths,
        name,
        "services",
        LibraryCommand::Remove { id, version },
      );
    }
  };
  println!("{}", serde_json::to_string_pretty(&result)?);
  Ok(())
}

pub(crate) fn print_init_summary(mode: &str) {
  println!("Launch mode: {mode}");
  println!("Configured build paths: ISOS_AETHER_BIN_DIR, ISOS_EI_BIN_DIR, ISOSUI_DIST_DIR.");
  println!("Use isos doctor to inspect local readiness.");
}
