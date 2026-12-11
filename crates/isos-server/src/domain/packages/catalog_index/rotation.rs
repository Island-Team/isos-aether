//! Verify a Center's joint-signed catalog key history and retain its accepted prefix.

use super::{Source, atomic_write, bounded};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, path::Path};

const CONTRACT: &str = "isos.package-index-key-rotation@v1";
const MAX_PROOF: u64 = 16 * 1024;
const MAX_STATEMENT: usize = 512;
const MAX_LINKS: usize = 16;
const MAX_WITNESS: u64 = 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
  payload: String,
  previous_signature: String,
  next_signature: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Statement {
  contract: String,
  source: String,
  previous_public_key: String,
  next_public_key: String,
}

#[derive(Default, Serialize)]
pub(super) struct History(Vec<Link>);

#[derive(Serialize)]
struct Link {
  previous: [u8; 32],
  next: [u8; 32],
  prefix: [u8; 32],
}

#[derive(Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Witness {
  root_key_id: String,
  current_key_id: String,
  prefix_sha256: String,
}

fn canonical_key(hex: &str) -> Result<[u8; 32]> {
  ensure!(
    hex.len() == 64
      && hex
        .bytes()
        .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()),
    "noncanonical Package Center rotation public key"
  );
  let mut key = [0u8; 32];
  hex::decode_to_slice(hex, &mut key)?;
  Ok(key)
}

fn verify_signature(key: &[u8; 32], payload: &[u8], signature: &str) -> Result<()> {
  ensure!(
    signature.len() == 88,
    "invalid Package Center rotation signature length"
  );
  let signature = STANDARD.decode(signature)?;
  ensure!(
    signature.len() == 64,
    "invalid Package Center rotation signature length"
  );
  UnparsedPublicKey::new(&ED25519, key)
    .verify(payload, &signature)
    .map_err(|_| anyhow::anyhow!("invalid Package Center rotation signature"))
}

impl History {
  pub(super) fn read(config_dir: &Path, source: &Source) -> Result<Self> {
    let Some(path) = &source.rotation_proof_file else {
      return Ok(Self::default());
    };
    ensure!(
      !path.as_os_str().is_empty(),
      "empty Package Center rotation proof file path"
    );
    let path = config_dir.join(path);
    ensure!(
      fs::metadata(&path)?.is_file(),
      "Package Center rotation proof must be a regular file"
    );
    let bytes = bounded(fs::File::open(&path)?, MAX_PROOF)?;
    Self::verify(source, &bytes)
      .with_context(|| format!("verify Package Center rotation proof for {}", source.id))
  }

  fn verify(source: &Source, bytes: &[u8]) -> Result<Self> {
    let proofs: Vec<Envelope> = serde_json::from_slice(bytes)?;
    ensure!(
      (1..=MAX_LINKS).contains(&proofs.len()),
      "invalid Package Center rotation proof chain size"
    );
    let mut links: Vec<Link> = Vec::with_capacity(proofs.len());
    let mut known = BTreeSet::new();
    let mut prefix = [0u8; 32];
    let mut expected_previous = None;
    for proof in proofs {
      ensure!(
        proof.payload.len() <= MAX_STATEMENT.div_ceil(3) * 4,
        "Package Center rotation statement exceeds its size limit"
      );
      let payload = STANDARD.decode(&proof.payload)?;
      ensure!(
        payload.len() <= MAX_STATEMENT,
        "Package Center rotation statement exceeds its size limit"
      );
      let statement: Statement = serde_json::from_slice(&payload)?;
      ensure!(
        statement.contract == CONTRACT && statement.source == source.id,
        "Package Center rotation proof targets a different source or contract"
      );
      let previous = canonical_key(&statement.previous_public_key)?;
      let next = canonical_key(&statement.next_public_key)?;
      if let Some(expected) = expected_previous {
        ensure!(
          previous == expected,
          "Package Center rotation chain is discontinuous"
        );
      } else {
        known.insert(previous);
      }
      ensure!(
        known.insert(next),
        "Package Center rotation chain reuses a key"
      );
      verify_signature(&previous, &payload, &proof.previous_signature)?;
      verify_signature(&next, &payload, &proof.next_signature)?;
      let mut digest = Sha256::new();
      digest.update(prefix);
      digest.update(&payload);
      prefix = digest.finalize().into();
      links.push(Link {
        previous,
        next,
        prefix,
      });
      expected_previous = Some(next);
    }
    ensure!(
      expected_previous == Some(source.public_key()?),
      "Package Center rotation chain does not end at its configured signing key"
    );
    Ok(Self(links))
  }

  pub(super) fn previous_key(&self, key_id: &str) -> Option<&[u8; 32]> {
    self
      .0
      .iter()
      .find_map(|link| (super::key_id(&link.previous) == key_id).then_some(&link.previous))
  }

  pub(super) fn starts_at(&self, key_id: &str) -> bool {
    self
      .0
      .first()
      .is_some_and(|link| super::key_id(&link.previous) == key_id)
  }

  fn witness_for(&self, link: &Link) -> Witness {
    Witness {
      root_key_id: super::key_id(&self.0[0].previous),
      current_key_id: super::key_id(&link.next),
      prefix_sha256: hex::encode(link.prefix),
    }
  }

  pub(super) fn witness(&self) -> Option<Witness> {
    self.0.last().map(|link| self.witness_for(link))
  }

  pub(super) fn accepted(&self, path: &Path) -> Result<Option<Witness>> {
    let file = match fs::File::open(path) {
      Ok(file) => file,
      Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
      Err(error) => return Err(error.into()),
    };
    let accepted: Witness = serde_json::from_slice(&bounded(file, MAX_WITNESS)?)?;
    ensure!(
      self.0.iter().any(|link| self.witness_for(link) == accepted),
      "Package Center rotation proof does not preserve the accepted chain prefix"
    );
    Ok(Some(accepted))
  }
}

#[cfg(test)]
pub(super) fn test_link(
  previous: &ring::signature::Ed25519KeyPair,
  next: &ring::signature::Ed25519KeyPair,
) -> serde_json::Value {
  use ring::signature::KeyPair;
  use serde_json::json;

  let payload = serde_json::to_vec(&json!({
    "contract": CONTRACT, "source": "lab",
    "previous_public_key": hex::encode(previous.public_key()),
    "next_public_key": hex::encode(next.public_key()),
  }))
  .unwrap();
  json!({
    "payload": STANDARD.encode(&payload),
    "previous_signature": STANDARD.encode(previous.sign(&payload)),
    "next_signature": STANDARD.encode(next.sign(&payload)),
  })
}

impl Witness {
  pub(super) fn persist(&self, path: &Path) -> Result<()> {
    atomic_write(path, &serde_json::to_vec(self)?)?;
    fs::File::open(path.parent().context("index cache parent missing")?)?.sync_all()?;
    Ok(())
  }
}
