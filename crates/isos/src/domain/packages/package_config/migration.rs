//! Explicit offline copy of a saved override to a matching UUID archive slot.

use super::{descriptor_and_template, read_saved_config, storage_path, validate_draft};
use crate::{
  app::config::Paths,
  domain::packages::{VerifiedPackage, canonical_json, digest, identity_store, verify_named},
};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{
  fs,
  io::{ErrorKind, Write},
  os::unix::fs::{DirBuilderExt, MetadataExt},
  path::{Path, PathBuf},
};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct MigrationPlan {
  contract: &'static str,
  deployment: String,
  deployment_scope_sha256: String,
  id: String,
  uuid: String,
  version: String,
  config_revision: String,
  source_receipt_sha256: String,
  destination_receipt_sha256: String,
  destination_exists: bool,
  #[serde(skip_serializing_if = "String::is_empty")]
  pub approval: String,
}

impl MigrationPlan {
  fn approval_for(&self, destination_exists: bool) -> Result<String> {
    let unsigned = Self {
      destination_exists,
      approval: String::new(),
      ..self.clone()
    };
    Ok(digest(&canonical_json(&unsigned)?))
  }
}

pub(crate) fn migrate(
  paths: &Paths,
  deployment: &str,
  id: &str,
  uuid: &str,
  version: &str,
  approval: Option<&str>,
) -> Result<MigrationPlan> {
  let _manager = crate::runtime::lock::Lock::take(paths)?;
  let _store = crate::domain::profiles::StoreLock::take(paths)?;
  let from = verify_named(paths, id, version)?;
  let to = identity_store::verify(paths, uuid, version)?;
  require_matching_archives(&from, &to)?;

  let source = storage_path(paths, deployment, &from)?;
  let destination = storage_path(paths, deployment, &to)?;
  let source_parent = source
    .parent()
    .context("source config directory is missing")?;
  let destination_parent = destination
    .parent()
    .context("destination config directory is missing")?;
  config_directories(&paths.data, source_parent, false)?;
  config_directories(&paths.data, destination_parent, false)?;
  let saved = read_saved_config(&source)?.context("named release has no saved config override")?;
  let existing = read_saved_config(&destination)?;
  ensure!(
    existing.as_ref().is_none_or(|config| config == &saved),
    "UUID release has a different saved config override"
  );
  let (descriptor, _) = descriptor_and_template(&to)?;
  validate_draft(&descriptor, &saved, id)
    .map_err(|_| anyhow::anyhow!("saved config does not match the destination descriptor"))?;

  let mut plan = MigrationPlan {
    contract: "isos.package-config-migration@v1",
    deployment: deployment.into(),
    deployment_scope_sha256: digest(
      fs::canonicalize(&paths.data)?
        .as_os_str()
        .as_encoded_bytes(),
    ),
    id: id.into(),
    uuid: uuid.into(),
    version: version.into(),
    config_revision: digest(saved.as_bytes()),
    source_receipt_sha256: from.receipt_digest()?,
    destination_receipt_sha256: to.receipt_digest()?,
    destination_exists: existing.is_some(),
    approval: String::new(),
  };
  plan.approval = plan.approval_for(plan.destination_exists)?;
  if let Some(approval) = approval {
    ensure!(
      plan.approval == approval
        || (plan.destination_exists && plan.approval_for(false)? == approval),
      "package config migration approval does not match current inputs"
    );
    if !plan.destination_exists {
      copy_override(paths, &destination, &saved)?;
      plan.destination_exists = true;
      plan.approval = plan.approval_for(true)?;
    }
  }
  Ok(plan)
}

/// Values prepared under the manager and store locks. Only their digest enters approval.
pub(crate) struct CutoverConfig {
  pub(crate) revision: String,
  copy: Option<(PathBuf, String)>,
}

impl CutoverConfig {
  pub(crate) fn needs_copy(&self) -> bool {
    self.copy.is_some()
  }

  pub(crate) fn stage(&self, paths: &Paths) -> Result<()> {
    if let Some((destination, saved)) = &self.copy {
      copy_override(paths, destination, saved)?;
    }
    Ok(())
  }
}

pub(crate) fn cutover_config(
  paths: &Paths,
  deployment: &str,
  from: &VerifiedPackage,
  to: &VerifiedPackage,
) -> Result<Option<CutoverConfig>> {
  if to.release.package_config.is_none() {
    return Ok(None);
  }
  let source = storage_path(paths, deployment, from)?;
  let destination = storage_path(paths, deployment, to)?;
  for path in [&source, &destination] {
    config_directories(
      &paths.data,
      path.parent().context("missing config directory")?,
      false,
    )?;
  }
  let (descriptor, template) = descriptor_and_template(to)?;
  let source_override = read_saved_config(&source)?;
  let destination_override = read_saved_config(&destination)?;
  let contents = source_override.as_deref().unwrap_or(&template);
  ensure!(
    destination_override
      .as_deref()
      .is_none_or(|saved| saved == contents),
    "UUID release has a different saved config override"
  );
  validate_draft(&descriptor, contents, &to.release.id)
    .map_err(|_| anyhow::anyhow!("saved config does not match the destination descriptor"))?;
  Ok(Some(CutoverConfig {
    revision: digest(contents.as_bytes()),
    copy: source_override
      .filter(|_| destination_override.is_none())
      .map(|saved| (destination, saved)),
  }))
}

fn copy_override(paths: &Paths, destination: &Path, saved: &str) -> Result<()> {
  let parent = destination.parent().context("missing config directory")?;
  config_directories(&paths.data, parent, true)?;
  let mut staged = tempfile::NamedTempFile::new_in(parent)?;
  staged.write_all(saved.as_bytes())?;
  staged.as_file().sync_all()?;
  staged
    .persist_noclobber(destination)
    .context("UUID config override already exists or cannot be published")?;
  fs::File::open(parent)?.sync_all()?;
  Ok(())
}

pub(crate) fn require_matching_archives(
  from: &VerifiedPackage,
  to: &VerifiedPackage,
) -> Result<()> {
  let before = &from.receipt;
  let after = &to.receipt;
  let historically_reviewed = after.historical_attestation_sha256.is_some();
  let same_authority = match (&before.center, &after.center) {
    (None, _) => historically_reviewed,
    (Some(source), Some(target)) => {
      (source.source == target.source && source.key_id == target.key_id)
        || identity_store::reviewed_historical_successor(to, &source.source, &source.key_id)?
    }
    _ => false,
  };
  ensure!(
    from.store_uuid().is_none()
      && to.store_uuid().is_some()
      && before.source_kind.as_deref() == Some("approved_catalog")
      && before.local_link.is_none()
      && same_authority,
    "config migration requires the original signing authority or an independently reviewed historical archive"
  );
  ensure!(
    before.id == after.id
      && before.version == after.version
      && (before.package_uuid == after.package_uuid
        || (before.package_uuid.is_none() && historically_reviewed))
      && before.asset_sha256 == after.asset_sha256
      && before.release_sha256 == after.release_sha256
      && before.payload_sha256 == after.payload_sha256,
    "config migration requires the same verified release in both stores"
  );
  Ok(())
}

/// Check storage components below the configured data directory. New directories
/// are private and recorded before publishing an override in the leaf.
fn config_directories(root: &Path, parent: &Path, create: bool) -> Result<()> {
  let mut current = root.to_path_buf();
  for component in parent.strip_prefix(root)?.components() {
    current.push(component);
    let metadata = match fs::symlink_metadata(&current) {
      Ok(metadata) => metadata,
      Err(error) if error.kind() == ErrorKind::NotFound && !create => return Ok(()),
      Err(error) if error.kind() == ErrorKind::NotFound => {
        fs::DirBuilder::new().mode(0o700).create(&current)?;
        let parent = current.parent().context("config directory has no parent")?;
        fs::File::open(parent)?.sync_all()?;
        fs::symlink_metadata(&current)?
      }
      Err(error) => return Err(error.into()),
    };
    ensure!(
      metadata.is_dir()
        && metadata.uid() == unsafe { libc::geteuid() }
        && metadata.mode() & 0o002 == 0,
      "unsafe package config directory"
    );
  }
  Ok(())
}
