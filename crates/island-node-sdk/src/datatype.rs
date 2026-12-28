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

/// Versioned package command semantics. Discovery alone grants no actuator route.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandMetadata {
  pub format: String,
  pub capability: String,
  pub description: String,
  pub stop_semantics: String,
  pub completion_semantics: String,
  #[serde(default)]
  pub completion_checks: Vec<CompletionCheck>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompletionCheck {
  pub member_id: String,
  pub pointer: String,
  pub argument: String,
}

/// Validate the finite closed JSON subset emitted by the Protobuf authoring tool.
/// Device transitions and physical Stop proof remain the adapter's responsibility.
pub fn command_metadata(descriptor: &DataTypeDescriptor) -> Result<CommandMetadata> {
  fn bounded(schema: &Value, depth: usize) -> bool {
    if depth > 8 || !schema.is_object() {
      return false;
    }
    let allowed = [
      "type",
      "additionalProperties",
      "properties",
      "required",
      "items",
      "minItems",
      "maxItems",
      "minimum",
      "maximum",
      "minLength",
      "maxLength",
      "enum",
      "$schema",
      "description",
      "x-unit",
      "x-frame",
      "x-positive-direction",
      "x-isos-command",
      "oneOf",
    ];
    if schema
      .as_object()
      .is_some_and(|fields| fields.keys().any(|k| !allowed.contains(&k.as_str())))
    {
      return false;
    }
    match schema["type"].as_str() {
      Some("object") => {
        schema["additionalProperties"] == false
          && schema["properties"].as_object().is_some_and(|properties| {
            properties.len() <= 64
              && properties.values().all(|s| bounded(s, depth + 1))
              && (schema.get("oneOf").is_none()
                || schema["oneOf"].as_array().is_some_and(|choices| {
                  let mut names = std::collections::BTreeSet::new();
                  (2..=32).contains(&choices.len())
                    && choices.iter().all(|choice| {
                      choice.as_object().is_some_and(|fields| fields.len() == 1)
                        && choice["required"].as_array().is_some_and(|required| {
                          required.len() == 1
                            && required[0].as_str().is_some_and(|name| {
                              properties.contains_key(name) && names.insert(name)
                            })
                        })
                    })
                }))
              && schema["required"].as_array().is_some_and(|required| {
                required
                  .iter()
                  .all(|name| name.as_str().is_some_and(|s| properties.contains_key(s)))
              })
          })
      }
      Some("array") => {
        schema.get("oneOf").is_none()
          && schema["maxItems"]
            .as_u64()
            .is_some_and(|n| n > 0 && n <= 1024)
          && bounded(&schema["items"], depth + 1)
      }
      Some("string") => {
        schema.get("oneOf").is_none()
          && (schema["enum"].as_array().is_some_and(|choices| {
            !choices.is_empty()
              && choices.len() <= 256
              && choices
                .iter()
                .all(|v| v.as_str().is_some_and(|s| !s.is_empty() && s.len() <= 1024))
          }) || schema["maxLength"]
            .as_u64()
            .is_some_and(|n| n > 0 && n <= 16384))
      }
      Some("integer" | "number") => {
        schema.get("oneOf").is_none()
          && schema["minimum"]
            .as_f64()
            .zip(schema["maximum"].as_f64())
            .is_some_and(|(lo, hi)| lo.is_finite() && hi.is_finite() && lo <= hi)
      }
      Some("boolean") => schema.get("oneOf").is_none(),
      _ => false,
    }
  }
  let metadata: CommandMetadata =
    serde_json::from_value(descriptor.schema["x-isos-command"].clone())
      .map_err(|_| SdkError("missing or invalid protobuf command metadata".into()))?;
  if metadata.format != "protobuf_command/1"
    || metadata.capability.is_empty()
    || metadata.capability.len() > 128
    || !metadata
      .capability
      .bytes()
      .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    || [
      &metadata.description,
      &metadata.stop_semantics,
      &metadata.completion_semantics,
    ]
    .iter()
    .any(|s| s.trim().is_empty() || s.len() > 1024)
    || descriptor.codec != "json_v1"
    || descriptor.media_type != "application/json"
    || descriptor.max_payload_bytes > 16384
    || descriptor.max_payload_bytes == 0
    || descriptor.schema["type"] != "object"
    || !bounded(&descriptor.schema, 0)
    || metadata.completion_checks.len() > 8
    || metadata.completion_checks.iter().any(|check| {
      check.member_id.is_empty()
        || check.member_id.len() > 128
        || !check.pointer.starts_with('/')
        || check.pointer.len() > 256
        || check.pointer.bytes().enumerate().any(|(index, byte)| {
          byte == b'~'
            && check
              .pointer
              .as_bytes()
              .get(index + 1)
              .is_none_or(|b| !b"01".contains(b))
        })
        || matches!(
          check.pointer.split('/').nth(1),
          Some("sample" | "sequence" | "timestamp")
        )
        || !descriptor.schema["required"]
          .as_array()
          .is_some_and(|keys| keys.contains(&Value::String(check.argument.clone())))
        || !matches!(
          descriptor.schema["properties"][&check.argument]["type"].as_str(),
          Some("string" | "boolean" | "integer" | "number")
        )
    })
  {
    return Err(SdkError(
      "invalid bounded protobuf command descriptor".into(),
    ));
  }
  compiled_data_schema(&descriptor.schema)?;
  Ok(metadata)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataTypeOrigin {
  Canonical,
  Contributed,
}

pub fn valid_data_type_identity(id: &str, version: &str, origin: DataTypeOrigin) -> bool {
  const RETIRED: &[&str] = include!(concat!(env!("OUT_DIR"), "/retired_payload_ids.rs"));
  if RETIRED.contains(&id) {
    return false;
  }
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
  validate_and_encode_data_payload(descriptor, payload, admitted_limit).map(drop)
}

/// Return the exact JSON bytes measured against the caller-authorized bound.
/// Owner-specific semantic checks and publication admission still apply.
pub fn validate_and_encode_data_payload(
  descriptor: &DataTypeDescriptor,
  payload: &Value,
  admitted_limit: u64,
) -> Result<Vec<u8>> {
  if admitted_limit == 0 {
    return Err(SdkError(format!(
      "invalid admitted payload bound for {}",
      descriptor.id
    )));
  }
  let bytes = serde_json::to_vec(payload)?;
  if bytes.len() as u64 > admitted_limit {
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
  Ok(bytes)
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
  fn proto_oneof_admits_one_bounded_operation_and_rejects_schema_escape() {
    let mut descriptor = sample();
    descriptor.schema = json!({
      "type":"object", "additionalProperties":false, "required":[],
      "properties":{"first":{"type":"boolean"},"second":{"type":"integer","minimum":0,"maximum":10}},
      "oneOf":[{"required":["first"]},{"required":["second"]}],
      "x-isos-command":{"format":"protobuf_command/1","capability":"fixture.oneof",
        "description":"One operation", "stop_semantics":"Run-bound Stop",
        "completion_semantics":"Separate device evidence"}
    });
    command_metadata(&descriptor).unwrap();
    for payload in [json!({"first":false}), json!({"second":0})] {
      validate_data_payload(&descriptor, &payload, 64).unwrap();
    }
    for payload in [
      json!({}),
      json!({"first":true,"second":1}),
      json!({"second":11}),
    ] {
      assert!(validate_data_payload(&descriptor, &payload, 64).is_err());
    }
    descriptor.schema["oneOf"][0] = json!({"required":["first"],"not":{}});
    assert!(command_metadata(&descriptor).is_err());
    descriptor.schema["oneOf"] = json!([{"required":["first"]},{"required":["first"]}]);
    assert!(command_metadata(&descriptor).is_err());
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
  fn validated_json_uses_exact_wire_length_and_rejects_invalid_payloads() {
    let descriptor = sample();
    let payload = json!({"value":1});
    let bytes = serde_json::to_vec(&payload).unwrap();
    let limit = bytes.len() as u64;
    assert_eq!(
      validate_and_encode_data_payload(&descriptor, &payload, limit).unwrap(),
      bytes
    );
    assert!(validate_and_encode_data_payload(&descriptor, &payload, limit - 1).is_err());
    assert!(validate_and_encode_data_payload(&descriptor, &json!({"value":"1"}), 64).is_err());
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
      "../../../contract/foundation/fixtures/datatype-registry-v1.fixture.json"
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
