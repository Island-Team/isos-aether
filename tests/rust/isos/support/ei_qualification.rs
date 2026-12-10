//! Offline checked publication exercises the real EI owner and exact worker archive.

use super::authoring_metadata;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  env, fs,
  os::unix::fs::PermissionsExt,
  path::Path,
  process::{Command, Output},
};

const PIN: &str = "test/echo";
const VERSION: &str = "0.2.0";
const NODE_TYPE: &str = "ei.cognition.pkg_test_echo.echo@v0.2";
const NODE_PATH: &str = "ei/cognition/pkg_test_echo/echo";

fn read_json(path: &Path) -> Value {
  serde_json::from_slice(&fs::read(path).unwrap_or_else(|error| panic!("{path:?}: {error}")))
    .unwrap_or_else(|error| panic!("{path:?}: {error}"))
}

fn success(output: Output) -> Vec<u8> {
  assert!(
    output.status.success(),
    "{}\n{}",
    String::from_utf8_lossy(&output.stdout),
    String::from_utf8_lossy(&output.stderr),
  );
  output.stdout
}

fn failure(output: Output) -> String {
  assert!(
    !output.status.success(),
    "{}\n{}",
    String::from_utf8_lossy(&output.stdout),
    String::from_utf8_lossy(&output.stderr),
  );
  format!(
    "{}\n{}",
    String::from_utf8_lossy(&output.stdout),
    String::from_utf8_lossy(&output.stderr)
  )
}

#[test]
#[ignore = "requires prepared EI and EOS owners and a loopback-only network namespace"]
fn checked_python_worker_replays_through_the_selected_ei_owner_offline() {
  let links: Vec<Value> = serde_json::from_slice(&success(
    Command::new("ip").args(["-j", "link"]).output().unwrap(),
  ))
  .unwrap();
  assert_eq!(links.len(), 1, "run in a loopback-only network namespace");
  assert_eq!(links[0]["ifname"], "lo");

  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let home = root.join("home");
  let python = std::env::var("ISOS_EI_TEST_PYTHON").expect("set ISOS_EI_TEST_PYTHON");
  let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../..")
    .canonicalize()
    .unwrap();
  let gh = root.join("fixture-gh");
  let preflight = root.join("preflight");
  fs::write(
    &gh,
    r#"#!/bin/sh
set -eu
[ "$1 $2" = "release list" ] || exit 92
printf '%s\n' "$1 $2" >> "$TEST_RELEASE_PREFLIGHT"
exit 91
"#,
  )
  .unwrap();
  fs::set_permissions(&gh, fs::Permissions::from_mode(0o700)).unwrap();
  let other_bin = root.join("unrelated-bin");
  fs::create_dir(&other_bin).unwrap();
  let other_isos = other_bin.join("isos");
  fs::write(&other_isos, "#!/bin/sh\nexit 88\n").unwrap();
  fs::set_permissions(&other_isos, fs::Permissions::from_mode(0o700)).unwrap();
  let system_path = env::var_os("PATH").unwrap();
  let path =
    env::join_paths(std::iter::once(other_bin).chain(env::split_paths(&system_path))).unwrap();
  let run = |args: &[&str]| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .args(args)
      .current_dir(root)
      .env("ISOS_HOME", &home)
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_PROFILE")
      .env_remove("ISOS_MODE")
      .env_remove("ISOS_CLI")
      .env("PATH", &path)
      .env("ISOS_GH", &gh)
      .env("TEST_RELEASE_PREFLIGHT", &preflight)
      .env("GIT_CONFIG_GLOBAL", "/dev/null")
      .env("GIT_CONFIG_NOSYSTEM", "1")
      .env("PYTHONPATH", &repo)
      .output()
      .unwrap()
  };
  success(run(&["config", "init", "--template", "mock"]));
  success(run(&[
    "pkg",
    "new",
    PIN,
    "--interface",
    "ei.owner.stage.v1",
    "--sdk-source",
    &python,
  ]));
  let checkout = root.join("echo");
  authoring_metadata::declare(&checkout, "");
  let source_commit = authoring_metadata::commit(&checkout);

  let mut graph = read_json(&home.join("config/graph-pool/demo.nodes.json"));
  assert_eq!(graph["requirements"]["packages"], json!({}));
  graph["nodes"][NODE_PATH] = json!({
    "node_type": NODE_TYPE,
    "package": {"id": PIN, "version": VERSION},
  });
  graph["requirements"]["packages"] = json!({ (PIN): VERSION });
  let graph_path = root.join("worker.nodes.json");
  fs::write(&graph_path, serde_json::to_vec_pretty(&graph).unwrap()).unwrap();
  let check = |output: &Path| {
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
  success(check(&checked));
  let report_path = checked.join("check.json");
  let report = read_json(&report_path);
  assert_eq!(report["qualified"], true, "{report}");
  assert_eq!(report["owner_validation"], "passed");
  assert_eq!(report["managed_replay"], "passed");
  authoring_metadata::assert_metadata(
    &read_json(&checked.join("release.json")),
    VERSION,
    &source_commit,
  );

  let replay = checked.join("graph-0/managed-replay");
  let run_evidence = read_json(&replay.join("run.json"));
  let run_id = run_evidence["run_id"].as_str().unwrap();
  let receipt = read_json(&replay.join("run-receipt.json"));
  let receipt_path =
    checked.join("isolated-store/data/state/packages/test/echo/0.2.0/receipt.json");
  let receipt_digest = hex::encode(Sha256::digest(fs::read(receipt_path).unwrap()));
  assert_eq!(receipt["run_id"], run_id);
  assert_eq!(
    receipt["package_inventory"],
    json!([{
      "id":PIN,"version":VERSION,"receipt_sha256":receipt_digest,
    }])
  );
  let result_path = replay.join("probe-0-output.json");
  let result = read_json(&result_path);
  assert_eq!(result["status"], 200, "{result}");
  assert_eq!(result["reply"]["run_id"], run_id);
  assert_eq!(
    result["reply"]["core_session_id"],
    receipt["core_sessions"]["ei"]
  );
  assert_eq!(
    result["reply"]["outputs"],
    json!([{"port":"result","payload":{"text":"hello"}}]),
  );
  let invalid = read_json(&replay.join("probe-0-invalid.json"));
  assert_eq!(invalid["status"], 503, "{invalid}");
  assert_eq!(invalid["reply"]["error"], "node_input_failed");
  for filename in ["probe-0-stale.json", "probe-0-after-stop.json"] {
    let fenced = read_json(&replay.join(filename));
    assert_eq!(fenced["status"], 409, "{filename}: {fenced}");
  }
  let stop = read_json(&replay.join("stop.json"));
  assert_eq!(stop["terminal"]["outcome"], "confirmed", "{stop}");
  assert_eq!(stop["terminal"]["run_id"], run_id);
  let workers = read_json(&replay.join("stopped-processes.json"));
  assert!(
    workers["reply"]["processes"]
      .as_array()
      .unwrap()
      .iter()
      .any(|worker| {
        worker["id"] == NODE_PATH && worker["state"] == "stopped" && worker["pid"].is_null()
      })
  );
  eprintln!(
    "Exact EI worker replay passed with typed reply, invalid and stale input rejected, and confirmed Stop"
  );

  let release = ["pkg", "release", "--checked", checked.to_str().unwrap()];
  let attestation_path = checked.join("qualification.json");
  let original_attestation = fs::read(&attestation_path).unwrap();
  let original_report = fs::read(&report_path).unwrap();
  let mut changed_attestation: Value = serde_json::from_slice(&original_attestation).unwrap();
  assert!(
    changed_attestation["ei_replay"].is_object(),
    "{changed_attestation}"
  );
  changed_attestation["ei_replay"] = json!({});
  let changed_attestation = serde_json::to_vec(&changed_attestation).unwrap();
  fs::write(&attestation_path, &changed_attestation).unwrap();
  let mut changed_report = report;
  changed_report["qualification_sha256"] = json!(hex::encode(Sha256::digest(changed_attestation)));
  fs::write(&report_path, serde_json::to_vec(&changed_report).unwrap()).unwrap();
  let error = failure(run(&release));
  assert!(error.to_lowercase().contains("ei replay"), "{error}");
  assert!(!preflight.exists());
  fs::write(&attestation_path, original_attestation).unwrap();
  fs::write(&report_path, original_report).unwrap();

  let original = fs::read(&result_path).unwrap();
  let changed = [original.as_slice(), b"\n"].concat();
  fs::write(&result_path, changed).unwrap();
  let error = failure(run(&release));
  assert!(error.contains("checked replay evidence changed"), "{error}");
  assert!(!preflight.exists());
  fs::write(&result_path, original).unwrap();

  let error = failure(run(&release));
  assert!(error.contains("cannot inspect GitHub releases"), "{error}");
  assert_eq!(fs::read_to_string(&preflight).unwrap(), "release list\n");
  eprintln!(
    "Modified attestation and replay evidence rejected before fresh replay reached the local publication stub"
  );

  let probe_path = checkout.join("qualification/ei-worker.json");
  let mut probe = read_json(&probe_path);
  probe["cases"][0]["expected_output"] = json!({"text":"wrong expected output"});
  fs::write(&probe_path, serde_json::to_vec_pretty(&probe).unwrap()).unwrap();
  authoring_metadata::commit(&checkout);
  let rejected = root.join("rejected");
  failure(check(&rejected));
  let report = read_json(&rejected.join("check.json"));
  assert_eq!(report["qualified"], false, "{report}");
  assert_eq!(report["owner_validation"], "passed");
  assert!(
    report["managed_replay"]
      .as_str()
      .unwrap()
      .contains("output"),
    "{report}"
  );
  assert!(!rejected.join("qualification.json").exists());
  assert_eq!(
    read_json(&rejected.join("graph-0/managed-replay/stop.json"))["terminal"]["outcome"],
    "confirmed"
  );
  eprintln!("Wrong expected output blocked qualification and the managed EI worker stopped");
}
