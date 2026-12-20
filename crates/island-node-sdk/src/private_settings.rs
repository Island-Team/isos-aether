//! Versioned private-profile values and declaration metadata.
//!
//! Profiles carry settings only. A node owner must separately qualify the
//! declaration, validate effective values and select its trusted profile directory.
use crate::{Result, SdkError};
use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const PROFILE_SETTING: &str = "private_profile";
pub const MAX_FIELDS: usize = 32;
pub const MAX_STRING_BYTES: usize = 8192;
pub const MAX_PROFILE_BYTES: usize = 32_768;

/// The private-settings write request. Deliberately has no Debug implementation.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
  pub profile: String,
  #[serde(deserialize_with = "unique_values")]
  pub values: BTreeMap<String, Value>,
}

fn unique_values<'de, D: Deserializer<'de>>(
  deserializer: D,
) -> std::result::Result<BTreeMap<String, Value>, D::Error> {
  struct Fields;
  impl<'de> Visitor<'de> for Fields {
    type Value = BTreeMap<String, Value>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("a private settings object with unique fields")
    }

    fn visit_map<M: MapAccess<'de>>(
      self,
      mut access: M,
    ) -> std::result::Result<Self::Value, M::Error> {
      let mut values = BTreeMap::new();
      while let Some((name, value)) = access.next_entry::<String, Value>()? {
        if values.len() >= MAX_FIELDS || values.insert(name, value).is_some() {
          return Err(de::Error::custom("invalid private settings fields"));
        }
      }
      Ok(values)
    }
  }
  deserializer.deserialize_map(Fields)
}

fn valid_name(name: &str, hyphen: bool) -> bool {
  !name.is_empty()
    && name.len() <= 48
    && name.as_bytes()[0].is_ascii_lowercase()
    && name.bytes().all(|byte| {
      byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_' || (hyphen && byte == b'-')
    })
}

pub fn valid_profile_name(name: &str) -> bool {
  valid_name(name, true)
}

pub fn valid_field_name(name: &str) -> bool {
  valid_name(name, false)
}

fn valid_value(value: &Value) -> bool {
  !value.is_array()
    && !value.is_object()
    && value
      .as_str()
      .is_none_or(|value| value.len() <= MAX_STRING_BYTES)
}

/// Encode one complete settings document. No diagnostic includes field values.
pub fn encode_profile(profile: &Profile) -> Result<Vec<u8>> {
  if !valid_profile_name(&profile.profile)
    || profile.values.is_empty()
    || profile.values.len() > MAX_FIELDS
  {
    return Err(SdkError("invalid private settings profile".into()));
  }
  let mut encoded = Vec::new();
  for (field, value) in &profile.values {
    if !valid_field_name(field) || !valid_value(value) {
      return Err(SdkError("invalid private settings field".into()));
    }
    encoded.extend_from_slice(field.as_bytes());
    encoded.push(b'=');
    serde_json::to_writer(&mut encoded, value)
      .map_err(|_| SdkError("could not encode private settings".into()))?;
    encoded.push(b'\n');
    if encoded.len() > MAX_PROFILE_BYTES {
      return Err(SdkError(
        "private settings profile exceeds byte limit".into(),
      ));
    }
  }
  Ok(encoded)
}

/// Decode a bounded private settings document without interpreting shell syntax.
/// An owner validates the returned fields against the selected declaration.
pub fn decode_profile(name: &str, raw: &[u8]) -> Result<Profile> {
  if !valid_profile_name(name) || raw.is_empty() || raw.len() > MAX_PROFILE_BYTES {
    return Err(SdkError("invalid private settings profile".into()));
  }
  let text =
    std::str::from_utf8(raw).map_err(|_| SdkError("invalid private settings document".into()))?;
  let mut values = BTreeMap::new();
  // Literal LF is the file delimiter. JSON string values may contain Unicode
  // line separators and must not be split at those characters.
  for line in text.strip_suffix('\n').unwrap_or(text).split('\n') {
    let (field, encoded) = line
      .split_once('=')
      .filter(|(field, _)| valid_field_name(field))
      .ok_or_else(|| SdkError("invalid private settings field".into()))?;
    let value = serde_json::from_str::<Value>(encoded)
      .map_err(|_| SdkError("invalid private settings field".into()))?;
    if !valid_value(&value)
      || values.len() >= MAX_FIELDS
      || values.insert(field.to_owned(), value).is_some()
    {
      return Err(SdkError("invalid private settings field".into()));
    }
  }
  Ok(Profile {
    profile: name.to_owned(),
    values,
  })
}

/// Validate settings metadata independently of the executing owner.
/// Returns true when the declaration opts in to private profiles.
pub fn validate_declarations(settings: &[Value]) -> Result<bool> {
  let mut private = BTreeSet::new();
  let mut selector = false;
  for field in settings {
    let flag = |key: &str| -> Result<bool> {
      match field.get(key) {
        None => Ok(false),
        Some(value) => value
          .as_bool()
          .ok_or_else(|| SdkError("private settings flags must be boolean".into())),
      }
    };
    let is_private = flag("private")?;
    let is_secret = flag("secret")?;
    let nullable = flag("nullable")?;
    let name = field["name"].as_str().unwrap_or_default();
    if name == PROFILE_SETTING {
      if selector
        || is_private
        || is_secret
        || nullable
        || field["data_type"] != "string"
        || field["required"] != false
        || field.get("default").is_some()
      {
        return Err(SdkError(
          "invalid private profile selector declaration".into(),
        ));
      }
      selector = true;
    }
    if is_secret && !is_private {
      return Err(SdkError("secret settings must be private".into()));
    }
    if nullable && !is_private {
      return Err(SdkError(
        "nullable private settings require a private field".into(),
      ));
    }
    if is_private
      && (!valid_field_name(name)
        || name == PROFILE_SETTING
        || name == "execution"
        || !private.insert(name)
        || !field["required"].is_boolean()
        || !matches!(
          field["data_type"].as_str(),
          Some(
            "string"
              | "integer"
              | "number"
              | "boolean"
              | "positive_integer"
              | "positive_number"
              | "nonnegative_integer"
          )
        )
        || (is_secret && field.get("default").is_some_and(|value| !value.is_null())))
    {
      return Err(SdkError("invalid private setting declaration".into()));
    }
  }
  if private.len() > MAX_FIELDS || selector == private.is_empty() {
    return Err(SdkError(
      "private settings require a profile selector and fields".into(),
    ));
  }
  Ok(selector)
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn private_values_encode_as_sorted_json_scalar_lines() {
    let profile: Profile = serde_json::from_value(json!({
      "profile":"model-demo",
      "values":{"model":"a\nb\u{2028}c","key":"quoted\"","port":9000,"active":true,"unset":null}
    }))
    .unwrap();
    let encoded = String::from_utf8(encode_profile(&profile).unwrap()).unwrap();
    let decoded = decode_profile(&profile.profile, encoded.as_bytes()).unwrap();
    assert_eq!(decoded.profile, profile.profile);
    assert_eq!(decoded.values, profile.values);
  }

  #[test]
  fn private_values_reject_invalid_names_types_and_limits() {
    for invalid in [
      json!({"profile":"../escape","values":{"key":"private-value"}}),
      json!({"profile":"safe","values":{}}),
      json!({"profile":"safe","values":{"UPPERCASE":"private-value"}}),
      json!({"profile":"safe","values":{"key":["private-value"]}}),
      json!({"profile":"safe","values":{"key":{"secret":"private-value"}}}),
      json!({"profile":"safe","values":{"key":"x".repeat(MAX_STRING_BYTES + 1)}}),
      json!({"profile":"safe","values":{
        "alpha":"x".repeat(MAX_STRING_BYTES), "bravo":"x".repeat(MAX_STRING_BYTES),
        "charlie":"x".repeat(MAX_STRING_BYTES), "delta":"x".repeat(MAX_STRING_BYTES)
      }}),
    ] {
      let profile = serde_json::from_value::<Profile>(invalid).unwrap();
      assert!(
        !encode_profile(&profile)
          .unwrap_err()
          .to_string()
          .contains("private-value")
      );
    }
    let many = (0..=MAX_FIELDS)
      .map(|i| (format!("field_{i}"), Value::Null))
      .collect();
    assert!(
      encode_profile(&Profile {
        profile: "safe".into(),
        values: many
      })
      .is_err()
    );
    assert!(
      serde_json::from_str::<Profile>(
        r#"{"profile":"safe","values":{"key":"first","key":"second"}}"#
      )
      .is_err()
    );
    for invalid in [
      b"".as_slice(),
      b"token=private-value\n",
      b"token=\"first\"\ntoken=\"second\"\n",
      b"token=[\"private-value\"]\n",
      b"token=\"private-value\"\n\n",
      b"UPPERCASE=\"private-value\"\n",
      b"\xff",
    ] {
      assert!(
        !decode_profile("safe", invalid)
          .err()
          .unwrap()
          .to_string()
          .contains("private-value")
      );
    }
    assert!(decode_profile("../escape", b"key=\"private-value\"\n").is_err());
  }

  #[test]
  fn catalog_private_fields_require_a_public_optional_profile_selector() {
    let selector = json!({"name":"private_profile","required":false,"data_type":"string"});
    let secret =
      json!({"name":"token","required":true,"data_type":"string","private":true,"secret":true});
    assert!(validate_declarations(&[selector.clone(), secret.clone()]).unwrap());
    assert!(!validate_declarations(&[]).unwrap());
    assert!(validate_declarations(&[secret.clone()]).is_err());
    assert!(validate_declarations(&[selector.clone()]).is_err());
    for invalid in [
      json!({"name":"token","data_type":"string","required":false,"secret":true}),
      json!({"name":"token","data_type":"string","required":false,"private":"true"}),
      json!({"name":"token","data_type":"object","required":false,"private":true}),
      json!({"name":"token","data_type":"string","required":false,"private":true,"secret":true,"default":"value"}),
      json!({"name":"execution","data_type":"string","required":false,"private":true}),
    ] {
      assert!(validate_declarations(&[selector.clone(), invalid]).is_err());
    }
  }
}
