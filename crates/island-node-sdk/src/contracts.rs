//! Canonical payload descriptors compiled from the repository contract tree.
use std::sync::LazyLock;
use serde_json::Value;

static PAYLOADS: LazyLock<Value> = LazyLock::new(|| {
  serde_json::from_str(include_str!(concat!(
    env!("OUT_DIR"),
    "/node_payloads.json"
  )))
  .expect("build-validated canonical node payloads")
});

/// Exact canonical descriptor inventory, independent of node discovery.
pub fn all_data_types() -> Vec<Value> {
  PAYLOADS
    .as_array()
    .expect("payload list")
    .iter()
    .map(|entry| entry["descriptor"].clone())
    .collect()
}

pub fn data_types(group: &str) -> Vec<Value> {
  PAYLOADS
    .as_array()
    .expect("payload list")
    .iter()
    .filter(|entry| entry["group"] == group)
    .map(|entry| entry["descriptor"].clone())
    .collect()
}

pub fn data_type(id: &str) -> Option<Value> {
  PAYLOADS
    .as_array()?
    .iter()
    .find(|entry| entry["descriptor"]["id"] == id)
    .map(|entry| entry["descriptor"].clone())
}

/// Resolve one exact admitted canonical JSON payload for a typed declaration.
pub fn datatype(id: &str) -> crate::Result<crate::Datatype> {
  crate::Datatype::from_shared_descriptor(
    data_type(id).ok_or_else(|| crate::SdkError(format!("canonical payload is missing: {id}")))?,
  )
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn embedded_payload_schemas_reject_wrong_units_shape_and_bounds() {
    let descriptor = data_type("normalized_axes_command@v0.2").unwrap();
    let validator = jsonschema::validator_for(&descriptor["schema"]).unwrap();
    assert!(validator.is_valid(&json!({"axes":{"steer":0.5},"lease_ms":100})));
    for invalid in [
      json!({"axes":{"steer":2},"lease_ms":100}),
      json!({"axes":{"steer":0.5},"lease_ms":1001}),
      json!({"axes":[],"lease_ms":100}),
    ] {
      assert!(!validator.is_valid(&invalid));
    }
    assert!(data_type("not_a_registered_type@v0.2").is_none());
  }

  #[test]
  fn all_canonical_groups_and_schema_documents_are_valid() {
    for group in [
      "registry",
      "pool",
      "inference",
      "ei",
      "isolated",
      "model",
      "stage",
    ] {
      let descriptors = data_types(group);
      assert!(!descriptors.is_empty(), "missing {group}");
      for descriptor in descriptors {
        jsonschema::validator_for(&descriptor["schema"])
          .unwrap_or_else(|error| panic!("{}: {error}", descriptor["id"]));
      }
    }
  }
}
