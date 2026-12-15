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
  #[serde(default, skip_serializing_if = "Option::is_none")]
  lease_until_ns: Option<u64>,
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
  leases: BTreeMap<String, u64>,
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
  let deliver = |request: &Value| {
    let node = request["node"].as_str().unwrap_or("");
    let mut body = request["body"].clone();
    if let Some(fields) = body.as_object_mut() {
      fields.remove("dispatcher_hold_ms");
    }
    body["admission_token"] = serde_json::json!(token);
    if let Some(deadline) = body
      .as_object_mut()
      .and_then(|fields| fields.remove("deadline_monotonic_ns"))
    {
      let now = island_foundation::time::monotonic_now_ns().map_err(DeliveryFailure::Rejected)?;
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
      let mut results = outputs
        .iter()
        .filter(|output| output["node"] == node && output["output"]["port"] == "command_result");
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
  };
  let valid_part = |request: &Value| {
    let node = request["node"].as_str().unwrap_or("");
    let port = request["port"].as_str().unwrap_or("");
    let part = request["part_port"].as_str().unwrap_or("");
    part_ports
      .get(&(node.to_owned(), port.to_owned()))
      .is_some_and(|expected| expected == part)
  };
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
    } else if request["op"] == "submit_step" {
      let actions = request["actions"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
      if actions.iter().all(valid_part) {
        serde_json::to_value(dispatcher.submit_step(
          request["step_id"].as_str().unwrap_or(""),
          actions,
          &deliver,
        ))
        .map_err(|error| error.to_string())?
      } else {
        serde_json::json!({"outcome":"rejected","error":"invalid dispatcher step part","actions":[]})
      }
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
        action_hold_ms(&request),
        || deliver(&request),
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
fn action_hold_ms(request: &Value) -> u64 {
  request["body"]["dispatcher_hold_ms"]
    .as_u64()
    .or_else(|| request["raw_payload"]["lease_ms"].as_u64())
    .unwrap_or(0)
}

fn part_is_leased(inner: &Inner, node: &str) -> bool {
  inner.leases.get(node).is_some_and(|deadline| {
    island_foundation::time::monotonic_now_ns().map_or(true, |now| now < *deadline)
  })
}

fn record_part_lease(
  inner: &mut Inner,
  node: &str,
  hold_ms: u64,
  result: &mut ExternalResult,
) -> Option<u64> {
  if hold_ms == 0 || result.outcome != ExternalOutcome::Completed {
    return None;
  }
  let deadline = match island_foundation::time::monotonic_now_ns() {
    Ok(now) => now.saturating_add(hold_ms.saturating_mul(1_000_000)),
    Err(_) => {
      result.outcome = ExternalOutcome::Unknown;
      result.reason = Some("movement lease could not be fenced".into());
      u64::MAX
    }
  };
  inner.leases.insert(node.to_owned(), deadline);
  Some(deadline)
}
fn step_outcome(actions: Vec<ExternalResult>) -> Value {
  let (outcome, error) = if actions
    .iter()
    .all(|action| action.outcome == ExternalOutcome::Completed)
  {
    ("completed", None)
  } else if actions
    .iter()
    .all(|action| action.outcome == ExternalOutcome::Rejected)
  {
    ("rejected", Some("dispatcher step rejected"))
  } else {
    (
      "outcome_unknown",
      Some("dispatcher step partially completed or outcome unknown"),
    )
  };
  serde_json::json!({"outcome":outcome,"error":error,"actions":actions})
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
    let mut leases = BTreeMap::new();
    let mut pending = BTreeSet::new();
    let mut step_results = BTreeMap::<String, (bool, bool)>::new();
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
      } else if matches!(record.phase.as_str(), "result" | "step_result") {
        pending.remove(&record.command_id);
        let result = record.result.ok_or("missing dispatcher result")?;
        if let Some(deadline) = record.lease_until_ns {
          leases.insert(record.node.clone(), deadline);
        }
        unknown |= result.outcome == ExternalOutcome::Unknown;
        if record.phase == "step_result" {
          let summary = step_results
            .entry(record.payload_digest.clone())
            .or_default();
          summary.0 |= result.outcome == ExternalOutcome::Completed;
          summary.1 |= result.outcome == ExternalOutcome::Rejected;
        }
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
    unknown |= step_results
      .values()
      .any(|(completed, rejected)| *completed && *rejected);
    Ok(Self {
      run_id: run_id.into(),
      revision: revision.into(),
      robot_id: robot_id.into(),
      dispatcher_id: dispatcher_id.into(),
      bindings: allowed,
      inner: Mutex::new(Inner {
        file,
        seen,
        leases,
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
    self.submit_part_with_failure(
      command_id,
      node,
      port,
      part_port,
      payload,
      payload["lease_ms"].as_u64().unwrap_or(0),
      || deliver().map_err(DeliveryFailure::Unknown),
    )
  }
  #[allow(clippy::too_many_arguments)]
  fn submit_part_with_failure<F>(
    &self,
    command_id: &str,
    node: &str,
    port: &str,
    part_port: &str,
    payload: &Value,
    hold_ms: u64,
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
    if part_is_leased(&inner, node) {
      return rejected("dispatcher part still has an active movement lease");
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
      lease_until_ns: None,
    };
    if append(&mut inner, &prepared).is_err() {
      inner.unknown = true;
      return rejected("dispatcher reservation durability failed");
    }
    let mut result = match deliver() {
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
    let lease_until_ns = record_part_lease(&mut inner, node, hold_ms, &mut result);
    let finished = Record {
      phase: "result".into(),
      result: Some(result.clone()),
      lease_until_ns,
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
  /// Reserve the full disjoint step before releasing any part. The runner
  /// waits for every adapter result before accepting another step.
  fn submit_step<F>(&self, step_id: &str, actions: &[Value], deliver: &F) -> Value
  where
    F: Fn(&Value) -> Result<(), DeliveryFailure> + Sync,
  {
    let rejected =
      |error: &str| serde_json::json!({"outcome":"rejected","error":error,"actions":[]});
    let unknown =
      |error: &str| serde_json::json!({"outcome":"outcome_unknown","error":error,"actions":[]});
    if !valid_id(step_id) || !(1..=16).contains(&actions.len()) {
      return rejected("invalid dispatcher step size");
    }
    let Ok(mut inner) = self.inner.lock() else {
      return unknown("dispatcher lock poisoned");
    };
    let signature = serde_json::json!([
      step_id,
      actions
        .iter()
        .map(|a| serde_json::json!([
          a["command_id"],
          a["node"],
          a["port"],
          a["part_port"],
          a["raw_payload"]
        ]))
        .collect::<Vec<_>>()
    ]);
    let digest = format!("{:x}", Sha256::digest(signature.to_string().as_bytes()));
    let mut nodes = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut records = Vec::with_capacity(actions.len());
    let mut replay = Vec::new();
    for action in actions {
      let id = action["command_id"].as_str().unwrap_or("");
      let node = action["node"].as_str().unwrap_or("");
      let port = action["port"].as_str().unwrap_or("");
      let part = action["part_port"].as_str().unwrap_or("");
      if !valid_id(id)
        || !ids.insert(id)
        || !nodes.insert(node)
        || !self.bindings.contains(&(node.to_owned(), port.to_owned()))
        || action["raw_payload"].is_null()
      {
        return rejected("invalid or overlapping dispatcher step action");
      }
      let Ok(payload) = serde_json::to_vec(&action["raw_payload"]) else {
        return rejected("invalid step action payload");
      };
      if payload.len() > 64 * 1024 {
        return rejected("step action payload too large");
      }
      if let Some((old_node, old_port, old_part, old_digest, result)) = inner.seen.get(id) {
        if (node, port, part, digest.as_str())
          != (
            old_node.as_str(),
            old_port.as_str(),
            old_part.as_str(),
            old_digest.as_str(),
          )
        {
          return rejected("step action ID reused for another command");
        }
        replay.push(result.clone());
      }
      records.push(Record {
        run_id: self.run_id.clone(),
        revision: self.revision.clone(),
        robot_id: self.robot_id.clone(),
        dispatcher_id: self.dispatcher_id.clone(),
        part_port: part.into(),
        command_id: id.into(),
        node: node.into(),
        port: port.into(),
        payload_digest: digest.clone(),
        phase: "prepared".into(),
        result: None,
        lease_until_ns: None,
      });
    }
    if replay.len() == actions.len() {
      return step_outcome(replay);
    }
    if !replay.is_empty() {
      return rejected("mixed new and previously admitted step actions");
    }
    if inner.closed || inner.unknown || inner.seen.len() + records.len() > MAX_COMMANDS {
      return rejected("dispatcher step admission closed or command limit reached");
    }
    if records
      .iter()
      .any(|record| part_is_leased(&inner, &record.node))
    {
      return rejected("dispatcher part still has an active movement lease");
    }
    for record in &records {
      if append(&mut inner, record).is_err() {
        inner.unknown = true;
        return unknown("dispatcher step reservation durability failed");
      }
    }
    let delivered = std::thread::scope(|scope| {
      let handles = actions
        .iter()
        .map(|action| scope.spawn(move || deliver(action)))
        .collect::<Vec<_>>();
      handles
        .into_iter()
        .map(|handle| {
          handle.join().unwrap_or_else(|_| {
            Err(DeliveryFailure::Unknown(
              "step release worker failed".into(),
            ))
          })
        })
        .collect::<Vec<_>>()
    });
    let mut results = Vec::with_capacity(actions.len());
    for ((mut record, delivery), action) in records.into_iter().zip(delivered).zip(actions) {
      let (outcome, reason) = match delivery {
        Ok(()) => (ExternalOutcome::Completed, None),
        Err(DeliveryFailure::Rejected(reason)) => (ExternalOutcome::Rejected, Some(reason)),
        Err(DeliveryFailure::Unknown(reason)) => (ExternalOutcome::Unknown, Some(reason)),
      };
      let mut result = ExternalResult {
        command_id: record.command_id.clone(),
        outcome,
        reason,
      };
      record.lease_until_ns = record_part_lease(
        &mut inner,
        &record.node,
        action_hold_ms(action),
        &mut result,
      );
      record.phase = "step_result".into();
      record.result = Some(result.clone());
      if append(&mut inner, &record).is_err() {
        result.outcome = ExternalOutcome::Unknown;
        result.reason = Some("dispatcher step result durability failed".into());
      }
      let Record {
        command_id,
        node,
        port,
        part_port,
        payload_digest,
        ..
      } = record;
      inner.seen.insert(
        command_id,
        (node, port, part_port, payload_digest, result.clone()),
      );
      results.push(result);
    }
    let report = step_outcome(results);
    if report["outcome"] == "outcome_unknown" {
      inner.unknown = true;
    }
    report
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
      lease_until_ns: None,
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

  fn step_fixture(path: &Path) -> ExternalDispatcher {
    ExternalDispatcher::open(
      path,
      "run",
      &"a".repeat(64),
      ["base", "arm"]
        .map(|part| ExternalBinding {
          node: format!("eos/hardware/robot/{part}"),
          port: "command".into(),
        })
        .to_vec(),
    )
    .unwrap()
  }

  fn step_action(part: &str, id: &str) -> Value {
    serde_json::json!({"command_id":id,"node":format!("eos/hardware/robot/{part}"),"port":"command","part_port":part,"raw_payload":{"target":0}})
  }

  #[test]
  fn step_checks_disjoint_parts_before_release_and_replays_as_one() {
    use std::sync::{
      Barrier,
      atomic::{AtomicUsize, Ordering},
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("journal");
    let dispatcher = step_fixture(&path);
    let calls = AtomicUsize::new(0);
    let should_not_run = |_: &Value| {
      calls.fetch_add(1, Ordering::Relaxed);
      Ok(())
    };
    let base = step_action("base", "base-1");
    let arm = step_action("arm", "arm-1");
    let conflicted = [base.clone(), step_action("base", "base-2")];
    assert_eq!(
      dispatcher.submit_step("step-1", &conflicted, &should_not_run)["outcome"],
      "rejected"
    );
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    let launch = Barrier::new(2);
    let plan = [base, arm];
    let report = dispatcher.submit_step("step-1", &plan, &|_| {
      calls.fetch_add(1, Ordering::Relaxed);
      launch.wait();
      Ok(())
    });
    assert_eq!(report["outcome"], "completed");
    drop(dispatcher);
    let dispatcher = step_fixture(&path);
    assert_eq!(
      dispatcher.submit_step("step-1", &plan, &should_not_run),
      report
    );
    assert_eq!(
      dispatcher.submit_step("different", &plan, &should_not_run)["outcome"],
      "rejected"
    );
    assert_eq!(calls.load(Ordering::Relaxed), 2);
  }

  #[test]
  fn movement_lease_reserves_only_its_own_part_across_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("journal");
    let dispatcher = step_fixture(&path);
    let mut base = step_action("base", "base-1");
    base["body"]["dispatcher_hold_ms"] = serde_json::json!(60000);
    assert_eq!(
      dispatcher.submit_step("step-1", &[base], &|_| Ok(()))["outcome"],
      "completed"
    );
    drop(dispatcher);
    let dispatcher = step_fixture(&path);
    assert_eq!(
      dispatcher.submit_step("step-2", &[step_action("base", "base-2")], &|_| {
        panic!("a leased part reached hardware");
      })["outcome"],
      "rejected"
    );
    assert_eq!(
      dispatcher.submit_step("step-3", &[step_action("arm", "arm-1")], &|_| Ok(()))["outcome"],
      "completed"
    );
  }

  #[test]
  fn partially_released_step_keeps_dispatcher_inhibited_after_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("journal");
    let dispatcher = step_fixture(&path);
    let report = dispatcher.submit_step(
      "step-1",
      &[step_action("base", "base-1"), step_action("arm", "arm-1")],
      &|action| {
        if action["part_port"] == "arm" {
          Err(DeliveryFailure::Rejected("adapter rejected".into()))
        } else {
          Ok(())
        }
      },
    );
    assert_eq!(report["outcome"], "outcome_unknown");
    drop(dispatcher);
    let dispatcher = step_fixture(&path);
    assert!(dispatcher.uncertain());
    let blocked = dispatcher.submit_step("step-2", &[step_action("base", "base-2")], &|_| {
      panic!("inhibited dispatcher reached hardware");
    });
    assert_eq!(blocked["outcome"], "rejected");
  }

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
