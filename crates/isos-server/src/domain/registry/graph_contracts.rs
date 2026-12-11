//! Author-facing type references derived from the shared node declaration.

use serde::Serialize;
use serde_json::Value;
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
