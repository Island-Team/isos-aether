//! Direct IsOS children for the narrow `isos.ui.external.v1` Unix-socket interface.
//! The receipt survives manager restarts; Stop requires both a fenced reply and child exit.

use crate::{
  app::config::{self, Paths},
  domain::{
    packages::{self, VerifiedPackage},
    registry::release::{ISOS_UI_WORKER, is_isos_ui_worker},
  },
  runtime::logs::node::NodeLog,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  fs,
  io::{BufRead, BufReader, Read, Write},
  os::unix::{
    fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
  },
  path::PathBuf,
  process::{Child as Process, Command, Stdio},
  thread,
  time::{Duration, Instant},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Child {
  node_path: String,
  node_type: String,
  pid: u32,
  start_ticks: u64,
  socket: PathBuf,
}

#[derive(Debug, Serialize, Deserialize)]
struct Receipt {
  run_id: String,
  revision: String,
  children: Vec<Child>,
}

struct Declaration {
  path: String,
  node_type: String,
  entrypoint: PathBuf,
  settings: Option<Value>,
}

fn receipt_path(paths: &Paths, name: &str) -> PathBuf {
  paths.runtime.join(format!("{name}.isos-external.json"))
}

fn child_identity(pid: u32) -> Result<(char, u64)> {
  let stat = fs::read_to_string(format!("/proc/{pid}/stat"))?;
  let fields: Vec<_> = stat
    .rsplit_once(") ")
    .context("invalid child process identity")?
    .1
    .split_whitespace()
    .collect();
  Ok((
    fields
      .first()
      .context("missing child process state")?
      .chars()
      .next()
      .context("empty child process state")?,
    fields
      .get(19)
      .context("missing child process start time")?
      .parse()?,
  ))
}

fn alive(child: &Child) -> bool {
  child_identity(child.pid).is_ok_and(|(state, ticks)| state != 'Z' && ticks == child.start_ticks)
}

fn read_receipt(paths: &Paths, name: &str) -> Result<Option<Receipt>> {
  let path = receipt_path(paths, name);
  let metadata = match fs::symlink_metadata(&path) {
    Ok(metadata) => metadata,
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
    Err(error) => return Err(error.into()),
  };
  ensure!(
    metadata.file_type().is_file()
      && metadata.uid() == unsafe { libc::geteuid() }
      && metadata.nlink() == 1
      && metadata.permissions().mode() & 0o7777 == 0o600
      && metadata.len() <= 65536,
    "unsafe IsOS external receipt"
  );
  let file = fs::OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
    .open(path)?;
  let opened = file.metadata()?;
  ensure!(
    metadata.ino() == opened.ino() && metadata.dev() == opened.dev(),
    "IsOS external receipt changed while opening"
  );
  let mut bytes = Vec::new();
  file.take(65537).read_to_end(&mut bytes)?;
  ensure!(bytes.len() <= 65536, "IsOS external receipt is too large");
  Ok(Some(serde_json::from_slice(&bytes)?))
}

#[derive(Debug)]
pub(crate) struct WorkerRejected;
impl std::fmt::Display for WorkerRejected {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_str("external worker rejected operation")
  }
}
impl std::error::Error for WorkerRejected {}

fn rpc(child: &Child, run_id: &str, revision: &str, op: &str, payload: Value) -> Result<Value> {
  let timeout = if op == "health" {
    Duration::from_millis(500)
  } else {
    Duration::from_millis(2000 + payload["deadline_ms"].as_u64().unwrap_or(0).min(60000))
  };
  let deadline = Instant::now() + timeout;
  let remaining = || {
    deadline
      .checked_duration_since(Instant::now())
      .filter(|duration| !duration.is_zero())
      .context("external node reply deadline expired")
  };
  let mut stream = isos_foundation::bridge::connect_bounded(&child.socket, timeout)?;
  let request = json!({"schema_version":1,"op":op,"run_id":run_id,"revision":revision,"node_path":child.node_path,"payload":payload});
  let mut bytes = serde_json::to_vec(&request)?;
  ensure!(bytes.len() <= 65536, "external node request exceeds 64 KiB");
  bytes.push(b'\n');
  let mut pending = bytes.as_slice();
  while !pending.is_empty() {
    stream.set_write_timeout(Some(remaining()?))?;
    let written = stream.write(pending)?;
    ensure!(written > 0, "external node request write stalled");
    pending = &pending[written..];
  }
  let mut line = Vec::new();
  let mut reader = BufReader::new(stream);
  loop {
    reader.get_mut().set_read_timeout(Some(remaining()?))?;
    let available = reader.fill_buf()?;
    ensure!(!available.is_empty(), "external node reply is incomplete");
    let end = available.iter().position(|byte| *byte == b'\n');
    let count = end.map_or(available.len(), |index| index + 1);
    ensure!(
      line.len() + count <= 65536,
      "external node reply exceeds 64 KiB"
    );
    line.extend_from_slice(&available[..count]);
    reader.consume(count);
    if end.is_some() {
      break;
    }
  }
  let reply: Value = serde_json::from_slice(&line)?;
  ensure!(
    reply["schema_version"] == 1
      && reply["run_id"] == run_id
      && reply["revision"] == revision
      && reply["node_path"] == child.node_path
      && reply["ok"].is_boolean(),
    "external node returned an invalid envelope or stale fence"
  );
  if reply["ok"] != true {
    return Err(WorkerRejected.into());
  }
  Ok(reply)
}

/// The probe only observes health. A failed application operation is never replayed.
fn monitor_child(
  mut process: Process,
  child: Child,
  run_id: String,
  revision: String,
  paths: Paths,
  deployment: String,
  log: Option<NodeLog>,
) {
  thread::spawn(move || {
    let mut ready = true;
    loop {
      thread::sleep(Duration::from_secs(1));
      let stopping = super::owner_deployment::selected(&paths, &deployment)
        .ok()
        .flatten()
        .is_some_and(|state| state["run_id"] == run_id && state["stop_requested"] == true);
      match process.try_wait() {
        Ok(Some(status)) => {
          if !stopping
            && read_receipt(&paths, &deployment)
              .ok()
              .flatten()
              .is_some_and(|receipt| receipt.run_id == run_id)
            && let Some(log) = &log
          {
            log.record(
              "error",
              "node_process_exited",
              "External node process exited",
              json!({"pid":child.pid,"exit":status.to_string()}),
            );
          }
          break;
        }
        Err(_) => {
          if let Some(log) = &log {
            log.record(
              "warn",
              "node_process_poll_failed",
              "Could not observe external node process",
              json!({"pid":child.pid}),
            );
          }
          break;
        }
        Ok(None) if stopping => continue,
        Ok(None) => {}
      }
      let healthy = rpc(&child, &run_id, &revision, "health", Value::Null).is_ok();
      if healthy != ready {
        if let Some(log) = &log {
          let (level, code, message) = if healthy {
            (
              "info",
              "node_health_recovered",
              "External node health recovered",
            )
          } else {
            (
              "warn",
              "node_health_unavailable",
              "External node did not answer its health probe",
            )
          };
          log.record(level, code, message, json!({"pid":child.pid}));
        }
        ready = healthy;
      }
    }
  });
}

fn declarations(graph: &Value, packages: &[VerifiedPackage]) -> Result<Vec<Declaration>> {
  let mut result = Vec::new();
  let Some(layers) = graph
    .pointer("/cores/isos/layers")
    .and_then(Value::as_object)
  else {
    return Ok(result);
  };
  for (layer, layer_value) in layers {
    for (group, group_value) in layer_value["groups"]
      .as_object()
      .into_iter()
      .flat_map(|groups| groups.iter())
    {
      for (id, node) in group_value["nodes"]
        .as_object()
        .into_iter()
        .flat_map(|nodes| nodes.iter())
      {
        let Some(package_id) = node.pointer("/package/id").and_then(Value::as_str) else {
          continue;
        };
        let version = node["package"]["version"]
          .as_str()
          .context("external node lacks package version")?;
        let node_type = node["node_type"]
          .as_str()
          .context("external node lacks type")?;
        let package = packages
          .iter()
          .find(|package| package.release.id == package_id && package.release.version == version)
          .context("external node package is not verified")?;
        let contributions = package
          .release
          .node_contributions
          .as_ref()
          .context("external node lacks contributions")?;
        let definition = contributions
          .node_types
          .iter()
          .find(|definition| definition["id"] == node_type)
          .context("external node type is not contributed by its exact package")?;
        if definition["implementation"]["kind"] != "external" {
          continue;
        }
        ensure!(
          is_isos_ui_worker(&definition["implementation"]),
          "IsOS external node interface is unsupported"
        );
        let declaration = contributions
          .processes
          .iter()
          .find(|process| process.node_type == node_type)
          .context("IsOS external node lacks a process declaration")?;
        ensure!(
          declaration.lifecycle_adapter == ISOS_UI_WORKER,
          "IsOS external process adapter is unsupported"
        );
        let entrypoint = packages::checked_file(&package.root, &declaration.entrypoint, true)?;
        let settings = if definition["settings"]
          .as_array()
          .is_some_and(|items| !items.is_empty())
          || node["settings"]
            .as_object()
            .is_some_and(|items| !items.is_empty())
          || definition["extensions"]
            .as_array()
            .is_some_and(|items| !items.is_empty())
        {
          crate::domain::registry::node_schema::validate_instance_settings(node, definition)?;
          let mut effective = serde_json::Map::new();
          for setting in definition["settings"].as_array().into_iter().flatten() {
            if let (Some(name), Some(default)) = (setting["name"].as_str(), setting.get("default"))
            {
              effective.insert(name.to_owned(), default.clone());
            }
          }
          if let Some(values) = node["settings"].as_object() {
            effective.extend(values.clone());
          }
          let value = Value::Object(effective);
          ensure!(
            serde_json::to_vec(&value)?.len() <= 65_536,
            "external node settings exceed 64 KiB"
          );
          Some(value)
        } else {
          None
        };
        result.push(Declaration {
          path: format!("isos/{layer}/{group}/{id}"),
          node_type: node_type.to_owned(),
          entrypoint,
          settings,
        });
      }
    }
  }
  Ok(result)
}

pub(crate) fn supports(graph: &Value, packages: &[VerifiedPackage]) -> Result<()> {
  let _ = declarations(graph, packages)?;
  Ok(())
}

pub(crate) fn start(
  paths: &Paths,
  name: &str,
  graph: &Value,
  run_id: &str,
  revision: &str,
  packages: &[VerifiedPackage],
) -> Result<()> {
  ensure!(
    read_receipt(paths, name)?.is_none(),
    "IsOS external child receipt is already present"
  );
  let nodes = declarations(graph, packages)?;
  if nodes.is_empty() {
    return Ok(());
  }
  let mut receipt = Receipt {
    run_id: run_id.to_owned(),
    revision: revision.to_owned(),
    children: Vec::new(),
  };
  config::atomic_write(&receipt_path(paths, name), &serde_json::to_vec(&receipt)?)?;
  for node in nodes {
    let Declaration {
      path: node_path,
      node_type,
      entrypoint,
      settings,
    } = node;
    let hash = hex::encode(Sha256::digest(node_path.as_bytes()));
    let socket = paths
      .runtime
      .join(format!("{name}.ui-{}.sock", &hash[..16]));
    ensure!(!socket.exists(), "external node socket already exists");
    let mut command = Command::new(entrypoint);
    command.env_remove("ISOS_NODE_SETTINGS");
    if let Some(settings) = settings {
      command.env("ISOS_NODE_SETTINGS", serde_json::to_string(&settings)?);
    }
    let log = NodeLog::open(paths, name, run_id, &node_path);
    let output = || {
      if log.is_some() {
        Stdio::piped()
      } else {
        Stdio::null()
      }
    };
    let mut process = command
      .env("ISOS_NODE_SOCKET", &socket)
      .env("ISOS_NODE_PATH", &node_path)
      .env("ISOS_RUN_ID", run_id)
      .env("ISOS_GRAPH_REVISION", revision)
      .stdin(Stdio::null())
      .stdout(output())
      .stderr(output())
      .spawn()
      .inspect_err(|_| {
        if let Some(log) = &log {
          log.record(
            "error",
            "node_start_failed",
            "Could not launch external node",
            json!({}),
          );
        }
      })?;
    if let Some(log) = &log {
      log.record(
        "info",
        "node_starting",
        "External node process started",
        json!({"pid":process.id()}),
      );
      if let Some(reader) = process.stdout.take() {
        log.capture(reader, "stdout");
      }
      if let Some(reader) = process.stderr.take() {
        log.capture(reader, "stderr");
      }
    }
    let start_ticks = match child_identity(process.id()) {
      Ok((_, ticks)) => ticks,
      Err(error) => {
        let _ = process.kill();
        let _ = process.wait();
        let _ = fs::remove_file(&socket);
        return Err(error);
      }
    };
    let child = Child {
      node_path,
      node_type,
      pid: process.id(),
      start_ticks,
      socket,
    };
    receipt.children.push(child.clone());
    if let Err(error) =
      config::atomic_write(&receipt_path(paths, name), &serde_json::to_vec(&receipt)?)
    {
      let _ = process.kill();
      let _ = process.wait();
      let _ = fs::remove_file(&child.socket);
      return Err(error);
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    let readiness = loop {
      if !alive(&child) {
        break Err(anyhow::anyhow!("external node exited before readiness"));
      }
      if rpc(&child, run_id, revision, "health", Value::Null).is_ok() {
        break Ok(());
      }
      if Instant::now() >= deadline {
        break Err(anyhow::anyhow!("external node did not become ready"));
      }
      thread::sleep(Duration::from_millis(50));
    };
    if let Err(error) = readiness {
      let _ = process.kill();
      let _ = process.wait();
      if let Some(log) = &log {
        log.record(
          "error",
          "node_start_failed",
          &error.to_string(),
          json!({"pid":child.pid}),
        );
      }
      return Err(error);
    }
    if let Some(log) = &log {
      log.record(
        "info",
        "node_ready",
        "External node is ready",
        json!({"pid":child.pid}),
      );
    }
    monitor_child(
      process,
      child,
      run_id.to_owned(),
      revision.to_owned(),
      paths.clone(),
      name.to_owned(),
      log,
    );
  }
  Ok(())
}

pub(crate) fn stop(paths: &Paths, name: &str, run_id: &str, revision: &str) -> Result<()> {
  let Some(receipt) = read_receipt(paths, name)? else {
    return Ok(());
  };
  ensure!(
    receipt.run_id == run_id && receipt.revision == revision,
    "IsOS external child receipt has a stale fence"
  );
  let mut failures = Vec::new();
  for child in receipt.children.iter().rev() {
    let result = (|| -> Result<()> {
      if alive(child) {
        rpc(child, run_id, revision, "stop", Value::Null)?;
        let deadline = Instant::now() + Duration::from_secs(5);
        while alive(child) && Instant::now() < deadline {
          thread::sleep(Duration::from_millis(50));
        }
        ensure!(
          !alive(child),
          "external node Stop was acknowledged but child remains alive"
        );
      }
      let _ = fs::remove_file(&child.socket);
      Ok(())
    })();
    if let Some(log) = NodeLog::open(paths, name, run_id, &child.node_path) {
      let (level, code, message) = if result.is_ok() {
        ("info", "node_stopped", "External node stopped")
      } else {
        (
          "error",
          "node_stop_unconfirmed",
          "External node Stop could not be confirmed",
        )
      };
      log.record(level, code, message, json!({"pid":child.pid}));
    }
    if let Err(error) = result {
      failures.push(format!("{}: {error}", child.node_path));
    }
  }
  ensure!(failures.is_empty(), "{}", failures.join(", "));
  fs::remove_file(receipt_path(paths, name))?;
  Ok(())
}

pub(crate) fn status(paths: &Paths, name: &str, run_id: &str, revision: &str) -> Result<Value> {
  let Some(receipt) = read_receipt(paths, name)? else {
    return Ok(json!({"ready":true,"children":[]}));
  };
  ensure!(
    receipt.run_id == run_id && receipt.revision == revision,
    "IsOS external child receipt has a stale fence"
  );
  let mut children = Vec::with_capacity(receipt.children.len());
  for batch in receipt.children.chunks(8) {
    thread::scope(|scope| {
      let checks = batch
        .iter()
        .map(|child| {
          scope.spawn(move || {
            alive(child) && rpc(child, run_id, revision, "health", Value::Null).is_ok()
          })
        })
        .collect::<Vec<_>>();
      for (child, check) in batch.iter().zip(checks) {
        let ready = check.join().unwrap_or(false);
        children.push(json!({"id":child.node_path,"core":"isos","node_path":child.node_path,"node_type":child.node_type,"ready":ready,"state":if ready {"running"} else {"unavailable"},"restarts":0,"pid":child.pid}));
      }
    });
  }
  Ok(json!({"ready":children.iter().all(|child| child["ready"] == true),"children":children}))
}

pub(crate) fn request(
  paths: &Paths,
  name: &str,
  run_id: &str,
  revision: &str,
  node_path: &str,
  op: &str,
  payload: Value,
) -> Result<Value> {
  ensure!(
    matches!(
      op,
      "health"
        | "capabilities"
        | "input"
        | "read"
        | "call"
        | "action_send"
        | "action_status"
        | "action_cancel"
    ),
    "unsupported external node operation"
  );
  let child = selected_child(paths, name, run_id, revision, node_path)?;
  rpc(&child, run_id, revision, op, payload)
}

fn selected_child(
  paths: &Paths,
  name: &str,
  run_id: &str,
  revision: &str,
  node_path: &str,
) -> Result<Child> {
  let receipt = read_receipt(paths, name)?.context("IsOS external node is not running")?;
  ensure!(
    receipt.run_id == run_id && receipt.revision == revision,
    "IsOS external node request has a stale fence"
  );
  let child = receipt
    .children
    .into_iter()
    .find(|child| child.node_path == node_path)
    .context("IsOS external node was not started")?;
  ensure!(alive(&child), "IsOS external node exited");
  Ok(child)
}

/// Retain the process start identity and private socket for a Stop check.
pub(crate) struct WorkerExitWitness(Child);

impl WorkerExitWitness {
  pub(crate) fn pid(&self) -> u32 {
    self.0.pid
  }

  pub(crate) fn confirm_exit(self) -> Result<Value> {
    let child = self.0;
    ensure!(
      !alive(&child),
      "IsOS external node did not exit: {}",
      child.node_path
    );
    match fs::symlink_metadata(&child.socket) {
      Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
      Err(error) => return Err(error).context("could not inspect the stopped worker socket"),
      Ok(_) => anyhow::bail!(
        "IsOS external node socket was not removed: {}",
        child.node_path
      ),
    }
    Ok(json!({"node_path":child.node_path,"pid":child.pid,"exited":true,"socket_removed":true}))
  }
}

pub(crate) fn worker_exit_witness(
  paths: &Paths,
  name: &str,
  run_id: &str,
  revision: &str,
  node_path: &str,
) -> Result<WorkerExitWitness> {
  let child = selected_child(paths, name, run_id, revision, node_path)?;
  ensure!(
    fs::symlink_metadata(&child.socket)?.file_type().is_socket(),
    "IsOS external node has no private runtime socket: {node_path}"
  );
  Ok(WorkerExitWitness(child))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::domain::{packages::Receipt as PackageReceipt, registry::release::Release};

  /// Build the actual SDK example, then run this boundary qualification explicitly.
  #[test]
  #[ignore = "requires ISOS_SDK_EXAMPLE pointing to built isos_single_file"]
  fn typed_sdk_example_runs_through_owner() {
    let executable =
      std::env::var_os("ISOS_SDK_EXAMPLE").expect("build SDK example and set ISOS_SDK_EXAMPLE");
    let inventory = Command::new(&executable).arg("inspect").output().unwrap();
    assert!(inventory.status.success());
    let inventory: Value = serde_json::from_slice(&inventory.stdout).unwrap();
    let definition = inventory[0]["node_type"].clone();
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let root = temp.path().join("package");
    fs::create_dir_all(root.join("bin")).unwrap();
    fs::copy(executable, root.join("bin/node")).unwrap();
    let release: Release = serde_json::from_value(json!({
      "contract":"isos.package@v1","schema_version":"0.2.2","id":"example/isos-sdk","kind":"component","version":"0.2.3",
      "source_commit":"0123456789012345678901234567890123456789","assets":[],
      "node_contributions":{"node_types":[definition],"data_types":inventory[0]["data_types"],
        "processes":[{"node_type":"isos.ui.example.scale@v0.2","entrypoint":"bin/node","lifecycle_adapter":"unix-socket-v1","resources":[]}]}
    })).unwrap();
    let package = VerifiedPackage {
      root: root.clone(),
      store: root,
      release,
      sidecar: None,
      receipt: PackageReceipt {
        center: None,
        schema_version: 2,
        id: "example/isos-sdk".into(),
        version: "0.2.3".into(),
        source_commit: None,
        asset_sha256: None,
        local_link: None,
        source_checkout: None,
        source_kind: None,
        release_sha256: None,
        payload_sha256: None,
        sidecar_sha256: None,
        package_uuid: None,
        historical_attestation_sha256: None,
        dependency_aliases: Default::default(),
      },
    };
    let graph = crate::domain::graph::graph_contract::parse(include_bytes!(
      "../../../../../tests/fixtures/graph/isos-sdk.nodes.json"
    ))
    .unwrap()
    .value;
    let revision = "a".repeat(64);
    supports(&graph, std::slice::from_ref(&package)).unwrap();
    start(&paths, "default", &graph, "sdk-run", &revision, &[package]).unwrap();
    assert_eq!(
      status(&paths, "default", "sdk-run", &revision).unwrap()["ready"],
      true
    );
    let path = "isos/ui/example/scale";
    assert!(
      request(
        &paths,
        "default",
        "stale",
        &revision,
        path,
        "input",
        json!({"port":"sample","value":{"value":3.0}})
      )
      .is_err()
    );
    assert!(
      request(
        &paths,
        "default",
        "sdk-run",
        &revision,
        path,
        "input",
        json!({"port":"sample","value":{"value":"bad"}})
      )
      .is_err()
    );
    assert_eq!(
      status(&paths, "default", "sdk-run", &revision).unwrap()["ready"],
      true
    );
    request(
      &paths,
      "default",
      "sdk-run",
      &revision,
      path,
      "input",
      json!({"port":"sample","value":{"value":3.0}}),
    )
    .unwrap();
    assert_eq!(
      request(
        &paths,
        "default",
        "sdk-run",
        &revision,
        path,
        "read",
        json!({"port":"scaled","value":null})
      )
      .unwrap()["payload"],
      json!({"value":6.0})
    );
    assert!(stop(&paths, "default", "stale", &revision).is_err());
    stop(&paths, "default", "sdk-run", &revision).unwrap();
    assert!(!receipt_path(&paths, "default").exists());
    assert!(
      request(
        &paths,
        "default",
        "sdk-run",
        &revision,
        path,
        "read",
        json!({"port":"scaled","value":null})
      )
      .is_err()
    );
  }

  #[test]
  fn verified_external_child_runs_inputs_reads_and_stops() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let root = temp.path().join("package");
    fs::create_dir_all(root.join("bin")).unwrap();
    let entrypoint = root.join("bin/node");
    fs::write(&entrypoint, r#"#!/usr/bin/env python3
import json, os, socket
print('external fixture began', flush=True)
s = socket.socket(socket.AF_UNIX)
s.bind(os.environ['ISOS_NODE_SOCKET'])
s.listen(8)
value = {'count': 0}
if 'ISOS_NODE_SETTINGS' in os.environ:
    settings = json.loads(os.environ['ISOS_NODE_SETTINGS'])
    assert settings == {'instruction': '\u4f60\u597d'}, settings
    value = {'count': len(settings['instruction'])}
while True:
    c, _ = s.accept()
    with c:
        request = json.loads(c.makefile().readline())
        if request['op'] == 'input': value = request['payload']['value']
        reply = {'schema_version': 1,  'ok': not (request['op'] == 'health' and os.path.exists(os.environ['ISOS_NODE_SOCKET'] + '.unhealthy')), 'run_id': request['run_id'], 'revision': request['revision'], 'node_path': request['node_path'], 'payload': value}
        c.sendall((json.dumps(reply) + '\n').encode())
        if request['op'] == 'stop': break
s.close()
"#).unwrap();
    let mut permissions = fs::metadata(&entrypoint).unwrap().permissions();
    permissions.set_mode(0o700);
    fs::set_permissions(&entrypoint, permissions).unwrap();
    let release: Release = serde_json::from_value(json!({
      "contract":"island.package.release","schema_version":"0.2.0","id":"community/panel","kind":"program","version":"1.0.0","source_commit":"0123456789012345678901234567890123456789","assets":[],
      "node_contributions":{"node_types":[{"id":"isos.ui.community.panel@v0.2","implementation":{"kind":"external","interface":"isos.ui.external.v1","version":"1","lifecycle_adapter":"unix-socket-v1"}}],
      "processes":[{"node_type":"isos.ui.community.panel@v0.2","entrypoint":"bin/node","lifecycle_adapter":"unix-socket-v1","resources":[]}]}
    })).unwrap();
    let package = VerifiedPackage {
      root: root.clone(),
      store: root,
      release,
      receipt: PackageReceipt {
        center: None,
        schema_version: 2,
        id: "community/panel".into(),
        version: "1.0.0".into(),
        source_commit: None,
        asset_sha256: None,
        local_link: None,
        source_checkout: None,
        source_kind: None,
        release_sha256: None,
        payload_sha256: None,
        sidecar_sha256: None,
        package_uuid: None,
        historical_attestation_sha256: None,
        dependency_aliases: Default::default(),
      },
      sidecar: None,
    };
    let graph: Value = serde_json::from_str(r#"{"version":"0.2.1","cores":{"isos":{"layers":{"ui":{"groups":{"community":{"nodes":{"panel":{"id":"panel","node_type":"isos.ui.community.panel@v0.2","package":{"id":"community/panel","version":"1.0.0"}}}}}}}}}}"#).unwrap();
    supports(&graph, &[package]).unwrap();
    let mut packages = [VerifiedPackage { root: temp.path().join("package"), store: temp.path().join("package"), release: serde_json::from_value(json!({
      "contract":"island.package.release","schema_version":"0.2.0","id":"community/panel","kind":"program","version":"1.0.0","source_commit":"0123456789012345678901234567890123456789","assets":[],
      "node_contributions":{"node_types":[{"id":"isos.ui.community.panel@v0.2","implementation":{"kind":"external","interface":"isos.ui.external.v1","version":"1","lifecycle_adapter":"unix-socket-v1"}}],
      "processes":[{"node_type":"isos.ui.community.panel@v0.2","entrypoint":"bin/node","lifecycle_adapter":"unix-socket-v1","resources":[]}]}
    })).unwrap(), receipt: PackageReceipt { center: None, schema_version: 2, id: "community/panel".into(), version: "1.0.0".into(), source_commit: None, asset_sha256: None, local_link: None, source_checkout: None, source_kind: None, release_sha256: None, payload_sha256: None, sidecar_sha256: None, package_uuid: None, historical_attestation_sha256: None, dependency_aliases: Default::default() }, sidecar: None }];
    let mut peer_graph = graph.clone();
    let nodes = &mut peer_graph["cores"]["isos"]["layers"]["ui"]["groups"]["community"]["nodes"];
    nodes["peer"] = nodes["panel"].clone();
    nodes["peer"]["id"] = json!("peer");
    start(
      &paths,
      "default",
      &peer_graph,
      "r1",
      &"a".repeat(64),
      &packages,
    )
    .unwrap();
    assert_eq!(
      status(&paths, "default", "r1", &"a".repeat(64)).unwrap()["ready"],
      true
    );
    let log_dir = crate::runtime::logs::directory(&paths, "default").unwrap();
    let wait_for = |code: &str| {
      let deadline = Instant::now() + Duration::from_secs(6);
      loop {
        let raw = fs::read_to_string(log_dir.join("isos.jsonl")).unwrap_or_default();
        if raw
          .lines()
          .filter_map(|line| serde_json::from_str::<Value>(line).ok())
          .any(|entry| {
            entry["event_code"] == code
              && entry["run_id"] == "r1"
              && entry["node_path"] == "/cores/isos/layers/ui/groups/community/nodes/panel"
          })
        {
          break;
        }
        assert!(Instant::now() < deadline, "missing {code} in {raw}");
        thread::sleep(Duration::from_millis(20));
      }
    };
    wait_for("external_node_output");
    let receipt = read_receipt(&paths, "default").unwrap().unwrap();
    let unhealthy = receipt.children[0].socket.with_extension("sock.unhealthy");
    fs::write(&unhealthy, b"").unwrap();
    wait_for("node_health_unavailable");
    let process_status = status(&paths, "default", "r1", &"a".repeat(64)).unwrap();
    assert_eq!(process_status["ready"], false);
    assert_eq!(process_status["children"][1]["ready"], true);
    assert_eq!(
      request(
        &paths,
        "default",
        "r1",
        &"a".repeat(64),
        "isos/ui/community/peer",
        "read",
        json!({"port":"state","value":null}),
      )
      .unwrap()["payload"]["count"],
      0
    );
    fs::remove_file(unhealthy).unwrap();
    wait_for("node_health_recovered");
    let node_path = "isos/ui/community/panel";
    request(
      &paths,
      "default",
      "r1",
      &"a".repeat(64),
      node_path,
      "input",
      json!({"port":"command","value":{"count":7}}),
    )
    .unwrap();
    assert_eq!(
      request(
        &paths,
        "default",
        "r1",
        &"a".repeat(64),
        node_path,
        "read",
        json!({"port":"state","value":null})
      )
      .unwrap()["payload"]["count"],
      7
    );
    assert!(
      request(
        &paths,
        "default",
        "old",
        &"a".repeat(64),
        node_path,
        "read",
        Value::Null
      )
      .is_err()
    );
    stop(&paths, "default", "r1", &"a".repeat(64)).unwrap();
    assert!(!receipt_path(&paths, "default").exists());
    packages[0].release.schema_version = "0.2.2".into();
    let definition = &mut packages[0]
      .release
      .node_contributions
      .as_mut()
      .unwrap()
      .node_types[0];
    definition["settings"] = json!([{"name":"instruction","data_type":"string","required":false,"description":"Instruction","default":"你好"}]);
    definition["extensions"] = json!([{"id":"isos.node.string_constraints","version":"1","kind":"validation","required":true,"config":{"settings":{"instruction":{"max_length":2}}}}]);
    let mut invalid = graph.clone();
    invalid["cores"]["isos"]["layers"]["ui"]["groups"]["community"]["nodes"]["panel"]["settings"] =
      json!({"instruction":"too long"});
    assert!(
      start(
        &paths,
        "default",
        &invalid,
        "r2",
        &"b".repeat(64),
        &packages
      )
      .is_err()
    );
    assert!(!receipt_path(&paths, "default").exists());
    start(&paths, "default", &graph, "r2", &"b".repeat(64), &packages).unwrap();
    assert_eq!(
      request(
        &paths,
        "default",
        "r2",
        &"b".repeat(64),
        node_path,
        "read",
        json!({"port":"state","value":null})
      )
      .unwrap()["payload"]["count"],
      2
    );
    stop(&paths, "default", "r2", &"b".repeat(64)).unwrap();

    // A child can exit before Stop. Its owned socket must still be removed.
    let stale_socket = paths.runtime.join("stale-external.sock");
    let listener = std::os::unix::net::UnixListener::bind(&stale_socket).unwrap();
    let stale = Receipt {
      run_id: "r2".into(),
      revision: "b".repeat(64),
      children: vec![Child {
        node_path: node_path.into(),
        node_type: "isos.ui.community.panel@v0.2".into(),
        pid: 0,
        start_ticks: 0,
        socket: stale_socket.clone(),
      }],
    };
    config::atomic_write(
      &receipt_path(&paths, "default"),
      &serde_json::to_vec(&stale).unwrap(),
    )
    .unwrap();
    stop(&paths, "default", "r2", &"b".repeat(64)).unwrap();
    drop(listener);
    assert!(!stale_socket.exists());

    // An immediately exiting child cannot leave a live process or a stuck socket.
    fs::write(&entrypoint, b"#!/bin/sh\nexit 0\n").unwrap();
    assert!(start(&paths, "default", &graph, "r3", &"c".repeat(64), &packages).is_err());
    let receipt = read_receipt(&paths, "default").unwrap().unwrap();
    assert!(receipt.children.iter().all(|child| !alive(child)));
    stop(&paths, "default", "r3", &"c".repeat(64)).unwrap();
    assert!(!receipt_path(&paths, "default").exists());
  }
}
