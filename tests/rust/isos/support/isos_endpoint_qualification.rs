//! Checked publication for service and action endpoints on the real IsOS owner.

use super::authoring_metadata;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  fs,
  os::unix::fs::PermissionsExt,
  path::Path,
  process::{Command, Output},
};

const ID: &str = "test/endpoints";
const VERSION: &str = "0.2.0";
const NODE_PATH: &str = "isos/ui/pkg-test-endpoints/scale";
const NODE_TYPE: &str = "isos.ui.pkg-test-endpoints.scale@v0.2";
const PROBE: &str = "qualification/isos-ui-endpoints.json";

fn read_json(path: &Path) -> Value {
  serde_json::from_slice(&fs::read(path).unwrap_or_else(|error| panic!("{path:?}: {error}")))
    .unwrap_or_else(|error| panic!("{path:?}: {error}"))
}

fn write_json(path: &Path, value: &Value) {
  fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

fn output_text(output: Output, expected_success: bool) -> String {
  let message = format!(
    "{}\n{}",
    String::from_utf8_lossy(&output.stdout),
    String::from_utf8_lossy(&output.stderr),
  );
  assert_eq!(output.status.success(), expected_success, "{message}");
  message
}

fn author_endpoints(repo: &Path, checkout: &Path) -> Value {
  fs::remove_file(checkout.join("qualification/isos-ui.json")).unwrap();
  let spec: serde_json::Value =
    serde_json::from_str(&fs::read_to_string(checkout.join("isos-package.json")).unwrap()).unwrap();
  let namespace = spec["package"]["uuid"].as_str().unwrap().replace('-', "");
  let example =
    fs::read_to_string(repo.join("crates/isos-node-sdk/examples/isos_single_file.rs")).unwrap();
  let (example, _) = example.split_once("#[cfg(test)]").unwrap();
  // Let the selected cancel input wait for a real cancellation, even on a slow host.
  let example = example
    .replace("isos.ui.example.scale@v0.2", NODE_TYPE)
    .replace("\"group\":\"example\"", "\"group\":\"pkg-test-endpoints\"")
    .replace("\"publisher\",\"subscriber\",", "")
    .replace(
      "    )\n  }\n  fn endpoint(",
      "    )?;\n    setup.action_feedback(\"scale_later\", \"scaled\")\n  }\n  fn endpoint(",
    )
    .replace("      if delayed {\n", "      if delayed {\n        ctx.feedback(serde_json::to_value(&sample)?)?;\n")
    .replace("example.sample@v0.2", &format!("p{namespace}.endpoint_sample@v0.1"))
    .replace(
      "let until = std::time::Instant::now() + Duration::from_secs(1);",
      "let delay = if sample.value == 9.0 { 10 } else { 1 };\n        let until = std::time::Instant::now() + Duration::from_secs(delay);",
    );
  fs::write(checkout.join("src/main.rs"), example).unwrap();
  json!({
    "schema_version": 1,
    "cases": [
      {
        "node_type": NODE_TYPE, "endpoint": "scale", "input": {"value": 3.0},
        "expected_output": {"value": 6.0}, "invalid_input": {"value": "three"}
      },
      {
        "node_type": NODE_TYPE, "endpoint": "scale_later", "input": {"value": 4.0},
        "expected_output": {"value": 8.0}, "invalid_input": {"value": "four"},
        "cancel_input": {"value": 9.0},
        "expected_feedback": {"value": 4.0}
      }
    ]
  })
}

#[test]
#[ignore = "requires cached Cargo dependencies, prepared EI and EOS owners, and a loopback-only network namespace"]
fn checked_rust_ui_endpoints_replay_offline() {
  let links: Value = serde_json::from_str(&output_text(
    Command::new("ip").args(["-j", "link"]).output().unwrap(),
    true,
  ))
  .unwrap();
  assert_eq!(links.as_array().unwrap().len(), 1, "use loopback only");
  assert_eq!(links[0]["ifname"], "lo");

  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let checkout = root.join("endpoints");
  let home = root.join("home");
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
  output_text(run(&["config", "init", "--template", "mock"]), true);
  output_text(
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
  let probe_path = checkout.join(PROBE);
  let probe = author_endpoints(&repo, &checkout);
  fs::copy(repo.join("Cargo.lock"), checkout.join("Cargo.lock")).unwrap();
  let mut incomplete = probe.clone();
  incomplete["cases"].as_array_mut().unwrap().pop().unwrap();
  write_json(&probe_path, &incomplete);
  output_text(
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
  authoring_metadata::commit(&checkout);

  let mut graph = read_json(&home.join("config/graph-pool/demo.nodes.json"));
  graph["requirements"]["packages"] = json!({ (ID): VERSION });
  graph["nodes"][NODE_PATH] = json!({
    "node_type": NODE_TYPE,
    "package": {"id": ID, "version": VERSION},
    "settings": {"scale": 2},
    "debug_endpoints": ["scale", "scale_later"],
  });
  let graph_path = root.join("endpoints.nodes.json");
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
      for filename in ["build.log", "check.json"] {
        if let Ok(log) = fs::read_to_string(output.join(filename)) {
          eprintln!("{filename}:\n{log}");
        }
      }
    }
    output_text(result, expected_success)
  };
  let missing_case = root.join("missing-case");
  let denied = check(&missing_case, false);
  assert!(
    denied.contains("cover every declared") && denied.contains("endpoint"),
    "{denied}"
  );
  assert!(!missing_case.join("qualification.json").exists());
  write_json(&probe_path, &probe);
  let source_commit = authoring_metadata::commit(&checkout);
  eprintln!("Check rejected the incomplete endpoint probe");

  graph["nodes"][NODE_PATH]["debug_endpoints"] = json!(["scale"]);
  write_json(&graph_path, &graph);
  let missing_grant = root.join("missing-debug-endpoint");
  let denied = check(&missing_grant, false);
  assert!(
    denied.contains("debug endpoint") && denied.contains("scale_later"),
    "{denied}"
  );
  assert!(!missing_grant.join("qualification.json").exists());
  graph["nodes"][NODE_PATH]["debug_endpoints"] = json!(["scale", "scale_later"]);
  write_json(&graph_path, &graph);
  eprintln!("Check rejected the graph without action debug admission");

  let checked = root.join("checked");
  check(&checked, true);
  let release = read_json(&checked.join("release.json"));
  authoring_metadata::assert_metadata(&release, VERSION, &source_commit);
  assert_eq!(
    release["node_contributions"]["node_types"][0]["interaction_roles"],
    json!(["service", "action"])
  );
  let store = checked.join("isolated-store/data/state/packages/test/endpoints/0.2.0");
  let archived_probe = fs::read(store.join(PROBE)).unwrap();
  assert_eq!(archived_probe, fs::read(&probe_path).unwrap());
  assert!(!store.join("qualification/isos-ui.json").exists());
  let receipt_digest = hex::encode(Sha256::digest(
    fs::read(store.join("receipt.json")).unwrap(),
  ));
  let report_path = checked.join("check.json");
  let mut report = read_json(&report_path);
  assert_eq!(report["qualified"], true, "{report}");
  assert_eq!(report["owner_validation"], "passed");
  assert_eq!(report["managed_replay"], "passed");
  let apply = read_json(&checked.join("graph-0/apply.json"));
  let revision = &apply["revision"];
  let replay = checked.join("graph-0/managed-replay");
  let run_id = read_json(&replay.join("run.json"))["run_id"]
    .as_str()
    .unwrap()
    .to_owned();
  let receipt = read_json(&replay.join("run-receipt.json"));
  assert_eq!(receipt["run_id"], run_id);
  assert_eq!(receipt["revision"], *revision);
  assert_eq!(
    receipt["package_inventory"],
    json!([{"id":ID,"version":VERSION,"receipt_sha256":receipt_digest}]),
  );

  for (file, endpoint, id, states, result) in [
    (
      "endpoint-0-call.json",
      "scale",
      "qualification-0-result",
      &["succeeded"][..],
      json!({"value":6.0}),
    ),
    (
      "endpoint-1-action-succeeded.json",
      "scale_later",
      "qualification-1-result",
      &["succeeded"][..],
      json!({"value":8.0}),
    ),
    (
      "endpoint-1-cancel-send.json",
      "scale_later",
      "qualification-1-cancel",
      &["running"][..],
      Value::Null,
    ),
    (
      "endpoint-1-action-cancel.json",
      "scale_later",
      "qualification-1-cancel",
      &["cancel_requested", "cancelled"][..],
      Value::Null,
    ),
    (
      "endpoint-1-action-cancelled.json",
      "scale_later",
      "qualification-1-cancel",
      &["cancelled"][..],
      Value::Null,
    ),
  ] {
    let reply = read_json(&replay.join(file));
    assert_eq!(reply["status"], 200, "{file}: {reply}");
    assert_eq!(reply["reply"]["ok"], true, "{file}: {reply}");
    let body = &reply["reply"]["data"];
    assert_eq!(body["id"], id, "{file}: {body}");
    assert_eq!(body["node"], NODE_PATH, "{file}: {body}");
    assert_eq!(body["port"], endpoint, "{file}: {body}");
    assert_eq!(body["run_id"], run_id, "{file}: {body}");
    assert_eq!(body["revision"], *revision, "{file}: {body}");
    assert!(
      body["status"]
        .as_str()
        .is_some_and(|state| states.contains(&state)),
      "{file}: {body}"
    );
    assert_eq!(body["result"], result, "{file}: {body}");
  }
  let feedback = read_json(&replay.join("endpoint-1-feedback.json"));
  assert_eq!(feedback["status"], 200, "{feedback}");
  assert_eq!(feedback["reply"]["data"]["id"], "qualification-1-result");
  assert_eq!(feedback["reply"]["data"]["run_id"], run_id);
  assert_eq!(feedback["reply"]["data"]["revision"], *revision);
  assert_eq!(feedback["reply"]["data"]["feedback"], json!({"value":4.0}));

  for index in 0..2 {
    for (name, status, code) in [
      ("invalid", 422, "admission_rejected"),
      ("stale", 409, "revision_conflict"),
      ("stale-run", 409, "revision_conflict"),
      ("after-stop", 409, "revision_conflict"),
    ] {
      let file = format!("endpoint-{index}-{name}.json");
      let rejection = read_json(&replay.join(&file));
      assert_eq!(rejection["status"], status, "{file}: {rejection}");
      assert_eq!(
        rejection["reply"]["error"]["code"], code,
        "{file}: {rejection}"
      );
    }
  }
  let stop = read_json(&replay.join("stop.json"));
  assert_eq!(stop["terminal"]["outcome"], "confirmed", "{stop}");
  assert_eq!(stop["terminal"]["run_id"], run_id);
  let exit = read_json(&replay.join("child-exit.json"));
  assert_eq!(exit["children"][0]["node_path"], NODE_PATH);
  assert_eq!(exit["children"][0]["exited"], true);
  assert_eq!(exit["children"][0]["socket_removed"], true);
  eprintln!("Qualified service and action results, typed feedback, cancellation and terminal Stop");

  let args = ["pkg", "release", "--checked", checked.to_str().unwrap()];
  let attestation_path = checked.join("qualification.json");
  let original = fs::read(&attestation_path).unwrap();
  let original_report = fs::read(&report_path).unwrap();
  let mut attestation = read_json(&attestation_path);
  assert_eq!(
    attestation["isos_ui_replay"]["endpoint_probe_sha256"],
    hex::encode(Sha256::digest(&archived_probe))
  );
  assert!(attestation["isos_ui_replay"]["probe_sha256"].is_null());
  attestation["isos_ui_replay"]
    .as_object_mut()
    .unwrap()
    .remove("endpoint_probe_sha256")
    .unwrap();
  let tampered = serde_json::to_vec(&attestation).unwrap();
  report["qualification_sha256"] = json!(hex::encode(Sha256::digest(&tampered)));
  fs::write(&attestation_path, tampered).unwrap();
  write_json(&report_path, &report);
  let denied = output_text(run(&args), false);
  assert!(
    denied.contains("checked IsOS UI replay evidence differs"),
    "{denied}"
  );
  assert!(!preflight.exists());
  fs::write(&attestation_path, original).unwrap();
  fs::write(&report_path, original_report).unwrap();

  let evidence_path = replay.join("endpoint-1-action-cancelled.json");
  let evidence = fs::read(&evidence_path).unwrap();
  fs::write(&evidence_path, [evidence.as_slice(), b"\n"].concat()).unwrap();
  let denied = output_text(run(&args), false);
  assert!(
    denied.contains("checked replay evidence changed"),
    "{denied}"
  );
  assert!(!preflight.exists());
  fs::write(&evidence_path, evidence).unwrap();

  let stub = output_text(run(&args), false);
  assert!(stub.contains("cannot inspect GitHub releases"), "{stub}");
  assert_eq!(fs::read_to_string(&preflight).unwrap(), "release list\n");
  eprintln!(
    "Checked release rejected altered endpoint proof and reached the local preflight stub with intact evidence"
  );
}
