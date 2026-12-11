//! Schema-backed strict owner metadata. Route authorization remains with the owning service.
use crate::contract::{CONTRACT_DIGEST, PEER_SESSION_VERSION, SCHEMAS_JSON, SESSION_VERSION, MEMORY};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::LazyLock;
use std::io;

static SCHEMAS: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(SCHEMAS_JSON).unwrap());
static VALIDATORS: LazyLock<BTreeMap<String, jsonschema::Validator>> = LazyLock::new(|| {
  SCHEMAS
    .as_object()
    .unwrap()
    .iter()
    .map(|(name, schema)| {
      (
        name.clone(),
        jsonschema::validator_for(schema).expect("generated transport schema"),
      )
    })
    .collect()
});

/// Rejects schema mismatches, non-integer JSON encodings for integer fields, and digest mismatch.
pub fn validate(name: &str, value: &Value) -> io::Result<()> {
  let validator = VALIDATORS
    .get(name)
    .ok_or_else(|| invalid("unknown transport schema"))?;
  if !validator.is_valid(value) || !strict_integers(&SCHEMAS[name], value) {
    return Err(invalid("invalid transport message"));
  }
  if matches!(
    name,
    "hello" | "hello_ack" | "hello_session" | "hello_ack_session"
  ) {
    if value["contract_digest"] != CONTRACT_DIGEST {
      return Err(invalid("transport contract digest mismatch"));
    }
    if matches!(name, "hello" | "hello_session") && value["core"] == value["receiver"] {
      return Err(invalid("transport peer identity mismatch"));
    }
  }
  Ok(())
}
fn strict_integers(schema: &Value, value: &Value) -> bool {
  if schema["type"] == "integer" && !(value.is_i64() || value.is_u64()) {
    return false;
  }
  if let (Some(properties), Some(object)) = (schema["properties"].as_object(), value.as_object()) {
    for (name, property) in properties {
      if let Some(value) = object.get(name) {
        if !strict_integers(property, value) {
          return false;
        }
      }
    }
  }
  true
}
pub fn hello(core: &str, receiver: &str, run_id: &str, revision: &str) -> Value {
  json!({"schema_version":SESSION_VERSION,"contract_digest":CONTRACT_DIGEST,"core":core,"receiver":receiver,"run_id":run_id,"revision":revision})
}
pub fn hello_ack(core: &str, run_id: &str, revision: &str) -> Value {
  json!({"schema_version":SESSION_VERSION,"contract_digest":CONTRACT_DIGEST,"core":core,"run_id":run_id,"revision":revision,"memory":MEMORY})
}
/// The ordered source and target lifecycle identities of a bridge peer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeerPair {
  source: crate::identity::Id,
  target: crate::identity::Id,
}

impl PeerPair {
  pub fn new(source: &str, target: &str) -> io::Result<Self> {
    let parse =
      |s| crate::identity::Id::parse(s).map_err(|_| invalid("invalid bridge peer session"));
    if source == target {
      return Err(invalid("bridge peer sessions must be distinct"));
    }
    Ok(Self {
      source: parse(source)?,
      target: parse(target)?,
    })
  }

  pub fn read(name: &str, metadata: &Value) -> io::Result<Option<Self>> {
    let schema = match (name, metadata["schema_version"].as_u64()) {
      ("hello", Some(version)) if version == PEER_SESSION_VERSION as u64 => "hello_session",
      ("hello_ack", Some(version)) if version == PEER_SESSION_VERSION as u64 => "hello_ack_session",
      (name, _) => name,
    };
    validate(schema, metadata)?;
    match (
      metadata.get("source_session_id"),
      metadata.get("target_session_id"),
    ) {
      (None, None) => Ok(None),
      (Some(Value::String(source)), Some(Value::String(target))) => {
        Self::new(source, target).map(Some)
      }
      _ => Err(invalid("incomplete bridge peer sessions")),
    }
  }

  pub fn reverse(&self) -> Self {
    Self {
      source: self.target.clone(),
      target: self.source.clone(),
    }
  }

  pub fn attach(&self, mut metadata: Value) -> Value {
    metadata["schema_version"] = json!(PEER_SESSION_VERSION);
    metadata["source_session_id"] = json!(self.source.as_str());
    metadata["target_session_id"] = json!(self.target.as_str());
    metadata
  }
}

fn invalid(message: &str) -> io::Error {
  io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn peer_pair_reverses_for_ack_and_preserves_legacy_handshake() {
    let run = "bridge-test";
    let revision = "a".repeat(64);
    let pair = PeerPair::new(
      "id1_11111111111111111111111111111111",
      "id1_22222222222222222222222222222222",
    )
    .unwrap();
    let legacy = hello("ei", "eos", run, &revision);
    assert_eq!(PeerPair::read("hello", &legacy).unwrap(), None);
    let mut current = pair.attach(legacy);
    assert_eq!(
      PeerPair::read("hello", &current).unwrap(),
      Some(pair.clone())
    );
    current.as_object_mut().unwrap().remove("target_session_id");
    assert!(PeerPair::read("hello", &current).is_err());
    let reversed = pair.reverse();
    assert_eq!(
      PeerPair::read(
        "hello_ack",
        &reversed.attach(hello_ack("eos", run, &revision))
      )
      .unwrap(),
      Some(reversed)
    );
  }

  #[test]
  fn shared_golden_messages() {
    for (source, expected) in [
      (
        include_str!("../../../contract/foundation/transport/fixtures/valid.json"),
        true,
      ),
      (
        include_str!("../../../contract/foundation/transport/fixtures/invalid.json"),
        false,
      ),
    ] {
      let source = source.replace("$CONTRACT_DIGEST", CONTRACT_DIGEST);
      let cases: Value = serde_json::from_str(&source).unwrap();
      for case in cases.as_array().unwrap() {
        assert_eq!(
          validate(case["schema"].as_str().unwrap(), &case["message"]).is_ok(),
          expected,
          "{}",
          case["id"]
        );
      }
    }
  }
}
