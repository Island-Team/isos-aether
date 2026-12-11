//! A Center-reviewed UUID assignment for an unchanged historical release.

use super::{
  InstallOrigin, MAX_ENVELOPE, MAX_LIFETIME_SECONDS, MAX_PAYLOAD, bounded, for_install, key_id,
  refresh::https_client, source, validate_exact_pin, verify_envelope,
};
use crate::{app::config::Paths, domain::packages};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

const CONTRACT: &str = "isos.package-historical-lineage@v1";
pub(crate) const MAX_EVIDENCE_BYTES: u64 = MAX_ENVELOPE.div_ceil(3) * 4 + 256;

#[derive(Deserialize)]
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
  manifest_sha256: String,
  review_id: String,
  evidence_sha256: String,
  manifest: Value,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct StoredEvidence {
  public_key: String,
  envelope: String,
}

impl Binding {
  fn review_sha256(&self) -> Result<String> {
    Ok(hex::encode(Sha256::digest(serde_json::to_vec(
      &serde_json::json!({
        "id": self.id,
        "version": self.version,
        "uuid": self.uuid,
        "review_id": self.review_id,
        "manifest_sha256": self.manifest_sha256,
        "evidence_sha256": self.evidence_sha256,
      }),
    )?)))
  }

  fn handoff(&self, release: &packages::Release) -> Result<Value> {
    Ok(serde_json::json!({
      "review_sha256": self.review_sha256()?,
      "receipt_manifest_sha256": packages::release_manifest_sha256(release)?,
      "binding": self,
    }))
  }
}

pub(crate) struct HistoricalProof {
  binding: Binding,
  release: packages::Release,
  public_key: [u8; 32],
  envelope: Vec<u8>,
  origin: InstallOrigin,
}

impl HistoricalProof {
  pub(crate) fn release(&self) -> &packages::Release {
    &self.release
  }

  pub(crate) fn origin(&self) -> &InstallOrigin {
    &self.origin
  }

  pub(crate) fn uuid(&self) -> &str {
    &self.binding.uuid
  }

  pub(crate) fn review_id(&self) -> &str {
    &self.binding.review_id
  }

  pub(crate) fn manifest_sha256(&self) -> &str {
    &self.binding.manifest_sha256
  }

  pub(crate) fn evidence_sha256(&self) -> &str {
    &self.binding.evidence_sha256
  }

  pub(crate) fn envelope_bytes(&self) -> &[u8] {
    &self.envelope
  }

  pub(crate) fn review_sha256(&self) -> Result<String> {
    self.binding.review_sha256()
  }

  pub(crate) fn handoff(&self) -> Result<Value> {
    self.binding.handoff(&self.release)
  }

  pub(crate) fn evidence_bytes(&self) -> Result<Vec<u8>> {
    let bytes = serde_json::to_vec(&StoredEvidence {
      public_key: hex::encode(self.public_key),
      envelope: STANDARD.encode(&self.envelope),
    })?;
    ensure!(
      bytes.len() as u64 <= MAX_EVIDENCE_BYTES,
      "stored historical package proof exceeds its size limit"
    );
    Ok(bytes)
  }
}

fn read_statement(bytes: &[u8], key: &[u8; 32], source_id: &str) -> Result<Statement> {
  ensure!(
    bytes.len() as u64 <= MAX_ENVELOPE,
    "historical package proof exceeds its size limit"
  );
  let envelope = serde_json::from_slice(bytes).context("read signed historical package proof")?;
  let payload = verify_envelope(envelope, key, MAX_PAYLOAD)?;
  let statement: Statement = serde_json::from_slice(&payload)?;
  ensure!(
    statement.contract == CONTRACT && statement.source_id == source_id,
    "historical package proof source or contract differs"
  );
  ensure!(
    statement.issued_at >= 0
      && statement.expires_at > statement.issued_at
      && statement.expires_at - statement.issued_at <= MAX_LIFETIME_SECONDS,
    "invalid historical package proof lifetime"
  );
  let binding = &statement.binding;
  validate_exact_pin(&binding.id, &binding.version)?;
  semver::Version::parse(&binding.version).context("historical release requires exact SemVer")?;
  packages::lineage::validate_uuid(&binding.uuid)?;
  packages::lineage::validate_uuid(&binding.review_id).context("invalid historical review ID")?;
  ensure!(
    binding.evidence_sha256.len() == 64
      && binding
        .evidence_sha256
        .bytes()
        .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f')),
    "invalid historical review evidence digest"
  );
  ensure!(
    binding.manifest_sha256 == hex::encode(Sha256::digest(serde_json::to_vec(&binding.manifest)?)),
    "historical package proof manifest digest differs"
  );
  Ok(statement)
}

fn checked_release(binding: &Binding) -> Result<packages::Release> {
  let release: packages::Release = serde_json::from_value(binding.manifest.clone())?;
  release.validate()?;
  ensure!(
    release.id == binding.id && release.version == binding.version,
    "historical package proof and manifest pin differ"
  );
  ensure!(
    matches!(
      release.schema_version.as_str(),
      "0.2.0" | "0.2.1" | "0.2.2" | "0.2.3"
    ) && packages::lineage::declared_uuid(&release)?.is_none(),
    "historical package proof requires a supported manifest without an advertised UUID"
  );
  Ok(release)
}

/// Verify a fresh review against the selected Center's exact active index entry.
pub(crate) fn load(
  paths: &Paths,
  source_id: &str,
  id: &str,
  version: &str,
  statement: Option<&Path>,
) -> Result<HistoricalProof> {
  validate_exact_pin(id, version)?;
  semver::Version::parse(version).context("historical release requires exact SemVer")?;
  let (namespace, name) = packages::validate_identity(id, version)?;
  let selected = source(paths, source_id)?;
  ensure!(
    selected.namespaces.iter().any(|entry| entry == namespace),
    "historical package namespace is not authorized by this Center source"
  );
  let envelope = if let Some(path) = statement {
    ensure!(
      fs::metadata(path)?.is_file(),
      "historical package proof must be a regular file"
    );
    bounded(fs::File::open(path)?, MAX_ENVELOPE)?
  } else {
    let (client, base) = https_client(&selected)?;
    let mut url = base.join("/api/packages/v2/historical-lineages/")?;
    url
      .path_segments_mut()
      .map_err(|_| anyhow::anyhow!("invalid Package Center URL"))?
      .pop_if_empty()
      .push(namespace)
      .push(name)
      .push(version);
    bounded(client.get(url).send()?.error_for_status()?, MAX_ENVELOPE)?
  };
  let public_key = selected.public_key()?;
  let statement = read_statement(&envelope, &public_key, source_id)?;
  let now = chrono::Utc::now().timestamp();
  ensure!(
    statement.issued_at <= now.saturating_add(300) && statement.expires_at > now,
    "historical package proof is expired or not yet valid"
  );
  let binding = statement.binding;
  ensure!(
    binding.id == id && binding.version == version,
    "historical package proof does not match the requested pin"
  );
  let index = for_install(paths, source_id)?;
  ensure!(
    index.origin.key_id == key_id(&public_key),
    "historical package proof signing key differs from the active index"
  );
  let exact = index
    .snapshot
    .releases
    .iter()
    .find(|entry| entry.id == id && entry.version == version)
    .context("historical release is absent from the active Package Center index")?;
  ensure!(
    binding.manifest == serde_json::to_value(exact)?,
    "historical package proof differs from the exact indexed release"
  );
  let release = checked_release(&binding)?;
  Ok(HistoricalProof {
    binding,
    release,
    public_key,
    envelope,
    origin: index.origin,
  })
}

/// Recheck persisted evidence using the independently verified receipt provenance.
pub(crate) fn verify_stored(
  bytes: &[u8],
  release: &packages::Release,
  origin: &InstallOrigin,
  uuid: &str,
) -> Result<()> {
  verified_stored_binding(bytes, release, origin, uuid).map(|_| ())
}

fn verified_stored_binding(
  bytes: &[u8],
  release: &packages::Release,
  origin: &InstallOrigin,
  uuid: &str,
) -> Result<Binding> {
  ensure!(
    bytes.len() as u64 <= MAX_EVIDENCE_BYTES,
    "stored historical package proof exceeds its size limit"
  );
  let stored: StoredEvidence = serde_json::from_slice(bytes)?;
  let mut public_key = [0; 32];
  hex::decode_to_slice(&stored.public_key, &mut public_key)?;
  ensure!(
    key_id(&public_key) == origin.key_id,
    "historical package proof signing key differs from the archive receipt"
  );
  let envelope = STANDARD.decode(stored.envelope)?;
  let statement = read_statement(&envelope, &public_key, &origin.source)?;
  let authenticated = checked_release(&statement.binding)?;
  ensure!(
    statement.binding.uuid == uuid
      && packages::release_manifest_sha256(&authenticated)?
        == packages::release_manifest_sha256(release)?,
    "historical package proof differs from the archived release or UUID"
  );
  Ok(statement.binding)
}

/// Return the exact handoff evidence from a locally verified archive even after the review expires.
pub(crate) fn stored_handoff(package: &packages::VerifiedPackage) -> Result<Value> {
  stored_binding(package)?.handoff(&package.release)
}

pub(in crate::domain::packages) fn stored_review_sha256(
  package: &packages::VerifiedPackage,
) -> Result<String> {
  stored_binding(package)?.review_sha256()
}

fn stored_binding(package: &packages::VerifiedPackage) -> Result<Binding> {
  let receipt = &package.receipt;
  let expected = receipt
    .historical_attestation_sha256
    .as_deref()
    .context("UUID archive has no historical review")?;
  let evidence = packages::checked_file(&package.store, packages::HISTORICAL_ATTESTATION, false)?;
  let bytes = packages::read_bounded(&evidence, MAX_EVIDENCE_BYTES)?;
  ensure!(
    hex::encode(Sha256::digest(&bytes)) == expected,
    "historical archive sidecar differs from the verified receipt"
  );
  verified_stored_binding(
    &bytes,
    &package.release,
    receipt
      .center
      .as_ref()
      .context("historical archive has no Center")?,
    receipt
      .package_uuid
      .as_deref()
      .context("historical archive has no UUID")?,
  )
}

#[cfg(test)]
mod tests {
  use super::*;
  use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
  };
  use serde_json::json;

  const SOURCE: &str = "lab";
  const ID: &str = "lab/camera";
  const VERSION: &str = "1.2.3";
  const UUID: &str = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
  const REVIEW: &str = "5f0b19e0-82ff-458d-bc20-742785a8e0a0";

  fn key() -> Ed25519KeyPair {
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap()
  }

  fn signed(key: &Ed25519KeyPair, value: &Value) -> Vec<u8> {
    let payload = serde_json::to_vec(value).unwrap();
    serde_json::to_vec(&json!({"success":true,"data":{
      "algorithm":"ed25519",
      "key_id":hex::encode(Sha256::digest(key.public_key())),
      "payload":STANDARD.encode(&payload),
      "signature":STANDARD.encode(key.sign(&payload)),
    }}))
    .unwrap()
  }

  fn manifest() -> Value {
    json!({
      "contract":"isos.package@v1","schema_version":"0.2.3","id":ID,
      "kind":"component","version":VERSION,"source_commit":"5".repeat(40),
      "node_contributions":{},
      "source_url":"https://github.com/lab/camera",
      "release_url":"https://github.com/lab/camera/releases/tag/v1.2.3",
      "assets":[{
        "os":"linux","arch":"x86_64",
        "url":"https://github.com/lab/camera/releases/download/v1.2.3/payload.tar.gz",
        "size_bytes":128,"sha256":"7".repeat(64)
      }]
    })
  }

  fn review(manifest: &Value, issued_at: i64, expires_at: i64) -> Value {
    json!({
      "contract": CONTRACT, "source_id": SOURCE, "issued_at": issued_at, "expires_at": expires_at,
      "binding": {
        "id": ID,"version": VERSION,"uuid": UUID,"review_id": REVIEW,
        "manifest_sha256": hex::encode(Sha256::digest(serde_json::to_vec(manifest).unwrap())),
        "evidence_sha256": "f".repeat(64), "manifest": manifest
      }
    })
  }

  #[test]
  fn fresh_historical_review_requires_exact_index_bytes_and_trusted_source() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(temp.path()).unwrap();
    fs::create_dir_all(&paths.config).unwrap();
    let signer = key();
    let config = paths.config.join("package-centers.toml");
    fs::write(&config, format!(
      "[[sources]]\nid = \"lab\"\nurl = \"https://center.invalid\"\npublic_key = \"{}\"\nnamespaces = [\"lab\"]\n",
      hex::encode(signer.public_key())
    )).unwrap();
    let selected = source(&paths, SOURCE).unwrap();
    let cache = super::super::cache(&paths, &selected);
    fs::create_dir_all(cache.parent().unwrap()).unwrap();
    let manifest = manifest();
    let now = chrono::Utc::now().timestamp();
    fs::write(
      &cache,
      signed(
        &signer,
        &json!({
          "schema_version":2,"package_names":[],"source_id":SOURCE,"revision":7,"generated_at":now-10,
          "expires_at":now+3600,"releases":[manifest]
        }),
      ),
    )
    .unwrap();
    let statement = temp.path().join("historical-envelope.json");
    let review = review(&manifest, now - 10, now + 3600);
    fs::write(&statement, signed(&signer, &review)).unwrap();
    let proof = load(&paths, SOURCE, ID, VERSION, Some(&statement)).unwrap();
    assert_eq!(proof.uuid(), UUID);
    assert_eq!(proof.review_id(), REVIEW);
    assert_eq!(proof.origin().revision, 7);
    assert_eq!(proof.envelope_bytes(), fs::read(&statement).unwrap());
    assert!(load(&paths, SOURCE, ID, "2.0.0", Some(&statement)).is_err());

    let mut altered = review.clone();
    altered["binding"]["manifest"]["description"] = json!("different release");
    altered["binding"]["manifest_sha256"] = json!(hex::encode(Sha256::digest(
      serde_json::to_vec(&altered["binding"]["manifest"]).unwrap(),
    )));
    fs::write(&statement, signed(&signer, &altered)).unwrap();
    assert!(
      load(&paths, SOURCE, ID, VERSION, Some(&statement))
        .err()
        .unwrap()
        .to_string()
        .contains("differs from the exact indexed release")
    );

    fs::write(&statement, signed(&key(), &review)).unwrap();
    assert!(load(&paths, SOURCE, ID, VERSION, Some(&statement)).is_err());
    let mut expired = review;
    expired["expires_at"] = json!(now);
    fs::write(&statement, signed(&signer, &expired)).unwrap();
    assert!(load(&paths, SOURCE, ID, VERSION, Some(&statement)).is_err());
  }

  #[test]
  fn stored_historical_review_uses_receipt_trust_and_does_not_expire() {
    let signer = key();
    let manifest = manifest();
    let release = serde_json::from_value(manifest.clone()).unwrap();
    let proof = signed(&signer, &review(&manifest, 9, 12));
    let origin = InstallOrigin {
      source: SOURCE.into(),
      key_id: hex::encode(Sha256::digest(signer.public_key())),
      revision: 4,
      snapshot_sha256: "a".repeat(64),
      expires_at: 12,
    };
    let bytes = serde_json::to_vec(&StoredEvidence {
      public_key: hex::encode(signer.public_key()),
      envelope: STANDARD.encode(&proof),
    })
    .unwrap();
    verify_stored(&bytes, &release, &origin, UUID).unwrap();
    assert!(verify_stored(&bytes, &release, &origin, REVIEW).is_err());
    let mut wrong_origin = origin.clone();
    wrong_origin.key_id = "b".repeat(64);
    assert!(verify_stored(&bytes, &release, &wrong_origin, UUID).is_err());
    wrong_origin = origin.clone();
    wrong_origin.source = "other".into();
    assert!(verify_stored(&bytes, &release, &wrong_origin, UUID).is_err());
    let mut edited: packages::Release = serde_json::from_value(manifest).unwrap();
    edited.assets[0].sha256 = "6".repeat(64);
    assert!(verify_stored(&bytes, &edited, &origin, UUID).is_err());
  }
}
