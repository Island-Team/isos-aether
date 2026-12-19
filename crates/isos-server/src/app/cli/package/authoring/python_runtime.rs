//! Prepare the base Python checker runtime without loading an IsOS home.

use crate::domain::packages::package_config::PythonRuntime;
use anyhow::{Context, Result, ensure};
use std::{
  env, fs,
  path::{Path, PathBuf},
  process::{Command, Stdio},
};

const PREPARE: &str = include_str!("prepare_checker_runtime.py");

pub(super) fn prepare(
  python: Option<&Path>,
  kit: Option<(&Path, &str)>,
  output: &Path,
) -> Result<()> {
  ensure!(
    cfg!(target_os = "linux"),
    "Python checker preparation requires Linux"
  );
  ensure!(
    output.file_name().is_some(),
    "expected a fresh runtime directory path"
  );
  match fs::symlink_metadata(output) {
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
    Err(error) => return Err(error).context("inspect checker runtime output"),
    Ok(_) => anyhow::bail!(
      "checker runtime output already exists: {}",
      output.display()
    ),
  }
  let parent = output
    .parent()
    .filter(|path| !path.as_os_str().is_empty())
    .unwrap_or(Path::new("."));
  let stage = tempfile::tempdir_in(parent).context("stage checker runtime beside its output")?;
  if let Some((archive, sha256)) = kit {
    PythonRuntime::stage_kit(archive, sha256, stage.path())?;
  } else {
    prepare_local(python, stage.path())?;
  }
  publish(&stage.path().join("verified"), output).with_context(|| {
    format!(
      "publish fresh checker runtime directory {}",
      output.display()
    )
  })
}

fn prepare_local(python: Option<&Path>, staging: &Path) -> Result<()> {
  let interpreter = if let Some(path) = python {
    std::path::absolute(path)?
  } else if let Some(profile) = env::var_os("ISOS_SYSTEM_PLATFORM_PROFILE") {
    let profile: serde_json::Value =
      serde_json::from_slice(&fs::read(profile).context("read system platform profile")?)?;
    let path = PathBuf::from(
      profile["python_executable"]
        .as_str()
        .context("system profile has no Python executable")?,
    );
    ensure!(
      path.is_absolute(),
      "system profile Python executable must be absolute"
    );
    path
  } else {
    PathBuf::from("python3")
  };
  let search = env::var_os("PATH").unwrap_or_default();
  let path = env::join_paths(env::split_paths(&search).filter(|directory| directory.is_absolute()))
    .context("resolve the checker preparation tool path")?;
  ensure!(
    !path.is_empty(),
    "checker runtime preparation needs absolute tool directories on PATH"
  );
  let status = Command::new(&interpreter)
    .args(["-I", "-S", "-B", "-X", "utf8", "-c", PREPARE])
    .arg(staging.canonicalize()?.join("candidate"))
    .env_clear()
    .env("PATH", path)
    .env("LC_ALL", "C")
    .stdin(Stdio::null())
    .status()
    .with_context(|| format!("run trusted CPython interpreter {}", interpreter.display()))?;
  ensure!(
    status.success(),
    "Python checker runtime preparation failed: {status}"
  );
  // Use the same layout, byte bounds, and regular-file checks as the package builder.
  PythonRuntime::stage_source(staging, "candidate", staging, "verified")?;
  Ok(())
}

#[cfg(target_os = "linux")]
fn publish(source: &Path, output: &Path) -> std::io::Result<()> {
  use std::{ffi::CString, os::unix::ffi::OsStrExt};

  let source = CString::new(source.as_os_str().as_bytes())?;
  let output = CString::new(output.as_os_str().as_bytes())?;
  // The sibling paths share a filesystem and an existing destination must stay intact.
  let result = unsafe {
    libc::renameat2(
      libc::AT_FDCWD,
      source.as_ptr(),
      libc::AT_FDCWD,
      output.as_ptr(),
      libc::RENAME_NOREPLACE,
    )
  };
  if result == 0 {
    Ok(())
  } else {
    Err(std::io::Error::last_os_error())
  }
}

#[cfg(not(target_os = "linux"))]
fn publish(_source: &Path, _output: &Path) -> std::io::Result<()> {
  Err(std::io::ErrorKind::Unsupported.into())
}
