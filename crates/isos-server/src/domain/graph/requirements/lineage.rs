//! Opt-in bindings between a saved graph and its verified package closure.

use crate::{
  app::config::Paths,
  domain::packages::{
    PackagePin, VerifiedPackage, identity_store, lineage::validate_uuid, validate_identity,
  },
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
  borrow::Borrow,
  collections::{BTreeMap, BTreeSet},
};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct LineageRequirements {
  schema_version: String,
  packages: BTreeMap<String, LineageBinding>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct LineageCenter {
  pub source: String,
  pub key_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct LineageBinding {
  version: String,
  uuid: String,
  release_sha256: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  local_payload_sha256: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  center: Option<LineageCenter>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  asset_sha256: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  payload_sha256: Option<String>,
}

fn valid_digest(digest: &str) -> bool {
  digest.len() == 64
    && digest
      .bytes()
      .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn exact_or_reviewed_restore(
  expected: &LineageBinding,
  actual: &LineageBinding,
  package: &VerifiedPackage,
) -> Result<bool> {
  if expected == actual {
    return Ok(true);
  }
  let (Some(before), Some(_)) = (&expected.center, &actual.center) else {
    return Ok(false);
  };
  let mut restored = actual.clone();
  restored.center = expected.center.clone();
  Ok(
    restored == *expected
      && identity_store::reviewed_historical_successor(package, &before.source, &before.key_id)?,
  )
}

impl LineageRequirements {
  pub(super) fn uuid_store(&self) -> bool {
    self.schema_version == "0.1.2"
  }

  pub(super) fn uuid_bindings(&self) -> Result<BTreeMap<String, super::UuidStoreBinding>> {
    self
      .packages
      .iter()
      .map(|(id, binding)| {
        let payload_sha256 = binding
          .payload_sha256
          .clone()
          .filter(|digest| valid_digest(digest))
          .with_context(|| format!("{id} has no valid UUID payload digest"))?;
        Ok((
          id.clone(),
          super::UuidStoreBinding {
            version: binding.version.clone(),
            uuid: binding.uuid.clone(),
            payload_sha256,
          },
        ))
      })
      .collect()
  }

  pub(super) fn verify_pin(
    &self,
    paths: &crate::app::config::Paths,
    id: &str,
    version: &str,
  ) -> Result<VerifiedPackage> {
    let expected = self
      .packages
      .get(id)
      .filter(|binding| binding.version == version)
      .with_context(|| format!("{id}@{version} has no exact UUID store binding"))?;
    let package = crate::domain::packages::identity_store::verify(paths, &expected.uuid, version)?;
    let actual = Self::collect([&package])?;
    ensure!(
      actual
        .packages
        .get(id)
        .map(|actual| exact_or_reviewed_restore(expected, actual, &package))
        .transpose()?
        .unwrap_or(false),
      "verified package lineage differs from graph binding for {id}@{version}"
    );
    Ok(package)
  }

  pub(super) fn check_upgrade(&self, paths: &Paths, candidate: &Self) -> Result<()> {
    ensure!(
      self.uuid_store() && candidate.uuid_store(),
      "upgrade requires an exact signed UUID closure"
    );
    let previous: BTreeMap<_, _> = self.packages.values().map(|pin| (&pin.uuid, pin)).collect();
    for (id, pin) in &candidate.packages {
      if let Some(old) = self.packages.get(id) {
        ensure!(
          old.uuid == pin.uuid,
          "graph upgrade changes the UUID selected for {id}"
        );
      }
      if let Some(old) = previous.get(&pin.uuid) {
        ensure!(
          old.version != pin.version || *old == pin,
          "graph upgrade changes immutable package {id}@{}",
          pin.version
        );
        if old.center != pin.center {
          let from = old
            .center
            .as_ref()
            .context("saved UUID pin lacks a Center")?;
          let to = pin
            .center
            .as_ref()
            .context("candidate UUID pin lacks a Center")?;
          ensure!(
            identity_store::is_successor(
              paths,
              &pin.uuid,
              &from.source,
              &from.key_id,
              &to.source,
              &to.key_id,
            )?,
            "graph upgrade changes the bound Center for {id} without a recorded origin transfer"
          );
        }
      }
    }
    Ok(())
  }

  pub(super) fn validate(&self, direct: &BTreeMap<String, String>) -> Result<()> {
    let signed = self
      .packages
      .values()
      .any(|binding| binding.center.is_some());
    ensure!(
      self.uuid_store() || self.schema_version == if signed { "0.1.1" } else { "0.1.0" },
      "unsupported package lineage requirements"
    );
    ensure!(
      !self.packages.is_empty()
        && self.packages.len() <= crate::domain::packages::MAX_DEPENDENCY_CLOSURE,
      "invalid package lineage closure size"
    );
    let mut uuids = BTreeSet::new();
    for (id, binding) in &self.packages {
      validate_identity(id, &binding.version)?;
      validate_uuid(&binding.uuid)?;
      if self.uuid_store() {
        semver::Version::parse(&binding.version)
          .context("UUID store requires an exact release version")?;
        ensure!(
          binding.center.is_some()
            && binding.asset_sha256.as_deref().is_some_and(valid_digest)
            && binding.payload_sha256.as_deref().is_some_and(valid_digest),
          "missing UUID store lineage provenance or digest for {id}"
        );
      } else {
        ensure!(
          binding.asset_sha256.is_none() && binding.payload_sha256.is_none(),
          "UUID store digests require lineage schema 0.1.2"
        );
      }
      if let Some(center) = &binding.center {
        crate::domain::packages::catalog_index::validate_source_id(&center.source)?;
        ensure!(
          valid_digest(&center.key_id) && binding.local_payload_sha256.is_none(),
          "invalid lineage Center for {id}"
        );
      }
      ensure!(
        uuids.insert(&binding.uuid),
        "duplicate package UUID in graph"
      );
      ensure!(
        valid_digest(&binding.release_sha256)
          && binding
            .local_payload_sha256
            .as_deref()
            .is_none_or(valid_digest)
          && (binding.version != "source" || binding.local_payload_sha256.is_some()),
        "invalid lineage digest for {id}"
      );
    }
    for (id, version) in direct {
      ensure!(
        self
          .packages
          .get(id)
          .is_some_and(|binding| &binding.version == version),
        "package lineage binding differs from graph pin {id}@{version}"
      );
    }
    Ok(())
  }

  pub(super) fn collect<'a>(
    packages: impl IntoIterator<Item = &'a VerifiedPackage>,
  ) -> Result<Self> {
    let mut packages = packages.into_iter().peekable();
    let uuid_store = packages
      .peek()
      .is_some_and(|package| package.receipt.is_uuid_store());
    let mut bindings = BTreeMap::new();
    for package in packages {
      ensure!(
        (package.receipt.is_uuid_store()) == uuid_store,
        "graph lineage cannot mix named and UUID store slots"
      );
      let receipt = &package.receipt;
      let binding = LineageBinding {
        version: package.release.version.clone(),
        uuid: receipt.package_uuid.clone().with_context(|| {
          format!(
            "{}@{} has no verified package UUID",
            package.release.id, package.release.version
          )
        })?,
        release_sha256: receipt
          .release_sha256
          .clone()
          .context("missing verified release digest")?,
        center: receipt.center.as_ref().map(|origin| LineageCenter {
          source: origin.source.clone(),
          key_id: origin.key_id.clone(),
        }),
        asset_sha256: if uuid_store {
          receipt.asset_sha256.clone()
        } else {
          None
        },
        payload_sha256: if uuid_store {
          receipt.payload_sha256.clone()
        } else {
          None
        },
        local_payload_sha256: if receipt.asset_sha256.is_none()
          || package.release.version == "source"
        {
          Some(
            receipt
              .payload_sha256
              .clone()
              .context("missing verified local payload digest")?,
          )
        } else {
          None
        },
      };
      ensure!(
        bindings
          .insert(package.release.id.clone(), binding)
          .is_none(),
        "duplicate package name in lineage closure"
      );
    }
    let signed = bindings.values().any(|binding| binding.center.is_some());
    let result = Self {
      schema_version: if uuid_store {
        "0.1.2"
      } else if signed {
        "0.1.1"
      } else {
        "0.1.0"
      }
      .into(),
      packages: bindings,
    };
    result.validate(&BTreeMap::new())?;
    Ok(result)
  }

  pub(super) fn center_for_sync(
    &self,
    paths: &crate::app::config::Paths,
  ) -> Result<Option<LineageCenter>> {
    use crate::domain::packages::package_path;

    let mut missing = false;
    let mut selected = None;
    for (id, binding) in &self.packages {
      let slot = if self.uuid_store() {
        crate::domain::packages::identity_store::path(paths, &binding.uuid, &binding.version)?
      } else {
        package_path(paths, id, &binding.version)?
      };
      if slot.try_exists()? {
        continue;
      }
      missing = true;
      if let Some(center) = &binding.center {
        ensure!(
          selected.as_ref().is_none_or(|current| current == center),
          "restore packages from each bound Center before syncing this graph"
        );
        selected = Some(center.clone());
      }
    }
    if missing && let Some(center) = &selected {
      ensure!(
        self
          .packages
          .values()
          .all(|binding| binding.center.as_ref() == Some(center)),
        "restore the exact missing packages from their bound Centers before syncing a mixed-source graph"
      );
    }
    Ok(selected)
  }

  pub(super) fn check_plan(
    &self,
    paths: &crate::app::config::Paths,
    plan: &crate::domain::packages::plan::InstallPlan,
  ) -> Result<()> {
    use crate::domain::packages::{release_manifest_sha256, verify};

    ensure!(
      plan.uuid_store == self.uuid_store(),
      "install plan changes the graph package store"
    );
    ensure!(
      plan.packages.len() == self.packages.len(),
      "install plan differs from graph lineage closure"
    );
    for package in &plan.packages {
      let expected = self
        .packages
        .get(&package.id)
        .with_context(|| format!("{} has no lineage binding in the saved graph", package.id))?;
      ensure!(
        expected.version == package.version,
        "install plan changes bound package {}",
        package.id
      );
      if package.installed {
        let verified = if self.uuid_store() {
          crate::domain::packages::identity_store::verify(paths, &expected.uuid, &package.version)?
        } else {
          verify(paths, &package.id, &package.version)?
        };
        let actual = Self::collect([&verified])?;
        ensure!(
          actual
            .packages
            .get(&package.id)
            .map(|actual| exact_or_reviewed_restore(expected, actual, &verified))
            .transpose()?
            .unwrap_or(false),
          "verified package lineage differs from graph binding for {}@{}",
          package.id,
          package.version
        );
      } else {
        ensure!(
          expected.local_payload_sha256.is_none() && package.source.is_none(),
          "restore bound local package {}@{} explicitly before sync",
          package.id,
          package.version
        );
        ensure!(
          expected
            .center
            .as_ref()
            .map(|origin| (&origin.source, &origin.key_id))
            == plan
              .center
              .as_ref()
              .map(|origin| (&origin.source, &origin.key_id)),
          "install plan changes the bound Center for {}@{}",
          package.id,
          package.version
        );
        let release = package
          .release
          .as_ref()
          .context("bound package requires release metadata")?;
        if self.uuid_store() {
          let asset =
            release.select_asset(&crate::domain::registry::release::Platform::current())?;
          ensure!(
            crate::domain::packages::lineage::declared_uuid(release)?
              == Some(expected.uuid.as_str())
              && expected.asset_sha256.as_deref().is_some_and(
                |digest| digest.eq_ignore_ascii_case(asset.sha256.trim_start_matches("sha256:"))
              ),
            "resolved asset differs from graph UUID binding"
          );
        }
        ensure!(
          release_manifest_sha256(release)? == expected.release_sha256,
          "resolved release differs from graph binding for {}@{}",
          package.id,
          package.version
        );
      }
    }
    Ok(())
  }

  pub(super) fn check<P: Borrow<VerifiedPackage>>(
    &self,
    selected: &[(PackagePin, P)],
  ) -> Result<()> {
    let actual = Self::collect(selected.iter().map(|(_, package)| package.borrow()))?;
    for (pin, package) in selected {
      let id = &pin.id;
      let expected = self
        .packages
        .get(id)
        .with_context(|| format!("{id} is missing from the saved package lineage"))?;
      ensure!(
        actual
          .packages
          .get(id)
          .map(|actual| exact_or_reviewed_restore(expected, actual, package.borrow()))
          .transpose()?
          .unwrap_or(false),
        "verified package lineage differs from graph binding for {id}@{}",
        expected.version
      );
    }
    ensure!(
      actual.packages.len() == self.packages.len(),
      "verified package closure differs from graph lineage bindings"
    );
    Ok(())
  }
}

/// Preserve the verified bytes and any existing trust anchor when changing slots.
pub(super) fn check_store_migration(
  before: &[(PackagePin, VerifiedPackage)],
  after: &[VerifiedPackage],
) -> Result<()> {
  let after: BTreeMap<_, _> = after
    .iter()
    .map(|package| (&package.release.id, package))
    .collect();
  ensure!(
    before.len() == after.len(),
    "UUID store migration changes the graph package closure"
  );
  for (pin, package) in before {
    let old = &package.receipt;
    let after = after
      .get(&pin.id)
      .with_context(|| format!("UUID store migration removes {}", pin.id))?;
    let new = &after.receipt;
    let same_authority = match (&old.center, &new.center) {
      (None, _) => true,
      (Some(source), Some(target)) => {
        (source.source == target.source && source.key_id == target.key_id)
          || identity_store::reviewed_historical_successor(after, &source.source, &source.key_id)?
      }
      _ => false,
    };
    ensure!(
      old.version == new.version
        && (old.package_uuid == new.package_uuid
          || (old.package_uuid.is_none() && new.historical_attestation_sha256.is_some()))
        && old.release_sha256 == new.release_sha256
        && old.payload_sha256 == new.payload_sha256
        && old
          .asset_sha256
          .as_ref()
          .is_none_or(|asset| new.asset_sha256.as_ref() == Some(asset))
        && same_authority,
      "UUID store migration changes bound package {}@{}",
      pin.id,
      pin.version
    );
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn transfer_does_not_allow_rebinding_an_immutable_graph_release() {
    let home = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: home.path().join("config"),
      data: home.path().join("data"),
      runtime: home.path().join("run"),
      qualification_projection: None,
    };
    let name = "vendor/adapter";
    let old = LineageRequirements {
      schema_version: "0.1.2".into(),
      packages: BTreeMap::from([(
        name.into(),
        LineageBinding {
          version: "1.0.0".into(),
          uuid: "bfaeec1a-97dd-4e18-8222-236c87811719".into(),
          release_sha256: "a".repeat(64),
          local_payload_sha256: None,
          center: Some(LineageCenter {
            source: "original".into(),
            key_id: "b".repeat(64),
          }),
          asset_sha256: Some("c".repeat(64)),
          payload_sha256: Some("d".repeat(64)),
        },
      )]),
    };

    let mut draft = old.clone();
    draft.packages.get_mut(name).unwrap().center = Some(LineageCenter {
      source: "successor".into(),
      key_id: "e".repeat(64),
    });
    let error = old.check_upgrade(&paths, &draft).unwrap_err();
    assert!(error.to_string().contains("changes immutable package"));

    let next = draft.packages.get_mut(name).unwrap();
    next.center = old.packages[name].center.clone();
    next.version = "1.1.0".into();
    old.check_upgrade(&paths, &draft).unwrap();

    draft.packages.get_mut(name).unwrap().center = Some(LineageCenter {
      source: "successor".into(),
      key_id: "e".repeat(64),
    });
    assert!(old.check_upgrade(&paths, &draft).is_err());
  }
}
