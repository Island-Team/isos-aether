//! Portable graph requirements, derived package pins and product compatibility.

mod lineage;
pub(crate) use lineage::LineageCenter;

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
  #[serde(default, skip_serializing_if = "Option::is_none")]
  package_lineage: Option<lineage::LineageRequirements>,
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
      package_lineage: None,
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
  if let Some(lineage) = &requirements.package_lineage {
    lineage.validate(&requirements.packages)?;
  }
  Ok(())
}

/// Bind the complete verified closure without changing any authored node pins.
pub(crate) fn bind_lineage(
  paths: &crate::app::config::Paths,
  graph: &mut Value,
  center: Option<&str>,
) -> Result<()> {
  let previous = graph
    .pointer("/requirements/package_lineage")
    .map(|value| serde_json::from_value::<lineage::LineageRequirements>(value.clone()))
    .transpose()?;
  let mut proposal = graph.clone();
  proposal["requirements"]
    .as_object_mut()
    .context("graph requirements are missing")?
    .remove("package_lineage");
  validate(&proposal)?;
  let internal = super::graph_contract::to_internal(&proposal)?;
  let selected = match center {
    Some(source) => {
      crate::domain::packages::verify_graph_from_uuid_store(paths, &internal, source)?
    }
    None
      if previous
        .as_ref()
        .is_some_and(lineage::LineageRequirements::uuid_store) =>
    {
      crate::domain::packages::verify_graph_packages(paths, graph)?
    }
    None => crate::domain::packages::verify_graph_packages(paths, &internal)?,
  };
  let lineage = lineage::LineageRequirements::collect(&selected)?;
  if center.is_some() && previous.is_some() {
    let before = crate::domain::packages::resolve_verified_graph_packages(paths, graph)?;
    lineage::check_store_migration(&before, &selected)?;
  }
  graph["requirements"]["package_lineage"] = serde_json::to_value(lineage)?;
  validate(graph)
}

/// Prepare a replacement without treating an edited draft as the trust baseline.
pub(crate) fn upgrade_lineage(
  paths: &crate::app::config::Paths,
  saved: &Value,
  mut draft: Value,
  center: &str,
) -> Result<Value> {
  validate(saved)?;
  let previous = saved
    .pointer("/requirements/package_lineage")
    .context("bind the saved graph to UUID storage before upgrading it")?;
  let previous = serde_json::from_value::<lineage::LineageRequirements>(previous.clone())?;
  ensure!(
    previous.uuid_store(),
    "bind the saved graph to UUID storage before upgrading it"
  );
  ensure!(
    super::graph_contract::is_saved(&draft),
    "expected a flat saved graph draft"
  );
  if let Some(requirements) = draft.get_mut("requirements") {
    requirements
      .as_object_mut()
      .context("invalid draft graph requirements")?
      .remove("package_lineage");
  }
  refresh(&mut draft)?;
  bind_lineage(paths, &mut draft, Some(center))?;
  let candidate = serde_json::from_value(draft["requirements"]["package_lineage"].clone())?;
  previous.check_upgrade(paths, &candidate)?;
  Ok(draft)
}

/// Check the closure against authored bindings before it reaches an owner.
pub(crate) fn check_package_lineage<
  P: std::borrow::Borrow<crate::domain::packages::VerifiedPackage>,
>(
  graph: &Value,
  packages: &[(crate::domain::packages::PackagePin, P)],
) -> Result<()> {
  if let Some(value) = graph.pointer("/requirements/package_lineage")
    && !value.is_null()
  {
    let binding = serde_json::from_value::<lineage::LineageRequirements>(value.clone())?;
    binding.check(packages)?;
  }
  Ok(())
}

pub(crate) fn center_for_lineage_sync(
  paths: &crate::app::config::Paths,
  graph: &Value,
) -> Result<Option<LineageCenter>> {
  let Some(value) = graph
    .pointer("/requirements/package_lineage")
    .filter(|value| !value.is_null())
  else {
    return Ok(None);
  };
  serde_json::from_value::<lineage::LineageRequirements>(value.clone())?.center_for_sync(paths)
}

pub(crate) fn check_package_lineage_plan(
  paths: &crate::app::config::Paths,
  graph: &Value,
  plan: &crate::domain::packages::plan::InstallPlan,
) -> Result<()> {
  if let Some(value) = graph.pointer("/requirements/package_lineage")
    && !value.is_null()
  {
    serde_json::from_value::<lineage::LineageRequirements>(value.clone())?
      .check_plan(paths, plan)?;
  }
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

pub(crate) struct UuidStoreBinding {
  pub version: String,
  pub uuid: String,
  pub payload_sha256: String,
}

/// Return the exact UUID slot and extracted payload expected by each graph pin.
pub(crate) fn uuid_store_bindings(
  graph: &Value,
) -> Result<Option<BTreeMap<String, UuidStoreBinding>>> {
  let Some(value) = graph
    .pointer("/requirements/package_lineage")
    .filter(|value| !value.is_null())
  else {
    return Ok(None);
  };
  let lineage: lineage::LineageRequirements = serde_json::from_value(value.clone())?;
  lineage
    .uuid_store()
    .then(|| lineage.uuid_bindings())
    .transpose()
}

/// Verify an individual saved-graph reference without acquiring dependencies.
pub(crate) fn verify_graph_pin(
  paths: &crate::app::config::Paths,
  graph: &Value,
  id: &str,
  version: &str,
) -> Result<crate::domain::packages::VerifiedPackage> {
  if let Some(value) = graph
    .pointer("/requirements/package_lineage")
    .filter(|value| !value.is_null())
  {
    let lineage: lineage::LineageRequirements = serde_json::from_value(value.clone())?;
    if lineage.uuid_store() {
      return lineage.verify_pin(paths, id, version);
    }
  }
  crate::domain::packages::verify(paths, id, version)
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  fn graph() -> Value {
    json!({"version":"0.2.1","robots":{"r":{"name":"R"}},"eos_instances":{"primary":{"robot_id":"r"}},"nodes":{}})
  }

  #[test]
  fn uuid_store_lineage_requires_exact_signed_artifact_and_payload() {
    let original = json!({
      "schema_version": "0.1.2",
      "packages": {"vendor/adapter": {
        "version": "1.0.0",
        "uuid": "bfaeec1a-97dd-4e18-8222-236c87811719",
        "release_sha256": "a".repeat(64),
        "asset_sha256": "b".repeat(64),
        "payload_sha256": "c".repeat(64),
        "center": {"source": "official", "key_id": "d".repeat(64)},
      }},
    });
    let direct = BTreeMap::from([("vendor/adapter".into(), "1.0.0".into())]);
    let check = |value| {
      serde_json::from_value::<lineage::LineageRequirements>(value)
        .unwrap()
        .validate(&direct)
    };
    assert!(check(original.clone()).is_ok());
    assert_eq!(
      uuid_store_bindings(&json!({"requirements":{"package_lineage":original.clone()}}))
        .unwrap()
        .unwrap()["vendor/adapter"]
        .uuid,
      "bfaeec1a-97dd-4e18-8222-236c87811719"
    );
    for field in ["asset_sha256", "payload_sha256", "center"] {
      let mut missing = original.clone();
      missing["packages"]["vendor/adapter"]
        .as_object_mut()
        .unwrap()
        .remove(field);
      assert!(check(missing).is_err(), "accepted missing {field}");
    }
    let mut old = original.clone();
    old["schema_version"] = json!("0.1.1");
    assert!(check(old).is_err());
    let mut source = original;
    source["packages"]["vendor/adapter"]["version"] = json!("source");
    assert!(check(source).is_err());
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
