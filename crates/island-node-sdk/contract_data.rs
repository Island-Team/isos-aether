//! Offline expansion and identity validation for canonical node payload contracts.
use std::collections::{BTreeMap, BTreeSet};
use serde_json::Value;

pub const MANIFEST: &str = "foundation/schemas/node/payloads.json";
const MAX_DEPTH: usize = 64;

pub fn relative_path(base: &str, reference: &str) -> Result<String, String> {
  if reference.is_empty() || reference.starts_with('/') || reference.contains([':', '\\', '#']) {
    return Err(format!("invalid local contract reference: {reference}"));
  }
  let mut parts: Vec<&str> = base
    .rsplit_once('/')
    .map_or(Vec::new(), |(parent, _)| parent.split('/').collect());
  for part in reference.split('/') {
    match part {
      "" | "." => return Err(format!("noncanonical contract reference: {reference}")),
      ".." => {
        parts.pop().ok_or("contract reference escapes root")?;
      }
      value => parts.push(value),
    }
  }
  let path = parts.join("/");
  if !path.starts_with("foundation/schemas/") || !path.ends_with(".json") {
    return Err(format!(
      "contract reference outside schema tree: {reference}"
    ));
  }
  Ok(path)
}

pub fn source_paths(manifest: &Value) -> Result<Vec<String>, String> {
  let sources = manifest["sources"]
    .as_array()
    .ok_or("payload catalog sources must be an array")?;
  let mut seen = BTreeSet::new();
  let mut result = Vec::new();
  for source in sources {
    let path = relative_path(MANIFEST, source.as_str().ok_or("invalid source path")?)?;
    if !seen.insert(path.clone()) {
      return Err(format!("duplicate payload schema source: {path}"));
    }
    result.push(path);
  }
  Ok(result)
}

const MAX_EXPANDED_NODES: usize = 100_000;
const MAX_EXPANDED_BYTES: usize = 4 * 1024 * 1024;

#[derive(Default)]
struct Budget {
  nodes: usize,
  bytes: usize,
}
impl Budget {
  fn charge(&mut self, nodes: usize, bytes: usize) -> Result<(), String> {
    self.nodes = self.nodes.saturating_add(nodes);
    self.bytes = self.bytes.saturating_add(bytes);
    if self.nodes > MAX_EXPANDED_NODES || self.bytes > MAX_EXPANDED_BYTES {
      return Err("payload schema expansion budget exceeded".into());
    }
    Ok(())
  }
  fn scalar(&mut self, value: &Value) -> Result<(), String> {
    let baseline = value.as_str().map_or(0, str::len);
    self.charge(0, baseline)?;
    let bytes = serde_json::to_vec(value).map_err(|error| error.to_string())?;
    self.charge(0, bytes.len() - baseline)
  }
  fn key(&mut self, value: &str) -> Result<(), String> {
    self.charge(0, value.len())?;
    let encoded = serde_json::to_vec(value).map_err(|error| error.to_string())?;
    self.charge(0, encoded.len() - value.len() + 1)
  }
}

fn copy_data(value: &Value, budget: &mut Budget, depth: usize) -> Result<Value, String> {
  if depth > MAX_DEPTH {
    return Err("payload schema reference depth exceeded".into());
  }
  budget.charge(1, 0)?;
  match value {
    Value::Object(fields) => {
      budget.charge(0, 2 + fields.len().saturating_sub(1))?;
      let mut result = serde_json::Map::new();
      for (key, item) in fields {
        budget.key(key)?;
        result.insert(key.clone(), copy_data(item, budget, depth + 1)?);
      }
      Ok(Value::Object(result))
    }
    Value::Array(values) => {
      budget.charge(0, 2 + values.len().saturating_sub(1))?;
      values
        .iter()
        .map(|item| copy_data(item, budget, depth + 1))
        .collect()
    }
    _ => {
      budget.scalar(value)?;
      Ok(value.clone())
    }
  }
}

struct Expander<'a> {
  documents: &'a BTreeMap<String, Value>,
  preserve_local: bool,
  stack: Vec<String>,
  budget: &'a mut Budget,
}
impl Expander<'_> {
  fn expand(
    &mut self,
    value: &Value,
    path: &str,
    root: &Value,
    depth: usize,
  ) -> Result<Value, String> {
    if depth > MAX_DEPTH {
      return Err("payload schema reference depth exceeded".into());
    }
    self.budget.charge(1, 0)?;
    if value.is_boolean() {
      self.budget.scalar(value)?;
      return Ok(value.clone());
    }
    let fields = value
      .as_object()
      .ok_or("schema reference target must be an object or boolean")?;
    if fields.contains_key("$dynamicRef") || fields.contains_key("$recursiveRef") {
      return Err("dynamic and recursive schema references are unsupported".into());
    }
    if let Some(reference) = fields.get("$ref") {
      let reference = reference
        .as_str()
        .ok_or("schema reference must be a string")?;
      if self.preserve_local && reference.starts_with('#') {
        let fragment = &reference[1..];
        let target = if fragment.is_empty() {
          root
        } else {
          if !fragment.starts_with('/') {
            return Err("only JSON pointer schema fragments are supported".into());
          }
          root
            .pointer(fragment)
            .ok_or_else(|| format!("unresolved schema reference: {reference}"))?
        };
        if !target.is_object() && !target.is_boolean() {
          return Err("schema reference target must be an object or boolean".into());
        }
      } else {
        if fields.len() != 1 {
          return Err("schema reference siblings are unsupported".into());
        }
        let (file, fragment) = reference.split_once('#').unwrap_or((reference, ""));
        let target_path = if file.is_empty() {
          path.to_owned()
        } else {
          relative_path(path, file)?
        };
        let documents = self.documents;
        let target_root = if file.is_empty() {
          root
        } else {
          documents
            .get(&target_path)
            .ok_or_else(|| format!("undeclared payload schema source: {target_path}"))?
        };
        let target = if fragment.is_empty() {
          target_root
        } else {
          if !fragment.starts_with('/') {
            return Err("only JSON pointer schema fragments are supported".into());
          }
          target_root
            .pointer(fragment)
            .ok_or_else(|| format!("unresolved schema reference: {reference}"))?
        };
        let key = format!("{target_path}#{fragment}");
        if self.stack.contains(&key) {
          return Err(format!("cyclic payload schema reference: {key}"));
        }
        self.stack.push(key);
        let result = self.expand(target, &target_path, target_root, depth + 1);
        self.stack.pop();
        return result;
      }
    }
    let keys: Vec<_> = fields
      .keys()
      .filter(|key| {
        !matches!(key.as_str(), "$id" | "$schema") && (self.preserve_local || *key != "$defs")
      })
      .collect();
    self.budget.charge(0, 2 + keys.len().saturating_sub(1))?;
    let mut result = serde_json::Map::new();
    for key in keys {
      self.budget.key(key)?;
      let item = &fields[key];
      let expanded = match key.as_str() {
        "additionalProperties"
        | "unevaluatedProperties"
        | "propertyNames"
        | "contains"
        | "if"
        | "then"
        | "else"
        | "not"
        | "items"
        | "additionalItems"
        | "unevaluatedItems"
        | "contentSchema" => self.expand(item, path, root, depth + 1)?,
        "properties" | "patternProperties" | "dependentSchemas" | "$defs" | "definitions" => {
          let schemas = item.as_object().ok_or("schema map must be an object")?;
          self.budget.charge(1, 2 + schemas.len().saturating_sub(1))?;
          let mut mapped = serde_json::Map::new();
          for (name, schema) in schemas {
            self.budget.key(name)?;
            mapped.insert(name.clone(), self.expand(schema, path, root, depth + 1)?);
          }
          Value::Object(mapped)
        }
        "allOf" | "anyOf" | "oneOf" | "prefixItems" => {
          let schemas = item
            .as_array()
            .ok_or("schema alternatives must be an array")?;
          self.budget.charge(1, 2 + schemas.len().saturating_sub(1))?;
          Value::Array(
            schemas
              .iter()
              .map(|schema| self.expand(schema, path, root, depth + 1))
              .collect::<Result<_, _>>()?,
          )
        }
        "dependencies" if item.is_object() => {
          let dependencies = item.as_object().expect("checked dependencies object");
          self
            .budget
            .charge(1, 2 + dependencies.len().saturating_sub(1))?;
          let mut mapped = serde_json::Map::new();
          for (name, dependency) in dependencies {
            self.budget.key(name)?;
            mapped.insert(
              name.clone(),
              if dependency.is_array() {
                copy_data(dependency, self.budget, depth + 1)?
              } else {
                self.expand(dependency, path, root, depth + 1)?
              },
            );
          }
          Value::Object(mapped)
        }
        _ => copy_data(item, self.budget, depth + 1)?,
      };
      result.insert(key.clone(), expanded);
    }
    Ok(Value::Object(result))
  }
}

pub fn resolve(manifest: &Value, documents: &BTreeMap<String, Value>) -> Result<Value, String> {
  if manifest["format_version"] != 1 || manifest["$id"] != "egia.contracts.node.payload_catalog.v1"
  {
    return Err("unsupported node payload catalog identity or version".into());
  }
  let sources = source_paths(manifest)?;
  let mut schema_ids = BTreeSet::new();
  for source in &sources {
    let document = documents
      .get(source)
      .ok_or_else(|| format!("missing payload schema source: {source}"))?;
    let identifier = document["$id"]
      .as_str()
      .filter(|value| !value.is_empty())
      .ok_or_else(|| format!("payload schema has no identity: {source}"))?;
    if !schema_ids.insert(identifier) {
      return Err(format!("duplicate payload schema identity: {identifier}"));
    }
  }
  if documents.len() != sources.len() {
    return Err("unexpected payload schema documents".into());
  }
  let mut seen = BTreeSet::new();
  let mut resolved = Vec::new();
  let mut budget = Budget::default();
  for entry in manifest["payloads"]
    .as_array()
    .ok_or("payload definitions must be an array")?
  {
    let group = entry["group"].as_str().ok_or("payload group missing")?;
    let owner = entry["owner"].as_str().ok_or("payload owner missing")?;
    let descriptor = &entry["descriptor"];
    let id = descriptor["id"]
      .as_str()
      .ok_or("payload identity missing")?;
    let (name, version) = id
      .split_once("@v")
      .ok_or("payload identity must be versioned")?;
    if name.is_empty()
      || !name.bytes().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'.')
      })
      || !matches!(version, "0.1" | "0.2")
      || !matches!(owner, "isos" | "ei" | "eos")
      || !matches!(
        group,
        "registry" | "pool" | "inference" | "ei" | "isolated" | "model" | "stage"
      )
    {
      return Err(format!("invalid payload namespace or version: {id}"));
    }
    if (group == "stage") != id.starts_with("ei.stage.")
      || (group == "inference") != id.starts_with("inference_")
      || (matches!(group, "ei" | "isolated" | "model" | "stage") && owner != "ei")
      || (matches!(group, "pool" | "inference") && owner != "eos")
    {
      return Err(format!("payload namespace ownership mismatch: {id}"));
    }
    if !seen.insert(id) {
      return Err(format!("duplicate or conflicting payload definition: {id}"));
    }
    if group != "stage"
      && (descriptor["version"] != version
        || descriptor["codec"] != "json_v1"
        || descriptor["media_type"] != "application/json"
        || descriptor["max_payload_bytes"]
          .as_u64()
          .is_none_or(|value| value == 0))
    {
      return Err(format!("invalid payload descriptor: {id}"));
    }
    let preserve = entry["preserve_local_refs"]
      .as_bool()
      .ok_or("reference mode missing")?;
    let schema_ref = descriptor["schema"]["$ref"]
      .as_str()
      .ok_or("payload schema reference missing")?;
    let schema_path = relative_path(MANIFEST, schema_ref)?;
    let schema_id = format!("egia.contracts.node.{}", id.replace("@v", ".v"));
    if documents
      .get(&schema_path)
      .and_then(|document| document["$id"].as_str())
      != Some(schema_id.as_str())
    {
      return Err(format!("payload schema identity mismatch: {id}"));
    }
    let mut entry = entry.clone();
    entry["descriptor"]["schema"] = Expander {
      documents,
      preserve_local: preserve,
      stack: Vec::new(),
      budget: &mut budget,
    }
    .expand(&descriptor["schema"], MANIFEST, manifest, 0)?;
    resolved.push(entry);
  }
  Ok(Value::Array(resolved))
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  fn fixture() -> (Value, BTreeMap<String, Value>) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract");
    let manifest: Value =
      serde_json::from_slice(&std::fs::read(root.join(MANIFEST)).unwrap()).unwrap();
    let documents = source_paths(&manifest)
      .unwrap()
      .into_iter()
      .map(|path| {
        let value = serde_json::from_slice(&std::fs::read(root.join(&path)).unwrap()).unwrap();
        (path, value)
      })
      .collect();
    (manifest, documents)
  }

  #[test]
  fn rejects_duplicate_and_conflicting_payload_identities() {
    for conflicting in [false, true] {
      let (mut manifest, documents) = fixture();
      let mut duplicate = manifest["payloads"][0].clone();
      if conflicting {
        duplicate["descriptor"]["purpose"] = json!("Conflicting meaning");
      }
      manifest["payloads"].as_array_mut().unwrap().push(duplicate);
      assert!(resolve(&manifest, &documents)
        .unwrap_err()
        .contains("duplicate or conflicting"));
    }
  }

  #[test]
  fn rejects_schema_identity_collisions_and_wrong_payload_binding() {
    let (manifest, mut documents) = fixture();
    let paths = source_paths(&manifest).unwrap();
    documents.get_mut(&paths[1]).unwrap()["$id"] = documents[&paths[0]]["$id"].clone();
    assert!(resolve(&manifest, &documents)
      .unwrap_err()
      .contains("duplicate payload schema identity"));
    let (mut manifest, documents) = fixture();
    manifest["payloads"][0]["descriptor"]["schema"] =
      manifest["payloads"][1]["descriptor"]["schema"].clone();
    assert!(resolve(&manifest, &documents)
      .unwrap_err()
      .contains("schema identity mismatch"));
  }

  #[test]
  fn rejects_namespace_takeover_and_nonlocal_undeclared_or_cyclic_refs() {
    let (mut manifest, documents) = fixture();
    let inference = manifest["payloads"]
      .as_array_mut()
      .unwrap()
      .iter_mut()
      .find(|entry| entry["group"] == "inference")
      .unwrap();
    inference["owner"] = json!("ei");
    assert!(resolve(&manifest, &documents)
      .unwrap_err()
      .contains("namespace ownership"));
    for reference in [
      "https://example.invalid/schema.json",
      "../../../../outside.json",
      "../models/not-declared.json",
      "arm_monitor_state.v0.2.schema.json",
    ] {
      let (manifest, mut documents) = fixture();
      documents
        .get_mut("foundation/schemas/node/arm_monitor_state.v0.2.schema.json")
        .unwrap()["properties"]["loop"] = json!({"$ref":reference});
      assert!(
        resolve(&manifest, &documents).is_err(),
        "accepted {reference}"
      );
    }
  }

  #[test]
  fn rejects_excessive_schema_depth_and_missing_preserved_local_ref() {
    let (manifest, mut documents) = fixture();
    let mut nested = json!({"type":"number"});
    for _ in 0..70 {
      nested = json!({"items":nested});
    }
    documents
      .get_mut("foundation/schemas/node/arm_monitor_state.v0.2.schema.json")
      .unwrap()["properties"]["deep"] = nested;
    assert!(resolve(&manifest, &documents)
      .unwrap_err()
      .contains("depth exceeded"));
    let (manifest, mut documents) = fixture();
    documents
      .get_mut("foundation/schemas/node/model_request.v0.2.schema.json")
      .unwrap()["properties"]["missing"] = json!({"$ref":"#/$defs/Missing"});
    assert!(resolve(&manifest, &documents)
      .unwrap_err()
      .contains("unresolved schema reference"));
  }

  #[test]
  fn unsupported_dynamic_refs_are_rejected_but_literal_data_remains_opaque() {
    for keyword in ["$dynamicRef", "$recursiveRef"] {
      let (manifest, mut documents) = fixture();
      documents
        .get_mut("foundation/schemas/node/arm_monitor_state.v0.2.schema.json")
        .unwrap()["properties"]["escape"] = json!({keyword:"https://example.invalid/remote"});
      assert!(resolve(&manifest, &documents)
        .unwrap_err()
        .contains("references are unsupported"));
    }
    let (manifest, mut documents) = fixture();
    let literal = json!({"$id":"payload-value","$schema":"literal-schema","$defs":{"x":1},"$ref":"https://example.invalid/literal","$dynamicRef":"literal"});
    let literal_schema =
      json!({"const":literal,"default":literal,"examples":[literal],"enum":[literal]});
    documents
      .get_mut("foundation/schemas/node/arm_monitor_state.v0.2.schema.json")
      .unwrap()["properties"]["literal"] = literal_schema.clone();
    let result = resolve(&manifest, &documents).unwrap();
    let arm = result
      .as_array()
      .unwrap()
      .iter()
      .find(|entry| entry["descriptor"]["id"] == "arm_monitor_state@v0.2")
      .unwrap();
    assert_eq!(
      arm["descriptor"]["schema"]["properties"]["literal"],
      literal_schema
    );
  }

  #[test]
  fn schema_refs_must_target_object_or_boolean_schemas() {
    for target in [json!("not-a-schema"), json!([true, false])] {
      let (manifest, mut documents) = fixture();
      let document = documents
        .get_mut("foundation/schemas/node/arm_monitor_state.v0.2.schema.json")
        .unwrap();
      document["literal_target"] = target;
      document["properties"]["escape"] = json!({"$ref":"#/literal_target"});
      assert!(resolve(&manifest, &documents)
        .unwrap_err()
        .contains("object or boolean"));
    }
  }

  #[test]
  fn exponential_reference_dags_hit_node_or_byte_budget_before_allocation() {
    for (levels, description_size) in [(18, 0), (7, 80_000)] {
      let (manifest, mut documents) = fixture();
      let document = documents
        .get_mut("foundation/schemas/node/arm_monitor_state.v0.2.schema.json")
        .unwrap();
      let mut definitions = serde_json::Map::new();
      definitions.insert(
        "n0".into(),
        json!({"type":"string","description":"x".repeat(description_size)}),
      );
      for index in 1..=levels {
        let reference = json!({"$ref":format!("#/$defs/n{}",index-1)});
        definitions.insert(format!("n{index}"), json!({"anyOf":[reference,reference]}));
      }
      document["$defs"] = Value::Object(definitions);
      document["properties"]["escape"] = json!({"$ref":format!("#/$defs/n{levels}")});
      assert!(resolve(&manifest, &documents)
        .unwrap_err()
        .contains("expansion budget exceeded"));
    }
  }
}
