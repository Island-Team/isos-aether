//! Protect selected package slots before removing their verified bytes.
use super::{
  VerifiedPackage, canonical_json, collect_pins, digest, identity_store, lineage, list,
  package_path, validate_identity, verify, verify_named,
};
use crate::{app::config::Paths, domain::profiles, runtime::lock::Lock};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{fmt, fs, io::ErrorKind};

#[derive(Clone, Copy)]
pub(crate) enum StoreSlot<'a> {
  Named { id: &'a str, version: &'a str },
  Uuid { uuid: &'a str, version: &'a str },
}

impl StoreSlot<'_> {
  pub(crate) fn matches(self, id: &str, version: &str, uuid: Option<&str>) -> bool {
    match self {
      Self::Named {
        id: expected,
        version: pinned,
      } => uuid.is_none() && id == expected && version == pinned,
      Self::Uuid {
        uuid: expected,
        version: pinned,
      } => uuid == Some(expected) && version == pinned,
    }
  }
}

impl fmt::Display for StoreSlot<'_> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let (id, version) = match self {
      Self::Named { id, version } => (id, version),
      Self::Uuid { uuid, version } => (uuid, version),
    };
    write!(f, "{id}@{version}")
  }
}

pub fn remove(paths: &Paths, id: &str, version: &str) -> Result<()> {
  let _lock = Lock::take(paths)?;
  let _store_lock = profiles::StoreLock::take(paths)?;
  ensure_named_dependencies_unreferenced(paths, id, version)?;
  profiles::ensure_unreferenced(paths, id, version)?;
  let path = package_path(paths, id, version)?;
  ensure!(
    path.join("receipt.json").is_file(),
    "package version is not installed"
  );
  ensure_local_unreferenced(paths, id, version)?;
  fs::remove_dir_all(path)?;
  Ok(())
}

fn ensure_named_dependencies_unreferenced(paths: &Paths, id: &str, version: &str) -> Result<()> {
  for installed in list(paths)? {
    if installed.id == id && installed.version == version {
      continue;
    }
    let package = verify(paths, &installed.id, &installed.version)?;
    ensure!(
      !package
        .release
        .dependencies
        .iter()
        .any(|dependency| dependency.id == id && dependency.version == version),
      "package {id}@{version} is required by installed package {}@{}",
      installed.id,
      installed.version
    );
  }
  Ok(())
}

#[derive(Debug, Serialize)]
pub(crate) struct UninstallPreview {
  id: String,
  version: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  package_uuid: Option<String>,
  receipt_sha256: String,
  approval: String,
}

#[derive(Debug)]
pub(crate) enum UninstallError {
  InvalidSelector(anyhow::Error),
  NotInstalled,
  NotVerified(anyhow::Error),
  Restricted(anyhow::Error),
  StaleApproval,
  State(anyhow::Error),
}

impl fmt::Display for UninstallError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::InvalidSelector(_) => "invalid package uninstall selector",
      Self::NotInstalled => "package version is not installed",
      Self::NotVerified(_) => "installed package could not be verified for uninstall",
      Self::Restricted(_) => "package uninstall is blocked by a reference or unverifiable state",
      Self::StaleApproval => "package uninstall approval differs from the installed receipt",
      Self::State(_) => "package uninstall state is unavailable",
    })
  }
}

impl std::error::Error for UninstallError {
  fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
    match self {
      Self::InvalidSelector(error)
      | Self::NotVerified(error)
      | Self::Restricted(error)
      | Self::State(error) => Some(error.as_ref()),
      Self::NotInstalled | Self::StaleApproval => None,
    }
  }
}

pub(crate) fn preview_uninstall(
  paths: &Paths,
  id: &str,
  version: &str,
  package_uuid: Option<&str>,
) -> Result<UninstallPreview, UninstallError> {
  let slot = uninstall_slot(id, version, package_uuid).map_err(UninstallError::InvalidSelector)?;
  let _manager = Lock::take(paths).map_err(UninstallError::State)?;
  let _store = profiles::StoreLock::take(paths).map_err(UninstallError::State)?;
  let package = verify_uninstall_target(paths, slot, id)?;
  ensure_slot_removable(paths, slot, &package).map_err(UninstallError::Restricted)?;
  uninstall_preview(&package).map_err(UninstallError::State)
}

pub(crate) fn uninstall_reviewed(
  paths: &Paths,
  id: &str,
  version: &str,
  package_uuid: Option<&str>,
  approval: &str,
) -> Result<(), UninstallError> {
  let slot = uninstall_slot(id, version, package_uuid).map_err(UninstallError::InvalidSelector)?;
  let _manager = Lock::take(paths).map_err(UninstallError::State)?;
  let _store = profiles::StoreLock::take(paths).map_err(UninstallError::State)?;
  let package = verify_uninstall_target(paths, slot, id)?;
  let reviewed = uninstall_preview(&package).map_err(UninstallError::State)?;
  if approval != reviewed.approval {
    return Err(UninstallError::StaleApproval);
  }
  ensure_slot_removable(paths, slot, &package).map_err(UninstallError::Restricted)?;
  remove_verified_slot(&package).map_err(UninstallError::State)
}

fn uninstall_slot<'a>(
  id: &'a str,
  version: &'a str,
  uuid: Option<&'a str>,
) -> Result<StoreSlot<'a>> {
  validate_identity(id, version)?;
  if let Some(uuid) = uuid {
    lineage::validate_uuid(uuid)?;
    identity_store::validate_version(version)?;
    Ok(StoreSlot::Uuid { uuid, version })
  } else {
    Ok(StoreSlot::Named { id, version })
  }
}

fn verify_uninstall_target(
  paths: &Paths,
  slot: StoreSlot<'_>,
  expected_id: &str,
) -> Result<VerifiedPackage, UninstallError> {
  let path = match slot {
    StoreSlot::Named { id, version } => package_path(paths, id, version),
    StoreSlot::Uuid { uuid, version } => identity_store::path(paths, uuid, version),
  }
  .map_err(UninstallError::State)?;
  match fs::symlink_metadata(&path) {
    Ok(_) => {}
    Err(error) if error.kind() == ErrorKind::NotFound => return Err(UninstallError::NotInstalled),
    Err(error) => return Err(UninstallError::State(error.into())),
  }
  let package = match slot {
    StoreSlot::Named { id, version } => verify_named(paths, id, version),
    StoreSlot::Uuid { uuid, version } => identity_store::verify(paths, uuid, version),
  }
  .map_err(UninstallError::NotVerified)?;
  if package.receipt.id != expected_id {
    return Err(UninstallError::InvalidSelector(anyhow::anyhow!(
      "package ID differs from the exact installed receipt"
    )));
  }
  Ok(package)
}

fn uninstall_preview(package: &VerifiedPackage) -> Result<UninstallPreview> {
  let receipt_sha256 = package.receipt_digest()?;
  let approval = digest(&canonical_json(&serde_json::json!({
    "operation": "isos.package.uninstall@v1",
    "id": package.receipt.id,
    "version": package.receipt.version,
    "package_uuid": package.store_uuid(),
    "store_slot": package.store.as_os_str().as_encoded_bytes(),
    "receipt_sha256": receipt_sha256,
  }))?);
  Ok(UninstallPreview {
    id: package.receipt.id.clone(),
    version: package.receipt.version.clone(),
    package_uuid: package.store_uuid().map(str::to_owned),
    receipt_sha256,
    approval,
  })
}

fn ensure_slot_removable(
  paths: &Paths,
  slot: StoreSlot<'_>,
  package: &VerifiedPackage,
) -> Result<()> {
  match slot {
    StoreSlot::Named { id, version } => {
      ensure_named_dependencies_unreferenced(paths, id, version)?;
      profiles::ensure_unreferenced(paths, id, version)?;
      ensure_local_unreferenced(paths, id, version)
    }
    StoreSlot::Uuid { uuid, version } => {
      identity_store::ensure_removable(paths, package, uuid, version)
    }
  }
}

pub(super) fn remove_verified_slot(package: &VerifiedPackage) -> Result<()> {
  let parent = package
    .store
    .parent()
    .context("package directory missing")?;
  let directory = fs::File::open(parent)?;
  let stage = tempfile::Builder::new()
    .prefix(".package-removal-")
    .tempdir_in(parent)?;
  let staged_release = stage.path().join("release");
  fs::rename(&package.store, &staged_release)?;
  if let Err(sync_error) = directory.sync_all() {
    if let Err(restore_error) = fs::rename(&staged_release, &package.store) {
      let staging = stage.keep();
      return Err(restore_error).with_context(|| {
        format!(
          "restore package from {} after directory sync failed: {sync_error}",
          staging.display()
        )
      });
    }
    return Err(sync_error).context("sync package directory after removing release");
  }
  if let Err(error) = stage.close() {
    tracing::warn!(
      %error,
      id = %package.receipt.id,
      version = %package.receipt.version,
      "removed package needs staging cleanup"
    );
  }
  Ok(())
}

pub(crate) fn ensure_local_unreferenced(paths: &Paths, id: &str, version: &str) -> Result<()> {
  ensure_local_slot_unreferenced(paths, StoreSlot::Named { id, version })
}

pub(crate) fn ensure_local_slot_unreferenced(paths: &Paths, slot: StoreSlot<'_>) -> Result<()> {
  crate::domain::profiles::ensure_active_unreferenced(paths, slot)?;
  let generated = paths.data.join("state/generated");
  if generated.exists() {
    for deployment in fs::read_dir(generated)? {
      let root = deployment?.path();
      let selected = root.join("selection.json");
      if !selected.exists() {
        continue;
      }
      let selection: serde_json::Value = serde_json::from_slice(&fs::read(selected)?)?;
      let deployment = root
        .file_name()
        .and_then(|v| v.to_str())
        .context("invalid deployment directory")?;
      let saved = fs::read(paths.node_graph_path(deployment))
        .context("read current applied deployment graph")?;
      let current_revision = crate::domain::graph::graph_contract::revision(&saved);

      for (revision, entry) in selection["entries"]
        .as_object()
        .context("invalid generated selection")?
      {
        if revision != &current_revision {
          continue;
        }
        let valid_hash = |s: &str| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit());
        ensure!(valid_hash(revision), "invalid generated revision");
        let generation = entry["generation"]
          .as_str()
          .context("legacy generated selection must be reapplied before package removal")?;
        ensure!(valid_hash(generation), "invalid generated generation");
        let manifest: serde_json::Value = serde_json::from_slice(&fs::read(
          root
            .join("v2")
            .join(revision)
            .join(generation)
            .join("manifest.json"),
        )?)?;
        let packages = manifest["packages"]
          .as_array()
          .context("invalid generated package inventory")?;
        for package in packages {
          let id = package["id"]
            .as_str()
            .context("invalid generated package ID")?;
          let version = package["version"]
            .as_str()
            .context("invalid generated package version")?;
          let uuid = inventory_store_uuid(package)?;
          ensure!(
            !slot.matches(id, version, uuid),
            "package is referenced by an applied deployment; change requirements and re-Apply first"
          );
        }
        if matches!(slot, StoreSlot::Uuid { .. })
          && packages.iter().any(|p| p["package_uuid"].is_null())
        {
          let graph = serde_json::from_slice(&saved)?;
          ensure!(
            !uuid_graph_references(&graph, slot)?,
            "package is referenced by an applied deployment; change requirements and re-Apply first"
          );
        }
      }
    }
  }
  let deployment_dir = paths.config.join("deployments");
  let deployments = match fs::read_dir(&deployment_dir) {
    Ok(deployments) => Some(deployments),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
    Err(error) => {
      return Err(error).with_context(|| format!("read {}", deployment_dir.display()));
    }
  };
  for deployment in deployments.into_iter().flatten() {
    let deployment = deployment?;
    if deployment
      .file_name()
      .to_string_lossy()
      .ends_with(".nodes.json")
    {
      let graph: serde_json::Value = serde_json::from_slice(&fs::read(deployment.path())?)?;
      let referenced = match slot {
        StoreSlot::Named { .. } => collect_pins(&graph)?
          .iter()
          .any(|pin| slot.matches(&pin.id, &pin.version, None)),
        StoreSlot::Uuid { .. } => uuid_graph_references(&graph, slot)?,
      };
      if referenced {
        anyhow::bail!(
          "package is referenced by an applied node graph; remove that reference first"
        );
      }
    }
  }
  Ok(())
}

fn uuid_graph_references(graph: &serde_json::Value, slot: StoreSlot<'_>) -> Result<bool> {
  use crate::domain::graph::requirements;
  let Some(bindings) = requirements::uuid_store_bindings(graph)? else {
    return Ok(false);
  };
  requirements::validate(graph)?;
  Ok(
    bindings
      .iter()
      .any(|(id, pin)| slot.matches(id, &pin.version, Some(&pin.uuid))),
  )
}

/// A missing UUID identifies legacy named inventory. Validate any explicit UUID.
pub(crate) fn inventory_store_uuid(package: &serde_json::Value) -> Result<Option<&str>> {
  package
    .get("package_uuid")
    .filter(|value| !value.is_null())
    .map(|value| {
      let uuid = value.as_str().context("invalid package inventory UUID")?;
      super::lineage::validate_uuid(uuid)?;
      Ok(uuid)
    })
    .transpose()
}
