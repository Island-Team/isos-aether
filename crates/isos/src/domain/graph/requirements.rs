//! Portable graph requirements, derived package pins and product compatibility.

use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Requirements {
  pub isos_min_inclusive: String,
  pub isos_max_exclusive: String,
  pub packages: BTreeMap<String, String>,
}

fn package_summary(graph: &Value) -> Result<BTreeMap<String, String>> {
  // Project directly rather than calling graph_contract::to_internal: that
  // entry point validates the summary itself.
  let projected;
  let graph = if graph.get("nodes").is_some() {
    let mut legacy = graph.clone();
    legacy["version"] = Value::String(super::multi_eos::MULTI_VERSION.into());
    projected = super::multi_eos::to_multi_internal(&legacy)?;
    &projected
  } else {
    graph
  };
  Ok(
    crate::domain::packages::collect_pins(graph)?
      .into_iter()
      .map(|pin| (pin.id, pin.version))
      .collect(),
  )
}

fn range(requirements: &Requirements) -> Result<(Version, Version)> {
  let min =
    Version::parse(&requirements.isos_min_inclusive).context("invalid minimum IsOS version")?;
  let max =
    Version::parse(&requirements.isos_max_exclusive).context("invalid maximum IsOS version")?;
  ensure!(min < max, "IsOS requirements range must be nonempty");
  Ok((min, max))
}

/// Refresh derived packages without requiring installed packages or changing a
/// deliberately authored product compatibility range.
pub fn refresh(graph: &mut Value) -> Result<()> {
  let packages = package_summary(graph)?;
  let mut requirements = if let Some(value) = graph.get("requirements") {
    serde_json::from_value::<Requirements>(value.clone()).context("invalid graph requirements")?
  } else {
    let current = Version::parse(env!("CARGO_PKG_VERSION"))?;
    let mut next = current.clone();
    next.patch = next
      .patch
      .checked_add(1)
      .context("IsOS patch version overflow")?;
    next.pre = semver::Prerelease::EMPTY;
    next.build = semver::BuildMetadata::EMPTY;
    Requirements {
      isos_min_inclusive: current.to_string(),
      isos_max_exclusive: next.to_string(),
      packages: BTreeMap::new(),
    }
  };
  range(&requirements)?;
  requirements.packages = packages;
  graph["requirements"] = serde_json::to_value(requirements)?;
  Ok(())
}

/// Require an exact summary on read; repairing a hand-edited graph is explicit.
pub fn validate(graph: &Value) -> Result<()> {
  let requirements: Requirements = serde_json::from_value(
    graph
      .get("requirements")
      .cloned()
      .context("graph 0.2.1 requires requirements; refresh requirements before use")?,
  )
  .context("invalid graph requirements")?;
  range(&requirements)?;
  ensure!(
    requirements.packages == package_summary(graph)?,
    "graph requirements package summary differs from node pins; refresh requirements before use"
  );
  Ok(())
}

pub fn check_isos(graph: &Value, version: &str) -> Result<()> {
  // Legacy graphs retain their previous compatibility behavior until migrated.
  let Some(value) = graph.get("requirements") else {
    return Ok(());
  };
  validate(graph)?;
  let requirements: Requirements = serde_json::from_value(value.clone())?;
  let (min, max) = range(&requirements)?;
  let current = Version::parse(version).context("invalid running IsOS version")?;
  ensure!(
    current >= min && current < max,
    "IsOS {version} is outside graph requirements [{min}, {max})"
  );
  Ok(())
}

/// Convert a saved graph under the exact-byte optimistic revision fence.
pub fn migrate(bytes: &[u8], expected_revision: &str) -> Result<Value> {
  ensure!(
    super::graph_contract::revision(bytes) == expected_revision,
    "graph revision changed; reload before conversion"
  );
  let raw: Value = serde_json::from_slice(bytes)?;
  let internal = super::graph_contract::internal_if_flat(raw)?;
  let mut saved = super::graph_contract::to_flat(&internal)?;
  refresh(&mut saved)?;
  Ok(saved)
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  fn graph() -> Value {
    json!({"version":"0.2.1","robots":{"r":{"name":"R"}},"eos_instances":{"primary":{"robot_id":"r"}},"nodes":{}})
  }

  #[test]
  fn refresh_is_deterministic_and_preserves_authored_range() {
    let mut graph = graph();
    refresh(&mut graph).unwrap();
    assert_eq!(graph["requirements"]["isos_min_inclusive"], "0.2.3");
    let first = graph.clone();
    refresh(&mut graph).unwrap();
    assert_eq!(first, graph);
    graph["requirements"]["isos_max_exclusive"] = json!("1.0.0");
    refresh(&mut graph).unwrap();
    assert_eq!(graph["requirements"]["isos_max_exclusive"], "1.0.0");
    assert!(check_isos(&graph, "0.2.3").is_ok());
    assert!(check_isos(&graph, "1.0.0").is_err());
  }

  #[test]
  fn summary_must_match_and_removes_unused_pins() {
    let mut graph = graph();
    assert!(validate(&graph).is_err());
    graph["nodes"]["ei/cognition/custom/one"] = json!({"node_type":"ei.cognition.custom.one@v0.2","package":{"id":"vendor/example","version":"1.2.3"}});
    refresh(&mut graph).unwrap();
    validate(&graph).unwrap();
    assert_eq!(graph["requirements"]["packages"]["vendor/example"], "1.2.3");
    graph["nodes"] = json!({});
    assert!(validate(&graph).is_err());
    refresh(&mut graph).unwrap();
    assert_eq!(graph["requirements"]["packages"], json!({}));
  }

  #[test]
  fn conflicting_versions_reject_without_installation() {
    let mut graph = graph();
    for (node, version) in [("a", "1.0.0"), ("b", "2.0.0")] {
      graph["nodes"][format!("ei/cognition/custom/{node}")] = json!({"node_type":"ei.cognition.custom.one@v0.2","package":{"id":"vendor/example","version":version}});
    }
    assert!(
      refresh(&mut graph)
        .unwrap_err()
        .to_string()
        .contains("conflicting versions")
    );
  }
  #[test]
  fn migration_is_revision_fenced_and_preserves_graph_data() {
    let mut legacy = graph();
    legacy["version"] = json!("0.3.1");
    let bytes = serde_json::to_vec(&legacy).unwrap();
    assert!(migrate(&bytes, "stale").is_err());
    let converted = migrate(&bytes, &super::super::graph_contract::revision(&bytes)).unwrap();
    assert_eq!(converted["version"], "0.2.1");
    assert_eq!(converted["nodes"], legacy["nodes"]);
    assert_eq!(converted["eos_instances"], legacy["eos_instances"]);
    validate(&converted).unwrap();
    let internal = super::super::graph_contract::to_internal(&converted).unwrap();
    assert_eq!(internal["version"], "0.3.1");
    assert_eq!(
      super::super::graph_contract::to_flat(&internal).unwrap(),
      converted
    );
  }

  #[test]
  fn pins_in_adapters_executables_and_settings_are_required() {
    let mut graph = graph();
    graph["nodes"]["ei/cognition/custom/a"] = json!({"node_type":"ei.cognition.custom.one@v0.2",
      "adapter":{"type":"custom","package":{"id":"vendor/adapter","version":"1.0.0"}},
      "settings":{"package":"vendor/library","version":"2.0.0","skill_executables":[{"package":{"id":"vendor/skill","version":"3.0.0"}}]}});
    refresh(&mut graph).unwrap();
    assert_eq!(
      graph["requirements"]["packages"],
      json!({"vendor/adapter":"1.0.0","vendor/library":"2.0.0","vendor/skill":"3.0.0"})
    );
    graph["requirements"]["isos_max_exclusive"] = json!("0.1.0");
    assert!(refresh(&mut graph).is_err());
  }
}
