//! Durable admission for package v2 actuators. One dispatcher belongs to one
//! IsOS deployment generation; the owner supplies the exact graph bindings.
use std::{
  collections::{BTreeMap, BTreeSet},
  fs::{File, OpenOptions},
  io::{BufRead, BufReader, Write},
  os::unix::{
    fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    io::AsRawFd,
  },
  path::{Path, PathBuf},
  sync::Mutex,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::dispatcher_contract::{ExternalBinding, ExternalOutcome, ExternalResult};

const MAX_RECORD: usize = 4 * 1024;
const MAX_COMMANDS: usize = 4096;
const MAX_COMMAND_ID: usize = 128;

#[derive(Serialize, Deserialize)]
struct Record {
  run_id: String,
  revision: String,
  #[serde(default)]
  robot_id: String,
  #[serde(default)]
  dispatcher_id: String,
  #[serde(default)]
  part_port: String,
  command_id: String,
  node: String,
  port: String,
  payload_digest: String,
  phase: String,
  result: Option<ExternalResult>,
}

enum DeliveryFailure {
  Rejected(String),
  Unknown(String),
}
impl From<String> for DeliveryFailure {
  fn from(reason: String) -> Self {
    Self::Unknown(reason)
  }
}

struct Inner {
  file: File,
  seen: BTreeMap<String, (String, String, String, String, ExternalResult)>,
  closed: bool,
  unknown: bool,
}

pub struct ExternalDispatcher {
  run_id: String,
  revision: String,
  robot_id: String,
  dispatcher_id: String,
  bindings: BTreeSet<(String, String)>,
  inner: Mutex<Inner>,
}

pub fn serve_worker() -> Result<(), String> {
  let stdin = std::io::stdin();
  let mut input = BufReader::new(stdin.lock());
  let mut line = String::new();
  input
    .read_line(&mut line)
    .map_err(|error| error.to_string())?;
  let init: Value = serde_json::from_str(&line).map_err(|error| error.to_string())?;
  if init["op"] != "init" {
    return Err("dispatcher init required".into());
  }
  let str_field = |key| init[key].as_str().unwrap_or("").to_owned();
  let worker_socket = PathBuf::from(str_field("worker_socket"));
  let mock_worker_socket = init["mock_worker_socket"].as_str().map(PathBuf::from);
  let token = str_field("admission_token");
  let trusted_mock_nodes: BTreeSet<String> = init["trusted_mock_nodes"]
    .as_array()
    .into_iter()
    .flatten()
    .filter_map(|node| node.as_str().map(str::to_owned))
    .collect();
  let bindings: Vec<ExternalBinding> = init["bindings"]
    .as_array()
    .ok_or("invalid bindings")?
    .iter()
    .map(|binding| ExternalBinding {
      node: binding["node"].as_str().unwrap_or("").into(),
      port: binding["port"].as_str().unwrap_or("").into(),
    })
    .collect();
  let part_ports: BTreeMap<(String, String), String> = init["bindings"]
    .as_array()
    .ok_or("invalid bindings")?
    .iter()
    .map(|binding| {
      (
        (
          binding["node"].as_str().unwrap_or("").into(),
          binding["port"].as_str().unwrap_or("").into(),
        ),
        binding["part_port"].as_str().unwrap_or("").into(),
      )
    })
    .collect();
  let dispatcher = ExternalDispatcher::open_scoped(
    Path::new(init["journal"].as_str().unwrap_or("")),
    &str_field("run_id"),
    &str_field("revision"),
    &str_field("robot_id"),
    &str_field("dispatcher_id"),
    bindings,
  )?;
  println!(
    "{}",
    serde_json::json!({"ok":true,"uncertain":dispatcher.uncertain()})
  );
  loop {
    line.clear();
    if input
      .read_line(&mut line)
      .map_err(|error| error.to_string())?
      == 0
    {
      break;
    }
    if line.len() > 1024 * 1024 {
      return Err("dispatcher request too large".into());
    }
    let request: Value = serde_json::from_str(&line).map_err(|error| error.to_string())?;
    let reply = if request["op"] == "close" {
      serde_json::json!({"ok":dispatcher.close().is_ok()})
    } else if request["op"] == "submit" {
      let command_id = request["command_id"].as_str().unwrap_or("");
      let node = request["node"].as_str().unwrap_or("");
      let port = request["port"].as_str().unwrap_or("");
      let part_port = request["part_port"].as_str().unwrap_or("");
      if part_ports
        .get(&(node.to_owned(), port.to_owned()))
        .is_none_or(|expected| expected != part_port)
      {
        println!(
          "{}",
          serde_json::json!({"command_id":command_id,"outcome":"rejected","reason":"invalid dispatcher part port"})
        );
        continue;
      }
      serde_json::to_value(dispatcher.submit_part_with_failure(
        command_id,
        node,
        port,
        part_port,
        &request["raw_payload"],
        || {
          let mut body = request["body"].clone();
          body["admission_token"] = serde_json::json!(token);
          if let Some(deadline) = body
            .as_object_mut()
            .and_then(|fields| fields.remove("deadline_monotonic_ns"))
          {
            let now =
              island_foundation::time::monotonic_now_ns().map_err(DeliveryFailure::Rejected)?;
            if deadline.as_u64().is_none_or(|end| now >= end) {
              return Err(DeliveryFailure::Rejected(
                "command deadline expired before release".into(),
              ));
            }
          }
          let target_socket = if node.starts_with("eos/hardware/mock/") {
            mock_worker_socket.as_ref().unwrap_or(&worker_socket)
          } else {
            &worker_socket
          };
          let reply = crate::native_worker_exchange::exchange(target_socket, &body)?;
          let result = reply["outputs"].as_array().and_then(|outputs| {
            let mut results = outputs.iter().filter(|output| {
              output["node"] == node && output["output"]["port"] == "command_result"
            });
            let result = results.next()?;
            results
              .next()
              .is_none()
              .then_some(&result["output"]["payload"])
          });
          if reply["ok"] == true
            && result.is_some_and(|result| {
              result["accepted"] == true
                && result
                  .get("status")
                  .is_none_or(|status| status == "succeeded")
            })
          {
            Ok(())
          } else if let Some(result) = result.filter(|result| {
            reply["ok"] == true
              && result["status"] == "failed"
              && matches!(
                result["error"]["code"].as_str(),
                Some(
                  "invalid_command"
                    | "invalid_movement"
                    | "invalid_pose"
                    | "out_of_range"
                    | "unreachable"
                )
              )
          }) {
            Err(DeliveryFailure::Rejected(
              result["error"]["message"]
                .as_str()
                .unwrap_or("command rejected")
                .into(),
            ))
          } else if trusted_mock_nodes.contains(node)
            && reply["ok"] == false
            && matches!(
              reply["error"].as_str(),
              Some(
                "command_invalid"
                  | "joint_names_invalid"
                  | "joint_limit"
                  | "monitor_unavailable"
                  | "stopping"
              )
            )
          {
            Err(DeliveryFailure::Rejected(
              reply["error"].as_str().unwrap_or("command_invalid").into(),
            ))
          } else {
            Err(DeliveryFailure::Unknown(
              result
                .and_then(|result| result["error"]["message"].as_str())
                .or_else(|| reply["error"].as_str())
                .unwrap_or("command outcome unknown")
                .into(),
            ))
          }
        },
      ))
      .map_err(|error| error.to_string())?
    } else {
      serde_json::json!({"ok":false})
    };
    println!("{reply}");
  }
  Ok(())
}

fn valid_id(value: &str) -> bool {
  !value.is_empty()
    && value.len() <= MAX_COMMAND_ID
    && value
      .bytes()
      .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
}
fn append(inner: &mut Inner, record: &Record) -> Result<(), String> {
  let mut bytes = serde_json::to_vec(record).map_err(|e| e.to_string())?;
  if bytes.len() > MAX_RECORD {
    return Err("dispatcher record too large".into());
  }
  bytes.push(b'\n');
  inner.file.write_all(&bytes).map_err(|e| e.to_string())?;
  inner.file.sync_all().map_err(|e| e.to_string())
}
impl ExternalDispatcher {
  #[cfg(test)]
  pub fn open(
    path: &Path,
    run_id: &str,
    revision: &str,
    bindings: Vec<ExternalBinding>,
  ) -> Result<Self, String> {
    Self::open_scoped(path, run_id, revision, "", "", bindings)
  }
  pub fn open_scoped(
    path: &Path,
    run_id: &str,
    revision: &str,
    robot_id: &str,
    dispatcher_id: &str,
    bindings: Vec<ExternalBinding>,
  ) -> Result<Self, String> {
    if !valid_id(run_id)
      || (robot_id.is_empty() != dispatcher_id.is_empty())
      || (!robot_id.is_empty() && (!valid_id(robot_id) || !valid_id(dispatcher_id)))
      || revision.len() != 64
      || !revision
        .bytes()
        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
      || !path.is_absolute()
    {
      return Err("invalid dispatcher generation".into());
    }
    let mut allowed = BTreeSet::new();
    for binding in bindings {
      if !binding.node.starts_with("eos/")
        || binding.port.is_empty()
        || !allowed.insert((binding.node, binding.port))
      {
        return Err("invalid or duplicate external binding".into());
      }
    }
    if allowed.is_empty() {
      return Err("empty external bindings".into());
    }
    let file = OpenOptions::new()
      .create(true)
      .append(true)
      .read(true)
      .mode(0o600)
      .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
      .open(path)
      .map_err(|e| e.to_string())?;
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    if !metadata.file_type().is_file()
      || metadata.nlink() != 1
      || metadata.uid() != unsafe { libc::geteuid() }
      || metadata.permissions().mode() & 0o077 != 0
      || metadata.len() > (MAX_RECORD * MAX_COMMANDS * 2) as u64
    {
      return Err("unsafe dispatcher journal path".into());
    }
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
      return Err("dispatcher journal already owned".into());
    }
    let parent = path.parent().ok_or("dispatcher journal parent missing")?;
    File::open(parent)
      .and_then(|dir| dir.sync_all())
      .map_err(|e| e.to_string())?;
    let mut seen = BTreeMap::new();
    let mut pending = BTreeSet::new();
    let mut closed = false;
    let mut unknown = false;
    let reader = file.try_clone().map_err(|e| e.to_string())?;
    let mut record_count = 0usize;
    for line in BufReader::new(reader).lines() {
      record_count += 1;
      if record_count > MAX_COMMANDS * 2 + 1 {
        return Err("dispatcher journal record limit exceeded".into());
      }
      let line = line.map_err(|e| e.to_string())?;
      if line.len() > MAX_RECORD {
        return Err("dispatcher journal record too large".into());
      }
      let record: Record = serde_json::from_str(&line).map_err(|e| e.to_string())?;
      if record.run_id != run_id
        || record.revision != revision
        || record.robot_id != robot_id
        || record.dispatcher_id != dispatcher_id
      {
        return Err("dispatcher journal generation mismatch".into());
      }
      if record.phase == "prepared" {
        pending.insert(record.command_id.clone());
      } else if record.phase == "closed" {
        closed = true;
      } else if record.phase == "result" {
        pending.remove(&record.command_id);
        let result = record.result.ok_or("missing dispatcher result")?;
        unknown |= result.outcome == ExternalOutcome::Unknown;
        seen.insert(
          record.command_id,
          (
            record.node,
            record.port,
            record.part_port,
            record.payload_digest,
            result,
          ),
        );
      } else {
        return Err("invalid dispatcher journal phase".into());
      }
    }
    Ok(Self {
      run_id: run_id.into(),
      revision: revision.into(),
      robot_id: robot_id.into(),
      dispatcher_id: dispatcher_id.into(),
      bindings: allowed,
      inner: Mutex::new(Inner {
        file,
        seen,
        closed,
        unknown: unknown || !pending.is_empty(),
      }),
    })
  }
  #[cfg(test)]
  pub fn submit<F>(
    &self,
    command_id: &str,
    node: &str,
    port: &str,
    payload: &Value,
    deliver: F,
  ) -> ExternalResult
  where
    F: FnOnce() -> Result<(), String>,
  {
    self.submit_part(command_id, node, port, "", payload, deliver)
  }
  #[cfg(test)]
  pub fn submit_part<F>(
    &self,
    command_id: &str,
    node: &str,
    port: &str,
    part_port: &str,
    payload: &Value,
    deliver: F,
  ) -> ExternalResult
  where
    F: FnOnce() -> Result<(), String>,
  {
    self.submit_part_with_failure(command_id, node, port, part_port, payload, || {
      deliver().map_err(DeliveryFailure::Unknown)
    })
  }
  fn submit_part_with_failure<F>(
    &self,
    command_id: &str,
    node: &str,
    port: &str,
    part_port: &str,
    payload: &Value,
    deliver: F,
  ) -> ExternalResult
  where
    F: FnOnce() -> Result<(), DeliveryFailure>,
  {
    let rejected = |reason: &str| ExternalResult {
      command_id: command_id.into(),
      outcome: ExternalOutcome::Rejected,
      reason: Some(reason.into()),
    };
    let Ok(payload_bytes) = serde_json::to_vec(payload) else {
      return rejected("invalid command payload");
    };
    if payload_bytes.len() > 64 * 1024 {
      return rejected("command payload too large");
    }
    let payload_digest = format!("{:x}", Sha256::digest(&payload_bytes));
    if !valid_id(command_id)
      || !self.bindings.contains(&(node.to_owned(), port.to_owned()))
      || payload.is_null()
    {
      return rejected("invalid command identity or binding");
    }
    let Ok(mut inner) = self.inner.lock() else {
      return rejected("dispatcher lock poisoned");
    };
    if let Some((old_node, old_port, old_part, old_digest, result)) = inner.seen.get(command_id) {
      return if old_node == node
        && old_port == port
        && old_part == part_port
        && old_digest == &payload_digest
      {
        result.clone()
      } else {
        rejected("command ID reused for another binding")
      };
    }
    if inner.closed || inner.unknown {
      return rejected("dispatcher admission closed");
    }
    if inner.seen.len() >= MAX_COMMANDS {
      return rejected("dispatcher command limit reached");
    }
    let prepared = Record {
      run_id: self.run_id.clone(),
      revision: self.revision.clone(),
      robot_id: self.robot_id.clone(),
      dispatcher_id: self.dispatcher_id.clone(),
      part_port: part_port.into(),
      command_id: command_id.into(),
      node: node.into(),
      port: port.into(),
      payload_digest: payload_digest.clone(),
      phase: "prepared".into(),
      result: None,
    };
    if append(&mut inner, &prepared).is_err() {
      inner.unknown = true;
      return rejected("dispatcher reservation durability failed");
    }
    let result = match deliver() {
      Ok(()) => ExternalResult {
        command_id: command_id.into(),
        outcome: ExternalOutcome::Completed,
        reason: None,
      },
      Err(failure) => {
        let (outcome, reason) = match failure {
          DeliveryFailure::Rejected(reason) => (ExternalOutcome::Rejected, reason),
          DeliveryFailure::Unknown(reason) => (ExternalOutcome::Unknown, reason),
        };
        ExternalResult {
          command_id: command_id.into(),
          outcome,
          reason: Some(reason),
        }
      }
    };
    let finished = Record {
      phase: "result".into(),
      result: Some(result.clone()),
      ..prepared
    };
    if append(&mut inner, &finished).is_err() {
      inner.unknown = true;
      return ExternalResult {
        command_id: command_id.into(),
        outcome: ExternalOutcome::Unknown,
        reason: Some("dispatcher result durability failed".into()),
      };
    }
    if result.outcome == ExternalOutcome::Unknown {
      inner.unknown = true;
    }
    inner.seen.insert(
      command_id.into(),
      (
        node.into(),
        port.into(),
        part_port.into(),
        payload_digest,
        result.clone(),
      ),
    );
    result
  }
  pub fn close(&self) -> Result<(), String> {
    let mut inner = self.inner.lock().map_err(|_| "dispatcher lock poisoned")?;
    if inner.closed {
      return Ok(());
    }
    inner.closed = true;
    let record = Record {
      run_id: self.run_id.clone(),
      revision: self.revision.clone(),
      robot_id: self.robot_id.clone(),
      dispatcher_id: self.dispatcher_id.clone(),
      part_port: String::new(),
      command_id: "stop".into(),
      node: String::new(),
      port: String::new(),
      payload_digest: String::new(),
      phase: "closed".into(),
      result: None,
    };
    append(&mut inner, &record)
  }
  pub fn uncertain(&self) -> bool {
    self.inner.lock().map_or(true, |inner| inner.unknown)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn opaque_worker_error_cannot_claim_proven_rejection() {
    let dir = tempfile::tempdir().unwrap();
    let dispatcher = ExternalDispatcher::open(
      &dir.path().join("journal"),
      "run",
      &"a".repeat(64),
      vec![ExternalBinding {
        node: "eos/hardware/base/b".into(),
        port: "command".into(),
      }],
    )
    .unwrap();
    let result = dispatcher.submit(
      "cmd",
      "eos/hardware/base/b",
      "command",
      &serde_json::json!({}),
      || Err("rejected:joint_limit".into()),
    );
    assert_eq!(result.outcome, ExternalOutcome::Unknown);
    assert_eq!(result.reason.as_deref(), Some("rejected:joint_limit"));
    assert!(dispatcher.uncertain());
  }
  #[test]
  fn durable_admission_dedup_and_stop() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("journal");
    let rev = "a".repeat(64);
    let binding = ExternalBinding {
      node: "eos/hardware/base/b".into(),
      port: "command".into(),
    };
    let dispatcher = ExternalDispatcher::open(&path, "run", &rev, vec![binding.clone()]).unwrap();
    let mut calls = 0;
    assert_eq!(
      dispatcher
        .submit(
          "cmd",
          "eos/hardware/base/b",
          "command",
          &serde_json::json!({}),
          || {
            calls += 1;
            Ok(())
          }
        )
        .outcome,
      ExternalOutcome::Completed
    );
    assert_eq!(
      dispatcher
        .submit(
          "cmd",
          "eos/hardware/base/b",
          "command",
          &serde_json::json!({}),
          || {
            calls += 1;
            Ok(())
          }
        )
        .outcome,
      ExternalOutcome::Completed
    );
    assert_eq!(calls, 1);
    assert_eq!(
      dispatcher
        .submit(
          "cmd",
          "eos/hardware/base/b",
          "command",
          &serde_json::json!({"changed":true}),
          || {
            calls += 1;
            Ok(())
          }
        )
        .outcome,
      ExternalOutcome::Rejected
    );
    assert_eq!(calls, 1);
    assert_eq!(
      dispatcher
        .submit(
          "cmd",
          "eos/hardware/base/b",
          "other",
          &serde_json::json!({}),
          || Ok(())
        )
        .outcome,
      ExternalOutcome::Rejected
    );
    dispatcher.close().unwrap();
    assert_eq!(
      dispatcher
        .submit(
          "next",
          "eos/hardware/base/b",
          "command",
          &serde_json::json!({}),
          || Ok(())
        )
        .outcome,
      ExternalOutcome::Rejected
    );
    drop(dispatcher);
    let reopened = ExternalDispatcher::open(&path, "run", &rev, vec![binding]).unwrap();
    assert_eq!(
      reopened
        .submit(
          "next",
          "eos/hardware/base/b",
          "command",
          &serde_json::json!({}),
          || Ok(())
        )
        .outcome,
      ExternalOutcome::Rejected
    );
  }
  #[test]
  fn ambiguous_delivery_inhibits_following_commands() {
    let dir = tempfile::tempdir().unwrap();
    let rev = "a".repeat(64);
    let dispatcher = ExternalDispatcher::open(
      &dir.path().join("journal"),
      "run",
      &rev,
      vec![ExternalBinding {
        node: "eos/hardware/base/b".into(),
        port: "command".into(),
      }],
    )
    .unwrap();
    assert_eq!(
      dispatcher
        .submit(
          "cmd",
          "eos/hardware/base/b",
          "command",
          &serde_json::json!({}),
          || Err("timeout".into())
        )
        .outcome,
      ExternalOutcome::Unknown
    );
    assert!(dispatcher.uncertain());
    assert_eq!(
      dispatcher
        .submit(
          "next",
          "eos/hardware/base/b",
          "command",
          &serde_json::json!({}),
          || Ok(())
        )
        .outcome,
      ExternalOutcome::Rejected
    );
  }
  #[test]
  fn journal_symlink_and_concurrent_owner_are_rejected() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let rev = "a".repeat(64);
    let binding = ExternalBinding {
      node: "eos/hardware/base/b".into(),
      port: "command".into(),
    };
    let target = dir.path().join("target");
    File::create(&target).unwrap();
    let link = dir.path().join("link");
    symlink(&target, &link).unwrap();
    assert!(ExternalDispatcher::open(&link, "run", &rev, vec![binding.clone()]).is_err());
    let path = dir.path().join("journal");
    let first = ExternalDispatcher::open(&path, "run", &rev, vec![binding.clone()]).unwrap();
    assert!(ExternalDispatcher::open(&path, "run", &rev, vec![binding]).is_err());
    drop(first);
  }
}
