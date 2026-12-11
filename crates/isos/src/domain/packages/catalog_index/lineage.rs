//! Verify an exact release attestation using the selected Center's trust policy.

use super::{Source, bounded, load, refresh::https_client, validate_exact_pin, verified_payload};
use crate::{app::config::Paths, domain::packages};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const CONTRACT: &str = "isos.package-lineage-binding@v1";
const MAX_STATEMENT: usize = 4096;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Statement {
  contract: String,
  source_id: String,
  issued_at: i64,
  expires_at: i64,
  binding: Binding,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Binding {
  id: String,
  version: String,
  uuid: String,
  source_url: String,
  manifest_sha256: String,
}

fn check(source: &Source, bytes: &[u8], release: &Value, now: i64) -> Result<Statement> {
  let payload = verified_payload(source, bytes, MAX_STATEMENT)?;
  let statement: Statement = serde_json::from_slice(&payload)?;
  ensure!(
    statement.contract == CONTRACT && statement.source_id == source.id,
    "package lineage statement identity mismatch"
  );
  ensure!(
    statement.issued_at >= 0
      && statement.issued_at <= now.saturating_add(300)
      && statement.expires_at > now
      && statement.expires_at > statement.issued_at
      && statement.expires_at - statement.issued_at <= super::MAX_LIFETIME_SECONDS,
    "invalid package lineage statement lifetime"
  );
  let binding = &statement.binding;
  ensure!(
    release["id"] == binding.id
      && release["version"] == binding.version
      && release["source_url"] == binding.source_url
      && hex::encode(Sha256::digest(serde_json::to_vec(release)?)) == binding.manifest_sha256,
    "package lineage statement differs from the exact indexed release"
  );
  packages::lineage::validate_uuid(&binding.uuid)?;
  Ok(statement)
}

pub fn inspect_lineage(paths: &Paths, source_id: &str, id: &str, version: &str) -> Result<Value> {
  validate_exact_pin(id, version)?;
  let (source, snapshot, _, now) = load(paths, source_id)?;
  ensure!(snapshot.expires_at > now, "Package Center index is expired");
  let release = snapshot
    .releases
    .iter()
    .find(|release| release.id == id && release.version == version)
    .context("exact release is absent from the Package Center index")?;
  let release = serde_json::to_value(release)?;
  let (client, base) = https_client(&source)?;
  let mut url = base.join("/api/packages/v2/lineages/")?;
  let (namespace, name) = packages::validate_identity(id, version)?;
  url
    .path_segments_mut()
    .map_err(|_| anyhow::anyhow!("invalid Package Center URL"))?
    .pop_if_empty()
    .push(namespace)
    .push(name)
    .push(version);
  let bytes = bounded(client.get(url).send()?.error_for_status()?, 8192)?;
  let statement = check(&source, &bytes, &release, chrono::Utc::now().timestamp())?;
  let installed = packages::package_path(paths, id, version)?.exists();
  if installed {
    let package = packages::verify(paths, id, version)?;
    let release: packages::Release = serde_json::from_value(release)?;
    ensure!(
      package.receipt.package_uuid.as_deref() == Some(statement.binding.uuid.as_str())
        && package.receipt.release_sha256.as_deref()
          == Some(packages::release_manifest_sha256(&release)?.as_str()),
      "package lineage statement differs from installed verified package"
    );
  }
  Ok(json!({"attestation":statement,"installed_verified":installed}))
}

#[cfg(test)]
mod tests {
  use super::*;
  use base64::{Engine, engine::general_purpose::STANDARD};
  use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
  };

  #[test]
  fn verifies_binding_only_for_the_trusted_source_exact_manifest_and_time() {
    let key = Ed25519KeyPair::from_pkcs8(
      Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
        .unwrap()
        .as_ref(),
    )
    .unwrap();
    let source = Source {
      input: super::super::SourceInput {
        id: "lab".into(),
        url: "https://example.com".into(),
        public_key: hex::encode(key.public_key()),
        namespaces: vec!["lab".into()],
        mirror: None,
        rotation_proof_file: None,
        index_schema: 2,
        enabled: true,
        refresh_interval_seconds: 0,
      },
      rotation: Default::default(),
    };
    let release =
      json!({"id":"lab/camera","version":"1.0.0","source_url":"https://github.com/lab/camera"});
    let proof = json!({
      "contract":CONTRACT,"source_id":"lab","issued_at":95,"expires_at":120,
      "binding":{"id":"lab/camera","version":"1.0.0","source_url":"https://github.com/lab/camera",
        "uuid":"16ecf74b-ff53-4eb3-a849-1f49b2ead970",
        "manifest_sha256":hex::encode(Sha256::digest(serde_json::to_vec(&release).unwrap()))}
    });
    let sign = |statement: &Value| {
      let bytes = serde_json::to_vec(statement).unwrap();
      serde_json::to_vec(&json!({"success":true,"data":{"algorithm":"ed25519",
        "payload":STANDARD.encode(&bytes),"signature":STANDARD.encode(key.sign(&bytes)),
        "key_id":hex::encode(Sha256::digest(key.public_key()))}}))
      .unwrap()
    };
    let envelope = sign(&proof);
    assert_eq!(
      check(&source, &envelope, &release, 100).unwrap().binding.id,
      "lab/camera"
    );
    assert!(check(&source, &envelope, &release, 120).is_err());
    let mut modified = release.clone();
    modified["description"] = json!("different release");
    assert!(check(&source, &envelope, &modified, 100).is_err());
    let mut other = proof;
    other["source_id"] = json!("other");
    assert!(check(&source, &sign(&other), &release, 100).is_err());
  }
}
