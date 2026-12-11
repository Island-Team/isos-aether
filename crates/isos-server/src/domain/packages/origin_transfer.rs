//! Offline proof of a Package Center authority handoff for an existing UUID.

use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::{Deserialize, Deserializer, Serialize, de};
use std::{collections::BTreeMap, fmt};

use super::{canonical_json, catalog_index, digest, lineage};

const CONTRACT: &str = "isos.package-origin-transfer@v1";
const REVIEW_CONTRACT: &str = "isos.package-origin-transfer@v2";
const MAX_RELEASES: usize = 4096;
const MAX_PAYLOAD_BYTES: usize = 512 * 1024;
pub(super) const MAX_ENVELOPE_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Origin {
  pub source: String,
  pub key_id: String,
}

impl From<&catalog_index::InstallOrigin> for Origin {
  fn from(origin: &catalog_index::InstallOrigin) -> Self {
    Self {
      source: origin.source.clone(),
      key_id: origin.key_id.clone(),
    }
  }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Envelope {
  pub payload: String,
  pub from_public_key: String,
  pub to_public_key: String,
  pub from_signature: String,
  pub to_signature: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Statement {
  contract: String,
  uuid: String,
  sequence: u64,
  #[serde(deserialize_with = "deserialize_predecessor")]
  previous_sha256: Option<String>,
  from: Origin,
  to: Origin,
  #[serde(deserialize_with = "deserialize_releases")]
  releases: BTreeMap<String, String>,
  #[serde(default, deserialize_with = "deserialize_historical_reviews")]
  historical_reviews: Option<BTreeMap<String, String>>,
}

#[derive(Debug)]
pub(super) struct Verified {
  pub uuid: String,
  pub sequence: u64,
  pub previous_sha256: Option<String>,
  pub from: Origin,
  pub to: Origin,
  pub releases: BTreeMap<String, String>,
  pub historical_reviews: BTreeMap<String, String>,
  pub sha256: String,
}

fn deserialize_predecessor<'de, D: Deserializer<'de>>(
  deserializer: D,
) -> std::result::Result<Option<String>, D::Error> {
  Option::deserialize(deserializer)
}

fn deserialize_historical_reviews<'de, D: Deserializer<'de>>(
  deserializer: D,
) -> std::result::Result<Option<BTreeMap<String, String>>, D::Error> {
  deserialize_releases(deserializer).map(Some)
}

fn deserialize_releases<'de, D: Deserializer<'de>>(
  deserializer: D,
) -> std::result::Result<BTreeMap<String, String>, D::Error> {
  struct Releases;

  impl<'de> de::Visitor<'de> for Releases {
    type Value = BTreeMap<String, String>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("unique release versions mapped to manifest SHA-256 digests")
    }

    fn visit_map<A: de::MapAccess<'de>>(
      self,
      mut map: A,
    ) -> std::result::Result<Self::Value, A::Error> {
      let mut releases = BTreeMap::new();
      while let Some((version, sha256)) = map.next_entry::<String, String>()? {
        if releases.len() >= MAX_RELEASES {
          return Err(de::Error::custom("origin transfer lists too many releases"));
        }
        if version.len() > 64
          || !semver::Version::parse(&version).is_ok_and(|parsed| parsed.to_string() == version)
        {
          return Err(de::Error::custom(
            "invalid exact release version in origin transfer",
          ));
        }
        if !is_digest(&sha256) {
          return Err(de::Error::custom(
            "invalid release manifest digest in origin transfer",
          ));
        }
        if releases.insert(version, sha256).is_some() {
          return Err(de::Error::custom(
            "duplicate release version in origin transfer",
          ));
        }
      }
      Ok(releases)
    }
  }

  deserializer.deserialize_map(Releases)
}

fn is_digest(value: &str) -> bool {
  value.len() == 64
    && value
      .bytes()
      .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn checked_signature(payload: &[u8], origin: &Origin, key: &str, signature: &str) -> Result<()> {
  catalog_index::validate_source_id(&origin.source)?;
  ensure!(
    is_digest(key),
    "origin transfer public key must be lowercase hex"
  );
  let key = hex::decode(key)?;
  ensure!(
    digest(&key) == origin.key_id,
    "origin transfer key ID mismatch"
  );
  ensure!(
    signature.len() == 88,
    "invalid origin transfer signature length"
  );
  let signature = STANDARD
    .decode(signature)
    .context("invalid origin transfer signature encoding")?;
  ensure!(
    signature.len() == 64,
    "invalid origin transfer signature length"
  );
  UnparsedPublicKey::new(&ED25519, key)
    .verify(payload, &signature)
    .map_err(|_| anyhow::anyhow!("invalid origin transfer signature"))
}

impl Envelope {
  pub(super) fn verify(&self) -> Result<Verified> {
    ensure!(
      self.payload.len() <= MAX_PAYLOAD_BYTES.div_ceil(3) * 4,
      "origin transfer statement is too large"
    );
    let payload = STANDARD
      .decode(&self.payload)
      .context("invalid origin transfer statement encoding")?;
    ensure!(
      payload.len() <= MAX_PAYLOAD_BYTES,
      "origin transfer statement is too large"
    );
    let statement: Statement =
      serde_json::from_slice(&payload).context("invalid origin transfer statement")?;
    ensure!(
      matches!(
        (statement.contract.as_str(), &statement.historical_reviews),
        (CONTRACT, None) | (REVIEW_CONTRACT, Some(_))
      ),
      "invalid origin transfer contract or historical reviews field"
    );
    let historical_reviews = statement.historical_reviews.unwrap_or_default();
    ensure!(
      historical_reviews
        .keys()
        .all(|version| statement.releases.contains_key(version)),
      "historical review commitment requires an exact release in the handoff"
    );
    lineage::validate_uuid(&statement.uuid)?;
    ensure!(
      match (statement.sequence, &statement.previous_sha256) {
        (1, None) => true,
        (2.., Some(previous)) => is_digest(previous),
        _ => false,
      },
      "invalid origin transfer sequence or predecessor"
    );
    ensure!(
      statement.from != statement.to,
      "origin transfer must change the authority"
    );
    checked_signature(
      &payload,
      &statement.from,
      &self.from_public_key,
      &self.from_signature,
    )
    .context("verify outgoing authority signature")?;
    checked_signature(
      &payload,
      &statement.to,
      &self.to_public_key,
      &self.to_signature,
    )
    .context("verify successor authority signature")?;

    Ok(Verified {
      uuid: statement.uuid,
      sequence: statement.sequence,
      previous_sha256: statement.previous_sha256,
      from: statement.from,
      to: statement.to,
      releases: statement.releases,
      historical_reviews,
      // Hash the fixed field order of Envelope, independent of the enclosing
      // JSON's whitespace or member order. Signatures still cover exact bytes.
      sha256: digest(&canonical_json(self)?),
    })
  }
}

#[cfg(test)]
pub(in crate::domain::packages) mod tests {
  use ring::signature::{Ed25519KeyPair, KeyPair};
  use serde_json::{Value, json};

  use super::*;

  pub(in crate::domain::packages) const UUID: &str = "ce723a1a-8938-47bc-9419-fc964020f6ea";

  pub(in crate::domain::packages) fn fixture() -> (Value, Ed25519KeyPair, Ed25519KeyPair) {
    let from = Ed25519KeyPair::from_seed_unchecked(&[1; 32]).unwrap();
    let to = Ed25519KeyPair::from_seed_unchecked(&[2; 32]).unwrap();
    let payload = json!({
      "contract": CONTRACT,
      "uuid": UUID,
      "sequence": 1,
      "previous_sha256": null,
      "from": { "source": "original", "key_id": digest(from.public_key().as_ref()) },
      "to": { "source": "successor", "key_id": digest(to.public_key().as_ref()) },
      "releases": { "1.2.3": "a".repeat(64) }
    });
    (payload, from, to)
  }

  pub(in crate::domain::packages) fn sign(
    payload: &[u8],
    from: &Ed25519KeyPair,
    to: &Ed25519KeyPair,
  ) -> Envelope {
    Envelope {
      payload: STANDARD.encode(payload),
      from_public_key: hex::encode(from.public_key().as_ref()),
      to_public_key: hex::encode(to.public_key().as_ref()),
      from_signature: STANDARD.encode(from.sign(payload).as_ref()),
      to_signature: STANDARD.encode(to.sign(payload).as_ref()),
    }
  }

  #[test]
  fn origin_transfer_requires_each_signature_on_the_same_bytes() {
    let (payload, from, to) = fixture();
    let envelope = sign(&serde_json::to_vec_pretty(&payload).unwrap(), &from, &to);
    let proof = envelope.verify().unwrap();
    assert_eq!(proof.uuid, UUID);
    assert_eq!(proof.from.source, "original");
    assert_eq!(proof.to.source, "successor");
    assert_eq!(proof.releases["1.2.3"], "a".repeat(64));

    let serialized = serde_json::to_vec_pretty(&envelope).unwrap();
    let parsed: Envelope = serde_json::from_slice(&serialized).unwrap();
    assert_eq!(parsed.verify().unwrap().sha256, proof.sha256);

    let single = sign(&serde_json::to_vec(&payload).unwrap(), &from, &to);
    let mut wrong_outgoing = envelope.clone();
    wrong_outgoing.from_signature = single.from_signature;
    assert!(wrong_outgoing.verify().is_err());
    let mut wrong_successor = envelope;
    wrong_successor.to_signature = single.to_signature;
    assert!(wrong_successor.verify().is_err());
  }

  #[test]
  fn historical_review_fields_are_versioned_and_require_a_committed_release() {
    let (mut payload, from, to) = fixture();
    let valid = |value: &Value| sign(&serde_json::to_vec(value).unwrap(), &from, &to).verify();
    payload["historical_reviews"] = json!({"1.2.3": "b".repeat(64)});
    assert!(valid(&payload).is_err());
    payload["contract"] = REVIEW_CONTRACT.into();
    assert_eq!(
      valid(&payload).unwrap().historical_reviews["1.2.3"],
      "b".repeat(64)
    );
    payload["historical_reviews"] = json!({"1.2.4": "b".repeat(64)});
    assert!(valid(&payload).is_err());
    payload["historical_reviews"] = Value::Null;
    assert!(valid(&payload).is_err());
    payload
      .as_object_mut()
      .unwrap()
      .remove("historical_reviews");
    assert!(valid(&payload).is_err());
  }

  #[test]
  fn origin_transfer_rejects_duplicate_versions_and_missing_predecessors() {
    let (mut payload, from, to) = fixture();
    let canonical = serde_json::to_string(&payload).unwrap();
    let entry = format!(r#""1.2.3":"{}""#, "a".repeat(64));
    let duplicates = canonical.replace(&entry, &format!("{entry},{entry}"));
    assert!(sign(duplicates.as_bytes(), &from, &to).verify().is_err());

    payload.as_object_mut().unwrap().remove("previous_sha256");
    assert!(
      sign(&serde_json::to_vec(&payload).unwrap(), &from, &to)
        .verify()
        .is_err()
    );

    payload["sequence"] = 2.into();
    payload["previous_sha256"] = Value::Null;
    assert!(
      sign(&serde_json::to_vec(&payload).unwrap(), &from, &to)
        .verify()
        .is_err()
    );
    payload["previous_sha256"] = "b".repeat(64).into();
    let successor = sign(&serde_json::to_vec(&payload).unwrap(), &from, &to)
      .verify()
      .unwrap();
    assert_eq!(successor.sequence, 2);
    assert_eq!(successor.previous_sha256, Some("b".repeat(64)));
  }
}
