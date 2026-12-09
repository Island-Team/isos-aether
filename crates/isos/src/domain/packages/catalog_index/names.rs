//! Signed bindings between reserved package names and exact published releases.
use super::{IndexedRelease, Source, MAX_RELEASES, Snapshot, validate_exact_pin};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct History {
  pub(super) uuid: String,
  pub(super) current_id: String,
  pub(super) names: Vec<String>,
  pub(super) releases: Vec<PublishedPin>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PublishedPin {
  pub(super) id: String,
  pub(super) version: String,
}

impl History {
  pub(super) fn contains_name(&self, id: &str) -> bool {
    self
      .names
      .binary_search_by(|name| name.as_str().cmp(id))
      .is_ok()
  }

  pub(super) fn pin(&self, version: &str) -> Option<&PublishedPin> {
    self.releases.iter().find(|pin| pin.version == version)
  }
}

pub(super) fn deserialize<'de, D: serde::Deserializer<'de>>(
  deserializer: D,
) -> std::result::Result<Option<Vec<History>>, D::Error> {
  Vec::deserialize(deserializer).map(Some)
}

pub(super) fn verify(
  source: &Source,
  history: &[History],
  releases: &[IndexedRelease],
) -> Result<()> {
  let raw: BTreeMap<_, _> = releases
    .iter()
    .map(|release| ((release.id.as_str(), release.version.as_str()), release))
    .collect();
  let mut uuids = BTreeSet::new();
  let mut names = BTreeSet::new();
  for entry in history {
    crate::domain::packages::lineage::validate_uuid(&entry.uuid)?;
    ensure!(
      uuids.insert(&entry.uuid),
      "duplicate UUID in Package Center name history"
    );
    ensure!(
      entry.names.len() > 1
        && entry.names.windows(2).all(|pair| pair[0] < pair[1])
        && entry.contains_name(&entry.current_id),
      "invalid Package Center name history"
    );
    for name in &entry.names {
      let (namespace, _) = crate::domain::packages::validate_identity(name, "1.0.0")?;
      ensure!(
        source.namespaces.iter().any(|allowed| allowed == namespace) && names.insert(name),
        "unauthorized or conflicting Package Center alias {name}"
      );
      ensure!(
        names.len() <= MAX_RELEASES * 4,
        "Package Center name history exceeds its size limit"
      );
    }
    let mut versions = BTreeSet::new();
    ensure!(
      entry
        .releases
        .windows(2)
        .all(|pair| (&pair[0].id, &pair[0].version) < (&pair[1].id, &pair[1].version)),
      "Package Center release bindings are not sorted and unique"
    );
    for release in &entry.releases {
      validate_exact_pin(&release.id, &release.version)?;
      ensure!(
        entry.contains_name(&release.id) && versions.insert(&release.version),
        "invalid or duplicate Package Center release in name history"
      );
      let raw = raw
        .get(&(release.id.as_str(), release.version.as_str()))
        .context("Package Center name history references a missing exact release")?;
      let contracts = raw
        .fields
        .get("contracts")
        .and_then(Value::as_array)
        .context("renamed package release is missing its lineage contracts")?;
      let mut claims = contracts.iter().filter_map(|claim| {
        claim
          .as_str()?
          .strip_prefix(crate::domain::packages::lineage::UUID_PREFIX)
      });
      ensure!(
        contracts
          .iter()
          .any(|claim| claim == crate::domain::packages::lineage::CONTRACT)
          && claims.next() == Some(entry.uuid.as_str())
          && claims.next().is_none(),
        "Package Center name history differs from the exact release UUID"
      );
    }
  }
  Ok(())
}

pub(super) fn preserve(previous: &Snapshot, candidate: &Snapshot) -> Result<()> {
  let by_uuid: BTreeMap<_, _> = candidate
    .name_history()
    .iter()
    .map(|entry| (&entry.uuid, entry))
    .collect();
  let by_pin: BTreeMap<_, _> = candidate
    .releases
    .iter()
    .map(|release| ((&release.id, &release.version), release))
    .collect();
  for old in previous.name_history() {
    let current = by_uuid
      .get(&old.uuid)
      .context("Package Center dropped a reserved package name history")?;
    ensure!(
      old.names.iter().all(|name| current.contains_name(name))
        && (old.current_id == current.current_id || !old.contains_name(&current.current_id)),
      "Package Center reassigned or reactivated a reserved package name"
    );
    for release in &old.releases {
      ensure!(
        match current.pin(&release.version) {
          Some(pin) => pin.id == release.id,
          None => !by_pin.contains_key(&(&release.id, &release.version)),
        },
        "Package Center changed or unbound an exact historical release"
      );
    }
  }
  for release in &previous.releases {
    ensure!(
      by_pin
        .get(&(&release.id, &release.version))
        .is_none_or(|new| *new == release),
      "Package Center changed existing exact release {}@{}",
      release.id,
      release.version
    );
  }
  Ok(())
}
