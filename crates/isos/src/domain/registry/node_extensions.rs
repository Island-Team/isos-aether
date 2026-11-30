//! Versioned declaration extensions; presentation never grants runtime authority.

use anyhow::{Result, bail, ensure};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

pub const FEATURE: &str = "node-extensions-v1";
const PRESENTATION: &str = "isos.node.presentation";
const CONSTRAINTS: &str = "isos.node.string_constraints";

fn object<'a>(value: &'a Value, allowed: &[&str]) -> Result<&'a Map<String, Value>> {
  let fields = value
    .as_object()
    .ok_or_else(|| anyhow::anyhow!("extension value must be an object"))?;
  ensure!(
    fields.keys().all(|key| allowed.contains(&key.as_str())),
    "unknown extension field"
  );
  Ok(fields)
}

fn identifier(id: &str) -> bool {
  id.len() <= 128
    && id.contains('.')
    && id.split('.').all(|part| {
      part.starts_with(|c: char| c.is_ascii_lowercase())
        && part
          .bytes()
          .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
    })
}

fn settings<'a>(
  node: &'a Value,
  extension: &'a Value,
) -> Result<Vec<(&'a str, &'a Value, &'a Value)>> {
  object(&extension["config"], &["settings"])?;
  let fields = extension["config"]["settings"]
    .as_object()
    .ok_or_else(|| anyhow::anyhow!("extension config.settings must be an object"))?;
  ensure!(
    (1..=64).contains(&fields.len()),
    "extension settings count must be 1..64"
  );
  let declarations = node["settings"]
    .as_array()
    .ok_or_else(|| anyhow::anyhow!("registered settings missing"))?;
  fields
    .iter()
    .map(|(name, value)| {
      let declaration = declarations
        .iter()
        .find(|setting| setting["name"] == *name)
        .ok_or_else(|| anyhow::anyhow!("extension refers to unknown setting {name}"))?;
      ensure!(
        declaration["data_type"] == "string",
        "extension setting {name} must be string"
      );
      Ok((name.as_str(), value, declaration))
    })
    .collect()
}

fn bounds(value: &Value) -> Result<(Option<u64>, Option<u64>)> {
  let fields = object(value, &["min_length", "max_length"])?;
  ensure!(!fields.is_empty(), "string constraints need a length bound");
  for bound in fields.values() {
    ensure!(
      bound.as_u64().is_some_and(|n| n <= 1_048_576),
      "string length bound must be integer 0..1048576"
    );
  }
  let minimum = value["min_length"].as_u64();
  let maximum = value["max_length"].as_u64();
  ensure!(
    minimum.zip(maximum).is_none_or(|(min, max)| min <= max),
    "string length bounds are reversed"
  );
  Ok((minimum, maximum))
}

fn check_string(name: &str, value: &Value, rules: &Value) -> Result<()> {
  let text = value
    .as_str()
    .ok_or_else(|| anyhow::anyhow!("extension setting {name} must be string"))?;
  let length = text.chars().count() as u64;
  let (minimum, maximum) = bounds(rules)?;
  ensure!(
    minimum.is_none_or(|min| length >= min) && maximum.is_none_or(|max| length <= max),
    "setting {name} violates string length constraints"
  );
  Ok(())
}

pub fn validate_type(node: &Value) -> Result<()> {
  let Some(extensions) = node.get("extensions") else {
    return Ok(());
  };
  let extensions = extensions
    .as_array()
    .ok_or_else(|| anyhow::anyhow!("extensions must be an array"))?;
  ensure!(
    extensions.len() <= 32,
    "at most 32 extensions are supported"
  );
  let mut ids = BTreeSet::new();
  for extension in extensions {
    let fields = object(extension, &["id", "version", "kind", "required", "config"])?;
    ensure!(
      fields.len() == 5,
      "extension descriptor requires id, version, kind, required, config"
    );
    let id = extension["id"].as_str().unwrap_or("");
    ensure!(
      identifier(id) && ids.insert(id),
      "invalid or duplicate extension identity"
    );
    ensure!(
      extension["version"]
        .as_str()
        .is_some_and(|version| !version.trim().is_empty() && version.chars().count() <= 32),
      "invalid extension version"
    );
    ensure!(
      matches!(
        extension["kind"].as_str(),
        Some("presentation" | "validation")
      ) && extension["required"].is_boolean(),
      "invalid extension kind or required flag"
    );
    ensure!(
      extension["config"].is_object() && serde_json::to_vec(&extension["config"])?.len() <= 65_536,
      "extension config must be an object of at most 64 KiB"
    );
    match id {
      PRESENTATION => {
        ensure!(
          extension["version"] == "1"
            && extension["kind"] == "presentation"
            && extension["required"] == false,
          "unsupported presentation extension identity"
        );
        for (name, editor, declaration) in settings(node, extension)? {
          object(editor, &["widget", "placeholder", "rows"])?;
          ensure!(
            declaration.get("selector").is_none()
              && declaration
                .get("choices")
                .is_none_or(|choices| choices.as_array().is_some_and(Vec::is_empty)),
            "presentation cannot override selector or choices for {name}"
          );
          ensure!(
            matches!(editor["widget"].as_str(), Some("text" | "multiline")),
            "unsupported setting widget"
          );
          if let Some(placeholder) = editor.get("placeholder") {
            ensure!(
              placeholder
                .as_str()
                .is_some_and(|text| text.chars().count() <= 256),
              "placeholder must be a string of at most 256 characters"
            );
          }
          if let Some(rows) = editor.get("rows") {
            ensure!(
              editor["widget"] == "multiline"
                && rows.as_u64().is_some_and(|rows| (2..=20).contains(&rows)),
              "rows requires multiline widget and integer 2..20"
            );
          }
        }
      }
      CONSTRAINTS => {
        ensure!(
          extension["version"] == "1"
            && extension["kind"] == "validation"
            && extension["required"] == true,
          "unsupported string constraints identity"
        );
        for (name, rules, declaration) in settings(node, extension)? {
          bounds(rules)?;
          if let Some(default) = declaration.get("default") {
            check_string(name, default, rules)?;
          }
        }
      }
      _ if extension["kind"] == "presentation" && extension["required"] == false => (),
      _ => bail!("unsupported required or validation extension {id}"),
    }
  }
  Ok(())
}

/// Revalidate descriptors and effective values even when called without registry admission.
pub fn validate_values(node: &Value, values: &Map<String, Value>) -> Result<()> {
  validate_type(node)?;
  for extension in node["extensions"].as_array().into_iter().flatten() {
    if extension["id"] == CONSTRAINTS {
      for (name, rules, declaration) in settings(node, extension)? {
        if let Some(value) = values.get(name).or_else(|| declaration.get("default")) {
          check_string(name, value, rules)?;
        }
      }
    }
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn extension_conformance_vectors_preserve_legacy_and_reject_unsupported_semantics() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
      "../../../../../tests/fixtures/node_extensions/cases.json"
    ))
    .unwrap();
    for case in cases {
      assert_eq!(
        validate_values(&case["definition"], case["values"].as_object().unwrap()).is_ok(),
        case["valid"].as_bool().unwrap(),
        "{}",
        case["name"]
      );
    }
  }

  #[test]
  fn presentation_cannot_bypass_selector_and_configs_are_bounded() {
    let mut node = json!({"settings":[{"name":"scene","data_type":"string","selector":{"provider":"package","resource":"scene"}}],
      "extensions":[{"id":"isos.node.presentation","version":"1","kind":"presentation","required":false,"config":{"settings":{"scene":{"widget":"text"}}}}]});
    assert!(validate_type(&node).is_err());
    node["extensions"] = json!([{"id":"vendor.presentation","version":"1","kind":"presentation","required":false,"config":{"text":"a".repeat(65536)}}]);
    assert!(validate_type(&node).is_err());
  }
}
