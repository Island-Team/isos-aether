//! Share completed checks with overlapping callers after exact input verification.

use super::package_check::{Failure, Reply};
use crate::app::config::{Paths, atomic_write};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::{
  fs::{self, OpenOptions},
  io::Read,
  os::unix::fs::{MetadataExt, OpenOptionsExt},
  path::Path,
  time::Duration,
};

const MAX_RECORDS: usize = 32;
const MAX_BYTES: u64 = 128 * 1024;
const WINDOW: Duration = Duration::from_secs(30);

pub(crate) struct Arrival(Option<Stamp>);

#[derive(Serialize, Deserialize)]
struct Stamp {
  clock: String,
  ns: u64,
}

impl Stamp {
  fn now() -> Option<Self> {
    let clock = island_foundation::time::clock_id();
    clock.starts_with("steady_boot:").then_some(())?;
    Some(Self {
      clock,
      ns: island_foundation::time::monotonic_now_ns().ok()?,
    })
  }

  fn age(&self, now: &Self) -> Option<Duration> {
    (self.clock == now.clock).then_some(())?;
    now.ns.checked_sub(self.ns).map(Duration::from_nanos)
  }
}

impl Arrival {
  pub(crate) fn now() -> Self {
    Self(Stamp::now())
  }
}

pub(crate) fn canonical_values(values: &toml::Value) -> Result<serde_json::Value> {
  let mut checker_values = serde_json::to_value(values)?;
  checker_values.sort_all_objects();
  Ok(checker_values)
}

#[derive(Serialize, Deserialize)]
struct Completion {
  fingerprint: String,
  finished: Stamp,
  outcome: Outcome,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
  Reply(Reply),
  Failed(String),
}

fn retained(path: &Path) -> Option<Vec<Completion>> {
  let file = OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
    .open(path)
    .ok()?;
  let meta = file.metadata().ok()?;
  if !meta.is_file() || meta.nlink() != 1 || meta.uid() != unsafe { libc::geteuid() } {
    return None;
  }
  let mut bytes = Vec::new();
  file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
  if bytes.len() as u64 > MAX_BYTES {
    return None;
  }
  let records: Vec<Completion> = serde_json::from_slice(&bytes).ok()?;
  (records.len() <= MAX_RECORDS).then_some(records)
}

/// The caller holds the package store lock across input verification and this operation.
/// The closure returns a sanitized reply or a manager error. The overlap cache never admits Apply.
pub(crate) fn run(
  paths: &Paths,
  deployment: &str,
  fingerprint: &str,
  arrival: &Arrival,
  execute: impl FnOnce() -> Result<Reply>,
) -> Result<Reply> {
  crate::runtime::process::validate_deployment_name(deployment)?;
  let (Some(arrival), Some(now)) = (&arrival.0, Stamp::now()) else {
    return execute();
  };
  let path = paths
    .generated(deployment)
    .join("package-check-overlap/results.json");
  if path
    .ancestors()
    .skip(1)
    .any(|ancestor| fs::symlink_metadata(ancestor).is_ok_and(|metadata| !metadata.is_dir()))
  {
    return execute();
  }
  let mut records = retained(&path).unwrap_or_default();
  records.retain(|entry| entry.finished.age(&now).is_some_and(|age| age <= WINDOW));
  if let Some(index) = records
    .iter()
    .rposition(|entry| entry.fingerprint == fingerprint && arrival.age(&entry.finished).is_some())
  {
    return match records.swap_remove(index).outcome {
      Outcome::Reply(reply) => Ok(reply),
      Outcome::Failed(code) => Err(
        Failure::from_code(&code)
          .map(anyhow::Error::new)
          .unwrap_or_else(|| anyhow::anyhow!("overlapping package check failed")),
      ),
    };
  }

  let result = execute();
  if let Some(finished) = Stamp::now() {
    let outcome = match &result {
      Ok(reply) => Outcome::Reply(Reply {
        status: reply.status,
        message: reply.message.clone(),
        path: reply.path.clone(),
      }),
      Err(error) => Outcome::Failed(super::package_config::check_failure(error).0.into()),
    };
    records.retain(|entry| {
      entry.fingerprint != fingerprint
        && entry
          .finished
          .age(&finished)
          .is_some_and(|age| age <= WINDOW)
    });
    records.push(Completion {
      fingerprint: fingerprint.into(),
      finished,
      outcome,
    });
    if records.len() > MAX_RECORDS {
      records.remove(0);
    }
    if let Ok(bytes) = serde_json::to_vec(&records)
      && bytes.len() as u64 <= MAX_BYTES
      && let Err(error) = atomic_write(&path, &bytes)
    {
      tracing::debug!(%error, "package Check overlap result could not be retained");
    }
  }
  result
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn shares_failures_only_with_overlapping_matching_calls() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(temp.path()).unwrap();
    let arrival = Arrival::now();
    if arrival.0.is_none() {
      return;
    }
    let executions = std::cell::Cell::new(0);
    let execute = || {
      executions.set(executions.get() + 1);
      Err(Failure::ProcessFailed.into())
    };
    for (fingerprint, expected) in [
      ("same-inputs", 1),
      ("same-inputs", 1),
      ("different-inputs", 2),
    ] {
      let error = run(&paths, "default", fingerprint, &arrival, execute).unwrap_err();
      assert_eq!(
        error.downcast_ref::<Failure>(),
        Some(&Failure::ProcessFailed)
      );
      assert_eq!(executions.get(), expected);
    }
    let error = run(&paths, "default", "same-inputs", &Arrival::now(), execute).unwrap_err();
    assert_eq!(
      error.downcast_ref::<Failure>(),
      Some(&Failure::ProcessFailed)
    );
    assert_eq!(executions.get(), 3);
  }
}
