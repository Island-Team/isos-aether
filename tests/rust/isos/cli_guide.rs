use std::process::Command;

fn isos(home: &std::path::Path, args: &[&str]) -> std::process::Output {
  Command::new(env!("CARGO_BIN_EXE_isos"))
    .args(args)
    .env("ISOS_HOME", home)
    .env("XDG_CONFIG_HOME", home.join("xdg-config"))
    .env_remove("ISOS_CONFIG")
    .env_remove("ISOS_MODE")
    .output()
    .expect("run IsOS CLI")
}

#[test]
fn failed_cli_apply_is_the_manager_scope_anchor_but_validate_is_not() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path().join("home");
  let path = temp.path().join("invalid.json");
  std::fs::write(&path, br#"{"version":"2.0.0","cores":{}}"#).unwrap();
  let name = path.to_str().unwrap();
  assert!(!isos(&home, &["config", "validate", name]).status.success());
  let before = isos(&home, &["logs", "all", "--current", "--format", "jsonl"]);
  assert!(before.status.success());
  let before_lines: Vec<serde_json::Value> = before
    .stdout
    .split(|byte| *byte == b'\n')
    .filter(|line| !line.is_empty())
    .map(|line| serde_json::from_slice(line).unwrap())
    .collect();
  assert!(
    before_lines
      .iter()
      .any(|line| line["event_code"] == "command_failed")
  );
  assert!(
    !before_lines
      .iter()
      .any(|line| line["event_code"] == "deployment_preflight_failed")
  );
  assert!(!isos(&home, &["config", "apply", name]).status.success());
  let after = isos(
    &home,
    &[
      "logs",
      "all",
      "--current",
      "--level",
      "error",
      "--format",
      "jsonl",
    ],
  );
  assert!(
    after.status.success(),
    "{}",
    String::from_utf8_lossy(&after.stderr)
  );
  let after_lines: Vec<serde_json::Value> = after
    .stdout
    .split(|byte| *byte == b'\n')
    .filter(|line| !line.is_empty())
    .map(|line| serde_json::from_slice(line).unwrap())
    .collect();
  let failure = after_lines
    .iter()
    .find(|line| line["event_code"] == "deployment_preflight_failed")
    .unwrap();
  assert_eq!(failure["source"], "isos.runtime.isos.event@aether-v0.2.3");
  let readable = isos(&home, &["logs", "all", "--current", "--level", "error"]);
  assert!(readable.status.success());
  let text = String::from_utf8(readable.stdout).unwrap();
  assert!(text.contains("@IsOS-aether-v0.2.3[ERROR]["));
  assert!(!text.contains('\u{1b}'));

  let status = isos(&home, &["status", "--json"]);
  assert!(status.status.success());
  let body: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
  assert_eq!(body["run_id_state"], "none");
}

#[test]
fn help_prints_quick_start_without_creating_home() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path().join("isos-home");
  let output = isos(&home, &["--help"]);
  assert!(output.status.success());
  let stdout = String::from_utf8(output.stdout).unwrap();
  assert!(stdout.contains("workbench"));
  assert!(stdout.contains("dev"));
  assert!(stdout.contains("product"));
  assert!(!home.exists());
  for args in [&["status"][..], &["status", "--json"][..]] {
    let status = isos(&home, args);
    assert!(
      status.status.success(),
      "{}",
      String::from_utf8_lossy(&status.stderr)
    );
    assert!(!home.exists());
  }
  assert!(isos(&home, &["--version"]).status.success());
  assert!(!home.exists());
  assert!(
    isos(&home, &["--generate-completion", "bash"])
      .status
      .success()
  );
  assert!(!home.exists());
}

#[test]
fn status_offers_the_software_demo() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let fresh = isos(home, &["status"]);
  assert!(String::from_utf8_lossy(&fresh.stdout).contains("graph new first-run"));
  assert!(isos(home, &["config", "init"]).status.success());
  let saved = isos(home, &["status"]);
  assert!(String::from_utf8_lossy(&saved.stdout).contains("graph check demo"));
}

#[test]
fn command_logging_keeps_the_explicit_deployment() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path().join("home");
  assert!(
    isos(
      &home,
      &[
        "--deployment",
        "practice",
        "config",
        "init",
        "--template",
        "mock"
      ]
    )
    .status
    .success()
  );
  let state = home.join("data/isos/state/logging");
  assert!(state.join("practice").is_dir());
  assert!(!state.join("default").exists());
}

#[test]
fn init_prints_mode_without_starting_manager() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path().join("isos-home");
  let output = isos(&home, &["init", "--mode", "dev"]);
  assert!(output.status.success());
  let stdout = String::from_utf8(output.stdout).unwrap();
  assert!(stdout.contains("editable graph:"));
  assert!(stdout.contains("Launch mode: dev"));
  assert!(stdout.contains("isos doctor"));
  assert!(home.join("config/graph-pool/demo.nodes.json").exists());
  assert_eq!(
    std::fs::read_to_string(home.join("config/isos.toml")).unwrap(),
    "[launch]\nmode = \"dev\"\n"
  );
  assert!(!home.join("data/isos/run/manager.sock").exists());
}

#[test]
fn product_init_mentions_configured_builds_without_starting_manager() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path().join("isos-home");
  let output = isos(&home, &["init", "--mode", "product"]);
  assert!(output.status.success());
  let stdout = String::from_utf8(output.stdout).unwrap();
  assert!(stdout.contains("ISOS_AETHER_BIN_DIR"));
  assert!(stdout.contains("ISOSUI_DIST_DIR"));
  assert_eq!(
    std::fs::read_to_string(home.join("config/isos.toml")).unwrap(),
    "[launch]\nmode = \"product\"\n"
  );
  assert!(stdout.contains("isos doctor"));
  assert!(!home.join("data/isos/run/manager.sock").exists());
}

#[test]
fn doctor_reports_local_readiness_as_json() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path().join("isos-home");
  let machine = isos(&home, &["doctor"]);
  assert!(machine.status.success());
  let report: serde_json::Value = serde_json::from_slice(&machine.stdout).unwrap();
  assert_eq!(report["manager"], "stopped");
  assert!(report.get("graph").is_none());
  assert!(report.get("owners").is_none());
  assert_eq!(report["mode"], "product");
  assert_eq!(report["interfaces"]["product_version"], "0.2.3");
  assert_eq!(report["interfaces"]["target_graph_format"], "0.2.1");
}

#[test]
fn mock_example_validates_through_current_owner_interfaces() {
  let temp = tempfile::tempdir().unwrap();
  let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
  let binary = std::path::Path::new(env!("CARGO_BIN_EXE_isos"));
  let graph = root.join("tests/fixtures/graph/mock-control.nodes.json");
  let before = std::fs::read(&graph).unwrap();
  let result = Command::new(binary)
    .args(["config", "validate", graph.to_str().unwrap()])
    .env("ISOS_HOME", temp.path())
    .env("ISOS_AETHER_BIN_DIR", binary.parent().unwrap())
    .env("ISOS_EI_BIN_DIR", root.join("ei/bin"))
    .env_remove("ISOS_CONFIG")
    .output()
    .unwrap();
  assert!(
    result.status.success(),
    "{}",
    String::from_utf8_lossy(&result.stderr)
  );
  assert_eq!(std::fs::read(&graph).unwrap(), before);
}

#[test]
fn init_preserves_the_software_demo_when_creating_the_mujoco_demo() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  assert!(isos(home, &["config", "init"]).status.success());
  let path = home.join("config/graph-pool/demo.nodes.json");
  let bytes = std::fs::read(&path).unwrap();
  let graph: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
  assert_eq!(graph["eos_instances"], serde_json::json!({}));
  assert!(graph["nodes"]["isos/ui/button/trigger"].is_object());

  assert!(
    isos(home, &["config", "init", "--template", "demo-mujoco"])
      .status
      .success()
  );
  assert_eq!(std::fs::read(&path).unwrap(), bytes);
  let mujoco = home.join("config/graph-pool/demo-mujoco.nodes.json");
  let graph: serde_json::Value = serde_json::from_slice(&std::fs::read(&mujoco).unwrap()).unwrap();
  assert_eq!(
    graph["requirements"]["packages"]["island/mujoco-sim"],
    "source"
  );

  let rejected = isos(home, &["config", "validate", mujoco.to_str().unwrap()]);
  assert!(!rejected.status.success());
  assert_eq!(std::fs::read(path).unwrap(), bytes);
  assert!(!home.join("data/isos/run/manager.sock").exists());
}

#[test]
fn package_config_check_rejects_stale_selection_before_reading_the_package() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path().join("home");
  assert!(isos(&home, &["init", "--mode", "dev"]).status.success());

  let checked = isos(
    &home,
    &[
      "pkg",
      "config",
      "check",
      "test/missing@0.2.3",
      "--graph",
      "demo",
      "--graph-revision",
      &"a".repeat(64),
    ],
  );
  assert!(!checked.status.success());
  assert!(
    String::from_utf8_lossy(&checked.stderr).contains("graph pool revision changed"),
    "{}",
    String::from_utf8_lossy(&checked.stderr)
  );
}

#[test]
fn canonical_datatypes_are_inspectable_without_a_deployment() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path().join("uninitialized");
  let id = "joint_state@v0.2";
  let list = isos(&home, &["type", "list", "--json"]);
  assert!(list.status.success());
  let ids: Vec<String> = serde_json::from_slice(&list.stdout).unwrap();
  assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
  assert!(ids.iter().any(|entry| entry == id));

  let info = isos(&home, &["type", "info", id]);
  assert!(info.status.success());
  let descriptor: serde_json::Value = serde_json::from_slice(&info.stdout).unwrap();
  assert_eq!(
    descriptor,
    island_node_sdk::contracts::data_type(id).unwrap()
  );

  let missing = isos(&home, &["type", "info", "joint_state"]);
  assert!(!missing.status.success());
  assert!(String::from_utf8_lossy(&missing.stderr).contains("unknown canonical datatype"));
}

#[test]
fn package_scaffolding_rejects_the_old_language_flag() {
  let temp = tempfile::tempdir().unwrap();
  let checkout = temp.path().join("checkout");
  let output = isos(
    temp.path(),
    &[
      "pkg",
      "new",
      "test/counter",
      "--language",
      "rust",
      "--output",
      checkout.to_str().unwrap(),
    ],
  );
  assert!(!output.status.success());
  assert!(String::from_utf8_lossy(&output.stderr).contains("--language"));
  assert!(!checkout.exists());
}
