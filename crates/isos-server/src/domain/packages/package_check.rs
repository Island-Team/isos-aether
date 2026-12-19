//! Bounded, isolated execution for package-owned configuration validation.

mod inputs;
mod python;

use anyhow::{Context, Result, ensure};
pub(crate) use inputs::{CheckInputError, CheckInputStamp, CheckInputs};
pub use inputs::InputDeclaration;
pub(crate) use island_node_sdk::package_check::{MAX_INPUTS, valid_input_id};
pub use island_node_sdk::package_check::{Reply, Status};
use island_node_sdk::package_check::{
  MAX_REPLY, decode_reply as parse_reply, encode_request, encode_request_with_inputs,
};
pub use python::PythonRuntime;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
  fmt, fs,
  io::{Read, Seek, SeekFrom, Write},
  os::unix::{
    fs::{OpenOptionsExt, PermissionsExt},
    process::CommandExt,
  },
  path::Path,
  process::{Child, Command, ExitStatus, Stdio},
  thread,
  time::{Duration, Instant},
};

pub(crate) const MAX_ENTRYPOINT: u64 = 16 * 1_048_576;
const TIMEOUT: Duration = Duration::from_secs(10);

/// Manager-owned failures with safe, stable diagnostics across Check and Apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
  Timeout,
  InvalidReply,
  ProcessFailed,
  Unavailable,
}

impl Failure {
  pub(crate) fn code(&self) -> &'static str {
    match self {
      Self::Timeout => "package_check_timeout",
      Self::InvalidReply => "package_check_invalid_reply",
      Self::ProcessFailed => "package_check_process_failed",
      Self::Unavailable => "package_check_unavailable",
    }
  }

  pub(crate) fn message(&self) -> &'static str {
    match self {
      Self::Timeout => "Package checker exceeded its execution deadline",
      Self::InvalidReply => "Package checker returned an invalid or oversized reply",
      Self::ProcessFailed => "Package checker exited unsuccessfully or its sandbox failed",
      Self::Unavailable => "IsOS could not prepare or start the package checker",
    }
  }

  pub(super) fn from_code(code: &str) -> Option<Self> {
    [
      Self::Timeout,
      Self::InvalidReply,
      Self::ProcessFailed,
      Self::Unavailable,
    ]
    .into_iter()
    .find(|failure| failure.code() == code)
  }
}

impl fmt::Display for Failure {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.message())
  }
}

impl std::error::Error for Failure {}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Checker {
  pub entrypoint: String,
  pub sha256: String,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub inputs: Vec<InputDeclaration>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub python: Option<PythonRuntime>,
}

impl Checker {
  pub(crate) fn seal(
    root: &Path,
    entrypoint: String,
    inputs: Vec<InputDeclaration>,
    python: Option<PythonRuntime>,
  ) -> Result<Self> {
    let (_, sha256) = copy_asset(
      root,
      &entrypoint,
      python.is_none(),
      MAX_ENTRYPOINT,
      std::io::sink(),
    )?;
    Ok(Self {
      entrypoint,
      sha256,
      inputs,
      python,
    })
  }

  pub(super) fn validate_runtime(&self) -> Result<()> {
    match &self.python {
      Some(runtime) => runtime.validate(),
      None => Ok(()),
    }
  }

  pub(super) fn verify_assets(&self, root: &Path) -> Result<()> {
    self.copy_entrypoint(root, std::io::sink())?;
    if let Some(runtime) = &self.python {
      runtime.verify(root)?;
    }
    Ok(())
  }

  fn copy_entrypoint(&self, root: &Path, output: impl Write) -> Result<()> {
    verify_asset(
      root,
      &self.entrypoint,
      self.python.is_none(),
      &self.sha256,
      MAX_ENTRYPOINT,
      output,
    )
    .context("verify package checker entrypoint")?;
    Ok(())
  }

  pub(crate) fn snapshot_inputs(
    &self,
    config: &toml::Value,
    selected: Option<&[String]>,
  ) -> Result<CheckInputs> {
    CheckInputs::capture(&self.inputs, config, selected)
  }

  pub(crate) fn fingerprint_inputs(
    &self,
    config: &toml::Value,
    selected: &[String],
  ) -> Result<Vec<CheckInputStamp>> {
    CheckInputs::fingerprint(&self.inputs, config, Some(selected))
  }
}

pub(super) fn request(
  id: &str,
  version: &str,
  uuid: Option<&str>,
  selected: Option<&[String]>,
  config: &serde_json::Value,
  inputs: Option<&CheckInputs>,
) -> Result<Vec<u8>> {
  Ok(match inputs {
    Some(inputs) => encode_request_with_inputs(
      id,
      version,
      uuid,
      selected,
      config,
      &inputs.protocol_files(),
    )?,
    None => encode_request(id, version, selected, config)?,
  })
}

fn verify_asset(
  root: &Path,
  relative: &str,
  executable: bool,
  sha256: &str,
  limit: u64,
  output: impl Write,
) -> Result<u64> {
  let (size, actual) = copy_asset(root, relative, executable, limit, output)?;
  ensure!(
    actual.eq_ignore_ascii_case(sha256),
    "package checker asset digest mismatch"
  );
  Ok(size)
}

fn copy_asset(
  root: &Path,
  relative: &str,
  executable: bool,
  limit: u64,
  mut output: impl Write,
) -> Result<(u64, String)> {
  let path = super::checked_file(root, relative, executable)?;
  let file = fs::OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
    .open(path)?;
  let metadata = file.metadata()?;
  ensure!(
    metadata.is_file() && (!executable || metadata.permissions().mode() & 0o111 != 0),
    "package checker asset is not an admissible regular file"
  );
  ensure!(
    metadata.len() <= limit,
    "package checker asset exceeds its size limit"
  );
  let mut file = file.take(limit + 1);
  let mut hash = Sha256::new();
  let mut bytes = [0; 16 * 1024];
  let mut size = 0;
  loop {
    let count = file.read(&mut bytes)?;
    if count == 0 {
      break;
    }
    size += count as u64;
    ensure!(
      size <= limit,
      "package checker asset exceeds its size limit"
    );
    hash.update(&bytes[..count]);
    output.write_all(&bytes[..count])?;
  }
  Ok((size, hex::encode(hash.finalize())))
}

/// Checkers share the same isolated process and reply limits. A package can
/// supply an exact Python runtime tree for its verified script.
pub(super) fn execute_package(
  checker: &Checker,
  root: &Path,
  request: &[u8],
  config: &serde_json::Value,
  inputs: &CheckInputs,
) -> Result<Reply> {
  let stage = tempfile::tempdir().context(Failure::Unavailable)?;
  let program = stage.path().join("check");
  let mode = if checker.python.is_some() {
    0o400
  } else {
    0o500
  };
  let staged = fs::OpenOptions::new()
    .write(true)
    .create_new(true)
    .mode(mode)
    .open(&program)
    .context(Failure::Unavailable)?;
  checker
    .copy_entrypoint(root, staged)
    .context(Failure::Unavailable)?;
  execute(
    stage.path(),
    request,
    config,
    inputs,
    checker.python.as_ref().map(|runtime| (runtime, root)),
  )
}

fn execute(
  stage: &Path,
  request: &[u8],
  config: &serde_json::Value,
  inputs: &CheckInputs,
  python: Option<(&PythonRuntime, &Path)>,
) -> Result<Reply> {
  let mut input = tempfile::tempfile().context(Failure::Unavailable)?;
  input.write_all(request).context(Failure::Unavailable)?;
  input
    .seek(SeekFrom::Start(0))
    .context(Failure::Unavailable)?;
  let mut output = tempfile::tempfile().context(Failure::Unavailable)?;
  let mut command = Command::new("/usr/bin/bwrap");
  command
    .args([
      "--unshare-all",
      "--unshare-user",
      "--die-with-parent",
      "--disable-userns",
      "--new-session",
      "--cap-drop",
      "ALL",
      "--clearenv",
      "--ro-bind",
    ])
    .arg(stage.join("check"))
    .arg("/check");
  let directory = stage.join("inputs");
  if inputs.stage(&directory).context(Failure::Unavailable)? {
    command.arg("--ro-bind").arg(directory).arg("/inputs");
  }
  if let Some((runtime, root)) = python {
    runtime
      .mount(root, &stage.join("python"), &mut command)
      .context(Failure::Unavailable)?;
  }
  command.args(["--remount-ro", "/", "--"]);
  match python {
    Some((runtime, _)) => runtime.invoke(&mut command).context(Failure::Unavailable)?,
    None => {
      command.arg("/check");
    }
  }
  let child_output = output.try_clone().context(Failure::Unavailable)?;
  // Sandbox preparation is separate from the subprocess execution deadline.
  let deadline = Instant::now() + TIMEOUT;
  let mut child = unsafe {
    command
      .env_clear()
      .stdin(input)
      .stdout(child_output)
      .stderr(Stdio::null())
      .pre_exec(|| {
        for (resource, bound) in [
          (libc::RLIMIT_FSIZE, MAX_REPLY as u64 + 1),
          (libc::RLIMIT_AS, 256 * 1_048_576),
          (libc::RLIMIT_CPU, TIMEOUT.as_secs()),
          (libc::RLIMIT_CORE, 0),
        ] {
          let limit = libc::rlimit {
            rlim_cur: bound,
            rlim_max: bound,
          };
          if libc::setrlimit(resource, &limit) == -1 {
            return Err(std::io::Error::last_os_error());
          }
        }
        Ok(())
      })
      .spawn()
  }
  .context("could not start package checker sandbox")
  .context(Failure::Unavailable)?;

  let status = wait_for_checker(&mut child, deadline)?;
  output
    .seek(SeekFrom::Start(0))
    .context(Failure::Unavailable)?;
  let mut bytes = Vec::new();
  output
    .take(MAX_REPLY as u64 + 1)
    .read_to_end(&mut bytes)
    .context(Failure::Unavailable)?;
  ensure!(bytes.len() <= MAX_REPLY, Failure::InvalidReply);
  ensure!(status.success(), Failure::ProcessFailed);
  parse_reply(&bytes, config).context(Failure::InvalidReply)
}

fn wait_for_checker(child: &mut Child, deadline: Instant) -> Result<ExitStatus> {
  let (failure, cause) = loop {
    let outcome = child.try_wait();
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
      break (Failure::Timeout, None);
    }
    match outcome {
      Ok(Some(status)) => return Ok(status),
      Ok(None) => thread::sleep(remaining.min(Duration::from_millis(10))),
      Err(error) => break (Failure::Unavailable, Some(error)),
    }
  };

  let _ = child.kill();
  child
    .wait()
    .context("could not reap package checker sandbox")
    .context(failure)?;
  Err(match cause {
    Some(error) => anyhow::Error::new(error).context(failure),
    None => failure.into(),
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  #[ignore = "requires Linux with bubblewrap user namespaces and a static C toolchain"]
  fn verified_native_checker_runs_in_isolation() {
    let stage = tempfile::tempdir().unwrap();
    let source = stage.path().join("checker.c");
    let binary = stage.path().join("checker");
    fs::write(
      &source,
      r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>
int main(void) {
  if (getenv("PATH") || access("/etc/passwd", F_OK) == 0) return 2;
  char request[4096];
  if (!fgets(request, sizeof(request), stdin) || request[0] != '{') return 3;
  if (strstr(request, "isos.package-check@v2")) {
    if (!strstr(request, "/inputs/calibration") || !strstr(request, "\"sha256\":")) return 4;
    FILE *file = fopen("/inputs/calibration", "r");
    char buffer[16];
    if (!file || !fgets(buffer, sizeof(buffer), file) || strcmp(buffer, "original")) return 5;
    if (chmod("/inputs/calibration", 0600) == 0 || access("/inputs/undeclared", F_OK) == 0) return 6;
    fputs("{\"status\":\"ok\",\"message\":\"Verified frozen checker input\"}", stdout);
  } else if (strstr(request, "\"width\":1000")) {
    fputs("{\"status\":\"error\",\"message\":\"Unsupported width\",\"path\":\"/width\"}", stdout);
  } else if (strstr(request, "\"width\":2000")) {
    for (int i = 0; i < 16384; i++) putchar('x');
  } else if (strstr(request, "\"width\":3000")) {
    fputs("invalid JSON", stdout);
  } else if (strstr(request, "\"width\":4000")) {
    return 11;
  } else {
    fputs("{\"status\":\"ok\",\"message\":\"Camera accepted the draft\"}", stdout);
  }
  return 0;
}
"#,
    )
    .unwrap();
    assert!(
      Command::new("cc")
        .arg("-static")
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .status()
        .unwrap()
        .success()
    );
    let executable = fs::read(binary).unwrap();
    let checker_root = tempfile::tempdir().unwrap();
    let checker_file = checker_root.path().join("check");
    fs::write(&checker_file, &executable).unwrap();
    fs::set_permissions(&checker_file, fs::Permissions::from_mode(0o500)).unwrap();
    let mut checker = Checker {
      entrypoint: "check".into(),
      sha256: hex::encode(Sha256::digest(&executable)),
      inputs: vec![],
      python: None,
    };
    let run = |width| {
      let config = serde_json::json!({"width": width});
      let request = request("vendor/camera", "1.2.3", None, None, &config, None).unwrap();
      execute_package(
        &checker,
        checker_root.path(),
        &request,
        &config,
        &CheckInputs::default(),
      )
    };
    let response = run(1280).unwrap();
    assert_eq!(response.status, Status::Ok);
    assert_eq!(response.message, "Camera accepted the draft");
    let response = run(1000).unwrap();
    assert_eq!(response.status, Status::Error);
    assert_eq!(response.path.as_deref(), Some("/width"));
    for (width, expected) in [
      (2000, Failure::InvalidReply),
      (3000, Failure::InvalidReply),
      (4000, Failure::ProcessFailed),
    ] {
      assert_eq!(
        run(width).unwrap_err().downcast_ref::<Failure>(),
        Some(&expected)
      );
    }

    let path = stage.path().join("calibration.txt");
    fs::write(&path, b"original").unwrap();
    fs::write(stage.path().join("undeclared"), b"private").unwrap();
    let config = toml::from_str(&format!("[host]\ncalibration = {path:?}")).unwrap();
    checker.inputs.push(InputDeclaration {
      id: "calibration".into(),
      section: "host".into(),
      field: "calibration".into(),
    });
    let inputs = checker.snapshot_inputs(&config, None).unwrap();
    fs::write(&path, b"changed after snapshot").unwrap();
    let config = serde_json::to_value(config).unwrap();
    let request = request("vendor/camera", "1.2.3", None, None, &config, Some(&inputs)).unwrap();
    let response =
      execute_package(&checker, checker_root.path(), &request, &config, &inputs).unwrap();
    assert_eq!(response.status, Status::Ok);
    assert_eq!(response.message, "Verified frozen checker input");
  }

  #[test]
  fn checker_deadline_reaps_its_child() {
    let mut sleeping_child = Command::new("/bin/sleep").arg("60").spawn().unwrap();
    let result = wait_for_checker(&mut sleeping_child, Instant::now());
    assert_eq!(
      result.unwrap_err().downcast_ref::<Failure>(),
      Some(&Failure::Timeout)
    );
    assert!(sleeping_child.try_wait().unwrap().is_some());
  }

  #[test]
  fn checker_deadline_rejects_an_exit_observed_afterward() {
    let mut child = Command::new("/bin/true").spawn().unwrap();
    assert!(child.wait().unwrap().success());
    let result = wait_for_checker(&mut child, Instant::now());
    assert_eq!(
      result.unwrap_err().downcast_ref::<Failure>(),
      Some(&Failure::Timeout)
    );
  }
}
