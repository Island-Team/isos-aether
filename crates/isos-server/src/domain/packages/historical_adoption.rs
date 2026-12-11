//! Operator approval for adopting an exact, reviewed historical archive.

use super::{
  Paths, Release, VerifiedPackage,
  catalog_index::{InstallOrigin, historical::HistoricalProof},
  digest, download_preview, identity_store, install_historical_archive, release,
  release_manifest_sha256, verify,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::path::Path;

pub(crate) fn adopt(
  paths: &Paths,
  proof: &HistoricalProof,
  archive: Option<&Path>,
  approval: Option<&str>,
) -> Result<Value> {
  identity_store::authorize_historical_candidate(paths, proof)?;
  let release = proof.release();
  let download = download_preview(release)?;
  let named = named_receipt(paths, proof)?;
  if let Some(archive) = archive {
    let asset = release.select_asset(&release::Platform::current())?;
    ensure!(
      archive.is_file(),
      "historical package archive must be a regular file"
    );
    release::verify_file(asset, archive)?;
  }
  let mut plan = json!({
    "contract": "isos.historical-package-adoption@v1",
    "id": release.id,
    "version": release.version,
    "uuid": proof.uuid(),
    "center": proof.origin(),
    "review_id": proof.review_id(),
    "evidence_sha256": proof.evidence_sha256(),
    "manifest_sha256": proof.manifest_sha256(),
    "receipt_manifest_sha256": release_manifest_sha256(release)?,
    "asset": download,
    "named_receipt_sha256": named,
  });
  let approved = digest(&serde_json::to_vec(&plan)?);
  plan["approval"] = json!(approved);
  if let Some(approval) = approval {
    ensure!(
      approval == approved,
      "historical package adoption approval changed"
    );
    let installed = install_historical_archive(paths, proof, archive, named.as_deref())?;
    plan["installed"] = json!(installed);
  }
  Ok(plan)
}

/// A verified named receipt anchors migration when this deployment already has one.
pub(super) fn named_receipt(paths: &Paths, proof: &HistoricalProof) -> Result<Option<String>> {
  let release = proof.release();
  let path = super::package_path(paths, &release.id, &release.version)?;
  match std::fs::symlink_metadata(path) {
    Ok(_) => (),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
    Err(error) => return Err(error).context("locate previous named package receipt"),
  }
  let previous = verify(paths, &release.id, &release.version)?;
  if let Some(center) = &previous.receipt.center {
    ensure!(
      (center.source == proof.origin().source && center.key_id == proof.origin().key_id)
        || identity_store::is_successor(
          paths,
          proof.uuid(),
          &center.source,
          &center.key_id,
          &proof.origin().source,
          &proof.origin().key_id,
        )?,
      "historical adoption requires the named archive's original or jointly approved successor Center"
    );
  }
  ensure!(
    previous.receipt.release_sha256.as_deref() == Some(release_manifest_sha256(release)?.as_str())
      && previous
        .receipt
        .package_uuid
        .as_deref()
        .is_none_or(|uuid| uuid == proof.uuid()),
    "reviewed historical proof differs from the installed named package"
  );
  Ok(Some(previous.receipt_digest()?))
}

/// Select only a reviewed, locally verified copy matching the exact indexed release.
pub(super) fn installed_for_index(
  paths: &Paths,
  origin: &InstallOrigin,
  release: &Release,
) -> Result<Option<VerifiedPackage>> {
  let manifest = release_manifest_sha256(release)?;
  let mut selected = None;
  for receipt in identity_store::list(paths)? {
    if receipt.id != release.id
      || receipt.version != release.version
      || receipt.historical_attestation_sha256.is_none()
      || receipt.release_sha256.as_deref() != Some(manifest.as_str())
    {
      continue;
    }
    let center = receipt
      .center
      .as_ref()
      .context("reviewed archive has no Center")?;
    let uuid = receipt
      .package_uuid
      .as_deref()
      .context("reviewed archive has no UUID")?;
    if (center.source != origin.source || center.key_id != origin.key_id)
      && !identity_store::is_successor(
        paths,
        uuid,
        &center.source,
        &center.key_id,
        &origin.source,
        &origin.key_id,
      )?
    {
      continue;
    }
    ensure!(
      selected.is_none(),
      "historical release matches multiple reviewed UUID archives"
    );
    let installed = identity_store::verify(paths, uuid, &release.version)?;
    identity_store::authorize_archive_for_center(&installed, origin)?;
    selected = Some(installed);
  }
  Ok(selected)
}
