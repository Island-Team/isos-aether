//! Checked publication for a native C++ node through its actual EOS owner.

#[path = "eos_status_route_qualification.rs"]
mod eos_status_route_qualification;

use super::{authoring_metadata, success};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  fs,
  os::unix::fs::PermissionsExt,
  path::Path,
  process::{Command, Output},
};

const PACKAGE: &str = "test/counter";
const VERSION: &str = "0.2.0";
const NODE_TYPE: &str = "eos.software.pkg-test-counter.count@v0.2";
const NODE_PATH: &str = "eos/primary/software/pkg-test-counter/counter";

fn read_json(path: &Path) -> Value {
  serde_json::from_slice(&fs::read(path).unwrap_or_else(|error| panic!("{path:?}: {error}")))
    .unwrap_or_else(|error| panic!("{path:?}: {error}"))
}

fn failure(output: Output) -> String {
  let message = format!(
    "{}\n{}",
    String::from_utf8_lossy(&output.stdout),
    String::from_utf8_lossy(&output.stderr)
  );
  assert!(!output.status.success(), "{message}");
  message
}

#[test]
#[ignore = "requires a C++ toolchain, prepared EOS and EI owners and a loopback-only network namespace"]
fn checked_cpp_node_replays_through_the_selected_eos_owner_offline() {
  let links: Vec<Value> = serde_json::from_slice(&success(
    Command::new("ip").args(["-j", "link"]).output().unwrap(),
  ))
  .unwrap();
  assert_eq!(links.len(), 1, "run in a loopback-only network namespace");
  assert_eq!(links[0]["ifname"], "lo");

  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let home = root.join("home");
  let gh = root.join("fixture-gh");
  let preflight = root.join("preflight");
  fs::write(
    &gh,
    "#!/bin/sh\nset -eu\n[ \"$1 $2\" = 'release list' ] || exit 92\nprintf '%s\\n' \"$1 $2\" >> \"$TEST_RELEASE_PREFLIGHT\"\nexit 91\n",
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
      .env("ISOS_GH", &gh)
      .env("TEST_RELEASE_PREFLIGHT", &preflight)
      .env("GIT_CONFIG_GLOBAL", "/dev/null")
      .env("GIT_CONFIG_NOSYSTEM", "1")
      .output()
      .unwrap()
  };
  success(run(&["config", "init", "--template", "mock"]));
  success(run(&[
    "pkg",
    "new",
    PACKAGE,
    "--interface",
    "isos_node_v1",
    "--with-proto",
  ]));
  success(run(&[
    "proto",
    "generate",
    "--source",
    "counter",
    "--write-lock",
  ]));
  let checkout = root.join("counter");
  authoring_metadata::declare(&checkout, "");
  let source_commit = authoring_metadata::commit(&checkout);

  let mut graph = read_json(&home.join("config/graph-pool/demo.nodes.json"));
  assert_eq!(graph["requirements"]["packages"], json!({}));
  graph["nodes"][NODE_PATH] = json!({
    "node_type": NODE_TYPE,
    "label": "C++ qualification counter",
    "package": {"id": PACKAGE, "version": VERSION},
    "debug_inputs": ["sample"],
  });
  graph["requirements"]["packages"] = json!({ (PACKAGE): VERSION });
  let graph_path = root.join("counter.nodes.json");
  let check = |output: &Path, graph: &Value| {
    fs::write(&graph_path, serde_json::to_vec_pretty(graph).unwrap()).unwrap();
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
    if !result.status.success()
      && let Ok(log) = fs::read_to_string(output.join("build.log"))
    {
      eprintln!("Package build log:\n{log}");
    }
    result
  };
  let checked = root.join("checked");
  success(check(&checked, &graph));
  let report_path = checked.join("check.json");
  let report = read_json(&report_path);
  assert_eq!(report["qualified"], true, "{report}");
  assert_eq!(report["native_abi"], "passed");
  assert_eq!(report["owner_validation"], "passed");
  assert_eq!(report["managed_replay"], "passed");
  authoring_metadata::assert_metadata(
    &read_json(&checked.join("release.json")),
    VERSION,
    &source_commit,
  );
  assert!(read_json(&checked.join("qualification.json"))["eos_software_replay"].is_object());

  let replay = checked.join("graph-0/managed-replay");
  let run_evidence = read_json(&replay.join("run.json"));
  let receipt = read_json(&replay.join("run-receipt.json"));
  let run_id = run_evidence["run_id"].as_str().unwrap();
  let digest = hex::encode(Sha256::digest(
    fs::read(checked.join("isolated-store/data/state/packages/test/counter/0.2.0/receipt.json"))
      .unwrap(),
  ));
  assert_eq!(receipt["run_id"], run_id);
  assert_eq!(
    receipt["package_inventory"],
    json!([{"id":PACKAGE,"version":VERSION,"receipt_sha256":digest}]),
  );

  let result_path = replay.join("probe-0-output.json");
  let result = read_json(&result_path);
  assert_eq!(result["status"], 200, "{result}");
  let reply = &result["reply"];
  assert_eq!(reply["ok"], true, "{reply}");
  assert_eq!(reply["run_id"], run_id, "{reply}");
  assert_eq!(
    reply["core_session_id"], receipt["core_sessions"]["eos-primary"],
    "{reply}"
  );
  assert_eq!(reply["sample"]["output"]["payload"], json!({"value":1}));
  let invalid = read_json(&replay.join("probe-0-invalid.json"));
  assert_eq!(invalid["status"], 422, "{invalid}");
  assert_eq!(
    invalid["reply"]["error"], "invalid_debug_payload",
    "{invalid}"
  );
  for (file, status, error) in [
    ("probe-0-stale.json", 422, "stale_or_missing_run"),
    ("probe-0-after-stop.json", 409, "core_session_mismatch"),
  ] {
    let rejected = read_json(&replay.join(file));
    assert_eq!(rejected["status"], status, "{file}: {rejected}");
    assert_ne!(rejected["reply"]["ok"], true, "{file}: {rejected}");
    assert_eq!(rejected["reply"]["error"], error, "{file}: {rejected}");
  }
  let after_rejection = read_json(&replay.join("probe-0-after-rejection.json"));
  assert_eq!(after_rejection["reply"]["ok"], true, "{after_rejection}");
  assert!(
    after_rejection["reply"]["sample"].is_null(),
    "{after_rejection}"
  );
  let stop = read_json(&replay.join("stop.json"));
  assert_eq!(stop["terminal"]["outcome"], "confirmed", "{stop}");
  assert_eq!(stop["terminal"]["run_id"], run_id);

  let release = ["pkg", "release", "--checked", checked.to_str().unwrap()];
  let attestation_path = checked.join("qualification.json");
  let original_attestation = fs::read(&attestation_path).unwrap();
  let original_report = fs::read(&report_path).unwrap();
  let mut attestation: Value = serde_json::from_slice(&original_attestation).unwrap();
  attestation["eos_software_replay"] = json!({});
  let changed = serde_json::to_vec(&attestation).unwrap();
  let mut changed_report = report;
  changed_report["qualification_sha256"] = json!(hex::encode(Sha256::digest(&changed)));
  fs::write(&attestation_path, changed).unwrap();
  fs::write(&report_path, serde_json::to_vec(&changed_report).unwrap()).unwrap();
  let error = failure(run(&release));
  assert!(
    error.contains("checked EOS software replay evidence differs"),
    "{error}"
  );
  assert!(!preflight.exists());
  fs::write(&attestation_path, original_attestation).unwrap();
  fs::write(&report_path, original_report).unwrap();

  let original = fs::read(&result_path).unwrap();
  fs::write(&result_path, [original.as_slice(), b"\n"].concat()).unwrap();
  let error = failure(run(&release));
  assert!(error.contains("checked replay evidence changed"), "{error}");
  assert!(!preflight.exists());
  fs::write(&result_path, original).unwrap();

  let error = failure(run(&release));
  assert!(error.contains("cannot inspect GitHub releases"), "{error}");
  assert_eq!(fs::read_to_string(&preflight).unwrap(), "release list\n");

  graph["nodes"][NODE_PATH]["debug_inputs"] = json!([]);
  let unadmitted = root.join("unadmitted");
  let error = failure(check(&unadmitted, &graph));
  let report = fs::read_to_string(unadmitted.join("check.json")).unwrap_or_default();
  assert!(
    error.contains("debug input") || report.contains("debug input"),
    "{error}\n{report}",
  );
  assert!(!unadmitted.join("qualification.json").exists());
}
