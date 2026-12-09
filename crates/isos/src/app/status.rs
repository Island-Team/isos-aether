//! Read-only deployment inspection for the status command.

use crate::{
  app::{cli::invocation, config::Paths, physical_stop},
  runtime::{
    logs::LogStore,
    manager::{manager_call, service_call},
    process::validate_deployment_name,
  },
};
use anyhow::Result;
use serde_json::json;
use std::{io::ErrorKind, os::unix::net::UnixStream};

pub(crate) fn show(paths: &Paths, name: &str, machine: bool) -> Result<()> {
  validate_deployment_name(name)?;
  let connected = match UnixStream::connect(paths.socket()) {
    Ok(_) => true,
    Err(error)
      if matches!(
        error.kind(),
        ErrorKind::NotFound | ErrorKind::ConnectionRefused
      ) =>
    {
      false
    }
    Err(error) => return Err(error.into()),
  };
  let mut status = if connected {
    let mut status = manager_call(paths, name, "deployment_status")?;
    status["manager"] = manager_call(paths, name, "manager_identity")?;
    status["services"] =
      service_call(paths, name, "services_status", None, None)?["services"].clone();
    status
  } else {
    physical_stop::offline_status(paths, name)
  };
  if status.get("run_id_state").is_none() {
    let (run, state) = LogStore::inspect_run_identity(paths, name);
    status["run_id"] = json!(run);
    status["run_id_state"] = json!(state);
  }
  if machine {
    println!("{}", serde_json::to_string_pretty(&status)?);
    return Ok(());
  }

  println!("Configuration directory: {}", paths.config.display());
  println!("Deployment: {name}");
  println!(
    "Manager: {}",
    if connected { "connected" } else { "offline" }
  );
  let graph = paths.node_graph_path(name);
  let saved = graph.try_exists()?;
  if saved {
    println!("Saved graph: {}", graph.display());
  } else {
    println!("Saved graph: none bound to this deployment");
  }
  if let Some(revision) = status["active_revision"].as_str() {
    println!("Active graph revision: {revision}");
  }
  let state = status["state"].as_str().unwrap_or("unknown");
  println!("Deployment state: {state}");
  if let Some(run) = status["run_id"].as_str() {
    println!("Run ID: {run}");
  }
  if let Some(processes) = status["processes"].as_array() {
    for item in processes {
      println!(
        "Process {}: {}",
        item["id"].as_str().unwrap_or("unknown"),
        item["state"].as_str().unwrap_or("unknown")
      );
      if let Some(error) = item["error"].as_str() {
        println!("  Reason: {error}");
      }
    }
  }
  if let Some(reason) = status["last_error"].as_str() {
    println!("Reason: {reason}");
  }
  let terminal = &status["terminal"];
  if let Some(outcome) = terminal["outcome"].as_str() {
    if let Some(run) = terminal["run_id"].as_str()
      && Some(run) != status["run_id"].as_str()
    {
      println!("Stop request run ID: {run}");
    }
    println!("Stop outcome: {outcome}");
    for (key, label) in [
      ("reason_code", "Reason"),
      ("recovery_method", "Recovery method"),
    ] {
      if let Some(detail) = terminal[key].as_str() {
        println!("{label}: {detail}");
      }
    }
    for process in terminal["processes"].as_array().into_iter().flatten() {
      println!(
        "Stop {}: {}",
        process["id"].as_str().unwrap_or("unknown"),
        process["outcome"].as_str().unwrap_or("unknown")
      );
    }
  }
  if !connected {
    println!("Owner readiness: unknown (manager offline)");
  }
  let bound_name = paths.bound_graph_name(name);
  let action: &[&str] = if terminal["outcome"]
    .as_str()
    .is_some_and(|value| value != "confirmed")
  {
    &["physical-stop", "check"]
  } else if state == "running" {
    &["logs", "--current"]
  } else if state == "degraded" {
    &["doctor"]
  } else if state == "stopped" && terminal.is_null() {
    if saved {
      &["graph", "check", &bound_name]
    } else if paths.graph_pool_path("first-run").try_exists()? {
      &["graph", "check", "first-run"]
    } else {
      &["graph", "new", "first-run"]
    }
  } else {
    return Ok(());
  };
  println!("Tip: {}", invocation(name, action)?);
  Ok(())
}
