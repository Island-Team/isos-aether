//! Qualify one exact package with simulator services and an EI worker offline.

use super::{
  CENTER, LIBRARY, VERSION as DEPENDENCY_VERSION, assert_success, create_candidate, read_json,
  seed_dependencies, write_executable,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  collections::BTreeSet,
  env, fs,
  path::{Path, PathBuf},
  process::{Command, Output},
};

const ID: &str = "island/mujoco-sim";
const VERSION: &str = "0.2.8";
const NODE: &str = "ei/cognition/pkg_island_mujoco_sim/echo";
const NODE_TYPE: &str = "ei.cognition.pkg_island_mujoco_sim.echo@v0.2";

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

fn candidate_fixture(
  root: &Path,
  fixture: &Path,
  run: impl Fn(&[&str]) -> Output,
) -> (PathBuf, Value) {
  let manifest = read_json(fixture.join("data/release-template.json"));
  let uuid = manifest["contracts"]
    .as_array()
    .unwrap()
    .iter()
    .filter_map(Value::as_str)
    .find_map(|contract| contract.strip_prefix("isos.package-uuid."))
    .expect("native package has an immutable UUID");
  let interpreter = env::var("EI_PYTHON").expect("use the prepared product interpreter");
  let addon = root.join("ei-addon");
  assert_success(run(&[
    "new",
    ID,
    "--interface",
    "ei.owner.stage.v1",
    "--sdk-source",
    &interpreter,
    "--output",
    addon.to_str().unwrap(),
  ]));
  let addon_config = addon.join("isos-package.json");
  let config = fs::read_to_string(&addon_config).unwrap();
  let settings: serde_json::Value = serde_json::from_str(&config).unwrap();
  let previous = settings["package"]["uuid"].as_str().unwrap();
  fs::write(&addon_config, config.replace(previous, uuid)).unwrap();
  let addon_worker = addon.join("worker.py");
  let worker = fs::read_to_string(&addon_worker).unwrap();
  assert!(worker.contains(&previous.replace('-', "")));
  fs::write(
    &addon_worker,
    worker.replace(&previous.replace('-', ""), &uuid.replace('-', "")),
  )
  .unwrap();
  let built_addon = root.join("ei-addon-build");
  assert_success(run(&[
    "build",
    "--source",
    addon.to_str().unwrap(),
    "--output",
    built_addon.to_str().unwrap(),
    "--version",
    VERSION,
  ]));

  let mixed = root.join("mixed");
  fs::create_dir_all(mixed.join("data")).unwrap();
  assert_success(
    Command::new("python3")
      .arg("-c")
      .arg(include_str!("mixed_hardware_fixture.py"))
      .args([fixture, &built_addon, &mixed])
      .output()
      .unwrap(),
  );
  let manifest = read_json(mixed.join("data/release-template.json"));
  assert!(
    manifest["node_contributions"]["data_types"]
      .as_array()
      .unwrap()
      .iter()
      .any(|definition| definition["id"] == format!("p{}.echo_text@v0.1", uuid.replace('-', "")))
  );
  let dependencies =
    json!([{"id":"lab/qual-library-old","version":DEPENDENCY_VERSION,"uuid":LIBRARY}]);
  (create_candidate(root, &mixed, &dependencies), manifest)
}

#[test]
#[ignore = "requires a verified native MuJoCo archive, prepared product owners and a loopback-only network namespace"]
fn mixed_native_services_and_python_worker_qualify_offline() {
  qualify_native_services_and_worker(false);
}

#[test]
#[ignore = "requires a verified native MuJoCo archive, prepared product owners and a loopback-only network namespace"]
fn shared_native_services_and_python_worker_qualify_offline() {
  qualify_native_services_and_worker(true);
}

fn qualify_native_services_and_worker(shared: bool) {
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
  let ei_bin = PathBuf::from(env::var_os("ISOS_EI_BIN_DIR").expect("use the packaged EI binaries"));
  let ei_sdk = ei_bin.parent().unwrap().join("pkg");
  assert!(ei_sdk.join("ei/lib/node").is_dir(), "{ei_sdk:?}");
  let temp = tempfile::tempdir().unwrap();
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
    let mut command = Command::new(env!("CARGO_BIN_EXE_isos"));
    if args.starts_with(&["build"]) {
      command
        .env("PYTHONPATH", &ei_sdk)
        .env("ISLAND_PREFIX", ei_sdk.parent().unwrap());
    }
    command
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

  let (source, manifest) = candidate_fixture(root, &fixture, run);
  let service_count = manifest["node_contributions"]["runtime_services"]
    .as_array()
    .unwrap()
    .len();
  let hardware = fixture.join("graph.nodes.json");
  let config = fixture.join("package.toml");
  let mut software_graph: Value = if shared {
    read_json(&hardware)
  } else {
    serde_json::from_str(include_str!(
      "../../../fixtures/graph/mock-control.nodes.json"
    ))
    .unwrap()
  };
  software_graph["requirements"]["packages"] = json!({ (ID): VERSION });
  software_graph["nodes"][NODE] =
    json!({"node_type":NODE_TYPE,"package":{"id":ID,"version":VERSION}});
  let software = root.join(if shared {
    "shared.nodes.json"
  } else {
    "mock-software.nodes.json"
  });
  write_json(&software, &software_graph);
  let check = |output: &Path, graphs: &[&Path]| {
    let mut args = vec![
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
    ];
    for graph in graphs {
      args.extend(["--graph", graph.to_str().unwrap()]);
    }
    run(&args)
  };
  let checked = root.join("checked");
  let result = if shared {
    software_graph["nodes"][NODE]["inputs"]["text"] =
      json!({"node": "eos/primary/hardware/camera/front", "output": "rgb"});
    let connected = root.join("connected.nodes.json");
    write_json(&connected, &software_graph);
    let rejected = root.join("connected-rejected");
    let error = failed(check(&rejected, &[&connected]));
    assert!(
      error.contains("software qualification requires an isolated exact candidate software node"),
      "{error}"
    );
    assert!(!rejected.join("qualification.json").exists());
    assert!(!rejected.join("graph-0/managed-replay").exists());
    eprintln!("Shared graph rejected a connected software probe before replay");
    check(&checked, &[&software])
  } else {
    for (name, graph) in [
      ("missing-software", &hardware),
      ("missing-hardware", &software),
    ] {
      let output = root.join(name);
      let error = failed(check(&output, &[graph]));
      assert!(
        error.contains("mixed qualification requires graphs covering both runtime service hardware and isolated software"),
        "{name}: {error}"
      );
      assert!(!output.join("qualification.json").exists());
      assert!(!output.join("graph-0/managed-replay").exists());
    }
    eprintln!("Each single-role graph set was rejected before owner replay");
    check(&checked, &[&hardware, &software])
  };
  if !result.status.success() {
    for name in ["build.log", "check.json"] {
      if let Ok(text) = fs::read_to_string(checked.join(name)) {
        eprintln!("{name}:\n{text}");
      }
    }
  }
  assert_success(result);
  let report_path = checked.join("check.json");
  let mut report = read_json(&report_path);
  assert_eq!(report["qualified"], true, "{report}");
  assert_eq!(report["native_abi"], "passed");
  assert_eq!(report["owner_validation"], "passed");
  assert_eq!(report["managed_replay"], "passed");
  let attestation_path = checked.join("qualification.json");
  let mut attestation = read_json(&attestation_path);
  assert_eq!(attestation["contract"], "isos.package-qualification@v3");
  let plan = attestation["composition_replay"]["graphs"]
    .as_array()
    .unwrap();
  let software_index = usize::from(!shared);
  assert_eq!(plan.len(), software_index + 1, "{plan:?}");
  assert_eq!(plan[0]["role"], if shared { "shared" } else { "hardware" });
  assert_eq!(plan[software_index]["owners"], json!(["ei"]));
  if !shared {
    assert_eq!(plan[1]["role"], "software");
    assert_eq!(plan[1]["config_types"], json!([]));
    assert!(plan[1]["services"].is_null());
  }
  assert_eq!(plan[0]["services"].as_array().unwrap().len(), service_count);
  assert_eq!(
    plan[0]["config_types"].as_array().unwrap().len(),
    service_count
  );
  let store = checked.join("isolated-store/data/state");
  let candidate_root = store.join("packages/island/mujoco-sim/0.2.8");
  let candidate_receipt = hex::encode(Sha256::digest(
    fs::read(candidate_root.join("receipt.json")).unwrap(),
  ));
  assert_eq!(
    attestation["ei_replay"]["probe_sha256"],
    hex::encode(Sha256::digest(
      fs::read(candidate_root.join("qualification/ei-worker.json")).unwrap()
    ))
  );
  assert_eq!(
    attestation["package_config_sha256"],
    hex::encode(Sha256::digest(fs::read(&config).unwrap()))
  );

  let hardware_dir = checked.join("graph-0/managed-replay/eos-hardware");
  let software_dir = checked.join(format!("graph-{software_index}/managed-replay/ei-worker"));
  let mut run_ids = Vec::new();
  for (graph, replay) in [(0, &hardware_dir), (software_index, &software_dir)] {
    let apply = read_json(checked.join(format!("graph-{graph}/apply.json")));
    let run_proof = read_json(replay.join("run.json"));
    let receipt = read_json(replay.join("run-receipt.json"));
    let revision = apply["revision"].as_str().unwrap();
    let run_id = run_proof["run_id"].as_str().unwrap();
    assert_eq!(plan[graph]["revision"], revision);
    assert_eq!(receipt["run_id"], run_id);
    assert_eq!(receipt["revision"], revision);
    let inventory = receipt["package_inventory"].as_array().unwrap();
    assert!(
      inventory.iter().any(|slot| {
        slot["id"] == ID
          && slot["version"] == VERSION
          && slot["receipt_sha256"] == candidate_receipt
      }),
      "{receipt}"
    );
    for dependency in ["lab/qual-base", "lab/qual-library"] {
      assert!(
        inventory.iter().any(|slot| slot["id"] == dependency),
        "{receipt}"
      );
    }
    let stop = read_json(replay.join("stop.json"));
    assert_eq!(stop["terminal"]["outcome"], "confirmed", "{stop}");
    assert_eq!(stop["terminal"]["run_id"], run_id);
    let config_path = store
      .join("package-config")
      .join(format!("pkg_{}", &revision[..12]))
      .join("island/mujoco-sim/0.2.8/package.toml");
    assert_eq!(fs::read(config_path).unwrap(), fs::read(&config).unwrap());
    run_ids.push(run_id.to_owned());
  }
  if shared {
    assert_eq!(run_ids[0], run_ids[1]);
  } else {
    assert_ne!(run_ids[0], run_ids[1]);
  }
  let service_receipt = read_json(hardware_dir.join("service-receipt.json"));
  assert_eq!(service_receipt["run_id"], run_ids[0]);
  assert_eq!(service_receipt["revision"], plan[0]["revision"]);
  let children = service_receipt["children"].as_array().unwrap();
  assert_eq!(children.len(), service_count);
  let mut device_count = 0;
  for service in plan[0]["services"].as_array().unwrap() {
    let child = children
      .iter()
      .find(|entry| entry["service_id"] == service["id"])
      .unwrap();
    assert_eq!(child["id"], ID);
    assert_eq!(child["version"], VERSION);
    assert_eq!(child["instance"], service["config_type"]);
    assert_eq!(child["config_digest"], attestation["package_config_sha256"]);
    assert!(
      plan[0]["config_types"]
        .as_array()
        .unwrap()
        .contains(&service["config_type"])
    );
    let expected = service["devices"]
      .as_array()
      .unwrap()
      .iter()
      .map(|device| device["device_id"].as_str().unwrap())
      .collect::<BTreeSet<_>>();
    let actual = child["devices"]
      .as_array()
      .unwrap()
      .iter()
      .map(|device| device.as_str().unwrap())
      .collect::<BTreeSet<_>>();
    assert_eq!(expected, actual);
    device_count += expected.len();
  }
  let coverage = read_json(hardware_dir.join("device-coverage.json"));
  let devices = coverage["devices"].as_array().unwrap();
  assert_eq!(devices.len(), device_count);
  for device in devices {
    let definition = manifest["node_contributions"]["node_types"]
      .as_array()
      .unwrap()
      .iter()
      .find(|node| node["id"] == device["node_type"])
      .unwrap();
    let commands = device["commands"].as_array().unwrap();
    if definition["safety_adapter_type"].is_string() {
      assert!(
        !commands.is_empty(),
        "missing Dispatcher proof for {device}"
      );
    }
    let evidence = device["observation"]
      .as_str()
      .into_iter()
      .chain(commands.iter().map(|command| command.as_str().unwrap()))
      .collect::<Vec<_>>();
    assert!(
      !evidence.is_empty(),
      "missing device replay proof: {device}"
    );
    for file in evidence {
      let exchange = read_json(hardware_dir.join(file));
      assert_eq!(exchange["ok"], true, "{exchange}");
      assert_eq!(exchange["run_id"], run_ids[0]);
      assert_eq!(exchange["revision"], plan[0]["revision"]);
      if file.starts_with("command-") {
        assert_eq!(exchange["outcome"], "completed", "{exchange}");
      }
    }
  }
  assert!(!software_dir.join("service-receipt.json").exists());
  assert_eq!(
    read_json(hardware_dir.join("socket-cleanup.json"))["removed"],
    true
  );
  let observation = read_json(hardware_dir.join("observe-0.json"));
  assert_eq!(observation["ok"], true, "{observation}");
  assert_eq!(observation["run_id"], run_ids[0]);
  let output = read_json(software_dir.join("probe-0-output.json"));
  assert_eq!(output["status"], 200, "{output}");
  assert_eq!(output["reply"]["run_id"], run_ids[1]);
  assert_eq!(
    output["reply"]["outputs"],
    json!([{"port":"result","payload":{"text":"hello"}}]),
  );
  if shared {
    assert_shared_run(
      &checked.join("graph-0/managed-replay"),
      &service_receipt,
      &plan[0]["revision"],
    );
    eprintln!("Native services and EI worker qualified under one ready Run and one confirmed Stop");
  } else {
    eprintln!(
      "Native services and the EI worker used the same exact receipt, returned real owner data and confirmed Stop"
    );
  }

  let release = ["release", "--checked", checked.to_str().unwrap()];
  let original = fs::read(&attestation_path).unwrap();
  let original_report = fs::read(&report_path).unwrap();
  attestation
    .as_object_mut()
    .unwrap()
    .remove("composition_replay")
    .unwrap();
  let tampered = serde_json::to_vec(&attestation).unwrap();
  report["qualification_sha256"] = json!(hex::encode(Sha256::digest(&tampered)));
  fs::write(&attestation_path, tampered).unwrap();
  write_json(&report_path, &report);
  let denied = failed(run(&release));
  assert!(
    denied.contains("composition") && denied.contains("evidence"),
    "{denied}"
  );
  assert!(!preflight.exists());
  fs::write(&attestation_path, original).unwrap();
  fs::write(&report_path, original_report).unwrap();

  for changed in [
    hardware_dir.join("service-receipt.json"),
    software_dir.join("probe-0-output.json"),
  ] {
    let original = fs::read(&changed).unwrap();
    fs::write(&changed, [original.as_slice(), b"\n"].concat()).unwrap();
    let denied = failed(run(&release));
    assert!(
      denied.contains("checked replay evidence changed"),
      "{denied}"
    );
    assert!(!preflight.exists());
    fs::write(&changed, original).unwrap();
  }
  if shared {
    let status = checked.join("graph-0/managed-replay/status.json");
    let original = fs::read(&status).unwrap();
    fs::remove_file(&status).unwrap();
    let denied = failed(run(&release));
    assert!(
      denied.contains("checked replay evidence changed"),
      "{denied}"
    );
    assert!(!preflight.exists());
    fs::write(status, original).unwrap();
  }
  fs::remove_file(home.join("config/package-centers.toml")).unwrap();
  fs::remove_dir_all(home.join("data/isos/package-indices")).unwrap();
  fs::remove_dir_all(home.join("data/isos/state/packages")).unwrap();
  let replayed = failed(run(&release));
  assert!(
    replayed.contains("cannot inspect GitHub releases"),
    "{replayed}"
  );
  assert_eq!(fs::read_to_string(&preflight).unwrap(), "release list\n");
  eprintln!(
    "Checked release rejected altered mixed evidence and replayed from the sealed local dependency inputs"
  );
}

fn assert_shared_run(replay: &Path, service_receipt: &Value, revision: &Value) {
  let run = read_json(replay.join("run.json"));
  let receipt = read_json(replay.join("run-receipt.json"));
  let stop = read_json(replay.join("stop.json"));
  let run_id = &receipt["run_id"];
  assert_eq!(run["run_id"], *run_id);
  assert_eq!(receipt["revision"], *revision);
  assert_eq!(stop["terminal"]["outcome"], "confirmed");
  assert_eq!(stop["terminal"]["run_id"], *run_id);
  for key in ["ei", "eos-primary"] {
    assert!(
      run["started"]
        .as_array()
        .unwrap()
        .iter()
        .any(|owner| owner == key)
    );
    assert!(
      stop["stopped"]
        .as_array()
        .unwrap()
        .iter()
        .any(|owner| owner == key)
    );
  }
  for name in ["status.json", "before-stop-status.json"] {
    let status = read_json(replay.join(name));
    assert_eq!(status["run_id"], *run_id);
    assert_eq!(status["active_revision"], *revision);
    assert_eq!(status["state"], "running");
    assert_eq!(status["data_admission_open"], true);
    assert_eq!(status["run_id_state"], "known");
    assert_eq!(status["core_sessions"], receipt["core_sessions"]);
    let ready = status["processes"].as_array().unwrap();
    for (key, state) in [("ei", "running"), ("eos-primary", "ready")] {
      assert!(
        ready.iter().any(|entry| {
          entry["id"] == key
            && entry["state"] == state
            && entry["health"]["run_id"] == *run_id
            && entry["health"]["revision"] == *revision
            && entry["health"]["session_id"] == receipt["core_sessions"][key]
        }),
        "{name}: {status}"
      );
    }
    for service in service_receipt["children"].as_array().unwrap() {
      let instance = service["instance"].as_str().unwrap();
      let id = format!("{ID}@{VERSION}/{instance}");
      assert!(
        ready.iter().any(|entry| {
          entry["id"] == id
            && entry["ready"] == true
            && entry["state"] == "running"
            && entry["pid"] == service["pid"]
            && entry["service_generation"] == service["generation"]
        }),
        "{name}: {service}: {status}"
      );
    }
  }
  for owner in ["eos-hardware", "ei-worker"] {
    let role = replay.join(owner);
    assert_eq!(read_json(role.join("run.json")), run);
    assert_eq!(read_json(role.join("run-receipt.json")), receipt);
    assert_eq!(read_json(role.join("stop.json")), stop);
  }
  let running = read_json(replay.join("ei-worker/running-processes.json"));
  assert!(
    running["reply"]["processes"]
      .as_array()
      .unwrap()
      .iter()
      .any(|worker| {
        worker["id"] == NODE
          && worker["state"] == "ready"
          && worker["pid"].as_u64().is_some_and(|pid| pid > 0)
      }),
    "{running}"
  );
}
