//! Exercise real MuJoCo camera and joint status routes to native C++ callbacks.

#[path = "checked_release_preflight.rs"]
mod checked_release_preflight;

use super::{
  CENTER, LIBRARY, VERSION as DEPENDENCY_VERSION, assert_success, create_candidate, read_json,
  seed_dependencies, write_executable,
};
use checked_release_preflight::{auth, write_auth, Catalog};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  env, fs,
  io::Write,
  os::unix::fs::PermissionsExt,
  path::{Path, PathBuf},
  process::{Command, Output},
};

const ID: &str = "island/mujoco-sim";
const VERSION: &str = "0.2.8";
const CAMERA: &str = "eos/primary/hardware/camera/front";
const ARM: &str = "eos/primary/hardware/manipulator/arm";
const JOINT_STATE: &str = "joint_state@v0.2";
const CONSUMER: &str = "eos/primary/software/pkg-island-mujoco-sim/witness";
const CONSUMER_TYPE: &str = "eos.software.pkg-island-mujoco-sim.witness@v0.2";
const PROBE: &str = "qualification/eos-pool-route.json";

#[derive(Clone, Copy)]
enum Route {
  Camera,
  JointStatus,
}

impl Route {
  fn source(self) -> (&'static str, &'static str, &'static str) {
    match self {
      Self::Camera => (CAMERA, "frame", "image_frame@v0.2"),
      Self::JointStatus => (ARM, "observation", JOINT_STATE),
    }
  }

  fn export(self) -> (&'static str, &'static str) {
    match self {
      Self::Camera => ("eos/primary/pool/vision/front", "front"),
      Self::JointStatus => ("eos/primary/pool/status/joint_status", "joint_status"),
    }
  }

  fn sample(self, witness: &Value) -> &Value {
    match self {
      Self::Camera => &witness["sample"],
      Self::JointStatus => &witness["observation"]["sample"],
    }
  }
}

fn write_json(path: &Path, value: &Value) {
  fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

fn failed(output: Output) -> String {
  let message = format!(
    "{}\n{}",
    String::from_utf8_lossy(&output.stdout),
    String::from_utf8_lossy(&output.stderr),
  );
  assert!(!output.status.success(), "{message}");
  message
}

fn create_fixture(
  root: &Path,
  fixture: &Path,
  route: Route,
  run: impl Fn(&[&str]) -> Output,
) -> PathBuf {
  let manifest = read_json(fixture.join("data/release-template.json"));
  let uuid = manifest["contracts"]
    .as_array()
    .unwrap()
    .iter()
    .filter_map(Value::as_str)
    .find_map(|contract| contract.strip_prefix("isos.package-uuid."))
    .unwrap();
  let addon = root.join("consumer");
  assert_success(run(&[
    "new",
    ID,
    "--interface",
    "isos_node_v1",
    "--output",
    addon.to_str().unwrap(),
  ]));
  let addon_manifest = addon.join("isos-package.json");
  let settings = fs::read_to_string(&addon_manifest).unwrap();
  let authored: serde_json::Value = serde_json::from_str(&settings).unwrap();
  let original_uuid = authored["package"]["uuid"].as_str().unwrap();
  fs::write(&addon_manifest, settings.replace(original_uuid, uuid)).unwrap();
  let (source, data_class) = match route {
    Route::Camera => {
      fs::OpenOptions::new()
        .append(true)
        .open(addon.join("CMakeLists.txt"))
        .unwrap()
        .write_all(
          b"find_package(OpenSSL REQUIRED)\n\
            target_link_libraries(eos-node PRIVATE OpenSSL::Crypto)\n\
            target_link_libraries(eos-node_inventory PRIVATE OpenSSL::Crypto)\n",
        )
        .unwrap();
      (include_str!("eos_pool_witness.cpp").to_owned(), "image")
    }
    Route::JointStatus => {
      let joint_state = &island_node_sdk::contracts::data_type(JOINT_STATE).unwrap()["schema"];
      let witness = json!({"type":"object","additionalProperties":false,
        "required":["observation"],"properties":{"observation":joint_state}});
      let source = include_str!("eos_status_witness.cpp")
        .replace("__DATATYPE__", JOINT_STATE)
        .replace("__NODE_GROUP__", "pkg-island-mujoco-sim")
        .replace("__NODE_NAME__", "witness")
        .replace("__WITNESS_SCHEMA__", &witness.to_string());
      (source, "observation")
    }
  };
  fs::write(
    addon.join("node.cpp"),
    source.replace("__NAMESPACE__", &format!("p{}", uuid.replace('-', ""))),
  )
  .unwrap();
  let (_, input_port, datatype) = route.source();
  fs::remove_file(addon.join("qualification/eos-software.json")).unwrap();
  write_json(
    &addon.join(PROBE),
    &json!({"schema_version":1,"cases":[
      {"node_type":CONSUMER_TYPE,"input_port":input_port,"output_port":"witness"}
    ]}),
  );
  let built = root.join("consumer-build");
  assert_success(run(&[
    "build",
    "--source",
    addon.to_str().unwrap(),
    "--output",
    built.to_str().unwrap(),
    "--version",
    VERSION,
  ]));
  let release = read_json(built.join("release.json"));
  let input = &release["node_contributions"]["node_types"][0]["inputs"][0];
  assert_eq!(input["data_class"], data_class);
  assert_eq!(
    input["contract"],
    json!({"owner":"eos","id":datatype,"version":"0.2"}),
  );

  let mixed = root.join("mixed");
  fs::create_dir_all(mixed.join("data")).unwrap();
  assert_success(
    Command::new("python3")
      .arg("-c")
      .arg(include_str!("mixed_hardware_fixture.py"))
      .args([fixture, &built, &mixed])
      .arg("eos-pool-route")
      .output()
      .unwrap(),
  );
  let pins = json!([{"id":"lab/qual-library-old","version":DEPENDENCY_VERSION,"uuid":LIBRARY}]);
  create_candidate(root, &mixed, &pins)
}

fn routed_graph(hardware: &Path, route: Route) -> Value {
  let mut graph = read_json(hardware);
  let camera = &mut graph["nodes"][CAMERA];
  camera["settings"]["camera_width"] = 160.into();
  camera["settings"]["camera_height"] = 120.into();
  camera["settings"]["capture_frequency_hz"] = 5.into();
  camera["observation"]["max_rate_hz"] = json!(5.0);
  let (kind, export_type, sample_bytes, capacity_bytes) = match route {
    Route::Camera => ("vision", "eos.pool.vision.export@v0.2", 131072, 524288),
    Route::JointStatus => {
      graph["nodes"][ARM]["observation"]["max_rate_hz"] = json!(10.0);
      ("status", "eos.pool.status.joint_export@v0.2", 4096, 65536)
    }
  };
  let (source, port, datatype) = route.source();
  let (export, pool) = route.export();
  graph["eos_instances"]["primary"]["pools"][pool] = json!({
    "kind":kind,"source_node":source,"source_port":port,"type_id":datatype,
    "max_sample_bytes":sample_bytes,"capacity_bytes":capacity_bytes,"max_age_ms":1000,
  });
  graph["nodes"][export] = json!({
    "node_type":export_type,"label":format!("{kind} export"),
    "resources":{"data":{"pool":pool,"selection":"newer","access":"copy",
      "max_age_ms":1000,"max_borrowed_bytes":sample_bytes,"max_copy_bytes":capacity_bytes}},
  });
  graph["nodes"][CONSUMER] = json!({
    "node_type":CONSUMER_TYPE,"label":"Typed route witness",
    "package":{"id":ID,"version":VERSION},
    "inputs":{(port):{"node":export,"output":"data"}},
  });
  graph
}

#[test]
#[ignore = "requires a verified native MuJoCo archive, a C++ toolchain with libcrypto, prepared product owners and a loopback-only network namespace"]
fn routed_native_camera_pool_qualifies_offline() {
  routed_qualification(Route::Camera, None);
}

#[test]
#[ignore = "requires the native route fixture, loopback-only network namespace and local catalog TLS fixture"]
fn downloaded_routed_native_camera_pool_release_replays_offline() {
  routed_qualification(Route::Camera, Some(&Catalog::from_env()));
}

#[test]
#[ignore = "requires a verified native MuJoCo archive, a C++ toolchain, prepared product owners and a loopback-only network namespace"]
fn routed_native_joint_pool_qualifies_offline() {
  routed_qualification(Route::JointStatus, None);
}

#[test]
#[ignore = "requires the native route fixture, loopback-only network namespace and local catalog TLS fixture"]
fn downloaded_routed_native_joint_pool_release_replays_offline() {
  routed_qualification(Route::JointStatus, Some(&Catalog::from_env()));
}

fn routed_qualification(route: Route, catalog: Option<&Catalog>) {
  let links = assert_success(Command::new("ip").args(["-j", "link"]).output().unwrap());
  let links: Vec<Value> = serde_json::from_slice(&links.stdout).unwrap();
  assert_eq!(links.len(), 1, "run in a loopback-only network namespace");
  assert_eq!(links[0]["ifname"], "lo");

  let fixture = PathBuf::from(
    env::var_os("ISOS_TEST_NATIVE_QUALIFICATION_FIXTURE")
      .expect("set ISOS_TEST_NATIVE_QUALIFICATION_FIXTURE to the native fixture directory"),
  )
  .canonicalize()
  .unwrap();
  let mut temp = tempfile::tempdir().unwrap();
  if env::var_os("ISOS_TEST_KEEP_NATIVE_ROUTE_FIXTURE").is_some() {
    temp.disable_cleanup(true);
    eprintln!(
      "Retaining native route fixture at {}",
      temp.path().display()
    );
  }
  let root = temp.path();
  let home = root.join("home");
  fs::create_dir(&home).unwrap();
  let (base_archive, library_archive) = seed_dependencies(&home);
  let preflight = root.join("preflight");
  let gh = root.join("reject-gh");
  write_executable(
    &gh,
    r#"#!/bin/sh
set -eu
[ "$1 $2" = "release list" ] || exit 92
printf '%s\n' "$1 $2" >> "$TEST_RELEASE_PREFLIGHT"
exit 91
"#,
  );
  let run = |args: &[&str]| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .arg("pkg")
      .args(args)
      .current_dir(root)
      .env("ISOS_HOME", &home)
      .env_remove("ISOS_PROFILE")
      .env_remove("ISOS_CLI")
      .env("ISOS_GH", &gh)
      .env("GIT_CONFIG_GLOBAL", "/dev/null")
      .env("GIT_CONFIG_NOSYSTEM", "1")
      .env("LIBGL_ALWAYS_SOFTWARE", "1")
      .env("TEST_RELEASE_PREFLIGHT", &preflight)
      .output()
      .unwrap()
  };
  for (pin, archive) in [
    ("lab/qual-base@2.0.0", base_archive),
    ("lab/qual-library@2.0.0", library_archive),
  ] {
    let args = [
      "install",
      pin,
      "--center",
      CENTER,
      "--uuid-store",
      "--asset",
      archive.to_str().unwrap(),
    ];
    let preview = run(&args);
    assert!(!preview.status.success());
    let plan: Value = serde_json::from_slice(&preview.stdout)
      .unwrap_or_else(|err| panic!("{err}: {}", String::from_utf8_lossy(&preview.stderr)));
    let approved = [
      args.as_slice(),
      &["--approve-plan", plan["approval"].as_str().unwrap()],
    ];
    assert_success(run(&approved.concat()));
  }

  let source = create_fixture(root, &fixture, route, run);
  let config = fixture.join("package.toml");
  let graph_path = root.join("routed.nodes.json");
  let (export, pool_name) = route.export();
  let mut graph = routed_graph(&fixture.join("graph.nodes.json"), route);
  assert!(graph["nodes"][CONSUMER]["debug_inputs"].is_null());
  write_json(&graph_path, &graph);
  graph["nodes"][export]["resources"]["data"]["selection"] = json!("latest");
  let rejected_graph = root.join("rejected.nodes.json");
  write_json(&rejected_graph, &graph);
  let check = |output: &Path, graph: &Path| {
    run(&[
      "check",
      "--source",
      source.to_str().unwrap(),
      "--output",
      output.to_str().unwrap(),
      "--version",
      VERSION,
      "--center",
      CENTER,
      "--package-config",
      config.to_str().unwrap(),
      "--graph",
      graph.to_str().unwrap(),
    ])
  };
  let rejected = root.join("rejected");
  let denied = failed(check(&rejected, &rejected_graph));
  assert!(
    denied.contains("newer selection and copy access"),
    "{denied}"
  );
  assert!(!rejected.join("qualification.json").exists());
  assert!(!rejected.join("graph-0/managed-replay").exists());
  eprintln!("Check rejected an export that would not prove distinct newer samples");
  if matches!(route, Route::JointStatus) {
    graph["nodes"][export]["resources"]["data"]["selection"] = json!("newer");
    graph["eos_instances"]["primary"]["pools"][pool_name]["source_node"] = json!(CAMERA);
    let wrong_source_graph = root.join("wrong-source.nodes.json");
    write_json(&wrong_source_graph, &graph);
    let wrong_source = root.join("wrong-source");
    let denied = failed(check(&wrong_source, &wrong_source_graph));
    assert!(
      denied.contains("exact same-package ABI v2 service manipulator"),
      "{denied}"
    );
    assert!(!wrong_source.join("graph-0/managed-replay").exists());
  }

  let checked = root.join("checked");
  let result = check(&checked, &graph_path);
  if !result.status.success() {
    for name in ["build.log", "check.json"] {
      if let Ok(log) = fs::read_to_string(checked.join(name)) {
        eprintln!("{name}:\n{log}");
      }
    }
  }
  assert_success(result);
  let report_path = checked.join("check.json");
  let mut report = read_json(&report_path);
  assert_eq!(report["qualified"], true);
  assert_eq!(report["native_abi"], "passed");
  assert_eq!(report["owner_validation"], "passed");
  assert_eq!(report["managed_replay"], "passed");

  let replay = checked.join("graph-0/managed-replay");
  let receipt = read_json(replay.join("run-receipt.json"));
  let run_id = &receipt["run_id"];
  let revision = &receipt["revision"];
  let eos_replay = replay.join("eos-software");
  let hw_replay = replay.join("eos-hardware");
  assert_eq!(read_json(hw_replay.join("run-receipt.json")), receipt);
  assert_eq!(read_json(eos_replay.join("run-receipt.json")), receipt);
  let devices = read_json(hw_replay.join("device-coverage.json"));
  let device_type = match route {
    Route::Camera => "eos.hardware.camera.device@v0.2",
    Route::JointStatus => "eos.hardware.manipulator.device@v0.2",
  };
  let device = devices["devices"]
    .as_array()
    .unwrap()
    .iter()
    .find(|device| device["node_type"] == device_type)
    .unwrap();
  let hardware_observation = read_json(hw_replay.join(device["observation"].as_str().unwrap()));
  let outputs = hardware_observation["outputs"].as_array().unwrap();
  assert_eq!(outputs.len(), 1, "{hardware_observation}");
  assert_eq!(outputs[0]["output"]["port"], route.source().1);
  let hardware_payload = &outputs[0]["output"]["payload"];
  match route {
    Route::Camera => {
      assert!(hardware_payload["data"].is_null());
      assert!(hardware_payload["data_sha256"].is_string());
    }
    Route::JointStatus => {
      assert_eq!(device["device_id"], "arm-0");
      assert!(!device["commands"].as_array().unwrap().is_empty());
    }
  }
  assert_eq!(
    read_json(checked.join("graph-0/apply.json"))["revision"],
    *revision
  );
  let store = checked.join("isolated-store/data/state/packages/island/mujoco-sim/0.2.8");
  assert!(store.join(PROBE).is_file());
  assert!(!store.join("qualification/eos-software.json").exists());
  let receipt_sha256 = hex::encode(Sha256::digest(
    fs::read(store.join("receipt.json")).unwrap(),
  ));
  assert!(
    receipt["package_inventory"]
      .as_array()
      .unwrap()
      .iter()
      .any(|slot| {
        slot["id"] == ID && slot["version"] == VERSION && slot["receipt_sha256"] == receipt_sha256
      })
  );

  let attest_path = checked.join("qualification.json");
  let mut attestation = read_json(&attest_path);
  assert_eq!(
    attestation["eos_software_replay"]["routed_probe_sha256"],
    hex::encode(Sha256::digest(fs::read(store.join(PROBE)).unwrap())),
  );
  assert!(attestation["eos_software_replay"]["probe_sha256"].is_null());
  let graph = &attestation["composition_replay"]["graphs"][0];
  assert_eq!(graph["role"], "shared", "{attestation}");
  assert_eq!(graph["owners"], json!(["eos-software"]));
  assert_eq!(graph["revision"], *revision);
  let (expected_source, port, datatype) = route.source();
  let mut sequences = Vec::new();
  for index in 0..2 {
    let witness = read_json(eos_replay.join(format!("routed-0-witness-{index}.json")));
    let pool = &witness["pool"]["reply"];
    let consumer = &witness["consumer"]["reply"];
    assert_eq!(witness["pool"]["status"], 200, "{witness}");
    assert_eq!(witness["consumer"]["status"], 200, "{witness}");
    for response in [pool, consumer] {
      assert_eq!(response["run_id"], *run_id, "{response}");
      assert_eq!(response["revision"], *revision, "{response}");
      assert_eq!(
        response["core_session_id"],
        receipt["core_sessions"]["eos-primary"]
      );
    }
    assert_eq!(pool["sample"]["type_id"], datatype);
    assert_eq!(pool["sample"]["source_port"], port);
    assert_eq!(pool["sample"]["cursor"]["pool"], pool_name);
    assert_eq!(pool["sample"]["cursor"]["eos"], "primary");
    assert_eq!(
      pool["sample"]["origin"]["node"],
      pool["sample"]["source_node"]
    );
    assert_eq!(pool["sample"]["origin"]["port"], port);
    assert_ne!(
      pool["sample"]["origin"]["pool"],
      pool["sample"]["cursor"]["pool"]
    );
    assert_eq!(
      pool["sample"]["source_node"],
      expected_source.replacen("eos/primary/", "eos/", 1)
    );
    let result = &consumer["sample"]["output"]["payload"];
    assert_eq!(consumer["sample"]["output"]["port"], "witness");
    assert_eq!(*result, pool["sample"]["payload"], "{witness}");
    match route {
      Route::Camera => {
        assert_eq!(result["width_px"], 160);
        assert_eq!(result["height_px"], 120);
        assert_eq!(result["encoding"], "jpeg");
        let digest = result["data_sha256"].as_str().unwrap();
        assert_eq!(digest.len(), 64);
        assert!(
          digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        );
        assert!(result["data"].is_null());
      }
      Route::JointStatus => {
        assert_eq!(result.as_object().unwrap().len(), 1);
        let observation = &result["observation"];
        let names = observation["joint_names"].as_array().unwrap();
        assert_eq!(names.len(), 6);
        assert_eq!(names[0], "shoulder_pan_joint");
        for field in ["position_rad", "velocity_rad_s"] {
          let values = observation[field].as_array().unwrap();
          assert_eq!(names.len(), values.len());
          assert!(values.iter().all(Value::is_number));
        }
        assert_eq!(observation["sample"]["clock"], "simulation");
        assert_eq!(observation["sample"]["frame_id"], "robot_base");
      }
    }
    let sample = route.sample(result);
    assert_eq!(
      pool["sample"]["origin"]["source_time_ns"],
      sample["source_time_ns"]
    );
    assert_eq!(pool["sample"]["origin"]["source_clock"], sample["clock"]);
    sequences.push([
      sample["sequence"].as_u64().unwrap(),
      sample["source_time_ns"].as_u64().unwrap(),
      pool["sample"]["cursor"]["sequence"].as_u64().unwrap(),
      pool["sample"]["origin"]["sequence"].as_u64().unwrap(),
    ]);
  }
  assert!(
    sequences[1]
      .iter()
      .zip(sequences[0])
      .all(|(second, first)| *second > first),
    "{sequences:?}"
  );
  if matches!(route, Route::JointStatus) {
    // A one-shot hardware Observe is insufficient. The routed callback must also
    // receive a later source sample through the owner-scheduled observation stream.
    let hardware_sequence = hardware_payload["sample"]["sequence"].as_u64().unwrap();
    assert!(sequences[1][0] > hardware_sequence, "{sequences:?}");
  }
  for interface in ["pool", "consumer"] {
    for (fence, status, error) in [
      ("stale", 422, "stale_or_missing_run"),
      ("after-stop", 409, "core_session_mismatch"),
    ] {
      let denied = read_json(eos_replay.join(format!("routed-0-{interface}-{fence}.json")));
      assert_eq!(denied["status"], status, "{denied}");
      assert_eq!(denied["reply"]["error"], error, "{denied}");
      assert!(denied["reply"]["sample"].is_null(), "{denied}");
    }
  }
  let stop = read_json(replay.join("stop.json"));
  assert_eq!(stop["terminal"]["outcome"], "confirmed", "{stop}");
  assert_eq!(stop["terminal"]["run_id"], *run_id);
  assert_eq!(read_json(hw_replay.join("stop.json")), stop);
  assert_eq!(read_json(eos_replay.join("stop.json")), stop);
  eprintln!("Verified two distinct routed {datatype} witnesses and the single confirmed Stop");

  let release = ["release", "--checked", checked.to_str().unwrap()];
  let original_attestation = fs::read(&attest_path).unwrap();
  let original_report = fs::read(&report_path).unwrap();
  attestation["eos_software_replay"]
    .as_object_mut()
    .unwrap()
    .remove("routed_probe_sha256")
    .unwrap();
  let tampered = serde_json::to_vec(&attestation).unwrap();
  report["qualification_sha256"] = json!(hex::encode(Sha256::digest(&tampered)));
  fs::write(&attest_path, tampered).unwrap();
  write_json(&report_path, &report);
  let denied = failed(run(&release));
  assert!(
    denied.contains("checked EOS software replay evidence differs"),
    "{denied}"
  );
  assert!(!preflight.exists());
  fs::write(&attest_path, original_attestation).unwrap();
  fs::write(&report_path, original_report).unwrap();

  let changed = eos_replay.join("routed-0-witness-1.json");
  let original = fs::read(&changed).unwrap();
  fs::write(&changed, [original.as_slice(), b"\n"].concat()).unwrap();
  let denied = failed(run(&release));
  assert!(
    denied.contains("checked replay evidence changed"),
    "{denied}"
  );
  assert!(!preflight.exists());
  fs::write(changed, original).unwrap();
  fs::remove_file(home.join("config/package-centers.toml")).unwrap();
  fs::remove_dir_all(home.join("data/isos/package-indices")).unwrap();
  fs::remove_dir_all(home.join("data/isos/state/packages")).unwrap();
  if let Some(catalog) = catalog {
    downloaded_release(root, &home, &checked, catalog, route);
    return;
  }
  let replayed = failed(run(&release));
  assert!(
    replayed.contains("cannot inspect GitHub releases"),
    "{replayed}"
  );
  assert_eq!(fs::read_to_string(&preflight).unwrap(), "release list\n");
  eprintln!(
    "Fresh checked release used sealed offline inputs and reached the local preflight stub"
  );
}

fn downloaded_release(root: &Path, home: &Path, checked: &Path, catalog: &Catalog, route: Route) {
  let gh = root.join("release-gh");
  write_executable(
    &gh,
    concat!(
      "#!/usr/bin/env python3\n",
      include_str!("checked_release_github.py")
    ),
  );
  let remote = root.join("release-assets");
  fs::create_dir(&remote).unwrap();
  let report = read_json(checked.join("check.json"));
  let archive = report["asset_name"].as_str().unwrap();
  for name in ["release.json", "qualification.json", archive] {
    fs::copy(checked.join(name), remote.join(name)).unwrap();
  }
  let installed = checked.join("isolated-store/data/state/packages/island/mujoco-sim/0.2.8");
  let installed_manifest = fs::read(installed.join("release.json")).unwrap();
  let receipt_bytes = fs::read(installed.join("receipt.json")).unwrap();
  let receipt: Value = serde_json::from_slice(&receipt_bytes).unwrap();
  assert_eq!(
    receipt["release_sha256"],
    hex::encode(Sha256::digest(&installed_manifest))
  );
  catalog.stage_manifest(&installed_manifest);
  let auth_path = home.join("config/auth.json");

  let checked_receipt = read_json(checked.join("graph-0/managed-replay/run-receipt.json"));
  let revision = &checked_receipt["revision"];
  let checked_run = &checked_receipt["run_id"];
  let attempt = |name: &str, corrupt: bool| {
    let state = root.join(name);
    fs::create_dir(&state).unwrap();
    let prior_auth = auth(!corrupt);
    write_auth(&auth_path, &prior_auth);
    let mut release = Command::new(env!("CARGO_BIN_EXE_isos"));
    let offset = catalog.configure(&mut release, "ready", !corrupt);
    let result = release
      .args(["pkg", "release", "--checked"])
      .arg(checked)
      .current_dir(root)
      .env("ISOS_HOME", home)
      .env_remove("ISOS_PROFILE")
      .env_remove("ISOS_CLI")
      .env("ISOS_GH", &gh)
      .env("GIT_CONFIG_GLOBAL", "/dev/null")
      .env("GIT_CONFIG_NOSYSTEM", "1")
      .env("LIBGL_ALWAYS_SOFTWARE", "1")
      .env("TEST_RELEASE_ASSETS", &remote)
      .env("TEST_RELEASE_STATE", &state)
      .env(
        "TEST_RELEASE_CORRUPT_FINAL_ARCHIVE",
        if corrupt { "1" } else { "0" },
      )
      .output()
      .unwrap();
    let stdout = String::from_utf8_lossy(&result.stdout);
    let stderr = String::from_utf8_lossy(&result.stderr);
    let output = format!("{stdout}\n{stderr}");
    fs::write(state.join("manager-output.log"), &output).unwrap();
    assert_eq!(result.status.success(), !corrupt, "{output}");
    catalog.assert_events(offset, "ready", !corrupt, !corrupt);
    let events = fs::read_to_string(state.join("github-events.jsonl"))
      .unwrap_or_else(|error| panic!("no GitHub trace: {error}\n{output}"));
    let events = events
      .lines()
      .map(|line| serde_json::from_str::<Vec<String>>(line).unwrap())
      .collect::<Vec<_>>();
    assert_eq!(
      events.len(),
      if corrupt { 12 } else { 14 },
      "{events:?}\n{output}"
    );
    assert_eq!(
      events
        .iter()
        .filter(
          |args| args.get(1).is_some_and(|command| command == "download")
            && args.get(6).is_some_and(|asset| asset == archive)
        )
        .count(),
      3,
      "{events:?}",
    );
    let preflight = captured_routed_run(&state.join("preflight"), revision, &receipt_bytes, route);
    assert_ne!(&preflight, checked_run);
    if corrupt {
      assert!(stderr.contains("asset SHA-256 mismatch"), "{output}");
      assert!(!state.join("downloaded").exists());
      assert!(!state.join("published").exists());
      assert_eq!(&events.last().unwrap()[..2], ["release", "download"]);
      assert_eq!(read_json(&auth_path), prior_auth);
    } else {
      let submitted = format!("published {ID} {VERSION} to the Island package catalog");
      assert!(stdout.lines().any(|line| line == submitted), "{output}");
      let [.., promote, view] = events.as_slice() else {
        unreachable!("GitHub event count verified above");
      };
      assert_eq!(&promote[..2], ["release", "edit"]);
      assert_eq!(promote.last().unwrap(), "--draft=false");
      assert_eq!(&view[..2], ["release", "view"]);
      assert_eq!(
        fs::read_to_string(state.join("published")).unwrap().trim(),
        format!("v{VERSION}")
      );
      let downloaded =
        captured_routed_run(&state.join("downloaded"), revision, &receipt_bytes, route);
      assert_ne!(&downloaded, checked_run);
      assert_ne!(downloaded, preflight);
      let renewed = read_json(&auth_path);
      assert_eq!(renewed["access_token"], "offline-fixture-renewed");
      assert_eq!(renewed["refresh_token"], "offline-fixture-rotated");
      assert_eq!(renewed["user"]["role"], "developer");
    }
    assert_eq!(
      fs::metadata(&auth_path).unwrap().permissions().mode() & 0o777,
      0o600
    );
  };
  attempt("corrupt-release", true);
  eprintln!("Rejected corrupted final archive after sealed asset comparisons");
  attempt("nominal-release", false);
  eprintln!(
    "Confirmed downloaded replay and Stop before local draft promotion and catalog approval"
  );
}

fn captured_routed_run(
  evidence: &Path,
  revision: &Value,
  receipt_bytes: &[u8],
  route: Route,
) -> Value {
  assert_eq!(
    fs::read(evidence.join("candidate-receipt.json")).unwrap(),
    receipt_bytes
  );
  let replay = evidence.join("managed-replay");
  let receipt = read_json(replay.join("run-receipt.json"));
  assert_eq!(receipt["revision"], *revision);
  let run_id = &receipt["run_id"];
  assert!(run_id.is_string());
  let stop = read_json(replay.join("stop.json"));
  assert_eq!(stop["terminal"]["run_id"], *run_id);
  assert_eq!(stop["terminal"]["outcome"], "confirmed");
  for role in ["eos-hardware", "eos-software"] {
    assert_eq!(
      read_json(replay.join(role).join("run-receipt.json")),
      receipt
    );
    assert_eq!(read_json(replay.join(role).join("stop.json")), stop);
  }
  let replay_outputs = replay.join("eos-software");
  let [first, second] = [0, 1].map(|index| {
    let witness = read_json(replay_outputs.join(format!("routed-0-witness-{index}.json")));
    let pool = &witness["pool"]["reply"];
    let consumer = &witness["consumer"]["reply"];
    for response in [pool, consumer] {
      assert_eq!(response["run_id"], *run_id);
      assert_eq!(response["revision"], *revision);
    }
    assert_eq!(
      pool["sample"]["payload"],
      consumer["sample"]["output"]["payload"]
    );
    let sample = route.sample(&pool["sample"]["payload"]);
    assert_eq!(pool["sample"]["type_id"], route.source().2);
    assert_eq!(
      pool["sample"]["origin"]["source_time_ns"],
      sample["source_time_ns"]
    );
    [
      sample["sequence"].as_u64().unwrap(),
      sample["source_time_ns"].as_u64().unwrap(),
      pool["sample"]["cursor"]["sequence"].as_u64().unwrap(),
      pool["sample"]["origin"]["sequence"].as_u64().unwrap(),
    ]
  });
  assert!(
    second
      .into_iter()
      .zip(first)
      .all(|(second, first)| second > first),
    "{first:?}, {second:?}"
  );
  for interface in ["pool", "consumer"] {
    for (fence, status, error) in [
      ("stale", 422, "stale_or_missing_run"),
      ("after-stop", 409, "core_session_mismatch"),
    ] {
      let reply = read_json(replay_outputs.join(format!("routed-0-{interface}-{fence}.json")));
      assert_eq!(reply["status"], status);
      assert_eq!(reply["reply"]["error"], error);
      assert!(reply["reply"]["sample"].is_null());
    }
  }
  run_id.clone()
}
