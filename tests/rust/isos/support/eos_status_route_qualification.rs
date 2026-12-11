//! End-to-end proof for the Mock arm observer through a status pool and C++ callback.

#[path = "checked_release_preflight.rs"]
mod checked_release_preflight;

use super::{NODE_PATH, NODE_TYPE, PACKAGE, authoring_metadata, failure, read_json, success};
use checked_release_preflight::{auth, write_auth, Catalog};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  env, fs,
  os::unix::fs::PermissionsExt,
  path::{Path, PathBuf},
  process::{Command, Output},
};

const OBSERVER: &str = "eos/primary/hardware/mock/arm_observer";
const OBSERVER_LOCAL: &str = "eos/hardware/mock/arm_observer";
const EXPORT: &str = "eos/primary/pool/status/arm_state";
const PROBE: &str = "qualification/eos-pool-route.json";
const DATATYPE: &str = "arm_monitor_state@v0.2";
const VERSION: &str = "0.2.1";

fn write_json(path: &Path, value: &Value) {
  fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

fn author(root: &Path, run: impl Fn(&[&str]) -> Output) -> PathBuf {
  success(run(&["pkg", "new", PACKAGE, "--interface", "isos_node_v1"]));
  let checkout = root.join("counter");
  authoring_metadata::declare(&checkout, "");
  let manifest: serde_json::Value =
    toml::from_str(&fs::read_to_string(checkout.join("isos-package.toml")).unwrap()).unwrap();
  let uuid = manifest["package"]["uuid"].as_str().unwrap();
  let mut observation: Value = serde_json::from_str(include_str!(
    "../../../../contract/foundation/schemas/node/arm_monitor_state.v0.2.schema.json"
  ))
  .unwrap();
  let schema = observation.as_object_mut().unwrap();
  schema.remove("$id");
  schema.remove("$schema");
  let witness = json!({"type":"object","additionalProperties":false,
    "required":["observation"],"properties":{"observation":observation}});
  fs::write(
    checkout.join("node.cpp"),
    include_str!("eos_status_witness.cpp")
      .replace("__NAMESPACE__", &format!("p{}", uuid.replace('-', "")))
      .replace("__DATATYPE__", DATATYPE)
      .replace("__NODE_GROUP__", "pkg-test-counter")
      .replace("__NODE_NAME__", "count")
      .replace("__WITNESS_SCHEMA__", &witness.to_string()),
  )
  .unwrap();
  fs::remove_file(checkout.join("qualification/eos-software.json")).unwrap();
  write_json(
    &checkout.join(PROBE),
    &json!({"schema_version":1,"cases":[
      {"node_type":NODE_TYPE,"input_port":"observation","output_port":"witness"}
    ]}),
  );
  authoring_metadata::commit(&checkout);
  checkout
}

fn graph(home: &Path) -> Value {
  let mut graph = read_json(&home.join("config/graph-pool/demo.nodes.json"));
  assert_eq!(
    graph["nodes"][OBSERVER]["node_type"],
    "eos.hardware.mock.arm_observer@v0.2"
  );
  graph["eos_instances"]["primary"]["pools"]["arm_state"] = json!({
    "kind":"status","source_node":OBSERVER,"source_port":"observation","type_id":DATATYPE,
    "max_sample_bytes":4096,"capacity_bytes":65536,"max_age_ms":1000,
  });
  graph["nodes"][EXPORT] = json!({
    "node_type":"eos.pool.status.export@v0.2","label":"Mock arm status export",
    "resources":{"data":{"pool":"arm_state","selection":"newer","access":"copy",
      "max_age_ms":1000,"max_borrowed_bytes":4096,"max_copy_bytes":262144}},
  });
  graph["nodes"][NODE_PATH] = json!({
    "node_type":NODE_TYPE,"label":"Typed arm observation witness",
    "package":{"id":PACKAGE,"version":VERSION},
    "inputs":{"observation":{"node":EXPORT,"output":"data"}},
  });
  graph["requirements"]["packages"] = json!({(PACKAGE):VERSION});
  graph
}

#[test]
#[ignore = "requires a C++ toolchain, prepared EOS and EI owners and a loopback-only network namespace"]
fn routed_mock_arm_status_pool_qualifies_offline() {
  qualification(false);
}

#[test]
#[ignore = "requires the Mock route runtime and local catalog TLS fixture"]
fn downloaded_routed_mock_arm_status_pool_release_replays_offline() {
  qualification(true);
}

fn qualification(downloaded: bool) {
  let links: Vec<Value> = serde_json::from_slice(&success(
    Command::new("ip").args(["-j", "link"]).output().unwrap(),
  ))
  .unwrap();
  assert_eq!(links.len(), 1, "run in a loopback-only network namespace");
  assert_eq!(links[0]["ifname"], "lo");

  let mut temp = tempfile::tempdir().unwrap();
  if env::var_os("ISOS_TEST_KEEP_STATUS_FIXTURE").is_some() {
    temp.disable_cleanup(true);
    eprintln!(
      "Retaining status qualification fixture at {}",
      temp.path().display()
    );
  }
  let root = temp.path();
  let home = root.join("home");
  let preflight = root.join("preflight");
  let gh = root.join("fixture-gh");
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
  let checkout = author(root, run);
  let mut graph = graph(&home);
  let graph_path = root.join("status-route.nodes.json");
  let check = |output: &Path, graph: &Value| {
    write_json(&graph_path, graph);
    run(&[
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
    ])
  };
  let checked = root.join("checked");
  let result = check(&checked, &graph);
  if !result.status.success() {
    for name in ["build.log", "check.json"] {
      if let Ok(log) = fs::read_to_string(checked.join(name)) {
        eprintln!("{name}:\n{log}");
      }
    }
  }
  success(result);
  let report = read_json(&checked.join("check.json"));
  for field in ["native_abi", "owner_validation", "managed_replay"] {
    assert_eq!(report[field], "passed", "{report}");
  }
  assert_eq!(report["qualified"], true, "{report}");
  let release = read_json(&checked.join("release.json"));
  let input = &release["node_contributions"]["node_types"][0]["inputs"][0];
  assert_eq!(input["data_class"], "observation");
  assert_eq!(
    input["contract"],
    json!({"owner":"eos","id":DATATYPE,"version":"0.2"})
  );

  let installed = checked.join(format!(
    "isolated-store/data/state/packages/{PACKAGE}/{VERSION}"
  ));
  assert!(!installed.join("qualification/eos-software.json").exists());
  let attestation = read_json(&checked.join("qualification.json"));
  assert_eq!(
    attestation["eos_software_replay"]["routed_probe_sha256"],
    digest(&installed.join(PROBE))
  );
  assert!(attestation["eos_software_replay"]["probe_sha256"].is_null());
  let replay = checked.join("graph-0/managed-replay");
  let receipt = read_json(&replay.join("run-receipt.json"));
  assert_eq!(
    receipt["package_inventory"],
    json!([
      {"id":PACKAGE,"version":VERSION,"receipt_sha256":digest(&installed.join("receipt.json"))}
    ])
  );
  assert_eq!(
    read_json(&checked.join("graph-0/apply.json"))["revision"],
    receipt["revision"]
  );
  assert_status_replay(&replay, &receipt);
  eprintln!("Confirmed two real status deliveries and the fenced Stop");

  let release = ["pkg", "release", "--checked", checked.to_str().unwrap()];
  let evidence = replay.join("routed-0-witness-1.json");
  let original = fs::read(&evidence).unwrap();
  fs::write(&evidence, [original.as_slice(), b"\n"].concat()).unwrap();
  let error = failure(run(&release));
  assert!(error.contains("checked replay evidence changed"), "{error}");
  assert!(!preflight.exists());
  fs::write(evidence, original).unwrap();
  eprintln!("Checked release rejected changed evidence before preflight");
  if downloaded {
    downloaded_release(root, &home, &checked, &installed, &receipt);
  } else {
    let error = failure(run(&release));
    assert!(error.contains("cannot inspect GitHub releases"), "{error}");
    assert_eq!(fs::read_to_string(&preflight).unwrap(), "release list\n");
    eprintln!("Fresh checked release completed replay before the local preflight stub");
  }

  let denied = root.join("denied");
  graph["nodes"][EXPORT]["resources"]["data"]["selection"] = json!("latest");
  let error = failure(check(&denied, &graph));
  assert!(error.contains("newer selection and copy access"), "{error}");
  assert!(!denied.join("qualification.json").exists());
  assert!(!denied.join("graph-0/managed-replay").exists());
  graph["nodes"][EXPORT]["resources"]["data"]["selection"] = json!("newer");
  graph["eos_instances"]["primary"]["pools"]["arm_state"]["source_node"] =
    json!("eos/primary/hardware/mock/arm");
  let wrong_source = root.join("wrong-source");
  let error = failure(check(&wrong_source, &graph));
  assert!(error.contains("shipped Mock arm observer"), "{error}");
  assert!(!wrong_source.join("qualification.json").exists());
  assert!(!wrong_source.join("graph-0/managed-replay").exists());
  eprintln!("Check rejected the latest binding and a substituted Mock arm source");
}

fn digest(path: &Path) -> String {
  hex::encode(Sha256::digest(fs::read(path).unwrap()))
}

fn downloaded_release(root: &Path, home: &Path, checked: &Path, installed: &Path, receipt: &Value) {
  let catalog = Catalog::from_env();
  catalog.stage_manifest(&fs::read(installed.join("release.json")).unwrap());
  let auth_path = home.join("config/auth.json");

  let gh = root.join("release-gh");
  fs::write(
    &gh,
    concat!(
      "#!/usr/bin/env python3\n",
      include_str!("checked_release_github.py")
    ),
  )
  .unwrap();
  fs::set_permissions(&gh, fs::Permissions::from_mode(0o700)).unwrap();
  let remote = root.join("release-assets");
  fs::create_dir(&remote).unwrap();
  let report = read_json(&checked.join("check.json"));
  for asset in [
    "release.json",
    "qualification.json",
    report["asset_name"].as_str().unwrap(),
  ] {
    fs::copy(checked.join(asset), remote.join(asset)).unwrap();
  }
  let attempt = |state: &Path, outcome: &str, refresh: bool| {
    fs::create_dir(state).unwrap();
    write_auth(&auth_path, &auth(refresh));
    let mut release = Command::new(env!("CARGO_BIN_EXE_isos"));
    for variable in ["ISOS_MODE", "ISOS_CONFIG", "ISOS_PROFILE", "ISOS_CLI"] {
      release.env_remove(variable);
    }
    let offset = catalog.configure(&mut release, outcome, refresh);
    let result = release
      .args(["pkg", "release", "--checked"])
      .arg(checked)
      .current_dir(root)
      .env("ISOS_HOME", home)
      .env("ISOS_GH", &gh)
      .env("GIT_CONFIG_GLOBAL", "/dev/null")
      .env("GIT_CONFIG_NOSYSTEM", "1")
      .env("TEST_RELEASE_ASSETS", &remote)
      .env("TEST_RELEASE_STATE", state)
      .env("TEST_RELEASE_CORRUPT_FINAL_ARCHIVE", "0")
      .output()
      .unwrap();
    fs::write(
      state.join("manager-output.log"),
      [result.stdout.as_slice(), result.stderr.as_slice()].concat(),
    )
    .unwrap();
    catalog.assert_events(offset, outcome, refresh, outcome == "ready");
    result
  };
  for (outcome, diagnostic) in [
    ("denied", "register the package lineage before publication"),
    ("missing", "preflight"),
  ] {
    let rejected = root.join(format!("catalog-{outcome}"));
    let error = failure(attempt(&rejected, outcome, false));
    assert!(error.contains(diagnostic), "{error}");
    assert_eq!(read_json(&auth_path), auth(false));
    let requests = fs::read_to_string(rejected.join("github-attempts.jsonl")).unwrap();
    let requests: Vec<Vec<String>> = requests
      .lines()
      .map(|line| serde_json::from_str(line).unwrap())
      .collect();
    assert_eq!(requests.len(), 2, "{requests:?}");
    assert_eq!(&requests[0][..2], ["release", "list"]);
    assert_eq!(requests[1][0], "api");
    assert!(requests[1][1].ends_with(&format!("/git/ref/tags/v{VERSION}")));
    assert!(!rejected.join("downloaded").exists());
    assert!(!rejected.join("published").exists());
  }
  eprintln!("Lineage denial and missing preflight blocked publication before GitHub mutation");
  let state = root.join("nominal-release");
  let result = success(attempt(&state, "ready", true));
  let output = String::from_utf8(result).unwrap();
  assert!(
    output.contains(&format!(
      "published {PACKAGE} {VERSION} to the Island package catalog"
    )),
    "{output}"
  );
  let renewed = read_json(&auth_path);
  assert_eq!(renewed["access_token"], "offline-fixture-renewed");
  let trace = fs::read_to_string(state.join("github-events.jsonl")).unwrap();
  assert_eq!(trace.lines().count(), 14, "{trace}");
  assert_eq!(
    fs::read_to_string(state.join("published")).unwrap().trim(),
    format!("v{VERSION}")
  );
  let runs = ["preflight", "downloaded"].map(|role| {
    let capture = state.join(role);
    assert_eq!(
      digest(&capture.join("candidate-receipt.json")),
      digest(&installed.join("receipt.json"))
    );
    let replay = capture.join("managed-replay");
    let fresh = read_json(&replay.join("run-receipt.json"));
    for field in ["revision", "package_inventory"] {
      assert_eq!(fresh[field], receipt[field]);
    }
    assert_ne!(fresh["run_id"], receipt["run_id"]);
    assert_status_replay(&replay, &fresh);
    fresh["run_id"].clone()
  });
  assert_ne!(runs[0], runs[1]);
  eprintln!("Confirmed fresh downloaded status replay and Stop before local promotion");
}

fn assert_status_replay(replay: &Path, receipt: &Value) {
  let observations = [0, 1].map(|index| {
    let witness = read_json(&replay.join(format!("routed-0-witness-{index}.json")));
    for side in ["pool", "consumer"] {
      assert_eq!(witness[side]["status"], 200, "{witness}");
      let reply = &witness[side]["reply"];
      assert_eq!(reply["run_id"], receipt["run_id"], "{reply}");
      assert_eq!(reply["revision"], receipt["revision"], "{reply}");
      assert_eq!(
        reply["core_session_id"], receipt["core_sessions"]["eos-primary"],
        "{reply}"
      );
    }
    let pool = &witness["pool"]["reply"]["sample"];
    assert_eq!(pool["type_id"], DATATYPE);
    assert_eq!(pool["source_node"], OBSERVER_LOCAL);
    assert_eq!(pool["source_port"], "observation");
    assert_eq!(pool["cursor"]["pool"], "arm_state");
    assert_eq!(pool["cursor"]["eos"], "primary");
    assert_eq!(pool["origin"]["port"], "observation");
    assert_eq!(pool["origin"]["node"], pool["source_node"]);
    assert_ne!(pool["origin"]["pool"], pool["cursor"]["pool"]);
    let consumer = &witness["consumer"]["reply"]["sample"]["output"];
    assert_eq!(consumer["port"], "witness");
    let observation = &consumer["payload"]["observation"];
    assert_eq!(consumer["payload"], pool["payload"], "{witness}");
    assert_eq!(observation["source_node"], OBSERVER_LOCAL);
    assert_eq!(observation["run_id"], receipt["run_id"]);
    assert_eq!(observation["revision"], receipt["revision"]);
    assert_eq!(observation["state"], "ready");
    assert_eq!(pool["origin"]["source_clock"], "monotonic");
    assert_eq!(
      pool["origin"]["source_time_ns"],
      observation["sampled_at_monotonic_ns"]
    );
    assert_eq!(
      observation["joint_positions_rad"].as_array().unwrap().len(),
      6
    );
    (
      observation["sequence"].as_u64().unwrap(),
      observation["sampled_at_monotonic_ns"].as_u64().unwrap(),
      pool["cursor"]["sequence"].as_u64().unwrap(),
      pool["origin"]["sequence"].as_u64().unwrap(),
    )
  });
  assert!(observations[1].0 > observations[0].0, "{observations:?}");
  assert!(observations[1].1 > observations[0].1, "{observations:?}");
  assert!(observations[1].2 > observations[0].2, "{observations:?}");
  assert!(observations[1].3 > observations[0].3, "{observations:?}");

  for side in ["pool", "consumer"] {
    for (fence, status, error) in [
      ("stale", 422, "stale_or_missing_run"),
      ("after-stop", 409, "core_session_mismatch"),
    ] {
      let reply = read_json(&replay.join(format!("routed-0-{side}-{fence}.json")));
      assert_eq!(reply["status"], status, "{reply}");
      assert_eq!(reply["reply"]["error"], error, "{reply}");
      assert!(reply["reply"]["sample"].is_null());
    }
  }
  let stop = read_json(&replay.join("stop.json"));
  assert_eq!(stop["terminal"]["run_id"], receipt["run_id"]);
  assert_eq!(stop["terminal"]["outcome"], "confirmed");
}
