//! Search projections from signed manifests, separate from install admission.

use super::{IndexedRelease, Snapshot};
use crate::domain::{
  registry::release::{Platform, Release},
  version,
};
use anyhow::{Result, ensure};
use semver::Version;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const OWNERS: &[&str] = &["isos", "ei", "eos"];
const CONTRIBUTIONS: &[&str] = &["node", "type", "service", "adapter", "graph"];
const MAX_HISTORY: usize = 20;

#[derive(Default)]
pub struct CatalogFilters {
  pub owner: Option<String>,
  pub contribution: Option<String>,
  pub compatible_only: bool,
}

impl CatalogFilters {
  pub fn validate(&self) -> Result<()> {
    ensure!(
      self
        .owner
        .as_deref()
        .is_none_or(|owner| OWNERS.contains(&owner)),
      "owner must be isos, ei, or eos"
    );
    ensure!(
      self
        .contribution
        .as_deref()
        .is_none_or(|contribution| CONTRIBUTIONS.contains(&contribution)),
      "contribution must be node, type, service, adapter, or graph"
    );
    Ok(())
  }

  pub(super) fn matches(&self, release: &IndexedRelease) -> bool {
    self
      .owner
      .as_deref()
      .is_none_or(|owner| release.owners().contains(&owner))
      && self
        .contribution
        .as_deref()
        .is_none_or(|contribution| release.contributions().contains(&contribution))
  }
}

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(super) enum Availability {
  Compatible,
  Incompatible { reason: &'static str },
  Unknown { reason: &'static str },
}

pub(super) struct DiscoveryHost {
  platform: Platform,
  version: Version,
}

impl DiscoveryHost {
  pub(super) fn current() -> Result<Self> {
    Ok(Self {
      platform: Platform::current(),
      version: Version::parse(&version::bundled()?.product_version)?,
    })
  }

  pub(super) fn availability(&self, release: &IndexedRelease) -> Availability {
    self.assess(release).0
  }

  pub(super) fn assess(&self, release: &IndexedRelease) -> (Availability, Option<Release>) {
    let unknown = Availability::Unknown {
      reason: "unsupported_release_metadata",
    };
    let Ok(parsed) = release.parse_manifest() else {
      return (unknown, None);
    };
    if let Some(bounds) = &parsed.compatibility
      && let (Ok(minimum), Ok(maximum)) = (
        Version::parse(&bounds.isos_min_inclusive),
        Version::parse(&bounds.isos_max_exclusive),
      )
      && minimum < maximum
      && (self.version < minimum || self.version >= maximum)
    {
      return (
        Availability::Incompatible {
          reason: "incompatible_isos_version",
        },
        None,
      );
    }
    if parsed.validate().is_err() {
      return (unknown, None);
    }
    let availability = if let Some(reason) = parsed.host_profile_mismatch(&self.platform) {
      Availability::Incompatible { reason }
    } else if parsed
      .select_asset_from_validated_manifest(&self.platform)
      .is_ok()
    {
      Availability::Compatible
    } else {
      Availability::Incompatible {
        reason: "no_matching_asset",
      }
    };
    (availability, Some(parsed))
  }
}

impl IndexedRelease {
  fn release_entries(&self, group: &str) -> &[Value] {
    self
      .fields
      .get(group)
      .and_then(Value::as_array)
      .map_or(&[], Vec::as_slice)
  }

  fn entries(&self, group: &str) -> &[Value] {
    self
      .fields
      .get("node_contributions")
      .and_then(|contributions| contributions.get(group))
      .and_then(Value::as_array)
      .map_or(&[], Vec::as_slice)
  }

  fn owners(&self) -> BTreeSet<&str> {
    let mut owners: BTreeSet<_> = self
      .entries("node_types")
      .iter()
      .chain(self.entries("bridge_adapters"))
      .filter_map(|node| node.get("core").and_then(Value::as_str))
      .filter(|owner| OWNERS.contains(owner))
      .collect();
    if !self.release_entries("adapters").is_empty()
      || ["runtime_services", "safety_adapters", "adapter_families"]
        .iter()
        .any(|name| !self.entries(name).is_empty())
    {
      owners.insert("eos");
    }
    owners
  }

  fn contributions(&self) -> Vec<&'static str> {
    [
      ("node", !self.entries("node_types").is_empty()),
      ("type", !self.entries("data_types").is_empty()),
      ("service", !self.entries("runtime_services").is_empty()),
      (
        "adapter",
        !self.release_entries("adapters").is_empty()
          || ["bridge_adapters", "safety_adapters", "adapter_families"]
            .iter()
            .any(|name| !self.entries(name).is_empty()),
      ),
      ("graph", !self.release_entries("graphs").is_empty()),
    ]
    .into_iter()
    .filter_map(|(name, present)| present.then_some(name))
    .collect()
  }

  pub(super) fn matches_discovery_text(&self, term: &str) -> bool {
    self.id.contains(term)
      || self
        .description()
        .is_some_and(|description| description.to_lowercase().contains(term))
      || self
        .entries("node_types")
        .iter()
        .chain(self.entries("data_types"))
        .chain(self.release_entries("graphs"))
        .filter_map(|entry| entry.get("id").and_then(Value::as_str))
        .any(|id| id.to_lowercase().contains(term))
  }

  pub(super) fn discovery_summary(&self, availability: Availability) -> Value {
    let mut summary = self.summary();
    summary["publisher"] = json!(
      self
        .id
        .split_once('/')
        .map_or("", |(namespace, _)| namespace)
    );
    summary["owners"] = json!(self.owners());
    summary["contributions"] = json!(self.contributions());
    summary["availability"] = json!(availability);
    if let Some(compatibility) = self.fields.get("compatibility") {
      summary["compatibility"] = compatibility.clone();
    }
    summary
  }
}

impl Snapshot {
  pub(super) fn discovery_history(&self, release: &IndexedRelease) -> Vec<Value> {
    let lineage = self.name_history().iter().find(|entry| {
      entry
        .pin(&release.version)
        .is_some_and(|pin| pin.id == release.id)
    });
    let mut versions: Vec<_> = match lineage {
      Some(history) => history
        .releases
        .iter()
        .map(|pin| (&pin.id, &pin.version))
        .collect(),
      None => self
        .releases
        .iter()
        .filter(|other| other.id == release.id)
        .map(|other| (&other.id, &other.version))
        .collect(),
    };
    versions.sort_unstable_by(|(a_id, a_version), (b_id, b_version)| {
      Version::parse(b_version)
        .ok()
        .cmp(&Version::parse(a_version).ok())
        .then_with(|| b_version.cmp(a_version))
        .then_with(|| a_id.cmp(b_id))
    });
    versions
      .into_iter()
      .take(MAX_HISTORY)
      .map(|(id, version)| json!({"id": id, "version": version}))
      .collect()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn release(value: Value) -> IndexedRelease {
    serde_json::from_value(value).unwrap()
  }

  #[test]
  fn faceted_search_uses_contributions_and_keeps_publisher_identity() {
    let release = release(json!({
      "id":"vendor/lens",
      "version":"1.0.0",
      "description":"Focus adjustment",
      "node_contributions":{
        "node_types":[{"id":"ei.bridge.mock@v0.2","core":"ei"}],
        "data_types":[{"id":"vendor.Sample@v0.1"}],
        "runtime_services":[{}]
      },
      "compatibility":{"required_owner_capabilities":[{"owner":"isos"}]}
    }));
    assert!(release.matches_discovery_text("vendor"));
    assert!(release.matches_discovery_text("adjustment"));
    assert!(release.matches_discovery_text("bridge.mock"));
    assert!(release.matches_discovery_text("vendor.sample"));
    assert!(!release.matches_discovery_text("required_owner_capabilities"));
    let mut filters = CatalogFilters {
      owner: Some("eos".to_owned()),
      contribution: Some("type".to_owned()),
      compatible_only: false,
    };
    filters.validate().unwrap();
    assert!(filters.matches(&release));
    filters.owner = Some("isos".to_owned());
    assert!(!filters.matches(&release));
    filters.owner = Some("vendor".to_owned());
    assert!(filters.validate().is_err());
    let metadata = release.discovery_summary(Availability::Compatible);
    assert_eq!(metadata["publisher"], "vendor");
    assert_eq!(metadata["owners"], json!(["ei", "eos"]));
    assert_eq!(
      metadata["contributions"],
      json!(["node", "type", "service"])
    );
  }

  #[test]
  fn host_availability_distinguishes_unknown_and_incompatible() {
    let host = DiscoveryHost {
      platform: Platform {
        python_version: Some("3.12".into()),
        system_profile: Some("ubuntu-24.04".into()),
        os: "linux".to_owned(),
        arch: "x86_64".to_owned(),
        libc: None,
        gpu: None,
        ros: None,
      },
      version: Version::parse("0.2.3").unwrap(),
    };
    let mut manifest = json!({
      "contract":"isos.package@v1",
      "schema_version":"0.2.3",
      "id":"lab/camera",
      "version":"1.0.0",
      "kind":"component",
      "source_commit":"a".repeat(40),
      "assets":[{
        "os":"linux","arch":"x86_64","url":"https://github.com/lab/camera/releases/download/v1.0.0/a.tar.gz",
        "size_bytes":1,"sha256":"b".repeat(64)
      }],
      "node_contributions":{}
    });
    let availability = |manifest: &Value| {
      serde_json::to_value(host.availability(&release(manifest.clone()))).unwrap()
    };
    assert_eq!(availability(&manifest), json!({"state":"compatible"}));
    manifest["assets"][0]["arch"] = json!("aarch64");
    assert_eq!(availability(&manifest)["reason"], "no_matching_asset");
    manifest["compatibility"] = json!({"isos_min_inclusive":"1.0.0","isos_max_exclusive":"2.0.0"});
    assert_eq!(
      availability(&manifest)["reason"],
      "incompatible_isos_version"
    );
    manifest["assets"][0]["arch"] = json!("x86_64");
    manifest["compatibility"] = json!({
      "isos_min_inclusive":"0.2.0","isos_max_exclusive":"0.3.0",
      "python_versions":["3.10","3.14"],"system_profiles":["ubuntu-24.04"]
    });
    assert_eq!(availability(&manifest)["reason"], "incompatible_python_version");
    manifest["compatibility"]["python_versions"] = json!(["3.12"]);
    manifest["compatibility"]["system_profiles"] = json!(["ubuntu-22.04"]);
    assert_eq!(availability(&manifest)["reason"], "incompatible_system_profile");
    manifest["compatibility"]["system_profiles"] = json!(["ubuntu-24.04"]);
    assert_eq!(availability(&manifest), json!({"state":"compatible"}));
    let legacy = json!({"id":"lab/camera","version":"1.0.0"});
    assert_eq!(
      availability(&legacy),
      json!({"state":"unknown","reason":"unsupported_release_metadata"})
    );
  }
}
