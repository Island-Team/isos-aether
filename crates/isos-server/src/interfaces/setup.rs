//! Typed core setup reply checked against the canonical v3 boundary.

use serde::Deserialize;
use serde_json::Value;
use std::sync::LazyLock;

static REPLY_SCHEMA: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
  let schema: Value = serde_json::from_str(include_str!(
    "../../../../contract/foundation/schemas/setup/setup-reply.v3.json"
  ))
  .expect("setup reply schema JSON");
  jsonschema::validator_for(&schema).expect("valid setup reply schema")
});

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SetupDiagnostic {
  pub(crate) path: String,
  pub(crate) code: String,
  pub(crate) message: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SetupFile {
  pub(crate) path: String,
  pub(crate) content: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SetupReply {
  pub(crate) schema_version: u32,
  pub(crate) ok: bool,
  pub(crate) diagnostics: Vec<SetupDiagnostic>,
  pub(crate) files: Vec<SetupFile>,
  #[serde(default)]
  pub(crate) identity: Option<Value>,
  #[serde(default)]
  pub(crate) catalog: Option<Value>,
}

impl SetupReply {
  pub(crate) fn decode(value: &Value) -> anyhow::Result<Self> {
    anyhow::ensure!(
      REPLY_SCHEMA.is_valid(value),
      "setup adapter response violates canonical schema 3"
    );
    Ok(serde_json::from_value(value.clone())?)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn canonical_setup_reply_fixtures_match_typed_boundary() {
    let fixtures: Value = serde_json::from_str(include_str!(
      "../../../../tests/fixtures/isos-interfaces/isos-setup-reply.json"
    ))
    .unwrap();
    for value in fixtures["valid"].as_array().unwrap() {
      SetupReply::decode(value).unwrap();
    }
    for value in fixtures["invalid"].as_array().unwrap() {
      assert!(
        SetupReply::decode(value).is_err(),
        "accepted invalid fixture: {value}"
      );
    }
  }
}
