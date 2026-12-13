//! Author-facing type references derived from the shared node declaration.

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::release::DataType;
use std::collections::BTreeMap;

pub(crate) fn ports(node: &Value) -> impl Iterator<Item = (&'static str, &Value)> {
  ["inputs", "outputs"]
    .into_iter()
    .flat_map(move |direction| {
      node[direction]
        .as_array()
        .into_iter()
        .flatten()
        .map(move |port| (direction, port))
    })
}

pub(crate) fn type_head(descriptor: &DataType) -> Value {
  json!({
    "type_id": descriptor.id,
    "codec": descriptor.codec,
    "media_type": descriptor.media_type,
    "purpose": descriptor.purpose,
    "max_payload_bytes": descriptor.max_payload_bytes,
  })
}

fn port_profile(node: &Value) -> Value {
  let mut profile = json!({"node_type": node["id"], "inputs": [], "outputs": []});
  if let Some(interface) = node["implementation"]["interface"].as_str() {
    profile["interface"] = json!(interface);
  }
  for (direction, port) in ports(node) {
    let mut projected = json!({"name": port["name"], "type_id": port["data_type"]});
    for field in [
      "port_type",
      "port_types",
      "transport",
      "delivery_mode",
      "data_class",
      "cardinality",
      "required",
      "contract",
      "description",
      "frequency_hz",
      "max_rate_hz",
    ] {
      if let Some(value) = port.get(field).filter(|value| !value.is_null()) {
        projected[field] = value.clone();
      }
    }
    profile[direction]
      .as_array_mut()
      .expect("profile port array")
      .push(projected);
  }
  profile
}

pub(crate) fn port_profile_digests(nodes: &[Value]) -> Result<BTreeMap<String, String>> {
  let mut digests = BTreeMap::new();
  for node in nodes {
    let identity = node["id"]
      .as_str()
      .context("node profile requires an exact node ID")?;
    let mut profile = port_profile(node);
    for direction in ["inputs", "outputs"] {
      for port in profile[direction]
        .as_array_mut()
        .expect("profile port array")
      {
        port
          .as_object_mut()
          .expect("profile port object")
          .remove("description");
      }
    }
    profile.sort_all_objects();
    let sha256 = hex::encode(Sha256::digest(serde_json::to_vec(&profile)?));
    ensure!(
      digests.insert(identity.to_owned(), sha256).is_none(),
      "duplicate node profile {identity}"
    );
  }
  Ok(digests)
}

pub(crate) fn foundation_catalog(nodes: &[Value], types: &[DataType]) -> Value {
  let profiles = nodes.iter().map(port_profile).collect::<Vec<_>>();
  json!({
    "type_heads": types.iter().map(type_head).collect::<Vec<_>>(),
    "node_profiles": profiles,
  })
}

#[derive(Serialize)]
pub(crate) struct PortUse<'a> {
  node_type: &'a str,
  direction: &'static str,
  port: &'a str,
  #[serde(skip_serializing_if = "Option::is_none")]
  package: Option<&'a Value>,
}

pub(crate) fn type_usage(nodes: &[Value]) -> BTreeMap<&str, Vec<PortUse<'_>>> {
  let mut usage: BTreeMap<&str, Vec<PortUse<'_>>> = BTreeMap::new();
  for node in nodes {
    let Some(node_type) = node["id"].as_str() else {
      continue;
    };
    for (direction, port) in ports(node) {
      if let (Some(datatype), Some(name)) = (port["data_type"].as_str(), port["name"].as_str()) {
        usage.entry(datatype).or_default().push(PortUse {
          node_type,
          direction,
          port: name,
          package: node.get("package").filter(|package| !package.is_null()),
        });
      }
    }
  }
  for uses in usage.values_mut() {
    uses.sort_by_key(|entry| {
      (
        entry.node_type,
        entry.package.and_then(|package| package["id"].as_str()),
        entry.package.and_then(|package| package["uuid"].as_str()),
        entry
          .package
          .and_then(|package| package["version"].as_str()),
        entry.direction,
        entry.port,
      )
    });
  }
  usage
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn reviewed_profile_preserves_explicit_types_and_legacy_absence() {
    let mut node = json!({"id":"ei.bridge.test.example@v0.2",
      "inputs":[{"name":"input","data_type":"sample@v1.0"}]});
    assert_eq!(
      port_profile(&node)["inputs"][0],
      json!({"name":"input","type_id":"sample@v1.0"})
    );
    let legacy = port_profile_digests(std::slice::from_ref(&node)).unwrap();
    node["inputs"][0]["port_type"] = json!("action");
    node["inputs"][0]["port_types"] = json!(["action", "service"]);
    assert_eq!(
      port_profile(&node)["inputs"][0],
      json!({"name":"input","type_id":"sample@v1.0","port_type":"action",
        "port_types":["action","service"]})
    );
    assert_ne!(legacy, port_profile_digests(&[node]).unwrap());
  }

  #[test]
  fn indexes_public_ports_in_all_cores_with_exact_package_attribution() {
    let nodes = json!([
      {"id":"isos.ui.test.source@v0.2","outputs":[{"name":"out","data_type":"sample@v1.0"}]},
      {"id":"eos.software.test.sink@v0.2","inputs":[{"name":"in","data_type":"sample@v1.0"}]},
      {"id":"ei.bridge.test.sink@v0.2","package":{"id":"vendor/test","version":"0.2.0"},
       "inputs":[{"name":"in","data_type":"sample@v1.0"}],
       "runtime":{"inputs":[{"name":"local","data_type":"private@v1.0"}]}}
    ]);
    assert_eq!(
      serde_json::to_value(type_usage(nodes.as_array().unwrap())).unwrap(),
      json!({"sample@v1.0":[
        {"node_type":"ei.bridge.test.sink@v0.2","direction":"inputs","port":"in",
         "package":{"id":"vendor/test","version":"0.2.0"}},
        {"node_type":"eos.software.test.sink@v0.2","direction":"inputs","port":"in"},
        {"node_type":"isos.ui.test.source@v0.2","direction":"outputs","port":"out"}
      ]})
    );
  }
}
