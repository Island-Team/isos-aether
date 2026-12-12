//! Locate and verify authoring files belonging to this installed manager.

use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
  collections::BTreeMap,
  env,
  fs::{self, File},
  os::unix::fs::PermissionsExt,
  path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct Inventory {
  schema_version: u32,
  product_version: String,
  source_commit: Option<String>,
  files: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Release {
  product_version: String,
  source_commit: Option<String>,
  authoring_sdk_sha256: String,
}

pub(crate) struct Sdk {
  root: PathBuf,
  inventory: Inventory,
}

impl Sdk {
  pub(crate) fn installed() -> Result<Self> {
    let executable = env::current_exe()?.canonicalize()?;
    let prefix = executable
      .parent()
      .and_then(Path::parent)
      .filter(|_| executable.ends_with("libexec/isos"))
      .context("the official authoring SDK requires an installed IsOS product")?;
    let sdk = Self::from_release(prefix)?;
    ensure!(
      sdk.inventory.product_version == env!("CARGO_PKG_VERSION"),
      "official authoring SDK version differs from the installed manager"
    );
    Ok(sdk)
  }

  pub(super) fn from_release(prefix: &Path) -> Result<Self> {
    let executable = prefix.join("libexec/isos");
    ensure!(
      executable.canonicalize()? == executable
        && fs::symlink_metadata(&executable).is_ok_and(|metadata| {
          metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
        }),
      "the official authoring SDK must belong to an installed IsOS release"
    );
    let root = prefix.join("share/isos/sdk");
    ensure!(
      root.canonicalize()? == root,
      "invalid official authoring SDK path"
    );
    let receipt =
      read_regular(&prefix.join("RELEASE.json")).context("read installed IsOS release")?;
    let release: Release = serde_json::from_slice(&receipt)
      .context("installed release has no official authoring SDK")?;
    let manifest = read_regular(&root.join("SDK.json")).context("read installed SDK inventory")?;
    ensure!(
      hex::encode(Sha256::digest(&manifest)) == release.authoring_sdk_sha256,
      "official authoring SDK inventory differs from the installed release"
    );
    let inventory: Inventory = serde_json::from_slice(&manifest)?;
    ensure!(
      inventory.schema_version == 1
        && release.product_version == inventory.product_version
        && release.source_commit == inventory.source_commit,
      "official authoring SDK identity differs from the installed release"
    );
    Ok(Self { root, inventory })
  }

  pub(crate) fn verify_file(&self, relative: &str) -> Result<PathBuf> {
    let expected = self
      .inventory
      .files
      .get(relative)
      .with_context(|| format!("official authoring SDK inventory has no {relative}"))?;
    let path = self.root.join(relative);
    ensure!(
      path.canonicalize()? == path && fs::symlink_metadata(&path)?.is_file(),
      "invalid official authoring SDK file {relative}"
    );
    let mut digest = Sha256::new();
    std::io::copy(&mut File::open(&path)?, &mut digest)?;
    ensure!(
      hex::encode(digest.finalize()) == *expected,
      "official authoring SDK file differs from its inventory: {relative}"
    );
    Ok(path)
  }

  pub(crate) fn verify_tree(&self, relative: &str) -> Result<PathBuf> {
    let directory = self.root.join(relative);
    ensure!(
      directory.canonicalize()? == directory && directory.is_dir(),
      "invalid official authoring SDK directory {relative}"
    );
    let prefix = format!("{relative}/");
    let expected = self
      .inventory
      .files
      .keys()
      .filter(|path| path.starts_with(&prefix))
      .count();
    let mut pending = vec![directory.clone()];
    let mut files = 0;
    while let Some(parent) = pending.pop() {
      for entry in fs::read_dir(parent)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
          pending.push(entry.path());
        } else {
          self.verify_file(
            entry
              .path()
              .strip_prefix(&self.root)?
              .to_str()
              .context("official authoring SDK contains a non-UTF-8 path")?,
          )?;
          files += 1;
        }
      }
    }
    ensure!(
      files > 0 && files == expected,
      "official authoring SDK inventory is incomplete for {relative}"
    );
    Ok(directory)
  }
}

fn read_regular(path: &Path) -> Result<Vec<u8>> {
  ensure!(
    fs::symlink_metadata(path)?.is_file(),
    "invalid installed SDK metadata file {}",
    path.display()
  );
  Ok(fs::read(path)?)
}

/// Inspect the installed catalog, or verify the files for one exact type.
pub(super) fn inspect(type_id: Option<&str>, json: bool) -> Result<()> {
  use crate::app::cli::package::bindings::{
    OFFICIAL_INDEX_FORMAT, OFFICIAL_INDEX_PATH, OfficialIndex, OfficialStatus,
  };

  let sdk = Sdk::installed()?;
  let index_path = sdk.verify_file(OFFICIAL_INDEX_PATH)?;
  let mut index: OfficialIndex =
    serde_json::from_slice(&fs::read(&index_path)?).context("read official datatype index")?;
  ensure!(
    index.format == OFFICIAL_INDEX_FORMAT,
    "unsupported official datatype index format"
  );
  if let Some(type_id) = type_id {
    index.types.retain(|entry| entry.type_id == type_id);
    let [entry] = index.types.as_slice() else {
      anyhow::bail!("official datatype index has no unique entry for {type_id}");
    };
    ensure!(
      Path::new(&entry.directory).file_name() == Some(std::ffi::OsStr::new(&entry.directory)),
      "invalid official datatype directory"
    );
    let directory = format!("types/{}", entry.directory);
    let descriptor = format!("{directory}/descriptor.json");
    sdk.verify_file(&descriptor)?;
    ensure!(
      sdk.inventory.files.get(&descriptor) == Some(&entry.descriptor_sha256),
      "official datatype descriptor does not match its index"
    );
    if matches!(entry.status, OfficialStatus::Generated) {
      for name in [
        "bindings.rs",
        "bindings.py",
        "bindings.hpp",
        "bindings.lock.json",
      ] {
        sdk.verify_file(&format!("{directory}/{name}"))?;
      }
    }
  }
  if json {
    println!(
      "{}",
      serde_json::to_string_pretty(&serde_json::json!({
        "format": index.format,
        "sdk_root": sdk.root,
        "index_path": index_path,
        "types": index.types,
      }))?
    );
  } else {
    println!("Official SDK at {}", sdk.root.display());
    for entry in index.types {
      let directory = sdk.root.join("types").join(&entry.directory);
      match entry.status {
        OfficialStatus::Generated => {
          println!("{}\tgenerated\t{}", entry.type_id, directory.display());
        }
        OfficialStatus::DescriptorOnly { reason } => {
          println!(
            "{}\tdescriptor only\t{}",
            entry.type_id,
            directory.display()
          );
          if type_id.is_some() {
            println!("{}", reason.message);
          }
        }
      }
    }
  }
  Ok(())
}
