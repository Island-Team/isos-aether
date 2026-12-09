//! Complete, archive-bound admission for packages with hardware and software.

use super::{Paths, Release, graph_contract, qualification_graph, service_owner, software, verify};
use crate::domain::{
  launch,
  registry::release::{NodeContributions, RuntimeService},
};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::PathBuf};

/// Detect even an unsupported combination so a hardware-only replay cannot
/// qualify a release while ignoring its software contributions.
pub(in crate::domain::packages) fn required(release: &Release) -> bool {
  release.node_contributions.as_ref().is_some_and(|declared| {
    !declared.runtime_services.is_empty()
      && (!declared.processes.is_empty()
        || declared
          .node_types
          .iter()
          .any(|node| !is_hardware_type(node)))
  })
}

pub(super) fn is_hardware_type(node: &Value) -> bool {
  node["core"] == "eos" && node["layer"] == "hardware"
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::domain::packages) enum GraphRole {
  Hardware,
  Software,
  Shared,
}

impl GraphRole {
  pub(in crate::domain::packages) fn has_hardware(self) -> bool {
    matches!(self, Self::Hardware | Self::Shared)
  }

  pub(in crate::domain::packages) fn has_software(self) -> bool {
    matches!(self, Self::Software | Self::Shared)
  }
}

#[derive(Serialize)]
pub(in crate::domain::packages) struct GraphPlan {
  pub(in crate::domain::packages) role: GraphRole,
  pub(in crate::domain::packages) config_types: Vec<String>,
  pub(in crate::domain::packages) revision: String,
  #[serde(skip_serializing_if = "Vec::is_empty")]
  owners: Vec<&'static str>,
  #[serde(skip_serializing_if = "Vec::is_empty")]
  services: Vec<ServiceProof>,
}

#[derive(Serialize)]
struct ServiceProof {
  id: String,
  config_type: String,
  devices: Vec<DeviceProof>,
}

#[derive(Serialize)]
struct DeviceProof {
  node_type: String,
  device_id: String,
  adapter_family: String,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
struct Device<'a> {
  node_type: &'a str,
  device_id: &'a str,
  adapter_family: &'a str,
}

pub(in crate::domain::packages) struct Plan {
  pub(in crate::domain::packages) graphs: Vec<GraphPlan>,
}

impl Plan {
  pub(in crate::domain::packages) fn evidence(&self) -> Value {
    json!({"schema_version": 1, "profile": "isolated-hardware-software-v1", "graphs": self.graphs})
  }
}

fn exact_pin(pin: &Value, release: &Release) -> bool {
  pin["id"] == release.id && pin["version"] == release.version
}

pub(super) fn graph_role(flat: &Value, release: &Release) -> Result<GraphRole> {
  let nodes = flat["nodes"]
    .as_object()
    .context("mixed qualification requires a saved flat graph")?;
  let mock_nodes = software::shipped_mock_nodes()?;
  let mut selects_hardware = false;
  let mut selects_software = false;
  for (path, node) in nodes {
    let pin = &node["package"];
    let adapter = &node["adapter"]["package"];
    let hardware_path = path.starts_with("eos/") && path.split('/').nth(2) == Some("hardware");
    if !adapter.is_null() {
      ensure!(
        exact_pin(adapter, release) && exact_pin(pin, release),
        "mixed qualification requires exact candidate hardware node and adapter pins at {path}"
      );
      ensure!(
        hardware_path && node["adapter"]["settings"]["service_instance"].is_string(),
        "mixed qualification requires a service-backed EOS hardware node at {path}"
      );
      selects_hardware = true;
    } else if !pin.is_null() {
      ensure!(
        exact_pin(pin, release),
        "mixed qualification graph has a non-candidate package at {path}"
      );
      selects_software = true;
    } else if hardware_path {
      ensure!(
        mock_nodes.iter().any(|(preset_path, preset)| {
          preset_path.starts_with("eos/")
            && preset_path.split('/').nth(2) == Some("hardware")
            && preset["node_type"] == node["node_type"]
            && preset["adapter"] == node["adapter"]
        }),
        "mixed qualification graph has hardware outside the verified candidate and shipped Mock boundary: {path}"
      );
    }
  }
  match (selects_hardware, selects_software) {
    (true, true) => Ok(GraphRole::Shared),
    (true, false) => Ok(GraphRole::Hardware),
    (false, true) => Ok(GraphRole::Software),
    (false, false) => anyhow::bail!(
      "mixed qualification requires each graph to select runtime service hardware or isolated software"
    ),
  }
}

fn device<'a>(node: &'a Value, context: &str) -> Result<Device<'a>> {
  Ok(Device {
    node_type: node["node_type"]
      .as_str()
      .with_context(|| format!("{context} lacks a node type"))?,
    device_id: node["adapter"]["settings"]["device_id"]
      .as_str()
      .with_context(|| format!("{context} lacks a device ID"))?,
    adapter_family: node["adapter"]["type"]
      .as_str()
      .with_context(|| format!("{context} lacks a hardware adapter type"))?,
  })
}

fn preset_devices<'a>(
  declared: &'a NodeContributions,
  service: &'a RuntimeService,
) -> Result<BTreeSet<Device<'a>>> {
  let preset = declared
    .node_sets
    .iter()
    .find(|set| set.id == service.config_service_type)
    .with_context(|| format!("runtime service {} has no matching node preset", service.id))?;
  let mut devices = BTreeSet::new();
  for node in &preset.nodes {
    let device = device(&node.profile, "runtime service preset node")?;
    ensure!(
      node.core == "eos"
        && node.layer == "hardware"
        && node.profile["adapter"]["settings"]["service_instance"] == service.config_service_type
        && service.node_types.iter().any(|id| *id == device.node_type)
        && devices.insert(device),
      "runtime service {} has an invalid or duplicate preset device {}/{}",
      service.id,
      device.node_type,
      device.device_id
    );
  }
  ensure!(
    devices
      .iter()
      .map(|device| device.node_type)
      .collect::<BTreeSet<_>>()
      == service.node_types.iter().map(String::as_str).collect(),
    "runtime service {} preset must include every declared hardware type",
    service.id
  );
  Ok(devices)
}

fn check_declarations(release: &Release, declared: &NodeContributions) -> Result<()> {
  ensure!(
    software::composed_lanes(release).is_some(),
    "mixed qualification has unsupported software nodes, processes, or routes"
  );
  let mut hardware_types = BTreeSet::new();
  let mut expected_libraries = BTreeSet::new();
  let mut hardware_libraries = BTreeSet::new();
  let mut hardware_safety = BTreeSet::new();
  for node in &declared.node_types {
    if is_hardware_type(node) {
      let implementation = &node["implementation"];
      ensure!(
        implementation["kind"] == "native_plugin" && implementation["abi"] == "isos_node_v2",
        "mixed qualification requires native ABI v2 for service-backed hardware: {}",
        node["id"]
      );
      hardware_types.insert(node["id"].as_str().context("hardware type ID is missing")?);
      hardware_libraries.insert(
        implementation["library"]
          .as_str()
          .context("hardware library is missing")?,
      );
      hardware_safety.extend(node["safety_adapter_type"].as_str());
    }
    if node["implementation"]["kind"] == "native_plugin" {
      expected_libraries.insert(
        node["implementation"]["library"]
          .as_str()
          .context("native library is missing")?,
      );
    }
  }
  ensure!(
    declared
      .libraries
      .iter()
      .map(|library| library.path.as_str())
      .collect::<BTreeSet<_>>()
      == expected_libraries,
    "mixed qualification has an unused or missing native library"
  );
  ensure!(
    !hardware_types.is_empty()
      && declared
        .runtime_services
        .iter()
        .flat_map(|service| service.node_types.iter().map(String::as_str))
        .collect::<BTreeSet<_>>()
        == hardware_types,
    "mixed qualification requires every hardware type to belong to a declared runtime service"
  );
  ensure!(
    declared.safety_adapters.iter().all(|adapter| {
      adapter["id"]
        .as_str()
        .is_some_and(|id| hardware_safety.contains(id))
    }),
    "mixed qualification has a safety adapter without a participating hardware type"
  );
  ensure!(
    release
      .adapters
      .iter()
      .map(|adapter| adapter.library.as_str())
      .collect::<BTreeSet<_>>()
      == hardware_libraries
      && declared.adapter_families.iter().all(|family| {
        release
          .adapters
          .iter()
          .any(|adapter| family["id"] == adapter.family)
      }),
    "mixed qualification has an unused or missing hardware adapter library or family"
  );

  let mut config_types = BTreeSet::new();
  for service in &declared.runtime_services {
    ensure!(
      config_types.insert(service.config_service_type.as_str()),
      "mixed qualification has an ambiguous service configuration type: {}",
      service.config_service_type
    );
    preset_devices(declared, service)?;
  }
  Ok(())
}

fn selected_devices<'a>(
  service: &'a RuntimeService,
  paths: &[String],
  flat: &'a Value,
  owner: &str,
  release: &Release,
  declared: &NodeContributions,
  families: &mut BTreeSet<String>,
) -> Result<BTreeSet<Device<'a>>> {
  let mut devices = BTreeSet::new();
  for path in paths {
    let local = path
      .strip_prefix("eos/")
      .context("invalid service node path")?;
    let path = format!("eos/{owner}/{local}");
    let node = &flat["nodes"][&path];
    ensure!(
      exact_pin(&node["adapter"]["package"], release),
      "invalid runtime service pin at {path}"
    );
    let selected = device(node, &path)?;
    let expected = declared
      .node_types
      .iter()
      .find(|definition| definition["id"] == selected.node_type)
      .with_context(|| format!("undeclared mixed qualification hardware node {path}"))?;
    ensure!(
      release
        .adapters
        .iter()
        .any(|declaration| declaration.family == selected.adapter_family
          && expected["implementation"]["library"] == declaration.library),
      "runtime service {} has an incorrect hardware adapter at {path}",
      service.id
    );
    ensure!(
      devices.insert(selected),
      "runtime service {} repeats the same hardware type and device at {path}",
      service.id
    );
    families.insert(selected.adapter_family.to_owned());
  }
  Ok(devices)
}

pub(in crate::domain::packages) fn plan(
  paths: &Paths,
  release: &Release,
  graphs: &[PathBuf],
) -> Result<Option<Plan>> {
  if !required(release) {
    return Ok(None);
  }
  let declared = software::declarations(release)?;
  check_declarations(release, declared)?;
  let candidate = verify(paths, &release.id, &release.version)?;
  let mut covered_services = BTreeSet::new();
  let mut covered_families = BTreeSet::new();
  let mut selected_software = false;
  let mut result = Vec::with_capacity(graphs.len());
  for path in graphs {
    let graph = software::read_graph(path)?;
    let flat = qualification_graph(&graph)?;
    let role = graph_role(&flat, release)?;
    let packages = software::verified_graph_packages(paths, &graph, &candidate)?;
    let revision = graph_contract::revision(&serde_json::to_vec_pretty(&flat)?);
    let mut entry = GraphPlan {
      role,
      revision,
      config_types: Vec::new(),
      services: Vec::new(),
      owners: Vec::new(),
    };
    if role.has_hardware() {
      let (owner, eos) = service_owner(&graph)?;
      let owner = owner.strip_prefix("eos-").context("missing EOS instance")?;
      let selected = launch::services::plan(&eos, &packages)?;
      ensure!(
        !selected.is_empty(),
        "mixed qualification hardware graph selects no runtime service"
      );
      for service in selected {
        let devices = selected_devices(
          service.service,
          &service.node_paths,
          &flat,
          owner,
          release,
          declared,
          &mut covered_families,
        )?;
        let expected = preset_devices(declared, service.service)?;
        ensure!(
          devices == expected,
          "runtime service {} graph must select every exact preset hardware type and device",
          service.service.id
        );
        covered_services.insert(service.service.id.clone());
        entry
          .config_types
          .push(service.service.config_service_type.clone());
        entry.services.push(ServiceProof {
          id: service.service.id.clone(),
          config_type: service.service.config_service_type.clone(),
          devices: devices
            .into_iter()
            .map(|device| DeviceProof {
              node_type: device.node_type.to_owned(),
              device_id: device.device_id.to_owned(),
              adapter_family: device.adapter_family.to_owned(),
            })
            .collect(),
        });
      }
    }
    if role.has_software() {
      selected_software = true;
      for role in software::graph_lanes(&flat, release)? {
        entry.owners.push(match role {
          software::OwnerLane::Ei => "ei",
          software::OwnerLane::EosSoftware => "eos-software",
          software::OwnerLane::IsosUi => "isos-ui",
        });
      }
    }
    result.push(entry);
  }
  ensure!(
    !covered_services.is_empty() && selected_software,
    "mixed qualification requires graphs covering both runtime service hardware and isolated software"
  );
  ensure!(
    declared
      .runtime_services
      .iter()
      .all(|service| covered_services.contains(&service.id)),
    "mixed qualification graphs must cover every declared runtime service"
  );
  ensure!(
    release
      .adapters
      .iter()
      .all(|adapter| covered_families.contains(&adapter.family)),
    "mixed qualification graphs must cover every declared hardware adapter family"
  );
  Ok(Some(Plan { graphs: result }))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::domain::registry::release::EI_PYTHON_WORKER;

  fn release() -> Release {
    serde_json::from_value(json!({
      "contract":"isos.package@v1","schema_version":"0.2.3","id":"vendor/device",
      "kind":"component","version":"0.2.0","source_commit":"a".repeat(40),
      "assets":[{"os":"linux","arch":"x86_64","url":"https://github.com/vendor/device/releases/download/v0.2.0/bundle.tar.gz","size_bytes":1,"sha256":"b".repeat(64)}],
      "adapters":[{"family":"fixture","library":"lib/device.so","sha256":"a".repeat(64)}],
      "node_contributions":{
        "node_types":[
          {"id":"eos.hardware.camera.device@v0.2","core":"eos","layer":"hardware",
            "implementation":{"kind":"native_plugin","abi":"isos_node_v2","library":"lib/device.so"}},
          {"id":"ei.cognition.test.echo@v0.2","core":"ei","implementation":{
            "kind":"external","interface":"ei.owner.stage.v1","version":"1","lifecycle_adapter":EI_PYTHON_WORKER}}
        ],
        "libraries":[{"path":"lib/device.so","sha256":"a".repeat(64)}],
        "processes":[{"node_type":"ei.cognition.test.echo@v0.2","entrypoint":"bin/worker","lifecycle_adapter":EI_PYTHON_WORKER,"resources":[]}],
        "runtime_services":[{"id":"fixture","entrypoint":"bin/run","config_service_type":"native",
          "node_types":["eos.hardware.camera.device@v0.2"]}],
        "node_sets":[{"id":"native","nodes":[{
          "ref":"front","core":"eos","layer":"hardware","profile":{
            "node_type":"eos.hardware.camera.device@v0.2",
            "adapter":{"type":"fixture","settings":{"device_id":"front","service_instance":"native"}}
          }
        }]}]
      }
    })).unwrap()
  }

  #[test]
  fn selects_distinct_or_shared_graph_roles_with_both_exact_hardware_pins() {
    let release = release();
    let pin = json!({"id":release.id,"version":release.version});
    let device = "eos/primary/hardware/camera/front";
    let worker = "ei/cognition/test/echo";
    let mut graph = json!({"nodes":{
      (device):{"package":pin,"adapter":{"package":pin,"settings":{"service_instance":"native"}}}
    }});
    assert_eq!(graph_role(&graph, &release).unwrap(), GraphRole::Hardware);
    graph["nodes"][device]["package"] = Value::Null;
    assert!(
      graph_role(&graph, &release)
        .unwrap_err()
        .to_string()
        .contains("exact candidate")
    );
    graph["nodes"][device]["package"] = pin.clone();
    graph["nodes"][worker] = json!({"package":pin});
    assert_eq!(graph_role(&graph, &release).unwrap(), GraphRole::Shared);
    graph["nodes"].as_object_mut().unwrap().remove(device);
    let observer = "eos/primary/hardware/mock/arm_observer";
    let status = "eos/primary/hardware/status/arm";
    let mock = software::shipped_mock_nodes().unwrap();
    graph["nodes"][observer] = mock[observer].clone();
    graph["nodes"][status] = mock[status].clone();
    assert_eq!(graph_role(&graph, &release).unwrap(), GraphRole::Software);
    graph["nodes"][observer]["adapter"] = json!({"type":"spoofed"});
    assert!(
      graph_role(&graph, &release)
        .unwrap_err()
        .to_string()
        .contains("shipped Mock boundary")
    );
    graph["nodes"][observer] = mock[observer].clone();
    graph["nodes"][device] = json!({
      "node_type":"eos.hardware.camera.device@v0.2","adapter":{"type":"unverified"}
    });
    assert!(
      graph_role(&graph, &release)
        .unwrap_err()
        .to_string()
        .contains("shipped Mock boundary")
    );
  }

  #[test]
  fn shared_software_probes_stay_isolated_from_hardware_routes() {
    const HARDWARE: &str = "eos/primary/hardware/camera/front";
    const SOFTWARE: &str = "ei/cognition/test/echo";
    let release = release();
    let pin = json!({"id":release.id,"version":release.version});
    let mut graph = json!({"nodes":{
      (HARDWARE):{
        "node_type":"eos.hardware.camera.device@v0.2",
        "package":pin,
        "adapter":{"package":pin,"settings":{"service_instance":"native"}}
      },
      (SOFTWARE):{"node_type":"ei.cognition.test.echo@v0.2","package":pin}
    }});
    assert_eq!(
      software::graph_lanes(&graph, &release).unwrap(),
      BTreeSet::from([software::OwnerLane::Ei])
    );
    graph["nodes"][SOFTWARE]["inputs"] = json!({"data":{"node":HARDWARE,"output":"frame"}});
    assert!(
      software::graph_lanes(&graph, &release)
        .unwrap_err()
        .to_string()
        .contains("isolated exact")
    );
    graph["nodes"][SOFTWARE]
      .as_object_mut()
      .unwrap()
      .remove("inputs");
    graph["nodes"][SOFTWARE]["resources"] = json!({"data":{"pool":"frames"}});
    assert!(
      software::graph_lanes(&graph, &release)
        .unwrap_err()
        .to_string()
        .contains("isolated exact")
    );
    graph["nodes"][SOFTWARE]
      .as_object_mut()
      .unwrap()
      .remove("resources");
    graph["eos_instances"] = json!({"primary":{"pools":{"frames":{"source_node":SOFTWARE}}}});
    assert!(
      software::graph_lanes(&graph, &release)
        .unwrap_err()
        .to_string()
        .contains("must not publish")
    );
    graph.as_object_mut().unwrap().remove("eos_instances");
    graph["nodes"][HARDWARE]["inputs"] = json!({"control":{"node":SOFTWARE,"output":"result"}});
    assert!(
      software::graph_lanes(&graph, &release)
        .unwrap_err()
        .to_string()
        .contains("must not deliver")
    );
  }

  #[test]
  fn rejects_extra_library_and_uncovered_service_type() {
    let release = release();
    assert!(required(&release));
    assert!(software::supports(&release, software::OwnerLane::Ei));
    assert!(!software::supported(&release));
    check_declarations(&release, release.node_contributions.as_ref().unwrap()).unwrap();

    let mut unused = release.clone();
    let declared = unused.node_contributions.as_mut().unwrap();
    declared.libraries.push(
      serde_json::from_value(json!({
        "path":"lib/unused.so","sha256":"a".repeat(64)
      }))
      .unwrap(),
    );
    assert!(
      check_declarations(&unused, unused.node_contributions.as_ref().unwrap())
        .unwrap_err()
        .to_string()
        .contains("missing native library")
    );

    let mut no_preset_device = release;
    let declared = no_preset_device.node_contributions.as_mut().unwrap();
    declared.node_sets[0].nodes.clear();
    assert!(
      check_declarations(
        &no_preset_device,
        no_preset_device.node_contributions.as_ref().unwrap()
      )
      .unwrap_err()
      .to_string()
      .contains("every declared hardware type")
    );
  }
}
