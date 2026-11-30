//! Bounded declaration extensions; optional presentation never weakens validation.
use std::collections::BTreeSet;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use crate::{NodeType, ProfileError, SettingType};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NodeExtension {
  pub id: String,
  pub version: String,
  pub kind: String,
  pub required: bool,
  pub config: Value,
}

fn invalid() -> ProfileError {
  ProfileError("invalid or unsupported node extension".into())
}

pub(crate) fn validate(definition: &NodeType) -> Result<(), ProfileError> {
  if definition.extensions.len() > 32 {
    return Err(invalid());
  }
  let mut ids = BTreeSet::new();
  for extension in &definition.extensions {
    if !ids.insert(&extension.id)
      || extension.id.len() > 128
      || extension.id.split('.').count() < 2
      || !extension.id.split('.').all(|part| {
        part.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
          && part
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
      })
      || extension.version.trim().is_empty()
      || extension.version.chars().count() > 32
      || !matches!(extension.kind.as_str(), "presentation" | "validation")
      || !extension.config.is_object()
      || serde_json::to_vec(&extension.config).map_or(true, |bytes| bytes.len() > 65536)
    {
      return Err(invalid());
    }
    let presentation = extension.id == "isos.node.presentation";
    let constraints = extension.id == "isos.node.string_constraints";
    if !presentation && !constraints {
      if extension.kind != "presentation" || extension.required {
        return Err(invalid());
      }
      continue;
    }
    if extension.version != "1"
      || extension.kind
        != if presentation {
          "presentation"
        } else {
          "validation"
        }
      || extension.required != constraints
    {
      return Err(invalid());
    }
    let config = extension.config.as_object().ok_or_else(invalid)?;
    let settings = config
      .get("settings")
      .and_then(Value::as_object)
      .ok_or_else(invalid)?;
    if config.len() != 1 || settings.is_empty() || settings.len() > 64 {
      return Err(invalid());
    }
    for (name, rule) in settings {
      let setting = definition
        .settings
        .iter()
        .find(|s| &s.name == name)
        .ok_or_else(invalid)?;
      let rule = rule.as_object().ok_or_else(invalid)?;
      if setting.data_type != SettingType::String {
        return Err(invalid());
      }
      if presentation {
        let widget = rule
          .get("widget")
          .and_then(Value::as_str)
          .ok_or_else(invalid)?;
        if setting.selector.is_some()
          || !setting.choices.is_empty()
          || !matches!(widget, "text" | "multiline")
          || rule
            .keys()
            .any(|key| !matches!(key.as_str(), "widget" | "placeholder" | "rows"))
          || rule
            .get("placeholder")
            .is_some_and(|v| v.as_str().is_none_or(|s| s.chars().count() > 256))
          || rule.get("rows").is_some_and(|v| {
            widget != "multiline" || v.as_u64().is_none_or(|n| !(2..=20).contains(&n))
          })
        {
          return Err(invalid());
        }
      } else {
        if rule.is_empty()
          || rule
            .keys()
            .any(|key| !matches!(key.as_str(), "min_length" | "max_length"))
          || rule
            .values()
            .any(|v| v.as_u64().is_none_or(|n| n > 1048576))
          || rule.get("min_length").and_then(Value::as_u64).unwrap_or(0)
            > rule
              .get("max_length")
              .and_then(Value::as_u64)
              .unwrap_or(1048576)
        {
          return Err(invalid());
        }
        if let Some(value) = &setting.default {
          validate_value(definition, name, value)?;
        }
      }
    }
  }
  Ok(())
}

pub(crate) fn validate_value(
  definition: &NodeType,
  name: &str,
  value: &toml::Value,
) -> Result<(), ProfileError> {
  for extension in &definition.extensions {
    if extension.id != "isos.node.string_constraints" {
      continue;
    }
    if let Some(rule) = extension.config.get("settings").and_then(|v| v.get(name)) {
      let length = value.as_str().ok_or_else(invalid)?.chars().count() as u64;
      if length < rule.get("min_length").and_then(Value::as_u64).unwrap_or(0)
        || length
          > rule
            .get("max_length")
            .and_then(Value::as_u64)
            .unwrap_or(u64::MAX)
      {
        return Err(ProfileError(format!(
          "setting {name} violates string constraints"
        )));
      }
    }
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::NodeTypeRegistry;
  use serde_json::json;

  fn declaration() -> NodeType {
    let mut node = serde_json::to_value(
      NodeTypeRegistry::builtin()
        .get("eos.skill.demo.joint_position@v0.2")
        .unwrap(),
    )
    .unwrap();
    node["settings"] = json!([{"name":"text","data_type":"string","required":false,"description":"Input text","default":"你好"}]);
    node["extensions"] = json!([{"id":"isos.node.string_constraints","version":"1","kind":"validation","required":true,"config":{"settings":{"text":{"min_length":2,"max_length":2}}}}]);
    serde_json::from_value(node).unwrap()
  }

  #[test]
  fn defaults_and_instance_lengths_use_unicode_characters() {
    let mut node = declaration();
    assert!(validate(&node).is_ok());
    assert!(validate_value(&node, "text", &toml::Value::String("🙂好".into())).is_ok());
    assert!(validate_value(&node, "text", &toml::Value::String("好".into())).is_err());
    node.settings[0].default = Some(toml::Value::String("long".into()));
    assert!(validate(&node).is_err());
  }

  #[test]
  fn unknown_metadata_round_trips_but_cannot_downgrade_validation() {
    let mut node = declaration();
    node.extensions[0] = serde_json::from_value(json!({"id":"vendor.future","version":"20","kind":"presentation","required":false,"config":{"opaque":[1,2]}})).unwrap();
    assert!(validate(&node).is_ok());
    let round_trip: NodeType =
      serde_json::from_value(serde_json::to_value(&node).unwrap()).unwrap();
    assert_eq!(round_trip.extensions[0].config, node.extensions[0].config);
    node.extensions[0].required = true;
    assert!(validate(&node).is_err());
    node.extensions.clear();
    assert!(validate(&node).is_ok());
    node = declaration();
    node.extensions[0].kind = "presentation".into();
    node.extensions[0].required = false;
    assert!(validate(&node).is_err());
  }

  #[test]
  fn presentation_rejects_selector_conflicts_and_unknown_fields() {
    let mut node = declaration();
    node.extensions[0] = serde_json::from_value(json!({"id":"isos.node.presentation","version":"1","kind":"presentation","required":false,"config":{"settings":{"text":{"widget":"multiline","rows":4}}}})).unwrap();
    assert!(validate(&node).is_ok());
    node.settings[0].choices.push("你好".into());
    assert!(validate(&node).is_err());
    node.settings[0].choices.clear();
    node.extensions[0].config["settings"]["text"]["extra"] = json!(true);
    assert!(validate(&node).is_err());
  }
}

#[cfg(test)]
mod shared_vectors {
  use super::*;
  #[test]
  fn all_readers_follow_the_same_extension_vectors() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
      "../../../../tests/fixtures/node_extensions/cases.json"
    ))
    .unwrap();
    for case in cases {
      let mut definition = serde_json::to_value(
        crate::NodeTypeRegistry::builtin()
          .get("eos.skill.demo.joint_position@v0.2")
          .unwrap(),
      )
      .unwrap();
      definition["settings"] = case["definition"]["settings"].clone();
      definition["extensions"] = case["definition"]["extensions"].clone();
      let result = serde_json::from_value::<NodeType>(definition)
        .map_err(|_| invalid())
        .and_then(|node| {
          validate(&node)?;
          for (name, value) in case["values"].as_object().unwrap() {
            let value = toml::Value::try_from(value.clone()).map_err(|_| invalid())?;
            validate_value(&node, name, &value)?;
          }
          Ok(())
        });
      assert_eq!(
        result.is_ok(),
        case["valid"].as_bool().unwrap(),
        "{}: {:?}",
        case["name"],
        result
      );
    }
  }
}
