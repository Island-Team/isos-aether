//! An optional lineage claim bound by the selected archive digest.
//!
//! A package UUID identifies the publisher's claimed lineage. Namespace,
//! approval and dependency resolution retain their existing authority.

use super::{Release, checked_file, read_bounded};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::{fs::File, io::Read, path::Path};

pub(crate) const CONTRACT: &str = "isos.package-lineage.v1";
pub(crate) const UUID_PREFIX: &str = "isos.package-uuid.";
pub(crate) const PATH: &str = "package-lineage.json";

pub(super) fn require_dependency_uuid(
  id: &str,
  version: &str,
  expected: Option<&str>,
  actual: Option<&str>,
) -> Result<()> {
  if let Some(expected) = expected {
    ensure!(
      actual == Some(expected),
      "package dependency {id}@{version} requires UUID {expected}; found {}",
      actual.unwrap_or("no verified UUID")
    );
  }
  Ok(())
}

pub(super) fn verify_dependency_closure<'a>(
  packages: impl IntoIterator<Item = (&'a Release, Option<&'a str>)> + Clone,
) -> Result<()> {
  if !packages
    .clone()
    .into_iter()
    .any(|(release, _)| release.schema_version == super::release::UUID_DEPENDENCY_SCHEMA)
  {
    return Ok(());
  }
  let mut seen = BTreeMap::new();
  for (release, verified_uuid) in packages {
    if let Some(uuid) = verified_uuid.or(declared_uuid(release)?) {
      let pin = (release.id.as_str(), release.version.as_str());
      if let Some((id, version)) = seen.insert(uuid, pin) {
        ensure!(
          (id, version) == pin,
          "package UUID {uuid} selects conflicting pins {id}@{version} and {}@{}",
          pin.0,
          pin.1
        );
      }
    }
  }
  Ok(())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lineage {
  contract: String,
  id: String,
  version: String,
  uuid: String,
}

impl Lineage {
  pub(crate) fn new(id: &str, version: &str, uuid: &str) -> Result<Self> {
    validate_uuid(uuid)?;
    Ok(Self {
      contract: CONTRACT.into(),
      id: id.into(),
      version: version.into(),
      uuid: uuid.into(),
    })
  }
}

pub(crate) fn new_uuid() -> Result<String> {
  let mut bytes = [0_u8; 16];
  File::open("/dev/urandom")?.read_exact(&mut bytes)?;
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  let hex = hex::encode(bytes);
  Ok(format!(
    "{}-{}-{}-{}-{}",
    &hex[..8],
    &hex[8..12],
    &hex[12..16],
    &hex[16..20],
    &hex[20..]
  ))
}

pub(crate) fn validate_uuid(uuid: &str) -> Result<()> {
  let bytes = uuid.as_bytes();
  ensure!(
    bytes.len() == 36
      && bytes[14] == b'4'
      && matches!(bytes[19], b'8' | b'9' | b'a' | b'b')
      && bytes.iter().enumerate().all(|(index, byte)| {
        if matches!(index, 8 | 13 | 18 | 23) {
          *byte == b'-'
        } else {
          byte.is_ascii_digit() || matches!(byte, b'a'..=b'f')
        }
      }),
    "package lineage requires a canonical UUIDv4"
  );
  Ok(())
}

pub(crate) fn declared_uuid(release: &Release) -> Result<Option<&str>> {
  let mut claims = release
    .contracts
    .iter()
    .filter_map(|claim| claim.strip_prefix(UUID_PREFIX));
  let uuid = claims.next();
  if let Some(uuid) = uuid {
    ensure!(
      release
        .contracts
        .iter()
        .any(|contract| contract == CONTRACT),
      "package UUID requires the lineage contract"
    );
    ensure!(
      claims.next().is_none(),
      "release advertises more than one package UUID"
    );
    validate_uuid(uuid)?;
  }
  Ok(uuid)
}

pub(super) fn load(root: &Path, release: &Release) -> Result<Option<String>> {
  if !release
    .contracts
    .iter()
    .any(|contract| contract == CONTRACT)
  {
    return Ok(None);
  }
  let path = checked_file(root, PATH, false)?;
  let lineage: Lineage = serde_json::from_slice(&read_bounded(&path, 4096)?)?;
  ensure!(
    lineage.contract == CONTRACT,
    "unsupported package lineage contract"
  );
  ensure!(
    lineage.id == release.id && lineage.version == release.version,
    "package lineage does not match the release pin"
  );
  validate_uuid(&lineage.uuid)?;
  ensure!(
    declared_uuid(release)?.is_none_or(|uuid| uuid == lineage.uuid),
    "package lineage file differs from the release UUID claim"
  );
  Ok(Some(lineage.uuid))
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;
  use std::fs;

  #[test]
  fn binds_claim_to_declared_release_and_rejects_invalid_uuid() {
    let payload = tempfile::tempdir().unwrap();
    let mut release: Release = serde_json::from_value(json!({
      "contract":"isos.package@v1","schema_version":"0.2.3","id":"test/lineage",
      "version":"1.2.3","kind":"component","source_commit":"0".repeat(40),"assets":[]
    }))
    .unwrap();
    let path = payload.path().join(PATH);
    fs::write(&path, b"legacy unrelated file").unwrap();
    assert_eq!(load(payload.path(), &release).unwrap(), None);
    release.contracts.push(CONTRACT.into());
    assert!(load(payload.path(), &release).is_err());
    let uuid = new_uuid().unwrap();
    let good = Lineage::new(&release.id, &release.version, &uuid).unwrap();
    fs::write(&path, serde_json::to_vec(&good).unwrap()).unwrap();
    assert_eq!(load(payload.path(), &release).unwrap(), Some(uuid.clone()));
    release.contracts.push(format!("{UUID_PREFIX}{uuid}"));
    assert_eq!(load(payload.path(), &release).unwrap(), Some(uuid.clone()));
    release
      .contracts
      .push(format!("{UUID_PREFIX}{}", new_uuid().unwrap()));
    assert!(declared_uuid(&release).is_err());
    release.contracts.remove(1);
    assert!(load(payload.path(), &release).is_err());
    release.contracts.pop();
    release.version = "1.2.4".into();
    assert!(load(payload.path(), &release).is_err());
    assert!(Lineage::new(&release.id, &release.version, &uuid.to_uppercase()).is_err());
    assert!(
      Lineage::new(
        &release.id,
        &release.version,
        "00000000-0000-0000-0000-000000000000"
      )
      .is_err()
    );
  }
}
