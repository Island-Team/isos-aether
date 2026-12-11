//! Archive and graph admission for the owner-supported EOS pool routes.

use super::super::{Paths, Release, digest, software};
use crate::domain::{
  graph::multi_eos::source_bindings,
  packages::{EOS_POOL_ROUTE_PROBE_PATH, VerifiedPackage},
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};

const MAX_FRAME_BYTES: u64 = 512 * 1024;
const MAX_WITNESS_BYTES: u64 = 4096;
const FRAME_TYPE: &str = "image_frame@v0.2";
const OBSERVATION_TYPE: &str = "arm_monitor_state@v0.2";
const MAX_OBSERVATION_BYTES: u64 = 4096;
const JOINT_STATE_TYPE: &str = "joint_state@v0.2";
const MAX_JOINT_STATE_BYTES: u64 = 16_384;
const JOINT_EXPORT: &str = "eos.pool.status.joint_export@v0.2";
pub(in crate::domain::packages::replay) const STATUS_EXPORT: &str = "eos.pool.status.export@v0.2";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::domain::packages::replay) enum SourceKind {
  Camera,
  MockArm,
  ServiceJoints,
}

impl SourceKind {
  pub(super) fn data_type(self) -> &'static str {
    match self {
      Self::Camera => FRAME_TYPE,
      Self::MockArm => OBSERVATION_TYPE,
      Self::ServiceJoints => JOINT_STATE_TYPE,
    }
  }

  pub(in crate::domain::packages::replay) fn source_port(self) -> &'static str {
    match self {
      Self::Camera => "frame",
      Self::MockArm | Self::ServiceJoints => "observation",
    }
  }

  fn pool_kind(self) -> &'static str {
    match self {
      Self::Camera => "vision",
      Self::MockArm | Self::ServiceJoints => "status",
    }
  }

  fn data_class(self) -> &'static str {
    match self {
      Self::Camera => "image",
      Self::MockArm | Self::ServiceJoints => "observation",
    }
  }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::domain::packages::replay) struct Probe {
  schema_version: u8,
  pub(in crate::domain::packages::replay) cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::domain::packages::replay) struct Case {
  pub(in crate::domain::packages::replay) node_type: String,
  pub(in crate::domain::packages::replay) input_port: String,
  pub(in crate::domain::packages::replay) output_port: String,
}

pub(in crate::domain::packages::replay) struct Target<'a> {
  pub(in crate::domain::packages::replay) path: &'a str,
  pub(in crate::domain::packages::replay) node: &'a Value,
  pub(in crate::domain::packages::replay) case: &'a Case,
  pub(in crate::domain::packages::replay) pool: &'a str,
  pub(in crate::domain::packages::replay) source: &'a str,
  pub(in crate::domain::packages::replay) kind: SourceKind,
  pub(in crate::domain::packages::replay) export: &'a str,
}

#[derive(Clone, Copy)]
pub(in crate::domain::packages::replay) struct Route<'a> {
  input_port: &'a str,
  pool: &'a str,
  source: &'a str,
  kind: SourceKind,
  pub(in crate::domain::packages::replay) export: &'a str,
}

fn routed_port(node: &Value, direction: &str, name: &str, kind: SourceKind) -> bool {
  let data_type = kind.data_type();
  node[direction].as_array().is_some_and(|ports| {
    ports.iter().any(|port| {
      port["name"] == name
        && port["data_type"] == data_type
        && port["transport"] == "in_process"
        && port["delivery_mode"] == "event"
        && port["data_class"] == kind.data_class()
        && port["contract"] == json!({"owner":"eos","id":data_type,"version":"0.2"})
    })
  })
}

fn absent_map(node: &Value, field: &str) -> bool {
  node
    .get(field)
    .is_none_or(|value| value.as_object().is_some_and(serde_json::Map::is_empty))
}

fn exact_pin(pin: &Value, release: &Release) -> bool {
  pin["id"] == release.id && pin["version"] == release.version
}

fn matches_path(path: &str, instance: &str, layer: &str, group: &str) -> bool {
  let mut parts = path.split('/');
  parts.next() == Some("eos")
    && parts.next() == Some(instance)
    && parts.next() == Some(layer)
    && parts.next() == Some(group)
    && parts.next().is_some_and(|id| !id.is_empty())
    && parts.next().is_none()
}

pub(in crate::domain::packages::replay) fn admit_route<'a>(
  graph: &'a Value,
  release: &Release,
  path: &str,
  node: &'a Value,
  declared: &Value,
  shared_hardware: bool,
) -> Result<Route<'a>> {
  let instance = path
    .split('/')
    .nth(1)
    .context("routed EOS node has no owner instance")?;
  let inputs = node["inputs"]
    .as_object()
    .context("routed EOS software node has no inputs")?;
  ensure!(
    inputs.len() == 1
      && absent_map(node, "resources")
      && node["debug_inputs"].as_array().is_none_or(Vec::is_empty)
      && node["debug_endpoints"].as_array().is_none_or(Vec::is_empty),
    "routed EOS qualification requires one saved input and no software resource or debug input grants: {path}"
  );
  let (input_port, binding) = inputs.iter().next().context("routed EOS input is absent")?;
  let sources = source_bindings(binding);
  let [source] = sources.as_slice() else {
    anyhow::bail!("routed EOS qualification requires a single saved source: {path}");
  };
  let export = source["node"]
    .as_str()
    .context("pool export source path is missing")?;
  let export_node = &graph["nodes"][export];
  let kind = match export_node["node_type"].as_str() {
    Some("eos.pool.vision.export@v0.2") if shared_hardware => SourceKind::Camera,
    Some(JOINT_EXPORT) if shared_hardware => SourceKind::ServiceJoints,
    Some(STATUS_EXPORT) if !shared_hardware => SourceKind::MockArm,
    _ => anyhow::bail!(
      "routed EOS qualification requires a service camera, service manipulator or shipped Mock status export: {path}"
    ),
  };
  ensure!(
    routed_port(declared, "inputs", input_port, kind)
      && source["output"] == "data"
      && matches_path(export, instance, "pool", kind.pool_kind())
      && export_node["package"].is_null()
      && export_node["adapter"].is_null()
      && absent_map(export_node, "inputs")
      && absent_map(export_node, "settings"),
    "routed EOS qualification requires the same-instance built-in pool export and matching typed input: {path}"
  );

  let resources = export_node["resources"]
    .as_object()
    .context("pool export has no resource binding")?;
  let binding = &export_node["resources"]["data"];
  ensure!(
    resources.len() == 1 && binding["selection"] == "newer" && binding["access"] == "copy",
    "routed EOS qualification requires one {} export data resource with newer selection and copy access",
    kind.pool_kind()
  );
  let pool = binding["pool"]
    .as_str()
    .context("pool export has no declared pool")?;
  let pool_settings = &graph["eos_instances"][instance]["pools"][pool];
  let (label, max_bytes) = match kind {
    SourceKind::Camera => ("image frame", MAX_FRAME_BYTES),
    SourceKind::MockArm => ("arm observation", MAX_OBSERVATION_BYTES),
    SourceKind::ServiceJoints => ("joint state", MAX_JOINT_STATE_BYTES),
  };
  ensure!(
    pool_settings["kind"] == kind.pool_kind()
      && pool_settings["type_id"] == kind.data_type()
      && pool_settings["source_port"] == kind.source_port()
      && pool_settings["max_sample_bytes"]
        .as_u64()
        .is_some_and(|bytes| (1..=max_bytes).contains(&bytes)),
    "routed EOS qualification requires a bounded {label} pool with max_sample_bytes at most {max_bytes}"
  );
  let source = pool_settings["source_node"]
    .as_str()
    .context("pool source node is missing")?;
  let source_node = &graph["nodes"][source];
  match kind {
    SourceKind::Camera => ensure!(
      matches_path(source, instance, "hardware", "camera")
        && source_node["node_type"] == "eos.hardware.camera.device@v0.2"
        && admits_service_source(release, source_node, kind)?,
      "routed EOS qualification requires an exact same-package ABI v2 service camera"
    ),
    SourceKind::ServiceJoints => ensure!(
      matches_path(source, instance, "hardware", "manipulator")
        && source_node["node_type"] == "eos.hardware.manipulator.device@v0.2"
        && admits_service_source(release, source_node, kind)?,
      "routed EOS qualification requires an exact same-package ABI v2 service manipulator"
    ),
    SourceKind::MockArm => ensure!(
      matches_path(source, instance, "hardware", "mock")
        && source_node["node_type"] == "eos.hardware.mock.arm_observer@v0.2"
        && source_node["package"].is_null()
        && source_node["adapter"].is_null()
        && absent_map(source_node, "inputs")
        && absent_map(source_node, "settings"),
      "routed EOS qualification requires the same-instance shipped Mock arm observer"
    ),
  }
  Ok(Route {
    input_port,
    pool,
    source,
    kind,
    export,
  })
}

fn admits_service_source(release: &Release, source: &Value, kind: SourceKind) -> Result<bool> {
  let contributions = software::declarations(release)?;
  let declared = contributions
    .node_types
    .iter()
    .find(|node| node["id"] == source["node_type"]);
  Ok(
    exact_pin(&source["package"], release)
      && exact_pin(&source["adapter"]["package"], release)
      && declared.is_some_and(|node| {
        node["implementation"]["kind"] == "native_plugin"
          && node["implementation"]["abi"] == "isos_node_v2"
          && routed_port(node, "outputs", kind.source_port(), kind)
      })
      && source["adapter"]["settings"]["service_instance"]
        .as_str()
        .is_some_and(|instance| {
          contributions.runtime_services.iter().any(|service| {
            service.config_service_type == instance
              && service
                .node_types
                .iter()
                .any(|id| source["node_type"] == *id)
          })
        }),
  )
}

pub(in crate::domain::packages::replay) fn read_probe(
  root: &Path,
  release: &Release,
) -> Result<Option<(Probe, String)>> {
  let Some(bytes) = software::optional_probe_bytes(root, EOS_POOL_ROUTE_PROBE_PATH)? else {
    return Ok(None);
  };
  let probe: Probe =
    serde_json::from_slice(&bytes).context("invalid routed EOS qualification probe")?;
  ensure!(
    probe.schema_version == 1 && (1..=software::MAX_CASES).contains(&probe.cases.len()),
    "routed EOS qualification probe requires schema 1 and between 1 and {} cases",
    software::MAX_CASES
  );
  let declared = software::declarations(release)?;
  let mut cases = BTreeSet::new();
  for case in &probe.cases {
    ensure!(
      cases.insert((&case.node_type, &case.input_port)),
      "duplicate routed EOS probe case for {}/{}",
      case.node_type,
      case.input_port
    );
    let node = declared
      .node_types
      .iter()
      .find(|node| {
        node["id"] == case.node_type
          && software::node_lane(node) == Some(software::OwnerLane::EosSoftware)
      })
      .context("routed EOS qualification case selects an undeclared native v1 software node")?;
    ensure!(
      (routed_port(node, "inputs", &case.input_port, SourceKind::MockArm)
        || (super::super::composition::required(release)
          && [SourceKind::Camera, SourceKind::ServiceJoints]
            .iter()
            .any(|kind| routed_port(node, "inputs", &case.input_port, *kind))))
        && software::port_type(node, "outputs", &case.output_port).is_some()
        && node["outputs"].as_array().is_some_and(|ports| {
          ports
            .iter()
            .any(|port| port["name"] == case.output_port && port["data_class"] != "command")
        }),
      "routed EOS qualification case selects incompatible software ports for {}",
      case.node_type
    );
  }
  Ok(Some((probe, digest(&bytes))))
}

pub(in crate::domain::packages::replay) fn targets<'a>(
  flat: &'a Value,
  release: &'a Release,
  probe: Option<&'a Probe>,
) -> Result<Vec<Target<'a>>> {
  let mut targets = Vec::new();
  for candidate in software::admitted_graph(flat, release)? {
    let Some(route) = candidate.route else {
      continue;
    };
    let case = probe
      .and_then(|probe| {
        probe.cases.iter().find(|case| {
          candidate.declared["id"] == case.node_type && route.input_port == case.input_port
        })
      })
      .with_context(|| {
        format!(
          "routed EOS qualification has no archive probe case for {}/{}",
          candidate.path, route.input_port
        )
      })?;
    targets.push(Target {
      path: candidate.path,
      node: candidate.declared,
      case,
      pool: route.pool,
      source: route.source,
      kind: route.kind,
      export: route.export,
    });
  }
  ensure!(
    targets.len() <= software::MAX_CASES,
    "routed EOS qualification graph exceeds the per-owner probe case limit"
  );
  Ok(targets)
}

pub(in crate::domain::packages::replay) fn validate_types(
  paths: &Paths,
  graph: &Value,
  candidate: &VerifiedPackage,
  targets: &[Target<'_>],
) -> Result<()> {
  software::verified_graph_packages(paths, graph, candidate)?;
  let declared = software::declarations(&candidate.release)?;
  for target in targets {
    let output = software::port_type(target.node, "outputs", &target.case.output_port)
      .context("routed EOS witness output type is missing")?;
    let descriptor = declared
      .data_types
      .iter()
      .find(|descriptor| descriptor.id == output)
      .context("routed EOS witness requires a package-owned output type")?;
    let max_witness_bytes = if target.kind == SourceKind::ServiceJoints {
      // Include the wrapper around the largest canonical observation.
      MAX_JOINT_STATE_BYTES + b"{\"observation\":}".len() as u64
    } else {
      MAX_WITNESS_BYTES
    };
    ensure!(
      descriptor.codec == "json_v1" && descriptor.max_payload_bytes <= max_witness_bytes,
      "routed EOS witness requires a JSON output bound no greater than {max_witness_bytes}"
    );
    if target.kind == SourceKind::ServiceJoints {
      let canonical = island_node_sdk::contracts::data_type(JOINT_STATE_TYPE)
        .context("canonical joint-state descriptor is missing")?;
      let schema = &descriptor.schema;
      ensure!(
        schema["type"] == "object"
          && schema["required"] == json!(["observation"])
          && schema["additionalProperties"] == false
          && schema["properties"] == json!({"observation":canonical["schema"]}),
        "routed joint witness output must be a closed record containing the canonical joint_state observation"
      );
    }
    // The EOS worker summarizes these type IDs on its bounded debug-read path.
    ensure!(
      !["image", "audio", "video"]
        .iter()
        .any(|media| output.contains(*media)),
      "routed EOS witness requires an output type that EOS debug-read returns without a media summary"
    );
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  const CAMERA: &str = "eos/primary/hardware/camera/front";
  const EXPORT: &str = "eos/primary/pool/vision/front";
  const TARGET: &str = "eos/primary/software/probe/witness";
  const CAMERA_TYPE: &str = "eos.hardware.camera.device@v0.2";
  const TARGET_TYPE: &str = "eos.software.probe.witness@v0.2";

  fn fixture() -> (Release, Value) {
    let port = json!({
      "name":"frame", "data_type":FRAME_TYPE,"transport":"in_process","delivery_mode":"event",
      "data_class":"image","contract":{"owner":"eos","id":FRAME_TYPE,"version":"0.2"}
    });
    let release: Release = serde_json::from_value(json!({
      "contract":"isos.package@v1","schema_version":"0.2.3","id":"vendor/device",
      "kind":"component","version":"0.2.0","source_commit":"a".repeat(40),
      "assets":[{"os":"linux","arch":"x86_64","url":"https://github.com/vendor/device/releases/download/v0.2.0/bundle.tar.gz","size_bytes":1,"sha256":"b".repeat(64)}],
      "node_contributions":{
        "node_types":[
          {"id":CAMERA_TYPE,"core":"eos","layer":"hardware","outputs":[port],
            "implementation":{"kind":"native_plugin","abi":"isos_node_v2","library":"lib/camera.so"}},
          {"id":TARGET_TYPE,"core":"eos","layer":"software","kind":"software","inputs":[port],
            "outputs":[{"name":"witness","data_type":"vendor.witness@v0.1"}],
            "implementation":{"kind":"native_plugin","abi":"isos_node_v1","library":"lib/witness.so"}}
        ],
        "runtime_services":[{"id":"camera","entrypoint":"bin/service","config_service_type":"native","node_types":[CAMERA_TYPE]}]
      }
    })).unwrap();
    let pin = json!({"id":release.id,"version":release.version});
    let graph = json!({
      "eos_instances":{"primary":{"pools":{"frames":{"kind":"vision","type_id":FRAME_TYPE,"max_sample_bytes":8192,
        "source_node":CAMERA,"source_port":"frame"}}}},
      "nodes":{
        (CAMERA):{"node_type":CAMERA_TYPE,"package":pin,"adapter":{"package":pin,
          "settings":{"service_instance":"native"}}},
        (EXPORT):{"node_type":"eos.pool.vision.export@v0.2",
          "resources":{"data":{"pool":"frames","selection":"newer","access":"copy"}}},
        (TARGET):{"node_type":TARGET_TYPE,"package":pin,"inputs":{"frame":{"node":EXPORT,"output":"data"}}}
      }
    });
    (release, graph)
  }

  #[test]
  fn exact_camera_route_rejects_missing_probe_and_direct_substitution() {
    let (release, graph) = fixture();
    let probe: Probe = serde_json::from_value(json!({"schema_version":1,"cases":[
      {"node_type":TARGET_TYPE,"input_port":"frame","output_port":"witness"}
    ]}))
    .unwrap();
    assert!(
      targets(&graph, &release, None)
        .err()
        .unwrap()
        .to_string()
        .contains("no archive probe case")
    );
    let selected = targets(&graph, &release, Some(&probe)).unwrap();
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].pool, "frames");
    assert_eq!(selected[0].source, CAMERA);
    assert_eq!(selected[0].export, EXPORT);
    assert!(
      software::eos_direct_targets(&graph, &release, None)
        .unwrap()
        .is_empty()
    );

    let mut direct = graph.clone();
    direct["nodes"][TARGET]
      .as_object_mut()
      .unwrap()
      .remove("inputs");
    assert!(targets(&direct, &release, Some(&probe)).unwrap().is_empty());
    assert!(software::eos_direct_targets(&direct, &release, None).is_err());
  }

  #[test]
  fn rejects_latest_unbounded_and_substituted_camera_paths() {
    let (release, mut graph) = fixture();
    graph["nodes"][EXPORT]["resources"]["data"]["selection"] = json!("latest");
    assert!(
      software::admitted_graph(&graph, &release)
        .err()
        .unwrap()
        .to_string()
        .contains("newer selection")
    );
    graph["nodes"][EXPORT]["resources"]["data"]["selection"] = json!("newer");
    graph["eos_instances"]["primary"]["pools"]["frames"]["max_sample_bytes"] =
      json!(MAX_FRAME_BYTES + 1);
    assert!(
      software::admitted_graph(&graph, &release)
        .err()
        .unwrap()
        .to_string()
        .contains("bounded image frame pool")
    );
    graph["eos_instances"]["primary"]["pools"]["frames"]["max_sample_bytes"] =
      json!(MAX_FRAME_BYTES);
    graph["eos_instances"]["primary"]["pools"]["frames"]["source_node"] =
      json!("eos/second/hardware/camera/front");
    assert!(
      software::admitted_graph(&graph, &release)
        .err()
        .unwrap()
        .to_string()
        .contains("same-package ABI v2 service camera")
    );
  }

  #[test]
  fn joint_route_requires_the_matching_same_instance_abi_v2_service_observation() {
    const ARM: &str = "eos/primary/hardware/manipulator/arm";
    const ARM_TYPE: &str = "eos.hardware.manipulator.device@v0.2";
    const JOINT_EXPORT_PATH: &str = "eos/primary/pool/status/joints";
    let (mut release, mut graph) = fixture();
    let declared = release.node_contributions.as_mut().unwrap();
    let port = json!({
      "name":"observation", "data_type":JOINT_STATE_TYPE,"transport":"in_process",
      "delivery_mode":"event","data_class":"observation",
      "contract":{"owner":"eos","id":JOINT_STATE_TYPE,"version":"0.2"}
    });
    declared.node_types[0]["id"] = json!(ARM_TYPE);
    declared.node_types[0]["outputs"] = json!([port]);
    declared.node_types[1]["inputs"] = json!([port]);
    declared.runtime_services[0].node_types = vec![ARM_TYPE.to_owned()];
    let mut arm = graph["nodes"][CAMERA].clone();
    arm["node_type"] = json!(ARM_TYPE);
    graph["nodes"][ARM] = arm;
    graph["nodes"][JOINT_EXPORT_PATH] = json!({
      "node_type":JOINT_EXPORT,
      "resources":{"data":{"pool":"joints","selection":"newer","access":"copy"}}
    });
    graph["nodes"][TARGET]["inputs"] =
      json!({"observation":{"node":JOINT_EXPORT_PATH,"output":"data"}});
    graph["eos_instances"]["primary"]["pools"] = json!({
      "joints":{"kind":"status","type_id":JOINT_STATE_TYPE,"max_sample_bytes":4096,
        "source_node":ARM,"source_port":"observation"}
    });
    let probe: Probe = serde_json::from_value(json!({"schema_version":1,"cases":[
      {"node_type":TARGET_TYPE,"input_port":"observation","output_port":"witness"}
    ]}))
    .unwrap();
    let selected = targets(&graph, &release, Some(&probe)).unwrap();
    assert_eq!(selected.len(), 1);
    assert!(selected[0].kind == SourceKind::ServiceJoints);
    assert_eq!(selected[0].source, ARM);
    assert_eq!(selected[0].export, JOINT_EXPORT_PATH);

    graph["eos_instances"]["primary"]["pools"]["joints"]["source_node"] = json!(CAMERA);
    assert!(
      software::admitted_graph(&graph, &release)
        .err()
        .unwrap()
        .to_string()
        .contains("exact same-package ABI v2 service manipulator")
    );
    graph["eos_instances"]["primary"]["pools"]["joints"]["source_node"] = json!(ARM);
    graph["nodes"][ARM]["adapter"]["settings"]["service_instance"] = json!("other");
    assert!(
      software::admitted_graph(&graph, &release)
        .err()
        .unwrap()
        .to_string()
        .contains("exact same-package ABI v2 service manipulator")
    );
  }
}
