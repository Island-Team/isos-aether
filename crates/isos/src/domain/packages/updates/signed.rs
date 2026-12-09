//! Read-only update candidates from each installed package's trusted Center.

use super::{MAX_PACKAGE_IDS, MAX_PATCH_PROBES};
use crate::{
  app::config::Paths,
  domain::{
    packages::{self, Receipt, StoreSlot, catalog_index, identity_store, origin_transfer::Origin},
    profiles,
    registry::release::Platform,
  },
};
use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::Serialize;
use std::{collections::BTreeMap, fs, io};

#[derive(Serialize)]
pub struct SignedUpdates {
  rows: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
  id: String,
  version: String,
  source: String,
  key_id: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  package_uuid: Option<String>,
  uuid_store: bool,
  status: Status,
  #[serde(skip_serializing_if = "Option::is_none")]
  candidate: Option<Candidate>,
  profiles: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
  Available,
  Current,
  IndexUnavailable,
  AuthorityChanged,
  Unsupported,
}

#[derive(Serialize)]
struct Candidate {
  id: String,
  version: String,
  release_sha256: String,
}

#[derive(Eq, Ord, PartialEq, PartialOrd)]
enum Identity {
  Named {
    id: String,
    source: String,
    key_id: String,
    package_uuid: Option<String>,
  },
  Uuid(String),
}

fn installed(paths: &Paths) -> Result<BTreeMap<Identity, (Option<Version>, Receipt)>> {
  let named = packages::list(paths)?
    .into_iter()
    .filter(|receipt| receipt.center.is_some())
    .filter_map(|receipt| {
      packages::verify_named(paths, &receipt.id, &receipt.version)
        .ok()
        .map(|package| package.receipt)
    });
  let identity = identity_store::inventory(paths)?
    .into_iter()
    .map(identity_store::InventoryRow::into_receipt);
  let mut highest = BTreeMap::new();
  for receipt in named.chain(identity) {
    let Some(origin) = &receipt.center else {
      continue;
    };
    let key = if receipt.is_uuid_store() {
      Identity::Uuid(
        receipt
          .package_uuid
          .clone()
          .context("verified UUID receipt lacks its UUID")?,
      )
    } else {
      Identity::Named {
        id: receipt.id.clone(),
        source: origin.source.clone(),
        key_id: origin.key_id.clone(),
        package_uuid: receipt.package_uuid.clone(),
      }
    };
    let version = Version::parse(&receipt.version).ok();
    if highest
      .get(&key)
      .is_none_or(|(previous, _)| &version > previous)
    {
      highest.insert(key, (version, receipt));
    }
    ensure!(
      highest.len() <= MAX_PACKAGE_IDS,
      "too many installed signed packages for update discovery"
    );
  }
  Ok(highest)
}

fn patches(
  version: Option<Version>,
  mut lookup: impl FnMut(&str) -> Result<Option<Candidate>>,
) -> (Status, Option<Candidate>) {
  let Some(mut version) = version else {
    return (Status::Unsupported, None);
  };
  if !version.pre.is_empty() || !version.build.is_empty() {
    return (Status::Unsupported, None);
  }
  let mut candidate = None;
  let mut status = Status::Current;
  for _ in 0..MAX_PATCH_PROBES {
    let Some(next) = version.patch.checked_add(1) else {
      break;
    };
    version.patch = next;
    match lookup(&version.to_string()) {
      Ok(Some(next)) => candidate = Some(next),
      Ok(None) => break,
      Err(_) => {
        status = Status::Unsupported;
        break;
      }
    }
  }
  if candidate.is_some() {
    status = Status::Available;
  }
  (status, candidate)
}

struct SourceIndex {
  source: String,
  key_id: Option<String>,
  index: Option<catalog_index::InstallIndex>,
}

impl SourceIndex {
  fn load(paths: &Paths, source: &str) -> Self {
    let index = catalog_index::for_install(paths, source).ok();
    let key_id = match &index {
      Some(index) => Some(index.origin.key_id.clone()),
      None => catalog_index::trusted_origin(paths, source)
        .ok()
        .map(|origin| origin.key_id),
    };
    Self {
      source: source.into(),
      key_id,
      index,
    }
  }
}

pub fn signed(paths: &Paths) -> Result<SignedUpdates> {
  let mut pending = installed(paths)?
    .into_iter()
    .map(|(identity, (version, receipt))| {
      let origin = match identity {
        Identity::Named { source, key_id, .. } => Origin { source, key_id },
        Identity::Uuid(uuid) => identity_store::current_origin(paths, &uuid)?,
      };
      Ok((origin, version, receipt))
    })
    .collect::<Result<Vec<_>>>()?;
  pending.sort_unstable_by(|left, right| left.0.source.cmp(&right.0.source));
  let mut loaded: Option<SourceIndex> = None;
  let host = Platform::current();
  let mut rows = Vec::new();
  for (origin, version, receipt) in pending {
    if loaded
      .as_ref()
      .is_some_and(|index| index.source != origin.source)
    {
      loaded = None;
    }
    let source = loaded.get_or_insert_with(|| SourceIndex::load(paths, &origin.source));
    let uuid_store = receipt.is_uuid_store();
    let slot = if uuid_store {
      StoreSlot::Uuid {
        uuid: receipt
          .package_uuid
          .as_deref()
          .context("verified UUID receipt lacks its UUID")?,
        version: &receipt.version,
      }
    } else {
      StoreSlot::Named {
        id: &receipt.id,
        version: &receipt.version,
      }
    };
    let (status, candidate) = match (&source.key_id, &source.index) {
      (Some(key), _) if key != &origin.key_id => (Status::AuthorityChanged, None),
      (_, Some(index)) => patches(version, |version| {
        let Some(release) = index.update_patch(
          &receipt.id,
          version,
          receipt.package_uuid.as_deref(),
          uuid_store,
        )?
        else {
          return Ok(None);
        };
        release.select_asset_from_validated_manifest(&host)?;
        if !uuid_store {
          let path = packages::package_path(paths, &release.id, version)?;
          match fs::symlink_metadata(path) {
            Ok(_) => anyhow::bail!("the named update slot is already occupied"),
            Err(error) if error.kind() == io::ErrorKind::NotFound => (),
            Err(error) => return Err(error.into()),
          }
        }
        Ok(Some(Candidate {
          release_sha256: packages::release_sha256(&release)?,
          id: release.id,
          version: release.version,
        }))
      }),
      (_, None) => (Status::IndexUnavailable, None),
    };
    let profiles = profiles::using_package_slot(paths, slot)?;
    rows.push(Row {
      id: receipt.id,
      version: receipt.version,
      source: origin.source,
      key_id: origin.key_id,
      package_uuid: receipt.package_uuid,
      uuid_store,
      status,
      candidate,
      profiles,
    });
  }
  rows.sort_by(|left, right| {
    (
      &left.id,
      &left.source,
      &left.package_uuid,
      left.uuid_store,
      &left.key_id,
    )
      .cmp(&(
        &right.id,
        &right.source,
        &right.package_uuid,
        right.uuid_store,
        &right.key_id,
      ))
  });
  Ok(SignedUpdates { rows })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn signed_patches_stop_at_missing_or_unsupported_candidate() {
    let mut probed = Vec::new();
    let (status, candidate) = patches(Some(Version::new(1, 2, 9)), |version| {
      probed.push(version.to_owned());
      if version == "1.2.10" {
        return Ok(Some(Candidate {
          id: "example/new".into(),
          version: version.into(),
          release_sha256: "a".repeat(64),
        }));
      }
      anyhow::bail!("unsupported exact patch");
    });
    assert!(matches!(status, Status::Available));
    assert_eq!(candidate.unwrap().version, "1.2.10");
    assert_eq!(probed, ["1.2.10", "1.2.11"]);
    let (status, candidate) = patches(Some(Version::new(1, 2, 9)), |_| Ok(None));
    assert!(matches!(status, Status::Current));
    assert!(candidate.is_none());
  }
}
