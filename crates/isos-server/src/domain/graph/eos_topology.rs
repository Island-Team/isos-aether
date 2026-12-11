//! Deployment-level EOS placement, separate from owner-local graph layers.

use super::graph_contract::Diagnostic;
use serde_json::Value;

pub(crate) const NOT_IMPLEMENTED: &str = "multi_eos_not_implemented";

pub(crate) fn check_supported(graph: &Value) -> Result<(), Diagnostic> {
  if graph["eos_instances"]
    .as_object()
    .is_some_and(|instances| instances.len() > 1)
  {
    plan_multi_eos()?;
  }
  Ok(())
}

/// Entry point for future deployment-level placement and routing.
fn plan_multi_eos() -> Result<(), Diagnostic> {
  Err(Diagnostic {
    path: "/eos_instances".into(),
    code: NOT_IMPLEMENTED,
    message: "Multi-EOS deployment topology is not implemented. Select one EOS instance.".into(),
    context: Default::default(),
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn deployment_topology_allows_one_eos_and_rejects_two() {
    assert!(check_supported(&json!({"version":"0.2.1","cores":{"eos":{}}})).is_ok());
    let mut graph = json!({"eos_instances":{"primary":{"robot_id":"robot"}}});
    assert!(check_supported(&graph).is_ok());
    graph["eos_instances"]["secondary"] = json!({"robot_id":"robot"});
    let diagnostic = check_supported(&graph).unwrap_err();
    assert_eq!(diagnostic.code, NOT_IMPLEMENTED);
    assert_eq!(diagnostic.path, "/eos_instances");
  }
}
