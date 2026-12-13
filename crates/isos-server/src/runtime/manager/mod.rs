use crate::app::{config, foreground::INTERRUPTED, server as http};
use crate::domain::{
  graph::{graph_contract, starter},
  services,
};
use crate::runtime::{logs as log_store, owners::core_setup, process};
use crate::interfaces::manager::*;
use crate::runtime::owners::owner_services::SharedOwners;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  fs,
  io::{Read, Write},
  os::unix::{
    fs::PermissionsExt,
    net::{UnixListener, UnixStream},
  },
  sync::{OnceLock, atomic::Ordering},
  time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub(crate) fn monotonic_millis() -> u64 {
  let mut clock = libc::timespec {
    tv_sec: 0,
    tv_nsec: 0,
  };
  let ok = unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut clock) == 0 };
  if !ok {
    return 0;
  }
  (clock.tv_sec as u64)
    .saturating_mul(1000)
    .saturating_add((clock.tv_nsec as u64) / 1_000_000)
}
pub(crate) fn emit_phase_timing(op: &str, phase: &str, phase_ms: u64, elapsed_ms: u64) {
  if std::env::var_os("ISOS_PHASE_TIMING").is_some() {
    eprintln!(
      "q03_phase_timing operation={op} phase={phase} phase_ms={phase_ms} elapsed_ms={elapsed_ms} monotonic_ms={}",
      monotonic_millis()
    );
  }
}
pub(crate) fn manager_session_id() -> &'static str {
  static SESSION: OnceLock<String> = OnceLock::new();
  SESSION.get_or_init(|| {
    format!(
      "m{}-{:x}",
      std::process::id(),
      SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
    )
  })
}

/// Diagnostic identity allocation is optional and never blocks command/Stop execution.
pub(crate) fn next_correlation_id() -> Option<String> {
  static IDS: OnceLock<Result<island_foundation::identity::IdAllocator, String>> = OnceLock::new();
  let allocated = IDS
    .get_or_init(island_foundation::identity::IdAllocator::random)
    .as_ref()
    .map_err(String::as_str)
    .and_then(|ids| ids.next().map_err(|_| "correlation index exhausted"));
  diagnostic_correlation(allocated)
}

fn diagnostic_correlation(
  allocated: std::result::Result<island_foundation::identity::Id, &str>,
) -> Option<String> {
  static WARNED: std::sync::Once = std::sync::Once::new();
  match allocated {
    Ok(id) => Some(id.to_string()),
    Err(error) => {
      WARNED.call_once(|| tracing::warn!(%error, "diagnostic correlation allocation unavailable"));
      None
    }
  }
}

/// Existing error envelopes require a string. This reserved marker is neither
/// unique nor canonical, and readers must never use it to group operations.
pub(crate) const CORRELATION_UNAVAILABLE: &str = "correlation_unavailable";

pub(crate) fn required_correlation_id() -> String {
  next_correlation_id().unwrap_or_else(|| CORRELATION_UNAVAILABLE.to_owned())
}

pub(crate) fn next_run_id() -> Result<String> {
  let id = island_foundation::identity::Id::random()
    .map_err(|error| anyhow::anyhow!("allocate deployment identity: {error}"))?;
  Ok(format!(
    "r{}-{id}",
    chrono::Utc::now().format("%Y%m%dT%H%M%S%3fZ")
  ))
}

pub(crate) fn manager_identity(paths: &config::Paths) -> Result<Value> {
  static EXECUTABLE_SHA256: std::sync::OnceLock<std::result::Result<String, String>> =
    std::sync::OnceLock::new();
  let executable_sha256 = EXECUTABLE_SHA256
    .get_or_init(|| {
      fs::read("/proc/self/exe")
        .map(|bytes| hex::encode(Sha256::digest(bytes)))
        .map_err(|error| error.to_string())
    })
    .as_ref()
    .map_err(|error| anyhow::anyhow!("read manager executable: {error}"))?;
  let executable = std::env::current_exe()?;
  let stat = fs::read_to_string("/proc/self/stat")?;
  let fields = stat
    .rsplit_once(") ")
    .context("read process start identity")?
    .1;
  let start_ticks = fields
    .split_whitespace()
    .nth(19)
    .context("process start identity is incomplete")?;
  Ok(json!({
      "pid": std::process::id(),
      "start_ticks": start_ticks,
      "mode": paths.mode()?,
      "executable": executable,
      // The source build can replace its path while this manager is still running.
      "executable_sha256": executable_sha256,
      "isos_version": env!("CARGO_PKG_VERSION"),
      "api_schema_version": "0.1.0",
      "service_contract_version": "1.0.0",
      "api_origin": http::local_origin()?,
      "http_deployment_fence": true,
      "ui_url": http::ui_url()?,
  }))
}

#[cfg(test)]
mod identity_tests {
  use super::*;

  #[test]
  fn missing_diagnostic_identity_does_not_synthesize_a_root() {
    assert!(diagnostic_correlation(Err("fixture entropy unavailable")).is_none());
    assert!(island_foundation::identity::Id::parse(CORRELATION_UNAVAILABLE).is_err());
    // Error-envelope fallback is deliberately not a globally unique identity.
    let record = island_foundation::logging::normalize_event(&json!({
      "source":"isos.runtime.test", "event_code":"stop_diagnostic", "message":"Stop diagnostic without correlation", "correlation_id":null
    })).unwrap();
    assert!(record["correlation_id"].is_null());
  }

  #[test]
  fn shared_correlations_roundtrip_real_ei_and_eos_event_producers() {
    use crate::runtime::owners::event_policy;
    let correlation = next_correlation_id().expect("shared identity allocation");
    assert!(island_foundation::identity::Id::parse(&correlation).is_ok());
    let next = next_correlation_id().unwrap();
    assert_ne!(correlation, next);
    assert_eq!(
      island_foundation::identity::Id::parse(&correlation)
        .unwrap()
        .root(),
      island_foundation::identity::Id::parse(&next)
        .unwrap()
        .root()
    );
    let mut eos_bytes = Vec::new();
    {
      let sink = eos_lib::events::EventSink::new(
        eos_lib::events::Source::Eos,
        "r_shared_id".to_owned(),
        &mut eos_bytes,
        eos_lib::time::SystemClock,
      )
      .unwrap();
      sink
        .emit_correlated(
          eos_lib::events::Event::Ready { node_count: 1 },
          None,
          Some(&correlation),
        )
        .unwrap();
    }
    let eos = event_policy::parse_child(&eos_bytes, "eos", "r_shared_id", 42).unwrap();
    event_policy::validate_stored(&eos).unwrap();
    assert_eq!(eos["correlation_id"], correlation);
    // Use the actual Python EI reviewed producer, not a hand-written fixture.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let python = std::env::var_os("EI_PYTHON")
      .unwrap_or_else(|| root.join("ei/.venv/bin/python").into_os_string());
    let script = "import sys\nfrom ei.lib.observability.events import EventSink\nsink=EventSink('r_shared_id',sys.stdout)\nassert sink.emit('ei_execution_rejected',fields={'reason_code':'policy_denied'},correlation_id=sys.argv[1])";
    let output = std::process::Command::new(python)
      .arg("-c")
      .arg(script)
      .arg(&correlation)
      .current_dir(&root)
      .env(
        "PYTHONPATH",
        format!(
          "{}:{}",
          root.join("crates/island-foundation/python").display(),
          root.display()
        ),
      )
      .output()
      .expect("EI Python producer");
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    // EI writes the current local-core envelope, read directly from the owner file.
    let ei: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(ei["correlation_id"], correlation);
    let directory = tempfile::tempdir().unwrap();
    let paths = config::Paths {
      config: directory.path().join("config"),
      data: directory.path().join("data"),
      runtime: directory.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let logs = log_store::LogStore::new(&paths, "default").unwrap();
    std::fs::write(logs.root().join("ei.jsonl"), format!("{ei}\n")).unwrap();
    let owner_page = logs
      .read_local_current(
        &paths,
        Some("r_shared_id"),
        log_store::CurrentQuery {
          source: "ei",
          level: "info",
          node_path: None,
          correlation_id: Some(&correlation),
          cursor: None,
          limit: 10,
          active_revision: None,
        },
      )
      .unwrap();
    assert!(
      owner_page["lines"]
        .as_array()
        .unwrap()
        .iter()
        .any(|record| record["correlation_id"] == correlation)
    );
    logs
      .append_event_context(
        "runtime",
        "info",
        "shared_identity_probe",
        "Shared identity diagnostic",
        log_store::LogContext {
          run_id: Some(manager_session_id()),
          correlation_id: Some(&correlation),
          node_path: None,
          fields: json!({}),
        },
      )
      .unwrap();
    let page = logs.read("runtime", None, 10).unwrap();
    assert!(
      page["lines"]
        .as_array()
        .unwrap()
        .iter()
        .any(|record| record["correlation_id"] == correlation)
    );
    assert!(manager_session_id().starts_with('m'));
  }

  #[test]
  fn deployment_identity_retains_run_token_grammar_and_embeds_utc_start() {
    let run = next_run_id().unwrap();
    let (timestamp, random) = run.strip_prefix('r').unwrap().split_once('-').unwrap();
    chrono::NaiveDateTime::parse_from_str(timestamp, "%Y%m%dT%H%M%S%3fZ").unwrap();
    assert!(
      island_foundation::identity::Id::parse(random)
        .unwrap()
        .indices()
        .is_empty()
    );
    assert!(run.len() <= 64);
    assert!(
      run
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    );
    assert_ne!(run, next_run_id().unwrap());
  }

  #[test]
  fn manager_identity_reuses_the_running_executable_digest() {
    let directory = tempfile::tempdir().unwrap();
    let paths = config::Paths {
      config: directory.path().join("config"),
      data: directory.path().join("data"),
      runtime: directory.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let expected = hex::encode(Sha256::digest(fs::read("/proc/self/exe").unwrap()));
    let first = manager_identity(&paths).unwrap();
    let second = manager_identity(&paths).unwrap();
    assert_eq!(first["executable_sha256"], expected);
    assert_eq!(second["executable_sha256"], first["executable_sha256"]);
    assert_eq!(second["pid"], first["pid"]);
  }
}

mod operations;
pub(crate) mod owner_deployment;
pub(crate) mod package_services;
#[cfg(test)]
mod package_service_config_tests;
mod socket;
mod daemon_runtime;
mod client;

pub(crate) use operations::api_call;
pub(crate) use socket::{bind_daemon, handle_client};
pub(crate) use daemon_runtime::daemon;
pub(crate) use client::{
  RemoteDiagnosticError, manager_call, manager_call_revision, manager_request,
  manager_status_for_http, manager_status_for_poll, service_call,
};
