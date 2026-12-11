//! Real CLI checks for portable requirements and read-only informational flags.
use serde_json::{Value, json};
use std::{
  fs,
  path::Path,
  process::{Command, Output},
};

fn isos(home: &Path, args: &[&str]) -> Output {
  Command::new(env!("CARGO_BIN_EXE_isos"))
    .args(args)
    .env("ISOS_HOME", home)
    .env_remove("ISOS_PROFILE")
    .env_remove("ISOS_CONFIG")
    .env_remove("ISOS_MODE")
    .output()
    .unwrap()
}

fn graph() -> Value {
  json!({"version":"0.2.1", "robots":{"robot":{"name":"Test robot"}},
    "eos_instances":{"primary":{"robot_id":"robot"}},"nodes":{},
    "requirements":{"isos_min_inclusive":"0.2.2","isos_max_exclusive":"0.2.3","packages":{}}})
}

#[test]
fn basic_flags_do_not_initialize_home_and_report_same_product_version() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path().join("unused");
  for flag in ["-v", "-V", "--version"] {
    let output = isos(&home, &[flag]);
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
      String::from_utf8(output.stdout).unwrap().trim(),
      "isos 0.2.2"
    );
    assert!(!home.exists());
  }
  for args in [
    vec!["--help"],
    vec!["pkg", "uninstall", "--help"],
    vec!["pkg", "install", "--help"],
    vec!["profile", "--help"],
  ] {
    assert!(isos(&home, &args).status.success());
    assert!(!home.exists());
  }
}

#[test]
fn explicit_requirements_refresh_is_deterministic_and_preserves_product_range() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path().join("home");
  let file = temp.path().join("graph.nodes.json");
  let mut draft = graph();
  draft["requirements"]["isos_min_inclusive"] = json!("0.2.0");
  draft["requirements"]["isos_max_exclusive"] = json!("0.3.0");
  draft["nodes"]["ei/cognition/custom/filter"] = json!({
    "node_type":"ei.cognition.custom.filter@v0.2", "package":{"id":"vendor/filter","version":"1.2.3"}});
  fs::write(&file, serde_json::to_vec(&draft).unwrap()).unwrap();
  let args = ["pkg", "requirements", "--graph", file.to_str().unwrap()];
  let output = isos(&home, &args);
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let bytes = fs::read(&file).unwrap();
  let updated: Value = serde_json::from_slice(&bytes).unwrap();
  assert_eq!(
    updated["requirements"]["packages"],
    json!({"vendor/filter":"1.2.3"})
  );
  assert_eq!(updated["requirements"]["isos_max_exclusive"], "0.3.0");
  assert_eq!(updated["nodes"], draft["nodes"]);
  assert!(isos(&home, &args).status.success());
  assert_eq!(fs::read(&file).unwrap(), bytes);
}

#[test]
fn graph_install_checks_product_version_and_never_rewrites_graph() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path().join("home");
  let file = temp.path().join("graph.nodes.json");
  for compatible in [true, false] {
    let mut draft = graph();
    if !compatible {
      draft["requirements"]["isos_min_inclusive"] = json!("99.0.0");
      draft["requirements"]["isos_max_exclusive"] = json!("100.0.0");
    }
    let bytes = serde_json::to_vec(&draft).unwrap();
    fs::write(&file, &bytes).unwrap();
    for command in [["pkg", "install"], ["pkg", "sync"]] {
      let output = isos(
        &home,
        &[command[0], command[1], "--graph", file.to_str().unwrap()],
      );
      assert_eq!(
        output.status.success(),
        compatible,
        "{}",
        String::from_utf8_lossy(&output.stderr)
      );
      assert_eq!(fs::read(&file).unwrap(), bytes);
      if !compatible {
        assert!(String::from_utf8_lossy(&output.stderr).contains("outside graph requirements"));
      }
    }
  }
}

#[test]
fn graph_install_rejects_conflicting_individual_install_arguments() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path().join("unused");
  for extra in [
    vec!["vendor/filter"],
    vec!["--version", "1.0.0"],
    vec!["--reinstall"],
    vec!["--source", "/tmp/source"],
  ] {
    let mut args = vec!["pkg", "install", "--graph", "/tmp/graph.nodes.json"];
    args.extend(extra);
    let output = isos(&home, &args);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot be used with"));
    assert!(!home.exists());
  }
}

#[test]
fn requirements_refresh_requires_explicit_conversion_of_owner_local_shape() {
  let temp = tempfile::tempdir().unwrap();
  let file = temp.path().join("legacy.nodes.json");
  let bytes = br#"{"version":"0.2.1","robot":{"id":"r","name":"Robot"},"cores":{"isos":{"layers":{}},"ei":{"layers":{}},"eos":{"layers":{}}}}"#;
  fs::write(&file, bytes).unwrap();
  let output = isos(
    &temp.path().join("home"),
    &["pkg", "requirements", "--graph", file.to_str().unwrap()],
  );
  assert!(!output.status.success());
  assert!(String::from_utf8_lossy(&output.stderr).contains("convert the graph"));
  assert_eq!(fs::read(&file).unwrap(), bytes);
}

#[test]
fn unfinished_profile_cutover_blocks_graph_updates() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path().join("home");
  let journal = home.join("config/profile-cutover.json");
  fs::create_dir_all(journal.parent().unwrap()).unwrap();
  fs::write(&journal, b"pending cutover").unwrap();
  let file = temp.path().join("graph.nodes.json");
  let original = serde_json::to_vec(&graph()).unwrap();
  fs::write(&file, &original).unwrap();

  let output = isos(
    &home,
    &["pkg", "requirements", "--graph", file.to_str().unwrap()],
  );
  assert!(!output.status.success());
  assert!(String::from_utf8_lossy(&output.stderr).contains("profile cutover recovery is pending"));
  assert_eq!(fs::read(file).unwrap(), original);
  assert_eq!(fs::read(journal).unwrap(), b"pending cutover");
}
