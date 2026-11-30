//! Schema-backed strict owner metadata. Route authorization remains with the owning service.
use crate::contract::{CONTRACT_DIGEST, SCHEMAS_JSON, SESSION_VERSION, MEMORY};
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
  if matches!(name, "hello" | "hello_ack") {
    if value["contract_digest"] != CONTRACT_DIGEST {
      return Err(invalid("transport contract digest mismatch"));
    }
    if name == "hello" && value["core"] == value["receiver"] {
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
fn invalid(message: &str) -> io::Error {
  io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn shared_golden_messages() {
    for (source, expected) in [
      (
        include_str!("../../../contract/transport/fixtures/valid.json"),
        true,
      ),
      (
        include_str!("../../../contract/transport/fixtures/invalid.json"),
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
