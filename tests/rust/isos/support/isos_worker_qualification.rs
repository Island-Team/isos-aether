//! Exercise the packaged Rust UI worker through the IsOS Workbench boundary.

use super::authoring_metadata;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  fs,
  os::unix::fs::PermissionsExt,
  path::Path,
  process::{Command, Output},
};

const ID: &str = "test/filter";
const VERSION: &str = "0.2.0";
const NODE_PATH: &str = "isos/ui/pkg-test-filter/scale";
const NODE_TYPE: &str = "isos.ui.pkg-test-filter.scale@v0.2";
const PROBE: &str = "qualification/isos-ui.json";

fn read_json(path: &Path) -> Value {
  serde_json::from_slice(&fs::read(path).unwrap_or_else(|error| panic!("{path:?}: {error}")))
    .unwrap_or_else(|error| panic!("{path:?}: {error}"))
}

fn write_json(path: &Path, value: &Value) {
  fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

fn outcome(output: Output, expected_success: bool) -> String {
  let message = format!(
    "{}\n{}",
    String::from_utf8_lossy(&output.stdout),
    String::from_utf8_lossy(&output.stderr),
  );
  assert_eq!(output.status.success(), expected_success, "{message}");
  message
}

#[test]
#[ignore = "requires cached Cargo dependencies, prepared EI and EOS owners, and a loopback-only network namespace"]
fn checked_rust_ui_worker_replays_offline() {
  let links: Value = serde_json::from_str(&outcome(
    Command::new("ip").args(["-j", "link"]).output().unwrap(),
    true,
  ))
  .unwrap();
  assert_eq!(links.as_array().unwrap().len(), 1, "use loopback only");
  assert_eq!(links[0]["ifname"], "lo");

  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let home = root.join("home");
  let checkout = root.join("filter");
  let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../..")
    .canonicalize()
    .unwrap();
  let sdk = repo.join("crates/isos-node-sdk");
  let gh = root.join("fixture-gh");
  let preflight = root.join("preflight");
  fs::write(
    &gh,
    r#"#!/bin/sh
set -eu
[ "$1 $2" = 'release list' ] || exit 92
printf '%s\n' "$1 $2" >> "$TEST_RELEASE_PREFLIGHT"
exit 91
"#,
  )
  .unwrap();
  fs::set_permissions(&gh, fs::Permissions::from_mode(0o700)).unwrap();
  let run = |args: &[&str]| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .args(args)
      .current_dir(root)
      .env("ISOS_HOME", &home)
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_PROFILE")
      .env_remove("ISOS_MODE")
      .env_remove("ISOS_CLI")
      .env("CARGO_NET_OFFLINE", "true")
      .env("CARGO_TARGET_DIR", checkout.join("target"))
      .env("ISOS_GH", &gh)
      .env("TEST_RELEASE_PREFLIGHT", &preflight)
      .env("GIT_CONFIG_GLOBAL", "/dev/null")
      .env("GIT_CONFIG_NOSYSTEM", "1")
      .output()
      .unwrap()
  };
  outcome(run(&["config", "init", "--template", "mock"]), true);
  outcome(
    run(&[
      "pkg",
      "new",
      ID,
      "--interface",
      "isos.ui.external.v1",
      "--sdk-source",
      sdk.to_str().unwrap(),
    ]),
    true,
  );
  fs::copy(repo.join("Cargo.lock"), checkout.join("Cargo.lock")).unwrap();
  outcome(
    run(&[
      "pkg",
      "build",
      "--source",
      checkout.to_str().unwrap(),
      "--output",
      "prepared",
    ]),
    true,
  );
  authoring_metadata::declare(&checkout, "");
  let source_commit = authoring_metadata::commit(&checkout);

  let authored_probe = checkout.join(PROBE);
  let mut probe = read_json(&authored_probe);
  assert_eq!(
    probe,
    json!({"schema_version":1,"cases":[{
      "node_type":NODE_TYPE,
      "input_port":"sample",
      "input":{"value":3},
      "output_port":"scaled",
      "expected_output":{"value":6.0},
      "invalid_input":{"value":"three"},
    }]})
  );
  let mut graph = read_json(&home.join("config/graph-pool/demo.nodes.json"));
  graph["requirements"]["packages"] = json!({ (ID): VERSION });
  graph["nodes"][NODE_PATH] = json!({
    "node_type": NODE_TYPE,
    "package": {"id": ID, "version": VERSION},
    "settings": {"scale": 2},
  });
  let graph_path = root.join("worker.nodes.json");
  write_json(&graph_path, &graph);

  let check = |output: &Path, expected_success: bool| {
    let result = run(&[
      "pkg",
      "check",
      "--source",
      checkout.to_str().unwrap(),
      "--output",
      output.to_str().unwrap(),
      "--version",
      VERSION,
      "--graph",
      graph_path.to_str().unwrap(),
    ]);
    if result.status.success() != expected_success {
      for name in ["build.log", "check.json"] {
        if let Ok(log) = fs::read_to_string(output.join(name)) {
          eprintln!("{name}:\n{log}");
        }
      }
    }
    outcome(result, expected_success)
  };
  let checked = root.join("checked");
  check(&checked, true);
  let release = read_json(&checked.join("release.json"));
  authoring_metadata::assert_metadata(&release, VERSION, &source_commit);
  let store = checked.join("isolated-store/data/state/packages/test/filter/0.2.0");
  assert_eq!(
    fs::read(store.join(PROBE)).unwrap(),
    fs::read(&authored_probe).unwrap()
  );
  assert!(store.join("bin/node").is_file());
  let store_digest = hex::encode(Sha256::digest(
    fs::read(store.join("receipt.json")).unwrap(),
  ));

  let report_path = checked.join("check.json");
  let mut report = read_json(&report_path);
  assert_eq!(report["qualified"], true, "{report}");
  assert_eq!(report["owner_validation"], "passed");
  assert_eq!(report["managed_replay"], "passed");
  let apply = read_json(&checked.join("graph-0/apply.json"));
  let replay = checked.join("graph-0/managed-replay");
  let run_proof = read_json(&replay.join("run.json"));
  let run_id = run_proof["run_id"].as_str().unwrap();
  let receipt = read_json(&replay.join("run-receipt.json"));
  assert_eq!(receipt["run_id"], run_id);
  assert_eq!(receipt["revision"], apply["revision"]);
  assert_eq!(
    receipt["package_inventory"],
    json!([{"id":ID,"version":VERSION,"receipt_sha256":store_digest}]),
  );

  let result = read_json(&replay.join("probe-0-output.json"));
  assert_eq!(result["status"], 200, "{result}");
  assert_eq!(result["reply"]["data"]["payload"], json!({"value":6.0}));
  assert_eq!(result["reply"]["data"]["run_id"], run_id);
  assert_eq!(
    result["reply"]["data"]["active_revision"],
    apply["revision"]
  );
  assert_eq!(result["reply"]["data"]["node_path"], NODE_PATH);
  assert_eq!(result["reply"]["data"]["port"], "scaled");
  for (file, status, code) in [
    ("probe-0-invalid.json", 422, "admission_rejected"),
    ("probe-0-stale.json", 409, "revision_conflict"),
    ("probe-0-after-stop.json", 409, "revision_conflict"),
  ] {
    let denied = read_json(&replay.join(file));
    assert_eq!(denied["status"], status, "{file}: {denied}");
    assert_eq!(denied["reply"]["error"]["code"], code, "{file}: {denied}");
  }
  let stop = read_json(&replay.join("stop.json"));
  assert_eq!(stop["terminal"]["outcome"], "confirmed", "{stop}");
  assert_eq!(stop["terminal"]["run_id"], run_id);
  let status = read_json(&replay.join("status.json"));
  assert_eq!(status["run_id"], run_id);
  assert_eq!(status["active_revision"], apply["revision"]);
  let worker = status["processes"]
    .as_array()
    .unwrap()
    .iter()
    .find(|child| child["node_path"] == NODE_PATH)
    .unwrap_or_else(|| panic!("running IsOS worker missing from status: {status}"));
  assert_eq!(worker["core"], "isos");
  assert_eq!(worker["node_type"], NODE_TYPE);
  assert_eq!(worker["ready"], true);
  assert_eq!(worker["state"], "running");
  assert!(worker["pid"].as_u64().is_some_and(|pid| pid > 0));
  let exit = read_json(&replay.join("child-exit.json"));
  assert_eq!(
    exit["children"],
    json!([{"node_path":NODE_PATH,"pid":worker["pid"],"exited":true,"socket_removed":true}])
  );
  eprintln!(
    "Qualified the exact Rust worker with typed output, stale input rejection and confirmed Stop"
  );

  let args = ["pkg", "release", "--checked", checked.to_str().unwrap()];
  let attestation_path = checked.join("qualification.json");
  let original = fs::read(&attestation_path).unwrap();
  let original_report = fs::read(&report_path).unwrap();
  let mut incomplete = read_json(&attestation_path);
  assert_eq!(
    incomplete["isos_ui_replay"]["probe_sha256"],
    hex::encode(Sha256::digest(fs::read(&authored_probe).unwrap()))
  );
  incomplete
    .as_object_mut()
    .unwrap()
    .remove("isos_ui_replay")
    .unwrap();
  let payload = serde_json::to_vec(&incomplete).unwrap();
  report["qualification_sha256"] = json!(hex::encode(Sha256::digest(&payload)));
  fs::write(&attestation_path, payload).unwrap();
  write_json(&report_path, &report);
  let denied = outcome(run(&args), false);
  assert!(
    denied.contains("checked IsOS UI replay evidence differs"),
    "{denied}"
  );
  assert!(!preflight.exists());
  fs::write(&attestation_path, original).unwrap();
  fs::write(&report_path, original_report).unwrap();

  let stub = outcome(run(&args), false);
  assert!(stub.contains("cannot inspect GitHub releases"), "{stub}");
  assert_eq!(fs::read_to_string(&preflight).unwrap(), "release list\n");
  eprintln!("Checked release required IsOS replay evidence and reached the local preflight stub");

  probe["cases"][0]["expected_output"] = json!({"value":8});
  write_json(&authored_probe, &probe);
  authoring_metadata::commit(&checkout);
  let rejected = root.join("wrong-result");
  check(&rejected, false);
  assert!(!rejected.join("qualification.json").exists());
  let report = read_json(&rejected.join("check.json"));
  assert_eq!(report["owner_validation"], "passed");
  assert!(
    report["managed_replay"]
      .as_str()
      .unwrap()
      .contains("output"),
    "{report}"
  );
  let stop = read_json(&rejected.join("graph-0/managed-replay/stop.json"));
  assert_eq!(stop["terminal"]["outcome"], "confirmed", "{stop}");
  eprintln!("Wrong expected output rejected qualification and still confirmed Stop");
}
