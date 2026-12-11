//! Pool nodes own declarations; Core owns run-scoped storage, grants and scheduling.
use serde_json::Value;
use std::sync::LazyLock;

pub const POINT_CLOUD_TYPE: &str = "point_cloud@v0.2";
pub fn data_types() -> Vec<Value> {
  crate::contracts::data_types("pool")
}

static EXPORTS: LazyLock<Vec<Value>> = LazyLock::new(|| {
  crate::declarations::node_types()
    .into_iter()
    .filter(|node| {
      node["layer"] == "pool"
        && node["implementation"]["kind"] == "built_in"
        && node["capabilities"]
          .as_array()
          .is_some_and(|capabilities| capabilities.iter().any(|capability| capability == "export"))
    })
    .collect()
});

/// The declaration is also the source of the built-in export's exact resource type.
pub fn export_type(node_type: &str) -> Option<&'static str> {
  EXPORTS
    .iter()
    .find(|node| node["id"].as_str() == Some(node_type))?["outputs"]
    .as_array()?
    .iter()
    .find(|port| port["name"] == "data")?["data_type"]
    .as_str()
}

pub fn node_types() -> Vec<Value> {
  EXPORTS.clone()
}

include!(concat!(env!("OUT_DIR"), "/pool_modules.rs"));

/// Forward an owner-admitted pool read; retention, freshness and lease proof
/// are completed by the resource host before this node transforms its output.
pub fn export_outputs(envelope: &Value) -> Vec<Value> {
  if let Some(samples) = envelope["pool_samples"].as_array() {
    samples.iter().map(|sample| serde_json::json!({"port":"data","payload":sample["payload"]})).collect()
  } else {
    vec![serde_json::json!({"port":"data","payload":envelope["payload"]})]
  }
}
