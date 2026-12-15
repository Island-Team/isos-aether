//! Exact archive selection passed only to in-process qualification replays.

use super::{CopyBudget, DependencyProof, copy_file, copy_tree};
use crate::domain::packages::{
  Paths, Receipt, Release, VerifiedPackage, catalog_index, checked_file, digest, identity_store,
  plan, read_bounded, resolve_candidate_dependencies, verify_named,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::PathBuf};

type Aliases = BTreeMap<String, String>;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
  package: DependencyProof,
  receipt_sha256: String,
  authority_sha256: String,
}

impl Archive {
  fn capture(package: &VerifiedPackage) -> Result<Self> {
    Ok(Self {
      package: DependencyProof::verified(package)?,
      receipt_sha256: package.receipt_digest()?,
      authority_sha256: digest(&read_bounded(
        &authority_file(package)?,
        identity_store::MAX_HISTORY_BYTES,
      )?),
    })
  }

  fn verify(
    &self,
    paths: &Paths,
    center: &catalog_index::InstallOrigin,
  ) -> Result<VerifiedPackage> {
    let uuid = self
      .package
      .uuid
      .as_deref()
      .context("qualification archive lacks UUID")?;
    let package = identity_store::verify(paths, uuid, &self.package.version)?;
    identity_store::authorize_archive_for_center(&package, center)?;
    let actual = Self::capture(&package)?;
    ensure!(
      actual.package == self.package
        && actual.receipt_sha256 == self.receipt_sha256
        && actual.authority_sha256 == self.authority_sha256,
      "staged qualification dependency differs from checked inputs"
    );
    Ok(package)
  }
}

fn authority_file(package: &VerifiedPackage) -> Result<PathBuf> {
  checked_file(
    package
      .store
      .parent()
      .context("qualification archive has no authority directory")?,
    identity_store::AUTHORITY,
    false,
  )
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Projection {
  center: catalog_index::InstallOrigin,
  candidate: DependencyProof,
  candidate_aliases: Aliases,
  dependencies: BTreeMap<String, Archive>,
}

fn signed_aliases(index: &catalog_index::InstallIndex, release: &Release) -> Result<Aliases> {
  let mut aliases = Aliases::new();
  for edge in &release.dependencies {
    if let Some(uuid) = &edge.uuid {
      let canonical = index.dependency_name(&edge.id, &edge.version, uuid)?;
      if canonical != edge.id {
        aliases.insert(edge.id.clone(), canonical.into());
      }
    }
  }
  Receipt::validate_alias_map(release, &aliases)?;
  Ok(aliases)
}

impl Projection {
  pub(super) fn select(
    source: &Paths,
    mut candidate: VerifiedPackage,
    center: &str,
  ) -> Result<Self> {
    let index = catalog_index::for_install(source, center)?;
    let candidate_proof = DependencyProof::verified(&candidate)?;
    let candidate_aliases = signed_aliases(&index, &candidate.release)?;
    candidate.receipt.dependency_aliases = candidate_aliases.clone();
    let packages = resolve_candidate_dependencies(candidate, |pin| {
      let release = index.resolve_attested(&pin.id, &pin.version)?;
      let package =
        plan::signed_slot(source, &index.origin, &release, true)?.with_context(|| {
          format!(
            "install {}@{} in the signed UUID store before Check",
            pin.id, pin.version
          )
        })?;
      ensure!(
        package.receipt.dependency_aliases == signed_aliases(&index, &release)?,
        "installed dependency aliases differ from the signed index for {}@{}",
        pin.id,
        pin.version
      );
      Ok(package)
    })?;
    let dependencies = packages
      .iter()
      .map(|package| Ok((package.release.id.clone(), Archive::capture(package)?)))
      .collect::<Result<_>>()?;
    Ok(Self {
      center: index.origin,
      candidate: candidate_proof,
      candidate_aliases,
      dependencies,
    })
  }

  fn bind_candidate(&self, mut candidate: VerifiedPackage) -> Result<VerifiedPackage> {
    ensure!(
      candidate.receipt.source_kind.as_deref() == Some("local_candidate")
        && DependencyProof::verified(&candidate)? == self.candidate,
      "qualification candidate differs from checked inputs"
    );
    Receipt::validate_alias_map(&candidate.release, &self.candidate_aliases)?;
    candidate
      .receipt
      .dependency_aliases
      .clone_from(&self.candidate_aliases);
    Ok(candidate)
  }

  pub(crate) fn verify(&self, paths: &Paths, id: &str, version: &str) -> Result<VerifiedPackage> {
    if id == self.candidate.id {
      return self.bind_candidate(verify_named(paths, id, version)?);
    }
    if let Some(archive) = self.dependencies.get(id) {
      ensure!(
        archive.package.id == id && archive.package.version == version,
        "qualification selected a different version for {id}"
      );
      return archive.verify(paths, &self.center);
    }
    anyhow::bail!("package {id}@{version} is outside the qualified dependency closure")
  }

  pub(crate) fn node_library_packages(&self, paths: &Paths) -> Result<Vec<VerifiedPackage>> {
    let candidate = self.verify(paths, &self.candidate.id, &self.candidate.version)?;
    let mut packages = vec![candidate];
    for archive in self.dependencies.values() {
      packages.push(archive.verify(paths, &self.center)?);
    }
    Ok(packages)
  }

  /// Recheck exactly the recorded closure and publish its verified copies into
  /// a fresh isolated store. The runtime scope itself is never serialized.
  pub(super) fn stage(
    &self,
    source: &Paths,
    target: &Paths,
    candidate: VerifiedPackage,
  ) -> Result<()> {
    ensure!(
      !self.dependencies.is_empty()
        && self.dependencies.len() < super::super::MAX_DEPENDENCY_CLOSURE,
      "invalid signed qualification closure size"
    );
    let candidate = self.bind_candidate(candidate)?;
    let packages = resolve_candidate_dependencies(candidate, |pin| {
      let archive = self
        .dependencies
        .get(&pin.id)
        .filter(|archive| archive.package.id == pin.id && archive.package.version == pin.version)
        .context("missing exact signed qualification dependency")?;
      archive.verify(source, &self.center)
    })?;
    ensure!(
      packages.len() == self.dependencies.len(),
      "qualification projection includes unselected dependencies"
    );

    let store = crate::domain::profiles::store(target)?;
    let scratch_dir = tempfile::Builder::new()
      .prefix(".qualification-uuid-")
      .tempdir_in(&store)?;
    let scratch = Paths {
      config: scratch_dir.path().join("config"),
      data: scratch_dir.path().join("data"),
      runtime: scratch_dir.path().join("run"),
      qualification_projection: None,
    };
    let mut budget = CopyBudget {
      bytes: plan::available_bytes(target)?.min(super::MAX_STAGED_BYTES),
      entries: super::MAX_STAGED_ENTRIES,
    };
    for package in packages {
      let uuid = package
        .store_uuid()
        .context("qualification input is not a UUID archive")?;
      let staged = identity_store::path(&scratch, uuid, &package.release.version)?;
      copy_tree(&package.store, &staged, &mut budget)?;
      let authority = authority_file(&package)?;
      let dest = staged
        .parent()
        .context("qualification archive authority path missing")?
        .join(identity_store::AUTHORITY);
      if !dest.exists() {
        let metadata = fs::symlink_metadata(&authority)?;
        budget.account(&metadata)?;
        copy_file(&authority, &dest, &metadata)?;
      }
      self.dependencies[&package.release.id].verify(&scratch, &self.center)?;
    }
    let identity_dir = identity_store::base(&scratch)?;
    let target_dir = identity_store::base(target)?;
    ensure!(
      !target_dir.try_exists()?,
      "signed qualification dependency store already exists"
    );
    fs::rename(identity_dir, target_dir)?;
    Ok(())
  }
}
