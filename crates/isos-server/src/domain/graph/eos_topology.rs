//! Deployment-level EOS placement, separate from owner-local graph layers.

use super::graph_contract::Diagnostic;
use serde_json::Value;

pub(crate) const NOT_IMPLEMENTED: &str = "multi_eos_not_implemented";

pub(crate) fn check_supported(graph: &Value) -> Result<(), Diagnostic> {
  instance(graph).map(|_| ())
}

pub(crate) fn instance(graph: &Value) -> Result<Option<&str>, Diagnostic> {
  let mut instances = graph["eos_instances"].as_object().into_iter().flatten();
  let instance = instances.next().map(|(id, _)| id.as_str());
  if instances.next().is_some() {
    return Err(Diagnostic {
      path: "/eos_instances".into(),
      code: NOT_IMPLEMENTED,
      message: "Multi-EOS deployment topology is not implemented. Select one EOS instance.".into(),
      context: Default::default(),
    });
  }
  Ok(instance)
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn deployment_topology_allows_one_eos_and_rejects_two() {
    assert!(check_supported(&json!({"version":"0.2.1","cores":{"eos":{}}})).is_ok());
    let mut graph = json!({"eos_instances":{"primary":{}}});
    assert!(check_supported(&graph).is_ok());
    graph["eos_instances"]["secondary"] = json!({});
    let diagnostic = check_supported(&graph).unwrap_err();
    assert_eq!(diagnostic.code, NOT_IMPLEMENTED);
    assert_eq!(diagnostic.path, "/eos_instances");
  }
}
