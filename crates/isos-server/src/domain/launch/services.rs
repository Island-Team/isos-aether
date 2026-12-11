//! Plan package runtime services from one EOS owner's graph and verified packages.

use crate::domain::{
  packages::VerifiedPackage,
  registry::release::{RuntimeService, runtime_service_order},
};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type SelectedPin<'a> = (&'a str, &'a str, &'a str);

pub(crate) struct SelectedService<'a> {
  pub(crate) package: &'a VerifiedPackage,
  pub(crate) service: &'a RuntimeService,
  pub(crate) node_paths: Vec<String>,
}

fn selections(graph: &Value) -> Result<BTreeMap<SelectedPin<'_>, Vec<String>>> {
  let mut selected: BTreeMap<_, Vec<String>> = BTreeMap::new();
  let layers = graph
    .pointer("/cores/eos/layers")
    .and_then(Value::as_object);
  for (layer, layer_value) in layers.into_iter().flatten() {
    let groups = layer_value.get("groups").and_then(Value::as_object);
    for (group, group_value) in groups.into_iter().flatten() {
      let nodes = group_value.get("nodes").and_then(Value::as_object);
      for (node_id, node) in nodes.into_iter().flatten() {
        let Some(instance) = node
          .pointer("/adapter/settings/service_instance")
          .and_then(Value::as_str)
        else {
          continue;
        };
        let id = node
          .pointer("/adapter/package/id")
          .and_then(Value::as_str)
          .context("service node lacks exact package id")?;
        let version = node
          .pointer("/adapter/package/version")
          .and_then(Value::as_str)
          .context("service node lacks exact package version")?;
        selected
          .entry((id, version, instance))
          .or_default()
          .push(format!("eos/{layer}/{group}/{node_id}"));
      }
    }
  }
  Ok(selected)
}

/// Return providers before dependents within this EOS instance. The graph selects all
/// services explicitly, and dependency IDs are local to the selected package release.
pub(crate) fn plan<'a>(
  graph: &Value,
  packages: &'a [VerifiedPackage],
) -> Result<Vec<SelectedService<'a>>> {
  let selected = selections(graph)?
    .into_iter()
    .map(|((id, version, instance), node_paths)| {
      let package = packages
        .iter()
        .find(|package| package.release.id == id && package.release.version == version)
        .with_context(|| {
          format!("selected package service {id}@{version}/{instance} is not verified")
        })?;
      let services = &package
        .release
        .node_contributions
        .as_ref()
        .context("package has no contributions")?
        .runtime_services;
      let mut matching = services
        .iter()
        .filter(|service| service.config_service_type == instance);
      let service = matching
        .next()
        .with_context(|| format!("selected service {id}@{version}/{instance} is undeclared"))?;
      if services
        .iter()
        .any(|service| !service.dependencies().is_empty())
      {
        ensure!(
          matching.next().is_none(),
          "selected service {id}@{version}/{instance} is ambiguous"
        );
      }
      Ok(SelectedService {
        package,
        service,
        node_paths,
      })
    })
    .collect::<Result<Vec<_>>>()?;
  // The input map is ordered by exact package pin and config service type. Using its
  // indices as tie breakers keeps established ordering for independent services.
  let indices: BTreeMap<_, _> = selected
    .iter()
    .enumerate()
    .map(|(index, entry)| {
      let release = &entry.package.release;
      (
        (
          release.id.as_str(),
          release.version.as_str(),
          entry.service.id.as_str(),
        ),
        index,
      )
    })
    .collect();
  let mut pending = BTreeMap::new();
  for (index, entry) in selected.iter().enumerate() {
    let release = &entry.package.release;
    let providers = entry.service.dependencies().iter().map(|dependency| {
      indices.get(&(release.id.as_str(), release.version.as_str(), dependency.as_str())).copied()
        .with_context(|| format!("runtime service {}@{}/{} depends on service {dependency}, which is not selected in this EOS instance", release.id, release.version, entry.service.id))
    }).collect::<Result<BTreeSet<_>>>()?;
    pending.insert(index, providers);
  }
  let order = runtime_service_order(&pending)
    .context("selected runtime service dependencies contain a cycle")?;
  let mut selected: Vec<_> = selected.into_iter().map(Some).collect();
  Ok(
    order
      .into_iter()
      .map(|index| {
        selected[index]
          .take()
          .expect("ordered service index is unique")
      })
      .collect(),
  )
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  fn service(id: &str, config_type: &str, depends_on: &[&str]) -> Value {
    json!({"id":id,"config_service_type":config_type,"entrypoint":"bin/run","node_types":["eos.hardware.camera.device@v0.2"],"depends_on":depends_on})
  }

  fn package(id: &str, services: &[Value]) -> VerifiedPackage {
    VerifiedPackage {
      root: Default::default(),
      store: Default::default(),
      sidecar: None,
      release: serde_json::from_value(json!({
        "contract":"isos.package@v1","schema_version":"0.2.3","id":id,"kind":"component",
        "version":"0.2.3","source_commit":"a".repeat(40),"assets":[],
        "node_contributions":{"runtime_services":services}
      }))
      .unwrap(),
      receipt: serde_json::from_value(json!({"schema_version":2,"id":id,"version":"0.2.3"}))
        .unwrap(),
    }
  }

  fn graph(selections: &[(&str, &str)]) -> Value {
    let nodes: serde_json::Map<_, _> = selections.iter().enumerate().map(|(index, (package, instance))| {
      (format!("node-{index}"),json!({"adapter":{"package":{"id":package,"version":"0.2.3"},"settings":{"service_instance":instance}}}))
    }).collect();
    json!({"cores":{"eos":{"layers":{"hardware":{"groups":{"camera":{"nodes":nodes}}}}}}})
  }

  #[test]
  fn service_plan_orders_dependencies_and_deduplicates_selected_instances() {
    let packages = [package(
      "vendor/camera",
      &[
        service("backend", "d-backend", &[]),
        service("frontend", "a-front", &["middle"]),
        service("middle", "c-middle", &["backend"]),
        service("standalone", "b-alone", &[]),
      ],
    )];
    let graph = graph(&[
      ("vendor/camera", "a-front"),
      ("vendor/camera", "c-middle"),
      ("vendor/camera", "a-front"),
      ("vendor/camera", "d-backend"),
      ("vendor/camera", "b-alone"),
    ]);
    let plan = plan(&graph, &packages).unwrap();
    assert_eq!(
      plan
        .iter()
        .map(|entry| entry.service.id.as_str())
        .collect::<Vec<_>>(),
      ["standalone", "backend", "middle", "frontend"]
    );
    assert_eq!(
      plan.last().unwrap().node_paths,
      ["eos/hardware/camera/node-0", "eos/hardware/camera/node-2"]
    );
  }

  #[test]
  fn service_plan_requires_a_provider_in_the_same_release_and_projection() {
    let packages = [
      package(
        "vendor/camera",
        &[
          service("frontend", "front", &["backend"]),
          service("backend", "back", &[]),
        ],
      ),
      package("vendor/other", &[service("backend", "back", &[])]),
    ];
    let graph = graph(&[("vendor/camera", "front"), ("vendor/other", "back")]);
    let error = plan(&graph, &packages).err().unwrap();
    assert!(
      error
        .to_string()
        .contains("service backend, which is not selected in this EOS instance")
    );
  }

  #[test]
  fn service_plan_preserves_legacy_selection_and_refuses_ordering_ambiguity() {
    let graph = graph(&[("vendor/camera", "front")]);
    let legacy = [package(
      "vendor/camera",
      &[
        service("frontend", "front", &[]),
        service("other", "front", &[]),
      ],
    )];
    assert_eq!(plan(&graph, &legacy).unwrap()[0].service.id, "frontend");
    let ordered = [package(
      "vendor/camera",
      &[
        service("frontend", "front", &["backend"]),
        service("other", "front", &[]),
        service("backend", "back", &[]),
      ],
    )];
    assert!(
      plan(&graph, &ordered)
        .err()
        .unwrap()
        .to_string()
        .contains("is ambiguous")
    );
  }
}
