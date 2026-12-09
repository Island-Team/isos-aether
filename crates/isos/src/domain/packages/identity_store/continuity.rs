//! Sealed history of mutually authorized additions to a UUID store trust root.

use super::{AUTHORITY, Authority, Paths, checked_root, read_bounded};
use crate::domain::packages::{
  VerifiedPackage, canonical_json,
  catalog_index::{self, historical},
  config, digest, lineage,
  origin_transfer::{Envelope, MAX_ENVELOPE_BYTES, Origin, Verified},
};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{collections::BTreeMap, fs, path::Path};

pub(in crate::domain::packages) const MAX_HISTORY_BYTES: u64 = 8 * MAX_ENVELOPE_BYTES;

pub(super) struct History {
  origins: Vec<Origin>,
  head: Option<String>,
  releases: BTreeMap<String, (String, usize)>,
  historical_reviews: BTreeMap<String, String>,
}

impl History {
  pub(super) fn load(root: &Authority) -> Result<Self> {
    let mut history = Self {
      origins: vec![Origin {
        source: root.source.clone(),
        key_id: root.key_id.clone(),
      }],
      head: None,
      releases: BTreeMap::new(),
      historical_reviews: BTreeMap::new(),
    };
    for envelope in &root.transfers {
      let proof = envelope.verify()?;
      history.check_next(&proof, &root.uuid)?;
      history.append(proof);
    }
    Ok(history)
  }

  fn check_next(&self, proof: &Verified, uuid: &str) -> Result<()> {
    ensure!(
      proof.uuid == uuid
        && proof.sequence == self.origins.len() as u64
        && proof.previous_sha256 == self.head
        && &proof.from == self.current(),
      "transfer proof does not extend the current UUID authority"
    );
    ensure!(
      !self.origins.contains(&proof.to),
      "transfer cannot restore a retired authority"
    );
    ensure!(
      !proof.releases.is_empty()
        && self
          .releases
          .iter()
          .all(|(version, (digest, _))| proof.releases.get(version) == Some(digest)),
      "transfer must preserve all committed release manifests"
    );
    ensure!(
      self
        .historical_reviews
        .iter()
        .all(|(version, digest)| { proof.historical_reviews.get(version) == Some(digest) }),
      "transfer must preserve all committed historical reviews"
    );
    Ok(())
  }

  fn append(&mut self, proof: Verified) {
    let epoch = self.origins.len() - 1;
    for (version, digest) in proof.releases {
      self.releases.entry(version).or_insert((digest, epoch));
    }
    self.historical_reviews = proof.historical_reviews;
    self.origins.push(proof.to);
    self.head = Some(proof.sha256);
  }

  pub(super) fn current(&self) -> &Origin {
    self.origins.last().expect("original UUID authority")
  }

  fn position(&self, origin: &Origin) -> Option<usize> {
    self.origins.iter().position(|approved| approved == origin)
  }

  pub(super) fn follows(&self, from: &Origin, to: &Origin) -> bool {
    self
      .position(from)
      .zip(self.position(to))
      .is_some_and(|(from, to)| from <= to)
  }

  pub(super) fn accepts_archive(&self, origin: &Origin, version: &str, manifest: &str) -> bool {
    if self.position(origin).is_none() {
      return false;
    }
    self.releases.get(version).map_or_else(
      || origin == self.current(),
      |(expected, _)| expected == manifest,
    )
  }

  fn require_historical_review(&self, origin: &Origin, version: &str, review: &str) -> Result<()> {
    if let Some(expected) = self.historical_reviews.get(version) {
      ensure!(
        expected == review,
        "historical review differs from its committed evidence"
      );
    } else if let Some((_, publisher)) = self.releases.get(version) {
      ensure!(
        self.origins.get(*publisher) == Some(origin),
        "successor recovery requires a committed historical review"
      );
    }
    Ok(())
  }

  pub(super) fn authorize_acquisition(
    &self,
    uuid: &str,
    origin: &Origin,
    version: &str,
    manifest: &str,
  ) -> Result<()> {
    if let Some((expected, publisher)) = self.releases.get(version) {
      ensure!(
        expected == manifest,
        "historical release {uuid}@{version} differs from its committed manifest"
      );
      ensure!(
        origin == self.current() || self.origins.get(*publisher) == Some(origin),
        "historical release {uuid}@{version} requires its recorded authority or the current Center"
      );
    } else {
      ensure!(
        origin == self.current(),
        "package UUID {uuid} is already bound to Center {} and its signing key",
        self.current().source
      );
    }
    Ok(())
  }
}

pub(in crate::domain::packages) fn authorize_archive_for_center(
  package: &super::VerifiedPackage,
  center: &catalog_index::InstallOrigin,
) -> Result<()> {
  let uuid = package
    .store_uuid()
    .context("qualification input is not a UUID archive")?;
  let directory = package.store.parent().context("UUID directory missing")?;
  let root = super::authority_at(directory, uuid)?;
  let digest = package
    .receipt
    .release_sha256
    .as_deref()
    .context("UUID receipt lacks manifest digest")?;
  History::load(&root)?.authorize_acquisition(
    uuid,
    &Origin::from(center),
    &package.release.version,
    digest,
  )
}

/// Verify an acquisition against the existing UUID authority if this store has one.
pub(in crate::domain::packages) fn authorize_historical_candidate(
  paths: &Paths,
  proof: &historical::HistoricalProof,
) -> Result<()> {
  let directory = super::base(paths)?.join(proof.uuid());
  if !super::checked_if_present(&directory)? {
    return Ok(());
  }
  let root = super::authority_at(&directory, proof.uuid())?;
  let history = History::load(&root)?;
  let origin = Origin::from(proof.origin());
  let release = proof.release();
  history.authorize_acquisition(
    proof.uuid(),
    &origin,
    &release.version,
    &super::super::release_manifest_sha256(release)?,
  )?;
  history.require_historical_review(&origin, &release.version, &proof.review_sha256()?)
}

pub(super) fn verify_archived_review(
  history: &History,
  package: &VerifiedPackage,
  origin: &Origin,
) -> Result<()> {
  if package.receipt.historical_attestation_sha256.is_some()
    && history.releases.contains_key(&package.release.version)
  {
    history.require_historical_review(
      origin,
      &package.release.version,
      &historical::stored_review_sha256(package)?,
    )?;
  }
  Ok(())
}

/// Test whether an exact reviewed archive is a verified replacement for its predecessor's graph pin.
pub(crate) fn reviewed_historical_successor(
  package: &VerifiedPackage,
  source: &str,
  key_id: &str,
) -> Result<bool> {
  if package.receipt.historical_attestation_sha256.is_none() {
    return Ok(false);
  }
  let uuid = package.store_uuid().context("missing historical UUID")?;
  let directory = package.store.parent().context("UUID directory missing")?;
  let history = History::load(&super::authority_at(directory, uuid)?)?;
  let from = Origin {
    source: source.into(),
    key_id: key_id.into(),
  };
  let to = Origin::from(
    package
      .receipt
      .center
      .as_ref()
      .context("missing historical Center")?,
  );
  let version = &package.release.version;
  Ok(
    from != to
      && history.follows(&from, &to)
      && history
        .releases
        .get(version)
        .is_some_and(|(digest, _)| Some(digest) == package.receipt.release_sha256.as_ref())
      && history.historical_reviews.contains_key(version),
  )
}

pub(crate) fn inspect_authority(paths: &Paths, uuid: &str) -> Result<serde_json::Value> {
  lineage::validate_uuid(uuid)?;
  let directory = checked_root(&super::base(paths)?.join(uuid))?;
  let authority = super::authority_at(&directory, uuid)?;
  let history = History::load(&authority)?;
  Ok(serde_json::json!({
    "contract": "isos.package-origin-authority@v1",
    "uuid": uuid,
    "root": history.origins.first(),
    "current": history.current(),
    "sequence": authority.transfers.len(),
    "proof_sha256": history.head,
    "committed_releases": history.releases.len(),
  }))
}

#[derive(Serialize)]
pub(crate) struct TransferPlan {
  contract: &'static str,
  uuid: String,
  sequence: u64,
  from: Origin,
  to: Origin,
  proof_sha256: String,
  store_sha256: String,
  retained_releases: usize,
  pub approval: String,
  active: bool,
}

pub(crate) fn transfer(
  paths: &Paths,
  uuid: &str,
  file: &Path,
  approval: Option<&str>,
) -> Result<TransferPlan> {
  ensure!(
    fs::metadata(file)?.is_file(),
    "transfer proof must be a regular file"
  );
  let envelope = serde_json::from_slice(&read_bounded(file, MAX_ENVELOPE_BYTES)?)?;
  transfer_proof(paths, uuid, envelope, approval)
}

pub(crate) fn transfer_from_center(
  paths: &Paths,
  uuid: &str,
  carrier: &str,
  sequence: u64,
  approval: Option<&str>,
) -> Result<TransferPlan> {
  let envelope = catalog_index::fetch_origin_proof(paths, carrier, uuid, sequence)?;
  transfer_proof(paths, uuid, envelope, approval)
}

fn transfer_proof(
  paths: &Paths,
  uuid: &str,
  envelope: Envelope,
  approval: Option<&str>,
) -> Result<TransferPlan> {
  use crate::{domain::profiles, runtime::lock::Lock};

  lineage::validate_uuid(uuid)?;
  let _manager = Lock::take(paths)?;
  let _store = profiles::StoreLock::take(paths)?;
  let directory = checked_root(&super::base(paths)?.join(uuid))
    .context("transfer requires a locally established UUID authority")?;
  let mut authority = super::authority_at(&directory, uuid)?;
  let history = History::load(&authority)?;
  let proof = envelope.verify()?;
  ensure!(
    proof.uuid == uuid,
    "transfer proof selects a different UUID"
  );
  let already_active = history.head.as_deref() == Some(&proof.sha256);
  if !already_active {
    history.check_next(&proof, uuid)?;
    ensure!(
      catalog_index::trusted_origin(paths, &proof.to.source)? == proof.to,
      "successor signing key differs from the enabled Center configuration"
    );
    for version in super::versions(&directory)? {
      let installed = super::verify(paths, uuid, &version)?;
      ensure!(
        proof.releases.get(&version) == installed.receipt.release_sha256.as_ref(),
        "transfer proof omits or changes installed release {uuid}@{version}"
      );
      if installed.receipt.historical_attestation_sha256.is_some() {
        ensure!(
          proof.historical_reviews.get(&version)
            == Some(&historical::stored_review_sha256(&installed)?),
          "transfer proof omits or changes installed historical review {uuid}@{version}"
        );
      }
    }
  }
  let mut plan = TransferPlan {
    contract: "isos.package-origin-transfer-plan@v1",
    uuid: uuid.into(),
    sequence: proof.sequence,
    from: proof.from.clone(),
    to: proof.to.clone(),
    proof_sha256: proof.sha256.clone(),
    store_sha256: digest(fs::canonicalize(&directory)?.as_os_str().as_encoded_bytes()),
    retained_releases: proof.releases.len(),
    approval: String::new(),
    active: false,
  };
  plan.approval = digest(&canonical_json(&plan)?);
  if let Some(approval) = approval {
    ensure!(
      approval == plan.approval,
      "transfer approval does not match the current inputs"
    );
    if !already_active {
      authority.schema_version = 2;
      authority.transfers.push(envelope);
      let bytes = canonical_json(&authority)?;
      ensure!(
        bytes.len() as u64 <= MAX_HISTORY_BYTES,
        "UUID store transfer history is too large"
      );
      config::atomic_write(&directory.join(AUTHORITY), &bytes)?;
    }
    fs::File::open(&directory)?.sync_all()?;
    plan.active = true;
  } else {
    plan.active = already_active;
  }
  Ok(plan)
}

#[cfg(test)]
mod tests {
  use super::*;

  const UUID: &str = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";

  #[test]
  fn successive_handoffs_retain_commitments_and_original_issuers() {
    let origin = |source: &str, key: &str| Origin {
      source: source.into(),
      key_id: key.repeat(64),
    };
    let first = origin("first", "a");
    let second = origin("second", "b");
    let third = origin("third", "c");
    let authority = Authority {
      schema_version: 1,
      uuid: UUID.into(),
      source: first.source.clone(),
      key_id: first.key_id.clone(),
      transfers: Vec::new(),
    };
    let mut history = History::load(&authority).unwrap();
    let historic = "d".repeat(64);
    let subsequent = "e".repeat(64);
    let first_transfer = Verified {
      uuid: UUID.into(),
      sequence: 1,
      previous_sha256: None,
      from: first.clone(),
      to: second.clone(),
      releases: BTreeMap::from([("1.0.0".into(), historic.clone())]),
      historical_reviews: BTreeMap::new(),
      sha256: "1".repeat(64),
    };
    history.check_next(&first_transfer, UUID).unwrap();
    history.append(first_transfer);
    let mut next = Verified {
      uuid: UUID.into(),
      sequence: 2,
      previous_sha256: Some("1".repeat(64)),
      from: second.clone(),
      to: third.clone(),
      releases: BTreeMap::from([("2.0.0".into(), subsequent.clone())]),
      historical_reviews: BTreeMap::new(),
      sha256: "2".repeat(64),
    };
    assert!(history.check_next(&next, UUID).is_err());
    next.releases.insert("1.0.0".into(), historic.clone());
    history.check_next(&next, UUID).unwrap();
    history.append(next);
    assert!(history.follows(&first, &third));
    assert!(!history.follows(&third, &first));
    assert!(
      history
        .authorize_acquisition(UUID, &first, "2.0.0", &subsequent)
        .is_err()
    );
    history
      .authorize_acquisition(UUID, &first, "1.0.0", &historic)
      .unwrap();
    history
      .authorize_acquisition(UUID, &second, "2.0.0", &subsequent)
      .unwrap();
    history
      .authorize_acquisition(UUID, &third, "1.0.0", &historic)
      .unwrap();
    assert!(history.accepts_archive(&second, "1.0.0", &historic));
    assert!(!history.accepts_archive(&third, "1.0.0", &subsequent));
  }
}
