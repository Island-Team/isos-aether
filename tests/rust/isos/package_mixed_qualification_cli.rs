//! Check mixed software packages through the selected EI, EOS and IsOS owners.

#[path = "support/authoring_metadata.rs"]
mod authoring_metadata;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  collections::BTreeSet,
  fs,
  os::unix::fs::PermissionsExt,
  path::Path,
  process::{Command, Output},
};

const ID: &str = "test/paired";
const VERSION: &str = "0.2.0";
const EI_NODE: &str = "ei/cognition/pkg_test_paired/echo";
const EOS_NODE: &str = "eos/primary/software/pkg-test-paired/counter";
const ISOS_NODE: &str = "isos/ui/pkg-test-paired/scale";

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

fn merge_scaffold(checkout: &Path, addition: &Path, implementation: &str, files: &[&str]) {
  let manifest = "isos-package.json";
  let mut source: serde_json::Value =
    serde_json::from_str(&fs::read_to_string(checkout.join(manifest)).unwrap()).unwrap();
  let extra: serde_json::Value =
    serde_json::from_str(&fs::read_to_string(addition.join(manifest)).unwrap()).unwrap();
  let namespace = |spec: &serde_json::Value| {
    format!(
      "p{}",
      spec["package"]["uuid"].as_str().unwrap().replace('-', "")
    )
  };
  let authored = fs::read_to_string(addition.join(implementation)).unwrap();
  let destination = checkout.join(implementation);
  fs::create_dir_all(destination.parent().unwrap()).unwrap();
  fs::write(
    destination,
    authored.replace(&namespace(&extra), &namespace(&source)),
  )
  .unwrap();
  source["nodes"]
    .as_array_mut()
    .unwrap()
    .extend(extra["nodes"].as_array().unwrap().iter().cloned());
  fs::write(
    checkout.join(manifest),
    serde_json::to_string_pretty(&source).unwrap(),
  )
  .unwrap();
  for path in files {
    fs::rename(addition.join(path), checkout.join(path)).unwrap();
  }
}

fn assert_owner_evidence(
  replay: &Path,
  owner: &str,
  receipt_sha256: &str,
  revision: &Value,
) -> String {
  let run = read_json(&replay.join("run.json"));
  let receipt = read_json(&replay.join("run-receipt.json"));
  let result = read_json(&replay.join("probe-0-output.json"));
  let stop = read_json(&replay.join("stop.json"));
  assert!(run["run_id"].is_string(), "{run}");
  assert_eq!(receipt["run_id"], run["run_id"]);
  assert_eq!(receipt["revision"], *revision);
  assert_eq!(
    receipt["package_inventory"],
    json!([{"id":ID,"version":VERSION,"receipt_sha256":receipt_sha256}]),
  );
  assert_eq!(result["status"], 200, "{result}");
  let reply = &result["reply"];
  let (invalid_status, stale_status) = if owner == "isos" {
    assert_eq!(reply["data"]["run_id"], run["run_id"], "{reply}");
    assert_eq!(reply["data"]["active_revision"], *revision);
    assert_eq!(reply["data"]["node_path"], ISOS_NODE);
    assert_eq!(reply["data"]["port"], "scaled");
    assert_eq!(reply["data"]["payload"], json!({"value":6.0}));
    let exit = read_json(&replay.join("child-exit.json"));
    assert_eq!(exit["children"][0]["node_path"], ISOS_NODE);
    assert_eq!(exit["children"][0]["exited"], true);
    assert_eq!(exit["children"][0]["socket_removed"], true);
    (422, 409)
  } else {
    assert_eq!(reply["run_id"], run["run_id"], "{reply}");
    assert!(reply["core_session_id"].is_string(), "{reply}");
    assert_eq!(reply["core_session_id"], receipt["core_sessions"][owner]);
    match owner {
      "ei" => {
        assert_eq!(
          reply["outputs"],
          json!([{"port":"result","payload":{"text":"hello"}}])
        );
        (503, 409)
      }
      "eos-primary" => {
        assert_eq!(reply["sample"]["output"]["payload"], json!({"value":1}));
        (422, 422)
      }
      _ => panic!("unexpected owner in fixture: {owner}"),
    }
  };
  for (file, status) in [
    ("probe-0-invalid.json", invalid_status),
    ("probe-0-stale.json", stale_status),
    ("probe-0-after-stop.json", 409),
  ] {
    let rejected = read_json(&replay.join(file));
    assert_eq!(rejected["status"], status, "{file}: {rejected}");
  }
  assert_eq!(stop["terminal"]["outcome"], "confirmed", "{stop}");
  assert_eq!(stop["terminal"]["run_id"], run["run_id"]);
  run["run_id"].as_str().unwrap().to_owned()
}

#[test]
#[ignore = "requires a C++ toolchain, prepared EI and EOS owners and a loopback-only network namespace"]
fn mixed_software_package_checks_and_replays_offline() {
  exercise_mixed_package(false);
}

#[test]
#[ignore = "requires C++ and Rust toolchains, prepared EI and EOS owners and a loopback-only network namespace"]
fn three_software_owners_qualify_one_archive_and_shared_graph_offline() {
  exercise_mixed_package(true);
}

fn exercise_mixed_package(include_isos: bool) {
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
  let checkout = root.join("paired");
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
      .env("PYTHONPATH", &repo)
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
      "ei.owner.stage.v1",
      "--sdk-source",
      &python,
    ]),
    true,
  );
  outcome(
    run(&[
      "pkg",
      "new",
      ID,
      "--interface",
      "isos_node_v1",
      "--output",
      "native",
    ]),
    true,
  );
  merge_scaffold(
    &checkout,
    &root.join("native"),
    "node.cpp",
    &["sdk", "CMakeLists.txt", "qualification/eos-software.json"],
  );
  if include_isos {
    let sdk = repo.join("crates/isos-node-sdk");
    outcome(
      run(&[
        "pkg",
        "new",
        ID,
        "--interface",
        "isos.ui.external.v1",
        "--sdk-source",
        sdk.to_str().unwrap(),
        "--output",
        "ui",
      ]),
      true,
    );
    merge_scaffold(
      &checkout,
      &root.join("ui"),
      "src/main.rs",
      &["Cargo.toml", "qualification/isos-ui.json"],
    );
    // The two stock samples describe different payloads under this shared package UUID.
    let rust_source = checkout.join("src/main.rs");
    let code = fs::read_to_string(&rust_source).unwrap();
    fs::write(
      &rust_source,
      code.replace(".sample@v0.1", ".scale_sample@v0.1"),
    )
    .unwrap();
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
  }
  authoring_metadata::declare(&checkout, "");
  let source_commit = authoring_metadata::commit(&checkout);

  let mut graph = read_json(&home.join("config/graph-pool/demo.nodes.json"));
  graph["requirements"]["packages"] = json!({ (ID): VERSION });
  graph["nodes"][EI_NODE] = json!({
    "node_type": "ei.cognition.pkg_test_paired.echo@v0.2",
    "package": {"id": ID, "version": VERSION},
  });
  graph["nodes"][EOS_NODE] = json!({
    "node_type": "eos.software.pkg-test-paired.count@v0.2",
    "label": "Mixed qualification counter",
    "package": {"id": ID, "version": VERSION},
    "debug_inputs": ["sample"],
  });
  if include_isos {
    graph["nodes"][ISOS_NODE] = json!({
      "node_type": "isos.ui.pkg-test-paired.scale@v0.2",
      "package": {"id": ID, "version": VERSION},
      "settings": {"scale": 2},
    });
  }
  let shared = root.join("shared.nodes.json");
  write_json(&shared, &graph);

  let check = |output: &Path, graphs: &[&Path], expected_success: bool| {
    let mut args = vec![
      "pkg",
      "check",
      "--source",
      checkout.to_str().unwrap(),
      "--output",
      output.to_str().unwrap(),
      "--version",
      VERSION,
    ];
    for path in graphs {
      args.extend(["--graph", path.to_str().unwrap()]);
    }
    let result = run(&args);
    if result.status.success() != expected_success {
      for filename in ["build.log", "check.json"] {
        if let Ok(log) = fs::read_to_string(output.join(filename)) {
          eprintln!("{filename}:\n{log}");
        }
      }
    }
    outcome(result, expected_success)
  };
  let checked = root.join("checked");
  if include_isos {
    check(&checked, &[&shared], true);
  } else {
    let ei = root.join("ei.nodes.json");
    let mut ei_graph = graph.clone();
    ei_graph["nodes"]
      .as_object_mut()
      .unwrap()
      .remove(EOS_NODE)
      .unwrap();
    write_json(&ei, &ei_graph);
    let eos = root.join("eos.nodes.json");
    graph["nodes"]
      .as_object_mut()
      .unwrap()
      .remove(EI_NODE)
      .unwrap();
    write_json(&eos, &graph);
    let rejected = root.join("missing-eos");
    let error = check(&rejected, &[&ei], false);
    assert!(
      error.contains("cover every declared software node"),
      "{error}"
    );
    assert!(!rejected.join("qualification.json").exists());
    eprintln!("An incomplete graph set failed the EOS contribution coverage check");
    check(&checked, &[&shared, &ei, &eos], true);
  }
  let report_path = checked.join("check.json");
  let mut report = read_json(&report_path);
  assert_eq!(report["qualified"], true, "{report}");
  assert_eq!(report["owner_validation"], "passed");
  assert_eq!(report["managed_replay"], "passed");
  authoring_metadata::assert_metadata(
    &read_json(&checked.join("release.json")),
    VERSION,
    &source_commit,
  );

  let receipt_sha256 = hex::encode(Sha256::digest(
    fs::read(checked.join("isolated-store/data/state/packages/test/paired/0.2.0/receipt.json"))
      .unwrap(),
  ));
  let mut revisions = BTreeSet::new();
  let mut runs = BTreeSet::new();
  let graphs = if include_isos {
    &[(0, true, true)][..]
  } else {
    &[(0, true, true), (1, true, false), (2, false, true)]
  };
  for &(index, ei_selected, eos_selected) in graphs {
    let graph = checked.join(format!("graph-{index}"));
    let apply = read_json(&graph.join("apply.json"));
    let revision = &apply["revision"];
    assert_eq!(apply["applied"], true, "{apply}");
    assert!(
      revisions.insert(revision.as_str().unwrap().to_owned()),
      "{apply}"
    );
    for (lane, owner, selected) in [
      ("ei-worker", "ei", ei_selected),
      ("eos-software", "eos-primary", eos_selected),
      ("isos-ui", "isos", include_isos),
    ] {
      let replay = graph.join("managed-replay").join(lane);
      if selected {
        let run = assert_owner_evidence(&replay, owner, &receipt_sha256, revision);
        assert!(runs.insert(run));
        eprintln!("Graph {index} qualified {owner} with typed output and confirmed Stop");
      } else {
        assert!(!replay.exists(), "{replay:?} should not have been replayed");
      }
    }
  }

  let attestation_path = checked.join("qualification.json");
  let attestation = read_json(&attestation_path);
  if include_isos {
    for key in ["ei_replay", "eos_software_replay", "isos_ui_replay"] {
      assert!(attestation[key].is_object(), "{attestation}");
    }
    return;
  }
  let original = fs::read(&attestation_path).unwrap();
  let original_report = fs::read(&report_path).unwrap();
  let release = ["pkg", "release", "--checked", checked.to_str().unwrap()];
  for (key, diagnostic) in [("ei_replay", "EI"), ("eos_software_replay", "EOS software")] {
    assert!(attestation[key].is_object(), "{attestation}");
    let mut incomplete = attestation.clone();
    incomplete.as_object_mut().unwrap().remove(key).unwrap();
    let bytes = serde_json::to_vec(&incomplete).unwrap();
    report["qualification_sha256"] = json!(hex::encode(Sha256::digest(&bytes)));
    fs::write(&attestation_path, bytes).unwrap();
    write_json(&report_path, &report);
    let failure = outcome(run(&release), false);
    assert!(
      failure.contains(&format!("checked {diagnostic} replay evidence differs")),
      "{failure}"
    );
    assert!(!preflight.exists());
  }
  fs::write(&attestation_path, original).unwrap();
  fs::write(&report_path, original_report).unwrap();
  let stub = outcome(run(&release), false);
  assert!(stub.contains("cannot inspect GitHub releases"), "{stub}");
  assert_eq!(fs::read_to_string(&preflight).unwrap(), "release list\n");
  eprintln!("Checked release required both owner proofs and reached the local preflight stub");
}
