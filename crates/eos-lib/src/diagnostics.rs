//! Local EOS diagnostics in the shared per-core JSONL stream.

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use island_foundation::logging::{LogPolicy, WriteConfig};

static WRITE_LOSSES: AtomicU64 = AtomicU64::new(0);
static SETTINGS: OnceLock<Result<DiagnosticSettings, String>> = OnceLock::new();
static DIRECTORY: OnceLock<Result<PathBuf, String>> = OnceLock::new();

#[derive(Debug)]
struct DiagnosticSettings {
  stem: String,
  policy: LogPolicy,
  rotation: WriteConfig,
}

impl DiagnosticSettings {
  fn resolve(mut get: impl FnMut(&str) -> Option<String>) -> Result<Self, String> {
    let stem = get("EOS_LOG_STEM").unwrap_or_else(|| "eos".into());
    if stem.is_empty()
      || stem.len() > 64
      || !stem
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    {
      return Err("EOS_LOG_STEM must be a simple log stem of at most 64 characters".into());
    }
    let policy = LogPolicy {
      level: get("ISOS_LOG_LEVEL").unwrap_or_else(|| "info".into()),
      detail: get("ISOS_LOG_DETAIL").unwrap_or_else(|| "standard".into()),
      flow_interval_ms: get("ISOS_LOG_FLOW_INTERVAL_MS")
        .map(|v| v.parse())
        .transpose()
        .map_err(|_| "ISOS_LOG_FLOW_INTERVAL_MS must be an integer")?
        .unwrap_or(1000),
    };
    policy.validate()?;
    let max_bytes = get("ISOS_LOG_MAX_BYTES")
      .map(|v| v.parse())
      .transpose()
      .map_err(|_| "ISOS_LOG_MAX_BYTES must be an integer")?
      .unwrap_or(8_388_608);
    let backups = get("ISOS_LOG_BACKUPS")
      .map(|v| v.parse())
      .transpose()
      .map_err(|_| "ISOS_LOG_BACKUPS must be an integer")?
      .unwrap_or(5);
    if !(65_536..=100_000_000).contains(&max_bytes) || !(1..=10).contains(&backups) {
      return Err("EOS log rotation bounds are invalid".into());
    }
    Ok(Self {
      stem,
      policy,
      rotation: WriteConfig { max_bytes, backups },
    })
  }
}

fn settings() -> io::Result<&'static DiagnosticSettings> {
  SETTINGS
    .get_or_init(|| DiagnosticSettings::resolve(|key| std::env::var(key).ok()))
    .as_ref()
    .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error.clone()))
}

/// Resolve and validate the owner handoff before runtime nodes start.
pub fn initialize() -> io::Result<()> {
  settings()?;
  if !directory()?.is_absolute() {
    return Err(io::Error::new(
      io::ErrorKind::InvalidInput,
      "EOS log directory must be absolute",
    ));
  }
  Ok(())
}

pub fn jsonl_path() -> io::Result<PathBuf> {
  Ok(directory()?.join(format!("{}.jsonl", settings()?.stem)))
}

pub fn write_losses() -> u64 {
  WRITE_LOSSES.load(Ordering::Relaxed)
}

/// Resolve the explicit shared sink or the documented home/user-data root.
pub fn directory() -> io::Result<PathBuf> {
  DIRECTORY
    .get_or_init(|| resolve_directory(|key| std::env::var_os(key).map(PathBuf::from)))
    .as_ref()
    .cloned()
    .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error.clone()))
}

fn resolve_directory(mut get: impl FnMut(&str) -> Option<PathBuf>) -> Result<PathBuf, String> {
  let selected = if let Some(directory) = get("ISOS_LOG_DIR") {
    directory
  } else if let Some(home) = get("ISOS_HOME") {
    home.join("data/log")
  } else if let Some(data) = get("XDG_DATA_HOME") {
    data.join("island/log")
  } else {
    get("HOME")
      .ok_or("HOME is required to resolve EOS diagnostics")?
      .join(".local/share/island/log")
  };
  if !selected.is_absolute()
    || selected
      .components()
      .any(|part| matches!(part, std::path::Component::ParentDir))
  {
    return Err("EOS log directory must be absolute without traversal".into());
  }
  Ok(selected)
}

pub fn write(
  dir: &Path,
  process: &str,
  level: &str,
  code: &str,
  message: &str,
  run_id: Option<&str>,
) -> io::Result<()> {
  let timestamp = island_foundation::time::utc_timestamp().map_err(io::Error::other)?;
  let clean = |value: &str| island_foundation::logging::sanitize_text(value, 4096);
  let mut record = serde_json::json!({
    "timestamp": timestamp,
    "level": level.to_ascii_lowercase(),
    "source": format!("eos.{process}@aether-v{}", env!("CARGO_PKG_VERSION")),
    "event_code": clean(code),
    "message": clean(message),
  });
  if let Some(run_id) = run_id {
    record["run_id"] = serde_json::json!(clean(run_id));
  }
  append_record(dir, &record)
}

pub fn append_record(dir: &Path, record: &serde_json::Value) -> io::Result<()> {
  // EOS owns this explicitly selected diagnostic directory. Preserve its
  // preparation policy; the generic writer never chmods an arbitrary parent.
  if !dir.is_absolute()
    || dir.parent().is_none()
    || dir.ancestors().any(|path| {
      fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink())
    })
  {
    return Err(io::Error::new(
      io::ErrorKind::InvalidInput,
      "unsafe EOS diagnostic directory",
    ));
  }
  fs::create_dir_all(dir)?;
  let metadata = fs::symlink_metadata(dir)?;
  if !metadata.is_dir()
    || metadata.uid() != unsafe { libc::geteuid() }
    || metadata.mode() & 0o1000 != 0
  {
    return Err(io::Error::new(
      io::ErrorKind::PermissionDenied,
      "EOS diagnostic directory must be owned and private",
    ));
  }
  fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
  let settings = settings()?;
  let rate_stem;
  let stem = if record["event_code"] == "port_rate_sample" {
    rate_stem = format!("port-rate-{}", settings.stem);
    &rate_stem
  } else {
    &settings.stem
  };
  island_foundation::logging::append_record(dir, stem, record, settings.rotation, &settings.policy)
}

pub fn report(
  dir: &Path,
  process: &str,
  level: &str,
  code: &str,
  message: &str,
  run_id: Option<&str>,
) {
  if let Err(error) = write(dir, process, level, code, message, run_id) {
    let lost = WRITE_LOSSES
      .fetch_add(1, Ordering::Relaxed)
      .saturating_add(1);
    eprintln!("eos diagnostic sink failed ({process}), lost_count={lost}: {error}");
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn diagnostic_directory_uses_one_explicit_home_or_user_data_contract() {
    let values = std::collections::BTreeMap::from([
      ("ISOS_LOG_DIR", "/selected/log"),
      ("ISOS_HOME", "/home/robot"),
      ("XDG_DATA_HOME", "/user-data"),
      ("HOME", "/home/operator"),
    ]);
    for (keys, expected) in [
      (
        vec!["ISOS_LOG_DIR", "ISOS_HOME", "XDG_DATA_HOME", "HOME"],
        "/selected/log",
      ),
      (
        vec!["ISOS_HOME", "XDG_DATA_HOME", "HOME"],
        "/home/robot/data/log",
      ),
      (vec!["XDG_DATA_HOME", "HOME"], "/user-data/island/log"),
      (vec!["HOME"], "/home/operator/.local/share/island/log"),
    ] {
      assert_eq!(
        resolve_directory(|key| keys.contains(&key).then(|| PathBuf::from(values[key]))).unwrap(),
        PathBuf::from(expected)
      );
    }
    assert!(resolve_directory(|_| None).is_err());
    assert!(
      resolve_directory(|key| (key == "ISOS_LOG_DIR").then(|| PathBuf::from("relative"))).is_err()
    );
  }

  #[test]
  fn diagnostic_settings_resolve_managed_stem_policy_and_rotation() {
    let values = std::collections::BTreeMap::from([
      ("EOS_LOG_STEM", "eos-primary"),
      ("ISOS_LOG_LEVEL", "debug"),
      ("ISOS_LOG_DETAIL", "verbose"),
      ("ISOS_LOG_FLOW_INTERVAL_MS", "2000"),
      ("ISOS_LOG_MAX_BYTES", "131072"),
      ("ISOS_LOG_BACKUPS", "2"),
    ]);
    let selected =
      DiagnosticSettings::resolve(|key| values.get(key).map(|v| (*v).to_owned())).unwrap();
    assert_eq!(selected.stem, "eos-primary");
    assert_eq!(selected.policy.level, "debug");
    assert_eq!(selected.policy.detail, "verbose");
    assert_eq!(selected.policy.flow_interval_ms, 2000);
    assert_eq!(selected.rotation.max_bytes, 131072);
    assert_eq!(selected.rotation.backups, 2);
    for (key, value) in [
      ("EOS_LOG_STEM", "../eos"),
      ("ISOS_LOG_LEVEL", "everything"),
      ("ISOS_LOG_DETAIL", "everything"),
      ("ISOS_LOG_FLOW_INTERVAL_MS", "0"),
      ("ISOS_LOG_MAX_BYTES", "1"),
      ("ISOS_LOG_BACKUPS", "11"),
    ] {
      assert!(DiagnosticSettings::resolve(|name| (name == key).then(|| value.to_owned())).is_err());
    }
  }

  #[test]
  fn diagnostic_file_uses_shared_jsonl_envelope_and_bounds_lines() {
    let dir = std::env::temp_dir().join(format!("eos-diagnostic-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    write(
      &dir,
      "runtime",
      "error",
      "profile_invalid",
      &"x".repeat(8000),
      Some("r_test"),
    )
    .unwrap();
    let output = fs::read_to_string(dir.join("eos.jsonl")).unwrap();
    let first: serde_json::Value = serde_json::from_str(output.lines().next().unwrap()).unwrap();
    assert_eq!(first["level"], "error");
    assert_eq!(first["source"], "eos.runtime@aether-v0.2.2");
    assert_eq!(first["run_id"], "r_test");
    assert_eq!(first["event_code"], "profile_invalid");
    assert!(output.len() < 5000);
    assert!(fs::read_to_string(dir.join("eos.log"))
      .unwrap()
      .starts_with("eos.runtime@IsOS-aether-v0.2.2[ERROR]["));
    write(
      &dir,
      "runtime",
      "error",
      "config_failed",
      "token=abc123 password=private",
      None,
    )
    .unwrap();
    let output = fs::read_to_string(dir.join("eos.jsonl")).unwrap();
    assert!(!output.contains("abc123"));
    assert!(!output.contains("private"));
    fs::remove_dir_all(dir).unwrap();
  }
}
