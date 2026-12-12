//! Scaffold and stage one package configuration checker.

use super::{Language, cargo_executable, packages};
use crate::domain::packages::package_config::{CHECKER_ENTRYPOINT_LIMIT, InputDeclaration};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
  fs,
  io::Read,
  os::unix::fs::{OpenOptionsExt, PermissionsExt},
  path::{Path, PathBuf},
  process::{Command, Stdio},
};

const PYTHON_HELPER: &str = include_str!("../../../../../../../ei/lib/node/package_check.py");

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Source {
  pub(super) language: Language,
  pub(super) target: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub(super) runtime: Option<String>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub(super) inputs: Vec<InputDeclaration>,
}

pub(super) fn scaffold(
  stage: &Path,
  language: Language,
  runtime: Option<String>,
) -> Result<Source> {
  let (target, path, template) = match language {
    Language::Rust => (
      "isos-check",
      "src/bin/isos-check.rs",
      include_str!("check.rs.in"),
    ),
    Language::Cpp => ("check.cpp", "check.cpp", include_str!("check.cpp.in")),
    Language::Python => ("check.py", "check.py", include_str!("check.py.in")),
  };
  let checker = Source {
    language,
    target: target.into(),
    runtime,
    inputs: Vec::new(),
  };
  checker.validate()?;
  let path = stage.join(path);
  fs::create_dir_all(path.parent().context("checker source has no parent")?)?;
  fs::write(path, template)?;
  Ok(checker)
}

impl Source {
  fn validate(&self) -> Result<()> {
    match self.language {
      Language::Python => {
        let runtime = self
          .runtime
          .as_deref()
          .context("Python checker requires an explicit package-relative runtime directory")?;
        ensure!(
          !runtime.is_empty()
            && runtime.split('/').all(|part| {
              !matches!(part, "" | "." | "..") && !part.chars().any(char::is_control)
            }),
          "invalid Python checker runtime directory"
        );
      }
      Language::Rust | Language::Cpp => ensure!(
        self.runtime.is_none(),
        "native checker cannot specify a Python runtime"
      ),
    }
    Ok(())
  }
}

pub(super) fn stage_program(source: &Path, checker: &Source, destination: &Path) -> Result<()> {
  checker.validate()?;
  match checker.language {
    Language::Rust => {
      let executable = build_rust(source, &checker.target)?;
      fs::copy(executable, destination).context("stage Rust checker executable")?;
    }
    Language::Cpp => {
      let unit = packages::checked_file(source, &checker.target, false)?;
      let result = Command::new("c++")
        .args(["-std=c++17", "-static", "-O2", "-s", "-I"])
        .arg(source.join("sdk"))
        .arg(unit)
        .arg("-o")
        .arg(destination)
        .current_dir(source)
        .status()
        .context("build C++ package checker")?;
      ensure!(
        result.success(),
        "C++ package checker build failed: {result}"
      );
    }
    Language::Python => {
      let entrypoint = packages::checked_file(source, &checker.target, false)?;
      return stage_python(&entrypoint, destination);
    }
  }
  fs::set_permissions(destination, fs::Permissions::from_mode(0o755))?;
  Ok(())
}

fn build_rust(source: &Path, target: &str) -> Result<PathBuf> {
  ensure!(
    !target.is_empty()
      && target.len() <= 128
      && target
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')),
    "invalid Rust checker target name"
  );
  let result = super::rust::cargo(source)?
    .args([
      "rustc",
      "--release",
      "--bin",
      target,
      "--message-format=json-render-diagnostics",
      "--",
      "-C",
      "target-feature=+crt-static",
      "-C",
      "strip=symbols",
    ])
    .stderr(Stdio::inherit())
    .output()
    .context("build Rust package checker")?;
  ensure!(
    result.status.success(),
    "Cargo checker build failed: {}",
    result.status
  );
  cargo_executable(result.stdout, target).context("Cargo did not report a checker executable")
}

fn stage_python(entrypoint: &Path, destination: &Path) -> Result<()> {
  let file = fs::OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
    .open(entrypoint)?;
  let metadata = file.metadata()?;
  ensure!(
    metadata.is_file() && metadata.len() <= CHECKER_ENTRYPOINT_LIMIT,
    "invalid Python checker source type or size"
  );
  let mut source = String::new();
  file
    .take(CHECKER_ENTRYPOINT_LIMIT + 1)
    .read_to_string(&mut source)?;
  ensure!(
    source.len() as u64 <= CHECKER_ENTRYPOINT_LIMIT,
    "Python checker source exceeds its size limit"
  );
  // The sandbox invokes a single digest-bound script. Embed the SDK as an
  // ordinary module so checker authors can use the same imports in source.
  let script = format!(
    "import sys as _isos_sys\n\
     from types import ModuleType as _IsosModuleType\n\
     _isos_helper = _IsosModuleType('isos_package_check')\n\
     _isos_sys.modules[_isos_helper.__name__] = _isos_helper\n\
     exec(compile({}, 'isos_package_check.py', 'exec'), _isos_helper.__dict__)\n\
     del _isos_sys, _IsosModuleType, _isos_helper\n\
     exec(compile({}, __file__, 'exec'))\n",
    serde_json::to_string(PYTHON_HELPER)?,
    serde_json::to_string(&source)?,
  );
  ensure!(
    script.len() as u64 <= CHECKER_ENTRYPOINT_LIMIT,
    "packaged Python checker exceeds its size limit"
  );
  fs::write(destination, script)?;
  Ok(())
}
