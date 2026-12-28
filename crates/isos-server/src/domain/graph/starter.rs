//! Create deployment drafts without installing packages or overwriting saved graphs.

use crate::app::config::Paths;
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::{
  fs,
  io::{ErrorKind, Write},
  os::unix::fs::MetadataExt,
  path::{Path, PathBuf},
};

const DEMO: &str = include_str!("../../../../../data/graph-pool/demo.nodes.json");
const DEMO_MUJOCO: &str = include_str!("../../../../../data/graph-pool/demo-mujoco.nodes.json");

const MUJOCO_LAYOUT: &[u8] =
  include_bytes!("../../../../../data/graph-pool/web-ui-demo-mujoco.json");

fn template(bytes: &str, name: &str) -> Result<Value> {
  let mut flat: Value = serde_json::from_str(bytes)?;
  super::hardware_bindings::allocate_draft(&mut flat)?;
  let mut graph = super::graph_contract::to_internal(&flat)?;
  graph["robot"]["id"] = json!(name);
  Ok(graph)
}

pub fn draft(paths: &Paths, name: &str) -> Result<Value> {
  draft_from(paths, name, "demo", DEMO)
}

pub fn mujoco_draft(paths: &Paths, name: &str) -> Result<Value> {
  draft_from(paths, name, "demo-mujoco", DEMO_MUJOCO)
}

fn draft_from(paths: &Paths, name: &str, pool_name: &str, fallback: &str) -> Result<Value> {
  let path = paths.graph_pool_path(pool_name);
  if let Ok(metadata) = fs::symlink_metadata(path.parent().expect("pool path has parent")) {
    anyhow::ensure!(
      metadata.file_type().is_dir(),
      "demo graph pool must be a directory"
    );
  }
  match fs::symlink_metadata(&path) {
    Ok(metadata) => {
      anyhow::ensure!(
        metadata.file_type().is_file() && metadata.nlink() == 1,
        "demo graph must be a regular file with one link"
      );
      anyhow::ensure!(metadata.len() <= 1024 * 1024, "demo graph is too large");
      let bytes =
        fs::read_to_string(&path).with_context(|| format!("read demo graph {}", path.display()))?;
      template(&bytes, name).with_context(|| format!("invalid demo graph {}", path.display()))
    }
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => template(fallback, name),
    Err(error) => Err(error).with_context(|| format!("inspect demo graph {}", path.display())),
  }
}

pub fn mock_draft(name: &str) -> Result<Value> {
  template(
    include_str!("../../../../../tests/fixtures/graph/mock-control.nodes.json"),
    name,
  )
}

#[cfg(test)]
pub fn test_draft(paths: &Paths, name: &str) -> Result<Value> {
  let preset: toml::Value = toml::from_str(include_str!(
    "../../../../../tests/fixtures/graph/mock-starter.toml"
  ))?;
  let flat = serde_json::to_value(preset)?;
  let mut graph = super::graph_contract::to_internal(&flat)?;
  graph["robot"]["id"] = json!(name);
  let _ = paths;
  Ok(graph)
}

#[cfg(test)]
pub fn test_draft_flat(paths: &Paths, name: &str) -> Result<Value> {
  Ok(super::graph_contract::to_flat(&test_draft(paths, name)?)?)
}

pub fn draft_flat(paths: &Paths, name: &str) -> Result<Value> {
  Ok(super::graph_contract::to_flat(&draft(paths, name)?)?)
}

fn selected_draft(paths: &Paths, deployment: &str, selected: &str) -> Result<Value> {
  match selected {
    "mock" => mock_draft(deployment),
    "demo-mujoco" => mujoco_draft(paths, deployment),
    _ => draft(paths, deployment),
  }
}

/// Save a new named draft while preserving any existing pool file.
pub(crate) fn create_named_draft(
  paths: &Paths,
  deployment: &str,
  name: &str,
  template: &str,
) -> Result<String> {
  let draft = selected_draft(paths, deployment, template)?;
  let bytes = serde_json::to_vec_pretty(&super::graph_contract::to_flat(&draft)?)?;
  crate::domain::packages::graphs::import(paths, name, &bytes)?;
  Ok(super::graph_contract::revision(&bytes))
}

pub fn init(paths: &Paths, name: &str) -> Result<PathBuf> {
  init_template(paths, name, "demo")
}

pub fn init_template(paths: &Paths, name: &str, selected: &str) -> Result<PathBuf> {
  let path = if selected == "demo-mujoco" {
    paths.graph_pool_path(selected)
  } else {
    paths.node_graph_path(name)
  };
  if !path.exists() {
    anyhow::ensure!(
      selected == "demo-mujoco" || !paths.graph_binding_path(name).exists(),
      "bound graph pool file is missing; choose a new pool file before saving"
    );
    let draft = selected_draft(paths, name, selected)?;
    let bytes = serde_json::to_vec_pretty(&super::graph_contract::to_flat(&draft)?)?;
    write_missing_pool_file(&path, &bytes)?;
  }
  for (graph, bytes) in [("demo", DEMO), ("demo-mujoco", DEMO_MUJOCO)] {
    write_missing_pool_file(&paths.graph_pool_path(graph), bytes.as_bytes())?;
  }
  write_missing_pool_file(
    &paths
      .graph_pool_path("demo-mujoco")
      .with_file_name("web-ui-demo-mujoco.json"),
    MUJOCO_LAYOUT,
  )?;
  Ok(path)
}

fn write_missing_pool_file(path: &Path, bytes: &[u8]) -> Result<()> {
  match fs::symlink_metadata(path) {
    Ok(_) => return Ok(()),
    Err(error) if error.kind() == ErrorKind::NotFound => {}
    Err(error) => return Err(error.into()),
  }
  let parent = path.parent().context("graph pool has no parent")?;
  fs::create_dir_all(parent)?;
  anyhow::ensure!(
    fs::symlink_metadata(parent)?.is_dir(),
    "unsafe graph pool directory"
  );
  let mut staged = tempfile::NamedTempFile::new_in(parent)?;
  staged.write_all(bytes)?;
  staged.as_file().sync_all()?;
  match staged.persist_noclobber(path) {
    Ok(_) => fs::File::open(parent)?.sync_all()?,
    Err(error) if error.error.kind() == ErrorKind::AlreadyExists => {}
    Err(error) => return Err(error.error.into()),
  }
  Ok(())
}

pub fn revision(path: &Path) -> Result<String> {
  use sha2::{Digest, Sha256};
  Ok(hex::encode(Sha256::digest(fs::read(path)?)))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn paths(temp: &tempfile::TempDir) -> Paths {
    Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    }
  }

  #[test]
  fn default_graph_selection_requires_explicit_mujoco_binding() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(&temp);
    crate::app::config::atomic_write(
      &paths.graph_pool_path("demo-mujoco"),
      include_bytes!("../../../../../data/graph-pool/demo-mujoco.nodes.json"),
    )
    .unwrap();
    assert_eq!(paths.bound_graph_name("default"), "demo");
    assert!(draft(&paths, "default").is_ok());
    std::os::unix::fs::symlink("missing.nodes.json", paths.graph_pool_path("demo")).unwrap();
    assert_eq!(paths.default_graph_name(), "demo");
    assert!(draft(&paths, "default").is_err());
  }

  #[test]
  fn demo_draft_reads_disk_edits_and_rejects_conflicts_without_bundled_fallback() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(&temp);
    let mut demo = draft_flat(&paths, "default").unwrap();
    let path = paths.graph_pool_path(paths.default_graph_name());
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    demo["nodes"]["isos/ui/button/trigger"]["label"] = json!("Edited");
    fs::write(&path, serde_json::to_vec(&demo).unwrap()).unwrap();
    let loaded = draft_flat(&paths, "robot-a").unwrap();
    assert_eq!(loaded["nodes"], demo["nodes"]);
    demo["nodes"]["isos/ui/button/trigger"]["label"] = json!("Edited again");
    fs::write(&path, serde_json::to_vec(&demo).unwrap()).unwrap();
    assert_eq!(
      draft_flat(&paths, "robot-a").unwrap()["nodes"],
      demo["nodes"]
    );
    fs::write(
      &path,
      "<<<<<<< HEAD\nconflicted demo\n=======\n>>>>>>> branch",
    )
    .unwrap();
    assert!(draft_flat(&paths, "robot-a").is_err());
    assert!(
      fs::read_to_string(&path)
        .unwrap()
        .starts_with("<<<<<<< HEAD")
    );
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(temp.path().join("missing"), &path).unwrap();
    assert!(draft_flat(&paths, "robot-a").is_err());
  }

  #[test]
  fn mujoco_demo_routes_agent_pool_and_free_view() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(&temp);
    let graph =
      super::super::graph_contract::to_flat(&mujoco_draft(&paths, "robot-a").unwrap()).unwrap();
    assert_eq!(graph["robot"]["id"], "robot-a");
    assert_eq!(
      graph["robot"]["profile_node"],
      "eos/primary/pool/status/profile"
    );
    let nodes = graph["nodes"].as_object().unwrap();
    let canonical: Value = serde_json::from_str(include_str!(
      "../../../../../data/graph-pool/demo-mujoco.nodes.json"
    ))
    .unwrap();
    assert_eq!(graph["nodes"], canonical["nodes"]);
    assert!(
      !nodes
        .values()
        .any(|node| node["node_type"] == "eos.hardware.mock.arm@v0.2")
    );
    assert_eq!(
      nodes["ei/cognition/context/environment"]["inputs"],
      json!({
        "hear_text":{"node":"isos/ui/text/speak_text","output":"text"},
        "snapshot":{"node":"ei/cognition/context/observations","output":"snapshot"},
        "image":{"node":"ei/cognition/context/observations","output":"image"},
        "memory":{"node":"ei/mission/memory/history","output":"context"},
        "skill_context":{"node":"ei/mission/memory/skill","output":"context"}
      })
    );
    assert_eq!(
      nodes["ei/mission/command/execute"]["inputs"],
      json!({
        "snapshot":{"node":"eos/primary/pool/status/status","output":"snapshot"}
      })
    );
    assert_eq!(
      nodes["eos/primary/pool/vision/model_image"]["resources"]["data"]["pool"],
      "agent_image_0"
    );
    assert_eq!(
      graph["eos_instances"]["primary"]["pools"]["agent_image_0"]["source_node"],
      "eos/primary/pool/ingest/agent_image_0"
    );
    for (name, pool) in graph["eos_instances"]["primary"]["pools"]
      .as_object()
      .unwrap()
    {
      let writer_path = format!("eos/primary/pool/ingest/{name}");
      assert_eq!(pool["source_node"], writer_path);
      assert_eq!(pool["source_port"], "data");
      assert_eq!(
        nodes[&writer_path]["node_type"],
        "eos.pool.ingest.writer@v0.2"
      );
      assert!(
        nodes[&writer_path]["inputs"]["data"]["node"]
          .as_str()
          .unwrap()
          .starts_with("eos/primary/hardware/")
      );
    }
    assert_eq!(
      nodes["ei/cognition/model/openai_1"]["node_type"],
      "ei.cognition.model.openai@v0.2"
    );
    assert_eq!(
      nodes["ei/cognition/model/openai_1"]["inputs"]["request"],
      json!([{"node":"ei/cognition/context/environment","output":"request"}])
    );
    assert_eq!(
      nodes["ei/mission/decision/mission"]["inputs"]["result"],
      json!([{"node":"ei/cognition/model/openai_1","output":"result"}])
    );
    assert!(!nodes.contains_key("eos/primary/interface/ingress/command"));
    assert!(!nodes.contains_key("ei/cognition/model/parse"));
    assert_eq!(
      nodes["eos/primary/dispatcher/parts/control"]["inputs"]["step"],
      json!({"node":"ei/mission/command/execute","output":"step"})
    );
    for part in nodes["eos/primary/dispatcher/parts/control"]["settings"]["parts"]
      .as_array()
      .unwrap()
    {
      let hardware = part["hardware_node"].as_str().unwrap();
      let input = part["hardware_input"].as_str().unwrap();
      assert_eq!(
        nodes[hardware]["inputs"][input],
        json!({"node":"eos/primary/dispatcher/parts/control","output":part["port"]})
      );
    }
    assert_eq!(
      nodes["isos/ui/monitor/camera_0"]["inputs"]["frame"]["node"],
      "eos/primary/pool/vision/spectator_0"
    );
    assert_eq!(
      nodes
        .values()
        .filter(|node| node["node_type"] == "isos.ui.monitor.camera@v0.2")
        .count(),
      1
    );
    assert_eq!(
      nodes["eos/primary/hardware/camera/spectator_0_control"]["inputs"]["control"],
      json!({"node":"isos/ui/monitor/camera_0","output":"control"})
    );
    assert!(nodes["eos/primary/hardware/camera/free"]["inputs"]["control"].is_null());
    assert!(!nodes.contains_key("isos/ui/control/free_camera"));
    assert!(!paths.node_graph_path("robot-a").exists());
    assert_eq!(
      crate::domain::packages::collect_pins(
        &super::super::graph_contract::to_internal(&graph).unwrap()
      )
      .unwrap()
      .len(),
      1
    );
  }

  #[test]
  fn mock_fixture_has_three_cores_control_chain_and_status_pool() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(&temp);
    paths.prepare().unwrap();
    let graph = test_draft(&paths, "robot-a").unwrap();
    assert_eq!(graph["version"], "0.3.1");
    assert_eq!(graph["robot"]["id"], "robot-a");
    assert_eq!(graph["cores"].as_object().unwrap().len(), 3);
    let expected = [
      (
        "/cores/isos/layers/ui/groups/button/nodes/trigger/node_type",
        "isos.ui.button.trigger@v0.2",
      ),
      (
        "/cores/ei/layers/system/groups/transfer/nodes/trigger/node_type",
        "ei.system.transfer.trigger@v0.2",
      ),
      (
        "/eos_instances/primary/layers/skill/groups/demo/nodes/joint_position/node_type",
        "eos.skill.demo.joint_position@v0.2",
      ),
      (
        "/eos_instances/primary/layers/dispatcher/groups/parts/nodes/control/node_type",
        "eos.dispatcher.parts.part@v0.2",
      ),
      (
        "/eos_instances/primary/layers/hardware/groups/mock/nodes/arm/node_type",
        "eos.hardware.mock.arm@v0.2",
      ),
      (
        "/eos_instances/primary/layers/hardware/groups/status/nodes/arm/node_type",
        "eos.hardware.status.pool@v0.2",
      ),
    ];
    for (path, node_type) in expected {
      assert_eq!(graph.pointer(path).and_then(Value::as_str), Some(node_type));
    }
    let dispatcher = &graph["eos_instances"]["primary"]["layers"]["dispatcher"]["groups"]["parts"]
      ["nodes"]["control"];
    assert_eq!(
      dispatcher["settings"],
      json!({"hardware_node":"eos/primary/hardware/mock/arm","hardware_input":"command","input_mode":"direct"})
    );
    assert_eq!(
      dispatcher["inputs"]["command"]["node"],
      "eos/primary/skill/demo/joint_position"
    );
    assert_eq!(dispatcher["inputs"]["command"]["output"], "command");
    assert_eq!(
      graph["eos_instances"]["primary"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["arm"]["inputs"]
        ["command"],
      json!({"node":"eos/primary/dispatcher/parts/control","output":"command"})
    );
    assert_eq!(
      graph["eos_instances"]["primary"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["arm"]["joint_names"]
        .as_array()
        .unwrap()
        .len(),
      6
    );
    assert_eq!(
      graph["cores"]["ei"]["layers"]["system"]["groups"]["transfer"]["nodes"]["trigger"]["inputs"]
        ["activation"]["node"],
      "isos/ui/button/trigger"
    );
    let observer = &graph["eos_instances"]["primary"]["layers"]["hardware"]["groups"]["mock"]["nodes"]
      ["arm_observer"];
    assert_eq!(observer["node_type"], "eos.hardware.mock.arm_observer@v0.2");
    assert!(observer.get("inputs").is_none());
    let pool =
      &graph["eos_instances"]["primary"]["layers"]["hardware"]["groups"]["status"]["nodes"]["arm"];
    assert_eq!(
      pool["settings"],
      json!({"source_node":"eos/primary/hardware/mock/arm_observer","source_port":"observation","max_age_ms":100})
    );
    assert!(pool.get("inputs").is_none());
    let eos = crate::domain::graph::multi_eos::eos_owner_projection(&graph, "primary").unwrap();
    assert_eq!(
      eos["cores"]["eos"]["layers"]["hardware"]["groups"]["status"]["nodes"]["arm"]["settings"]["source_node"],
      "eos/hardware/mock/arm_observer"
    );
    assert!(graph["cores"]["ei"]["layers"].get("cognition").is_none());
  }

  #[test]
  fn mock_example_extends_the_mock_fixture_with_builtin_cognition() {
    let temp = tempfile::tempdir().unwrap();
    let expected = test_draft(&paths(&temp), "default").unwrap();
    let saved_flat: Value = serde_json::from_str(include_str!(concat!(
      env!("CARGO_MANIFEST_DIR"),
      "/../../tests/fixtures/graph/mock-control.nodes.json"
    )))
    .unwrap();
    let saved = crate::domain::graph::graph_contract::to_internal(&saved_flat).unwrap();
    assert!(
      crate::domain::packages::collect_pins(&saved)
        .unwrap()
        .is_empty()
    );
    assert!(
      !saved_flat["nodes"]
        .as_object()
        .unwrap()
        .values()
        .any(|node| node.get("package").is_some())
    );
    let model = &saved["cores"]["ei"]["layers"]["cognition"]["groups"]["model"]["nodes"]["openai"];
    assert_eq!(model["node_type"], "ei.cognition.model.openai@v0.2");
    assert_eq!(
      model["inputs"]["request"],
      json!({"node":"ei/cognition/context/compiler","output":"model_input"})
    );
    assert!(model["settings"].get("model").is_none());
    let translator =
      &saved["cores"]["ei"]["layers"]["cognition"]["groups"]["output"]["nodes"]["translator"];
    assert_eq!(
      translator["node_type"],
      "ei.cognition.output.translator@v0.2"
    );
    let mut generic = saved.clone();
    generic
      .pointer_mut("/cores/ei/layers")
      .unwrap()
      .as_object_mut()
      .unwrap()
      .remove("cognition");
    generic["robot"] = expected["robot"].clone();
    assert_eq!(generic, expected);
    let count = saved["cores"]
      .as_object()
      .unwrap()
      .values()
      .flat_map(|core| core["layers"].as_object().unwrap().values())
      .flat_map(|layer| layer["groups"].as_object().unwrap().values())
      .map(|group| group["nodes"].as_object().unwrap().len())
      .sum::<usize>();
    assert_eq!(
      count
        + saved["eos_instances"]["primary"]["layers"]
          .as_object()
          .unwrap()
          .values()
          .flat_map(|layer| layer["groups"].as_object().unwrap().values())
          .map(|group| group["nodes"].as_object().unwrap().len())
          .sum::<usize>(),
      11
    );
  }

  #[test]
  fn demo_fixture_has_control_chain_and_independent_status_pool() {
    let path =
      Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/graph/demo-only.nodes.json");
    let graph: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let instances = super::super::graph_contract::instances(&graph);
    assert_eq!(instances.len(), 7);
    assert_eq!(
      instances
        .iter()
        .map(|instance| instance.node["inputs"]
          .as_object()
          .map_or(0, |inputs| inputs.len()))
        .sum::<usize>(),
      4
    );
    assert!(
      instances
        .iter()
        .all(|instance| !instance.path.contains("arm_status"))
    );
    let pool = &graph["cores"]["eos"]["layers"]["hardware"]["groups"]["status"]["nodes"]["arm"];
    assert_eq!(pool["node_type"], "eos.hardware.status.pool@v0.2");
    assert_eq!(
      pool["settings"]["source_node"],
      "eos/hardware/mock/arm_observer"
    );
    assert!(pool.get("inputs").is_none());
  }

  #[test]
  fn init_populates_both_bundled_graphs_and_preserves_local_edits() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(&temp);
    let demo = paths.graph_pool_path("demo");
    let mujoco = paths.graph_pool_path("demo-mujoco");

    assert_eq!(init(&paths, "default").unwrap(), demo);
    assert!(demo.is_file());
    assert_eq!(fs::read(&mujoco).unwrap(), DEMO_MUJOCO.as_bytes());
    assert_eq!(paths.bound_graph_name("default"), "demo");

    fs::write(&demo, b"local demo edits").unwrap();
    fs::remove_file(&mujoco).unwrap();
    init(&paths, "default").unwrap();
    assert_eq!(fs::read(&demo).unwrap(), b"local demo edits");
    assert_eq!(fs::read(&mujoco).unwrap(), DEMO_MUJOCO.as_bytes());

    fs::write(&mujoco, b"local MuJoCo edits").unwrap();
    init(&paths, "default").unwrap();
    assert_eq!(fs::read(mujoco).unwrap(), b"local MuJoCo edits");
  }

  #[test]
  fn init_preserves_existing_authored_graph() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(&temp);
    paths.prepare().unwrap();
    let path = init(&paths, "robot-a").unwrap();
    let graph: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let canonical: Value = serde_json::from_str(include_str!(
      "../../../../../data/graph-pool/demo.nodes.json"
    ))
    .unwrap();
    assert_eq!(graph["nodes"], canonical["nodes"]);
    fs::write(&path, "authored").unwrap();
    assert_eq!(init(&paths, "robot-a").unwrap(), path);
    assert_eq!(fs::read_to_string(path).unwrap(), "authored");
  }

  #[test]
  fn unrelated_json_does_not_block_current_graph_init() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths(&temp);
    paths.prepare().unwrap();
    let other = paths.config.join("deployments/robot-a.json");
    fs::create_dir_all(other.parent().unwrap()).unwrap();
    fs::write(&other, b"unrelated data").unwrap();
    assert_eq!(
      init(&paths, "robot-a").unwrap(),
      paths.node_graph_path("robot-a")
    );
    assert_eq!(fs::read(&other).unwrap(), b"unrelated data");
  }
}
