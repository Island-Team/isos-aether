//! Official and explicit checkout modes for package Cargo builds.

use super::official_sdk::Sdk;
use anyhow::{Context, Result, ensure};
use std::{fs, path::Path, process::Command};

const VENDOR: &str = "isos-official-vendor";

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

  let dependencies = manifest
    .get("dependencies")
    .context("guided Rust package requires an installed IsOS node interface dependency")?;
  // Existing scaffolds can still build against the exact release that staged them.
  let mut selected = ["isos-node-interface", "isos-node-sdk"]
    .into_iter()
    .filter_map(|name| dependencies.get(name).map(|dependency| (name, dependency)));
  let (name, dependency) = selected
    .next()
    .context("guided Rust package requires an installed IsOS node interface dependency")?;
  ensure!(
    selected.next().is_none(),
    "guided Rust package declares two IsOS interfaces"
  );
  let suffix = Path::new("share/isos/sdk/rust/crates").join(name);
  let declared = dependency
    .get("path")
    .and_then(toml::Value::as_str)
    .map(Path::new)
    .filter(|path| path.is_absolute() && path.ends_with(&suffix))
    .with_context(|| {
      format!("guided Rust package requires the absolute path of its installed {name}")
    })?;
  let prefix = declared
    .ancestors()
    .nth(suffix.components().count())
    .context("guided Rust package SDK has no installed release")?;
  let root = Sdk::from_release(prefix)
    .and_then(|sdk| sdk.verify_tree("rust"))
    .context("load this package's pinned Rust authoring SDK release")?;
  ensure!(
    declared == root.join("crates").join(name),
    "guided Rust package requires the canonical path of its installed {name}"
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
