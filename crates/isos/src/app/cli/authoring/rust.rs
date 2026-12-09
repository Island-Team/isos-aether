//! Official and explicit checkout modes for package Cargo builds.

use super::official_sdk::Sdk;
use anyhow::{Context, Result, ensure};
use serde_json::json;
use std::{fs, path::Path, process::Command};

pub(super) const WORKER: &str = "isos-worker";
const VENDOR: &str = "isos-official-vendor";
const SDK_CRATE: &str = "crates/isos-node-sdk";

pub(super) fn scaffold(path: &Path, sdk_source: Option<&Path>) -> Result<()> {
  let installed = sdk_source.is_none().then(installed_rust).transpose()?;
  let sdk_crate = if let Some(root) = &installed {
    let vendor = root.join("vendor");
    fs::create_dir(path.join(".cargo"))?;
    fs::write(
      path.join(".cargo/config.toml"),
      toml::to_string(&json!({
        "net": {"offline":true},
        "source": {
          "crates-io":{"replace-with":VENDOR},
          (VENDOR):{"directory":vendor}
        }
      }))?,
    )?;
    fs::copy(root.join("scaffold-Cargo.lock"), path.join("Cargo.lock"))?;
    root.join(SDK_CRATE)
  } else {
    sdk_source
      .expect("explicit source")
      .canonicalize()
      .context("locate SDK checkout")?
  };
  ensure!(
    sdk_crate.join("Cargo.toml").is_file(),
    "the SDK source must name the isos-node-sdk crate directory"
  );
  let mut manifest = json!({
    "workspace": {},
    "package": {"name":WORKER,"version":"0.1.0","edition":"2024","publish":false},
    "dependencies": {"isos-node-sdk":{"path":sdk_crate},"serde":{"version":"1","features":["derive"]},"serde_json":"1"}
  });
  if installed.is_some() {
    manifest["package"]["metadata"]["isos"]["official-sdk"] = json!(true);
  }
  fs::write(path.join("Cargo.toml"), toml::to_string(&manifest)?)?;
  Ok(())
}

fn installed_rust() -> Result<std::path::PathBuf> {
  Sdk::installed()
    .and_then(|sdk| sdk.verify_tree("rust"))
    .context("load the installed Rust authoring SDK; from a checkout use --sdk-source with the isos-node-sdk crate")
}

pub(super) fn cargo(source: &Path) -> Result<Command> {
  let mut command = Command::new("cargo");
  command.current_dir(source);
  let manifest = match fs::read_to_string(source.join("Cargo.toml")) {
    Ok(manifest) => {
      toml::from_str::<toml::Value>(&manifest).context("read Cargo package manifest")?
    }
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(command),
    Err(error) => return Err(error).context("read Cargo package manifest"),
  };
  if !manifest
    .get("package")
    .and_then(|package| package.get("metadata"))
    .and_then(|metadata| metadata.get("isos"))
    .and_then(|isos| isos.get("official-sdk"))
    .and_then(toml::Value::as_bool)
    .unwrap_or(false)
  {
    return Ok(command);
  }

  let suffix = Path::new("share/isos/sdk/rust/crates/isos-node-sdk");
  let declared = manifest
    .get("dependencies")
    .and_then(|dependencies| dependencies.get("isos-node-sdk"))
    .and_then(|dependency| dependency.get("path"))
    .and_then(toml::Value::as_str)
    .map(Path::new)
    .filter(|path| path.is_absolute() && path.ends_with(suffix))
    .context("guided Rust package requires the absolute path of its installed isos-node-sdk")?;
  let prefix = declared
    .ancestors()
    .nth(suffix.components().count())
    .context("guided Rust package SDK has no installed release")?;
  let root = Sdk::from_release(prefix)
    .and_then(|sdk| sdk.verify_tree("rust"))
    .context("load this package's pinned Rust authoring SDK release")?;
  ensure!(
    declared == root.join(SDK_CRATE),
    "guided Rust package requires the canonical path of its installed isos-node-sdk"
  );
  ensure!(
    fs::read(source.join("Cargo.lock")).context("read the guided Rust package Cargo.lock")?
      == fs::read(root.join("scaffold-Cargo.lock"))?,
    "guided Rust Cargo.lock differs from the installed SDK lock; select an explicit SDK workflow to customize dependencies"
  );
  let vendor = root.join("vendor");
  let vendor = toml::Value::String(
    vendor
      .to_str()
      .context("official Rust SDK path must be UTF-8")?
      .to_owned(),
  );
  command
    .arg("--frozen")
    .arg("--config")
    .arg(format!("source.crates-io.replace-with=\"{VENDOR}\""))
    .arg("--config")
    .arg(format!("source.{VENDOR}.directory={vendor}"));
  Ok(command)
}
