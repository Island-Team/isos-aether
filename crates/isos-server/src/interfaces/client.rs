//! Validate public API projections against the root client contract.
use serde_json::{Value, json};
use std::{
  collections::BTreeMap,
  sync::{Arc, LazyLock, Mutex},
};

static CONTRACT: LazyLock<Value> = LazyLock::new(|| {
  serde_json::from_str(include_str!(concat!(
    env!("OUT_DIR"),
    "/client-models.v0.1.10.json"
  )))
  .expect("checked root client contract is JSON")
});
static VALIDATORS: LazyLock<Mutex<BTreeMap<String, Arc<jsonschema::Validator>>>> =
  LazyLock::new(|| Mutex::new(BTreeMap::new()));

pub(crate) fn validate(name: &str, value: &Value) -> anyhow::Result<()> {
  anyhow::ensure!(
    CONTRACT["$defs"].get(name).is_some(),
    "unknown public client contract {name}"
  );
  let validator = {
    let mut validators = VALIDATORS
      .lock()
      .map_err(|_| anyhow::anyhow!("client contract cache unavailable"))?;
    if let Some(validator) = validators.get(name) {
      Arc::clone(validator)
    } else {
      let source = json!({"$schema":CONTRACT["$schema"],"$defs":CONTRACT["$defs"],"$ref":format!("#/$defs/{name}")});
      let validator = Arc::new(jsonschema::validator_for(&source)?);
      validators.insert(name.to_owned(), Arc::clone(&validator));
      validator
    }
  };
  validator
    .validate(value)
    .map_err(|error| anyhow::anyhow!("public {name} contract: {error}"))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn port_type_projection_keeps_legacy_ports_readable() {
    let mut port = json!({"name":"reply","data_type":"text_message@v0.1","required":false});
    validate("PortDefinition", &port).unwrap();
    for role in ["sub", "pub", "action", "service"] {
      port["port_type"] = json!(role);
      validate("PortDefinition", &port).unwrap();
    }
    port["port_type"] = json!("publisher");
    assert!(validate("PortDefinition", &port).is_err());
  }

  #[test]
  fn uuid_lineage_api_requires_signed_archive_digests() {
    let mut binding = json!({
      "schema_version": "0.1.2",
      "packages": {"vendor/adapter": {
        "version": "1.0.0",
        "uuid": "bfaeec1a-97dd-4e18-8222-236c87811719",
        "release_sha256": "a".repeat(64),
        "asset_sha256": "b".repeat(64),
        "payload_sha256": "c".repeat(64),
        "center": {"source": "official", "key_id": "d".repeat(64)},
      }},
    });
    assert!(validate("GraphPackageLineage", &binding).is_ok());
    binding["packages"]["vendor/adapter"]
      .as_object_mut()
      .unwrap()
      .remove("asset_sha256");
    assert!(validate("GraphPackageLineage", &binding).is_err());
    binding["schema_version"] = json!("0.1.1");
    assert!(validate("GraphPackageLineage", &binding).is_ok());
  }

  #[test]
  fn rejects_incompatible_api_projection_and_unknown_contract() {
    assert!(
      validate(
        "SystemHealth",
        &json!({"service":"isos","state":"ready","owners":[]})
      )
      .is_ok()
    );
    assert!(
      validate(
        "SystemHealth",
        &json!({"service":"ei","state":"ready","owners":[]})
      )
      .is_err()
    );
    assert!(
      validate(
        "SystemHealth",
        &json!({"service":"isos","state":"ready","owners":"invalid"})
      )
      .is_err()
    );
    assert!(validate("not-a-contract", &Value::Null).is_err());
  }

  #[test]
  fn api_nullable_fields_and_required_fields_remain_distinct() {
    assert!(
      validate(
        "ProcessStatus",
        &json!({"schema_version":"0.1.0","processes":[],"run_id":null})
      )
      .is_ok()
    );
    assert!(
      validate(
        "ProcessStatus",
        &json!({"schema_version":"0.1.0","processes":[],"run_id":42})
      )
      .is_err()
    );
    assert!(validate("ProcessStatus", &json!({"schema_version":"0.1.0"})).is_err());
  }
}
