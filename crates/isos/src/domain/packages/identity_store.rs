//! Archive storage addressed by a durable package UUID and exact version.
use super::{
  Paths, Receipt, VerifiedPackage, catalog_index::InstallOrigin, checked_file, checked_root,
  config, lineage, read_bounded,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
  fs,
  io::ErrorKind,
  path::{Path, PathBuf},
};

mod continuity;
pub(crate) use continuity::{
  inspect_authority, reviewed_historical_successor, transfer, transfer_from_center,
};
pub(super) use continuity::{
  MAX_HISTORY_BYTES, authorize_archive_for_center, authorize_historical_candidate,
};
use super::origin_transfer::{Envelope, Origin};
use continuity::History;

const DIRECTORY: &str = ".identity-v1";
pub(super) const AUTHORITY: &str = "authority.json";
pub(super) const RECEIPT_SCHEMA: u32 = 3;
pub(super) const HISTORICAL_RECEIPT_SCHEMA: u32 = 4;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Authority {
  schema_version: u32,
  uuid: String,
  source: String,
  key_id: String,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  transfers: Vec<Envelope>,
}

fn checked_if_present(path: &Path) -> Result<bool> {
  match fs::symlink_metadata(path) {
    Ok(_) => {
      checked_root(path)?;
      Ok(true)
    }
    Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
    Err(error) => Err(error.into()),
  }
}

pub(super) fn base(paths: &Paths) -> Result<PathBuf> {
  let store = crate::domain::profiles::store(paths)?;
  checked_if_present(&store)?;
  let base = store.join(DIRECTORY);
  checked_if_present(&base)?;
  Ok(base)
}

pub(super) fn validate_version(version: &str) -> Result<()> {
  ensure!(
    version.len() <= 64,
    "UUID store release version exceeds 64 bytes"
  );
  semver::Version::parse(version).context("UUID store requires an exact SemVer release version")?;
  Ok(())
}

fn authority_at(directory: &Path, uuid: &str) -> Result<Authority> {
  let file = checked_file(directory, AUTHORITY, false)?;
  let authority: Authority = serde_json::from_slice(&read_bounded(&file, MAX_HISTORY_BYTES)?)?;
  ensure!(
    matches!(
      (authority.schema_version, authority.transfers.is_empty()),
      (1, true) | (2, false)
    ) && authority.uuid == uuid
      && authority.key_id.len() == 64
      && authority
        .key_id
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
    "invalid UUID store authority for {uuid}"
  );
  super::catalog_index::validate_source_id(&authority.source)?;
  Ok(authority)
}

fn check_named_authority(paths: &Paths, uuid: &str, origin: &InstallOrigin) -> Result<()> {
  // Existing signed named releases may predate UUID storage. Preserve their
  // authority when the operator first adds this UUID to the durable store.
  for receipt in super::list(paths)? {
    let Some(center) = receipt
      .center
      .filter(|_| receipt.package_uuid.as_deref() == Some(uuid))
    else {
      continue;
    };
    if center.source == origin.source && center.key_id == origin.key_id {
      continue;
    }
    let verified = super::verify(paths, &receipt.id, &receipt.version)?;
    ensure!(
      verified.receipt.package_uuid.as_deref() != Some(uuid),
      "package UUID {uuid} is already bound to Center {} and its signing key by a named receipt",
      center.source
    );
  }
  Ok(())
}

pub(super) struct Destination {
  pub(super) target: PathBuf,
  pub(super) staging_parent: PathBuf,
  first: Option<Authority>,
}

pub(super) fn destination(
  paths: &Paths,
  uuid: &str,
  version: &str,
  center: &InstallOrigin,
  manifest_sha256: &str,
) -> Result<Destination> {
  lineage::validate_uuid(uuid)?;
  validate_version(version)?;
  let base = base(paths)?;
  let directory = base.join(uuid);
  let target = directory.join(version);
  let (staging_parent, first) = if checked_if_present(&directory)? {
    let authority = authority_at(&directory, uuid)?;
    checked_if_present(&target)?;
    History::load(&authority)?.authorize_acquisition(
      uuid,
      &Origin::from(center),
      version,
      manifest_sha256,
    )?;
    (directory, None)
  } else {
    check_named_authority(paths, uuid, center)?;
    (
      base,
      Some(Authority {
        schema_version: 1,
        uuid: uuid.into(),
        source: center.source.clone(),
        key_id: center.key_id.clone(),
        transfers: Vec::new(),
      }),
    )
  };
  Ok(Destination {
    target,
    staging_parent,
    first,
  })
}

impl Destination {
  /// Commit the first verified release and its authority in one rename.
  pub(super) fn publish(self, stage: &Path, payload: &Path) -> Result<()> {
    if let Some(authority) = self.first {
      let lineage = stage.join("lineage");
      fs::create_dir(&lineage)?;
      config::atomic_write(
        &lineage.join(AUTHORITY),
        &super::canonical_json(&authority)?,
      )?;
      fs::rename(
        payload,
        lineage.join(self.target.file_name().context("UUID version missing")?),
      )?;
      fs::File::open(&lineage)?.sync_all()?;
      fs::rename(
        lineage,
        self.target.parent().context("UUID directory missing")?,
      )?;
    } else {
      fs::rename(payload, &self.target)?;
    }
    fs::File::open(self.staging_parent)?.sync_all()?;
    Ok(())
  }
}

pub(crate) fn path(paths: &Paths, uuid: &str, version: &str) -> Result<PathBuf> {
  lineage::validate_uuid(uuid)?;
  validate_version(version)?;
  let directory = base(paths)?.join(uuid);
  checked_if_present(&directory)?;
  let store = directory.join(version);
  checked_if_present(&store)?;
  Ok(store)
}

pub(crate) fn verify(paths: &Paths, uuid: &str, version: &str) -> Result<VerifiedPackage> {
  let store = path(paths, uuid, version)?;
  let directory = checked_root(store.parent().context("UUID directory missing")?)?;
  let authority = authority_at(&directory, uuid)?;
  let package = super::verify_at(store, None, version, Some(uuid))?;
  let history = History::load(&authority)?;
  let center = package
    .receipt
    .center
    .as_ref()
    .context("UUID receipt lacks its original Center")?;
  let manifest = package
    .receipt
    .release_sha256
    .as_deref()
    .context("UUID receipt lacks a manifest digest")?;
  ensure!(
    history.accepts_archive(&Origin::from(center), version, manifest),
    "verified UUID store receipt differs from the bound Center for {uuid}@{version}"
  );
  continuity::verify_archived_review(&history, &package, &Origin::from(center))?;
  Ok(package)
}

pub(crate) fn is_successor(
  paths: &Paths,
  uuid: &str,
  old_source: &str,
  old_key: &str,
  new_source: &str,
  new_key: &str,
) -> Result<bool> {
  lineage::validate_uuid(uuid)?;
  let directory = base(paths)?.join(uuid);
  if !checked_if_present(&directory)? {
    return Ok(false);
  }
  let root = authority_at(&directory, uuid)?;
  Ok(History::load(&root)?.follows(
    &Origin {
      source: old_source.into(),
      key_id: old_key.into(),
    },
    &Origin {
      source: new_source.into(),
      key_id: new_key.into(),
    },
  ))
}

fn versions(directory: &Path) -> Result<Vec<String>> {
  let mut versions = Vec::new();
  for version in fs::read_dir(directory)? {
    let version = version?
      .file_name()
      .into_string()
      .map_err(|_| anyhow::anyhow!("invalid UUID store entry"))?;
    if version != AUTHORITY && !version.starts_with('.') {
      validate_version(&version)?;
      versions.push(version);
    }
  }
  versions.sort();
  Ok(versions)
}

fn slots(paths: &Paths) -> Result<Vec<(String, String)>> {
  let base = base(paths)?;
  if !checked_if_present(&base)? {
    return Ok(Vec::new());
  }
  let mut slots = Vec::new();
  for entry in fs::read_dir(base)? {
    let entry = entry?;
    let uuid = entry
      .file_name()
      .into_string()
      .map_err(|_| anyhow::anyhow!("invalid UUID store directory"))?;
    if uuid.starts_with('.') {
      continue;
    }
    lineage::validate_uuid(&uuid)?;
    ensure!(
      entry.file_type()?.is_dir(),
      "invalid UUID store directory for {uuid}"
    );
    slots.extend(
      versions(&entry.path())?
        .into_iter()
        .map(|version| (uuid.clone(), version)),
    );
  }
  slots.sort();
  Ok(slots)
}

/// Remove one verified release after checking references under the shared store lock.
pub(crate) fn remove(paths: &Paths, uuid: &str, version: &str) -> Result<()> {
  use crate::{domain::profiles, runtime::lock::Lock};

  lineage::validate_uuid(uuid)?;
  validate_version(version)?;
  let _manager = Lock::take(paths)?;
  let _store = profiles::StoreLock::take(paths)?;
  let package = verify(paths, uuid, version)?;
  ensure_removable(paths, &package, uuid, version)?;
  super::removal::remove_verified_slot(&package)
}

/// Check the exact release under the manager and store locks.
pub(super) fn ensure_removable(
  paths: &Paths,
  package: &VerifiedPackage,
  uuid: &str,
  version: &str,
) -> Result<()> {
  use super::StoreSlot;
  use crate::domain::profiles;

  let slot = StoreSlot::Uuid { uuid, version };
  profiles::ensure_slot_unreferenced(paths, slot)?;
  super::ensure_local_slot_unreferenced(paths, slot)?;

  for (installed_uuid, installed_version) in slots(paths)? {
    if installed_uuid == uuid && installed_version == version {
      continue;
    }
    let installed = verify(paths, &installed_uuid, &installed_version)?;
    ensure!(
      !installed.release.dependencies.iter().any(|dependency| {
        dependency.version == version
          && dependency
            .uuid
            .as_deref()
            .map_or(dependency.id == package.release.id, |pin| pin == uuid)
      }),
      "package {slot} is required by installed package {} ({installed_uuid}@{installed_version})",
      installed.release.id
    );
  }

  Ok(())
}

pub(crate) fn list(paths: &Paths) -> Result<Vec<Receipt>> {
  slots(paths)?
    .into_iter()
    .map(|(uuid, version)| Ok(verify(paths, &uuid, &version)?.receipt))
    .collect()
}

pub(super) fn current_origin(paths: &Paths, uuid: &str) -> Result<Origin> {
  lineage::validate_uuid(uuid)?;
  let directory = checked_root(&base(paths)?.join(uuid))?;
  Ok(
    History::load(&authority_at(&directory, uuid)?)?
      .current()
      .clone(),
  )
}

#[derive(Serialize)]
pub(crate) struct InventoryRow {
  #[serde(flatten)]
  receipt: Receipt,
  configurable: bool,
}

impl InventoryRow {
  pub(super) fn into_receipt(self) -> Receipt {
    self.receipt
  }

  pub(crate) fn is_historical(&self) -> bool {
    self.receipt.schema_version == HISTORICAL_RECEIPT_SCHEMA
  }
}

impl From<VerifiedPackage> for InventoryRow {
  fn from(package: VerifiedPackage) -> Self {
    Self {
      configurable: package.release.package_config.is_some(),
      receipt: package.receipt,
    }
  }
}

pub(crate) fn inventory(paths: &Paths) -> Result<Vec<InventoryRow>> {
  Ok(
    slots(paths)?
      .into_iter()
      .filter_map(|(uuid, version)| match verify(paths, &uuid, &version) {
        Ok(package) => Some(package.into()),
        Err(error) => {
          tracing::warn!(%uuid, %version, %error, "UUID package inventory excludes an unverifiable slot");
          None
        }
      })
      .collect(),
  )
}
