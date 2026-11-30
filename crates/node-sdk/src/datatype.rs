//! Owner-neutral datatype declarations. Registration grants no route or runtime authority.
use std::{
  collections::BTreeMap,
  sync::{Arc, LazyLock, Mutex},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use crate::{Result, SdkError};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataTypeDescriptor {
  pub id: String,
  pub version: String,
  pub purpose: String,
  pub media_type: String,
  pub codec: String,
  pub schema: Value,
  pub max_payload_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataTypeOrigin {
  Canonical,
  Contributed,
}

pub fn valid_data_type_identity(id: &str, version: &str, origin: DataTypeOrigin) -> bool {
  let legacy_canonical_version = origin == DataTypeOrigin::Canonical
    && !version.is_empty()
    && version.bytes().all(|byte| byte.is_ascii_digit());
  let valid_version = legacy_canonical_version
    || version.split_once('.').is_some_and(|(major, minor)| {
      !major.is_empty()
        && !minor.is_empty()
        && major.bytes().all(|b| b.is_ascii_digit())
        && minor.bytes().all(|b| b.is_ascii_digit())
    });
  let (name, suffix_valid) = match id.rsplit_once('@') {
    Some((name, suffix)) => (name, suffix == format!("v{version}")),
    None => (id, origin == DataTypeOrigin::Canonical),
  };
  let segments = name.split('.');
  valid_version
    && suffix_valid
    && (origin == DataTypeOrigin::Canonical || segments.clone().count() >= 2)
    && segments.clone().all(|segment| {
      !segment.is_empty()
        && segment
          .bytes()
          .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
    })
}

// Schemas are immutable; retain a bounded shared compilation cache. The entry
// count is an implementation cache bound, not an admitted payload/queue policy.
static SCHEMAS: LazyLock<Mutex<BTreeMap<Vec<u8>, Arc<jsonschema::Validator>>>> =
  LazyLock::new(|| Mutex::new(BTreeMap::new()));
pub fn compiled_data_schema(schema: &Value) -> Result<Arc<jsonschema::Validator>> {
  let key = serde_json::to_vec(schema)?;
  let mut cache = SCHEMAS
    .lock()
    .map_err(|_| SdkError("data schema cache unavailable".into()))?;
  if let Some(validator) = cache.get(&key) {
    return Ok(Arc::clone(validator));
  }
  let validator = Arc::new(
    jsonschema::options()
      .should_validate_formats(true)
      .build(schema)
      .map_err(|error| SdkError(format!("invalid data schema: {error}")))?,
  );
  if cache.len() >= 128 {
    cache.pop_first();
  }
  cache.insert(key, Arc::clone(&validator));
  Ok(validator)
}

pub fn validate_data_type_descriptor(
  descriptor: &DataTypeDescriptor,
  origin: DataTypeOrigin,
) -> Result<()> {
  if !valid_data_type_identity(&descriptor.id, &descriptor.version, origin)
    || descriptor.purpose.trim().is_empty()
    || descriptor.media_type.trim().is_empty()
    || descriptor.codec.trim().is_empty()
    || descriptor.max_payload_bytes == 0
    || !descriptor.schema.is_object()
    || (descriptor.codec == "json_v1" && descriptor.media_type != "application/json")
  {
    return Err(SdkError(format!(
      "invalid data type descriptor: {}",
      descriptor.id
    )));
  }
  compiled_data_schema(&descriptor.schema)?;
  Ok(())
}

/// The caller must authorize this finite admitted bound. This mechanism does
/// not grant overrides of descriptor limits or perform owner semantic checks.
pub fn validate_data_payload(
  descriptor: &DataTypeDescriptor,
  payload: &Value,
  admitted_limit: u64,
) -> Result<()> {
  if admitted_limit == 0 {
    return Err(SdkError(format!(
      "invalid admitted payload bound for {}",
      descriptor.id
    )));
  }
  if serde_json::to_vec(payload)?.len() as u64 > admitted_limit {
    return Err(SdkError(format!(
      "payload exceeds bound for {}",
      descriptor.id
    )));
  }
  if !compiled_data_schema(&descriptor.schema)?.is_valid(payload) {
    return Err(SdkError(format!(
      "payload does not match {}",
      descriptor.id
    )));
  }
  Ok(())
}

#[derive(Clone, Debug, Default)]
pub struct DataTypeRegistry {
  types: BTreeMap<String, (DataTypeDescriptor, DataTypeOrigin)>,
}
impl DataTypeRegistry {
  pub fn new() -> Self {
    Self::default()
  }
  pub fn insert(&mut self, descriptor: DataTypeDescriptor, origin: DataTypeOrigin) -> Result<()> {
    validate_data_type_descriptor(&descriptor, origin)?;
    if let Some((previous, previous_origin)) = self.types.get(&descriptor.id) {
      if origin != *previous_origin {
        return Err(SdkError(format!(
          "datatype origin conflicts with registered type: {}",
          descriptor.id
        )));
      }
      if previous != &descriptor {
        return Err(SdkError(format!("conflicting datatype: {}", descriptor.id)));
      }
      return Ok(());
    }
    self
      .types
      .insert(descriptor.id.clone(), (descriptor, origin));
    Ok(())
  }
  pub fn get(&self, id: &str) -> Option<&DataTypeDescriptor> {
    self.types.get(id).map(|(descriptor, _)| descriptor)
  }
  pub fn origin(&self, id: &str) -> Option<DataTypeOrigin> {
    self.types.get(id).map(|(_, origin)| *origin)
  }
  pub fn iter(&self) -> impl Iterator<Item = &DataTypeDescriptor> {
    self.types.values().map(|(descriptor, _)| descriptor)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  fn sample() -> DataTypeDescriptor {
    DataTypeDescriptor {
      id: "vendor.sample@v0.2".into(),
      version: "0.2".into(),
      purpose: "Sample".into(),
      media_type: "application/json".into(),
      codec: "json_v1".into(),
      schema: json!({"type":"object","required":["value"],"additionalProperties":false,"properties":{"value":{"type":"integer"}}}),
      max_payload_bytes: 64,
    }
  }

  #[test]
  fn equal_references_merge_but_canonical_identity_cannot_be_contributed() {
    let descriptor = sample();
    let mut registry = DataTypeRegistry::new();
    registry
      .insert(descriptor.clone(), DataTypeOrigin::Canonical)
      .unwrap();
    registry
      .insert(descriptor.clone(), DataTypeOrigin::Canonical)
      .unwrap();
    assert!(registry
      .insert(descriptor.clone(), DataTypeOrigin::Contributed)
      .is_err());
    let mut local = DataTypeRegistry::new();
    local
      .insert(descriptor.clone(), DataTypeOrigin::Contributed)
      .unwrap();
    local
      .insert(descriptor.clone(), DataTypeOrigin::Contributed)
      .unwrap();
    let mut changed = descriptor;
    changed.purpose = "Different meaning".into();
    assert!(local.insert(changed, DataTypeOrigin::Contributed).is_err());
    assert_eq!(local.iter().count(), 1);
  }

  #[test]
  fn schema_and_finite_admitted_bound_are_both_enforced() {
    let descriptor = sample();
    assert!(validate_data_payload(&descriptor, &json!({"value":1}), 64).is_ok());
    assert!(validate_data_payload(&descriptor, &json!({"value":"1"}), 64).is_err());
    assert!(validate_data_payload(&descriptor, &json!({"value":1}), 1).is_err());
    assert!(validate_data_payload(&descriptor, &json!({"value":1}), 0).is_err());
    // Explicitly admitted carrier limits may exceed the descriptor recommendation;
    // authorization of that override remains in the owner.
    assert!(validate_data_payload(&descriptor, &json!({"value":1}), 128).is_ok());
    assert!(validate_data_payload(&descriptor, &json!({"value":1}), u64::MAX).is_ok());
  }
  #[test]
  fn payload_formats_are_asserted_without_overriding_declared_dialect() {
    for dialect in [
      "http://json-schema.org/draft-07/schema#",
      "https://json-schema.org/draft/2020-12/schema",
    ] {
      let validator =
        compiled_data_schema(&json!({"$schema":dialect,"type":"string","format":"date-time"}))
          .unwrap();
      assert!(validator.is_valid(&json!("2026-11-24T10:00:00Z")));
      assert!(!validator.is_valid(&json!("not-a-timestamp")));
    }
  }

  #[test]
  fn all_shared_registry_vectors_agree() {
    let fixture: Value = serde_json::from_str(include_str!(
      "../../../contract/node/datatype-registry-v1.fixture.json"
    ))
    .unwrap();
    assert_eq!(fixture["format_version"], 1);
    fn origin(value: &Value) -> DataTypeOrigin {
      match value.as_str().unwrap() {
        "canonical" => DataTypeOrigin::Canonical,
        "contributed" => DataTypeOrigin::Contributed,
        other => panic!("unknown fixture origin: {other}"),
      }
    }
    for case in fixture["identities"].as_array().unwrap() {
      assert_eq!(
        valid_data_type_identity(
          case["id"].as_str().unwrap(),
          case["version"].as_str().unwrap(),
          origin(&case["origin"])
        ),
        case["valid"].as_bool().unwrap(),
        "identity: {case}"
      );
    }
    for case in fixture["descriptors"].as_array().unwrap() {
      let valid = serde_json::from_value::<DataTypeDescriptor>(case["descriptor"].clone())
        .is_ok_and(|descriptor| {
          validate_data_type_descriptor(&descriptor, origin(&case["origin"])).is_ok()
        });
      assert_eq!(
        valid,
        case["valid"].as_bool().unwrap(),
        "descriptor: {}",
        case["name"]
      );
    }
    for case in fixture["registrations"].as_array().unwrap() {
      let mut registry = DataTypeRegistry::new();
      let valid = case["entries"].as_array().unwrap().iter().all(|entry| {
        serde_json::from_value::<DataTypeDescriptor>(entry["descriptor"].clone()).is_ok_and(
          |descriptor| {
            registry
              .insert(descriptor, origin(&entry["origin"]))
              .is_ok()
          },
        )
      });
      assert_eq!(
        valid,
        case["valid"].as_bool().unwrap(),
        "registration: {}",
        case["name"]
      );
      if let Some(ids) = case.get("ids") {
        assert_eq!(
          json!(registry
            .iter()
            .map(|descriptor| &descriptor.id)
            .collect::<Vec<_>>()),
          *ids,
          "registry order: {}",
          case["name"]
        );
      }
    }
    for case in fixture["payloads"].as_array().unwrap() {
      let descriptor: DataTypeDescriptor =
        serde_json::from_value(case["descriptor"].clone()).unwrap();
      assert_eq!(
        validate_data_payload(
          &descriptor,
          &case["payload"],
          case["limit"].as_u64().unwrap()
        )
        .is_ok(),
        case["valid"].as_bool().unwrap(),
        "payload: {}",
        case["name"]
      );
    }
  }
}
