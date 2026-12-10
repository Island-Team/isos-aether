//! Verify SDK scaffold, build, archive verification and source installation.

#[path = "support/authoring_metadata.rs"]
mod authoring_metadata;
#[path = "support/isos_endpoint_qualification.rs"]
mod isos_endpoint_qualification;
#[path = "support/isos_worker_qualification.rs"]
mod isos_worker_qualification;
use serde_json::Value;
use std::{fs, path::Path, process::Command};

#[test]
fn scaffold_build_verify_and_install_source() {
  let temp = tempfile::tempdir().unwrap();
  let checkout = temp.path().join("filter");
  let archive_dir = temp.path().join("bundle");
  let sdk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../isos-node-sdk");
  let binary = env!("CARGO_BIN_EXE_isos");
  let invoke = |args: &[&str]| {
    Command::new(binary)
      .current_dir(temp.path())
      .args(args)
      .env("ISOS_HOME", temp.path().join("home"))
      .env("ISOS_CLI", binary)
      .env("CARGO_NET_OFFLINE", "true")
      .env("CARGO_TARGET_DIR", checkout.join("target"))
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_PROFILE")
      .env_remove("ISOS_MODE")
      .output()
      .unwrap()
  };
  let isos = |args: &[&str]| {
    let output = invoke(args);
    assert!(
      output.status.success(),
      "{args:?}\n{}\n{}",
      String::from_utf8_lossy(&output.stdout),
      String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
  };
  isos(&[
    "pkg",
    "new",
    "test/filter",
    "--sdk-source",
    sdk.to_str().unwrap(),
    "--output",
    checkout.to_str().unwrap(),
  ]);
  assert!(!temp.path().join("home").exists());
  fs::copy(
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock"),
    checkout.join("Cargo.lock"),
  )
  .unwrap();
  isos(&[
    "pkg",
    "build",
    "--source",
    checkout.to_str().unwrap(),
    "--output",
    archive_dir.to_str().unwrap(),
    "--version",
    "0.2.1",
  ]);
  let manifest = archive_dir.join("release.json");
  let release: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
  assert!(release.get("source_url").is_none());
  assert!(release.get("release_url").is_none());
  assert!(release.get("compatibility").is_none());
  assert_eq!(release["version"], "0.2.1");
  assert_eq!(release["contracts"][0], "isos.package-lineage.v1");
  assert_eq!(
    release["node_contributions"]["node_types"][0]["id"],
    "isos.ui.pkg-test-filter.scale@v0.2"
  );
  let source: serde_json::Value =
    serde_json::from_str(&fs::read_to_string(checkout.join("isos-package.json")).unwrap()).unwrap();
  assert_eq!(source["nodes"][0]["interface"], "isos.ui.external.v1");
  assert!(source["nodes"][0].get("language").is_none());
  assert_eq!(
    release["node_contributions"]["processes"][0]["lifecycle_adapter"],
    "unix-socket-v1"
  );
  let uuid = source["package"]["uuid"].as_str().unwrap();
  assert_eq!(release["contracts"][1], format!("isos.package-uuid.{uuid}"));
  assert_eq!(uuid.len(), 36);
  assert_eq!(&uuid[14..15], "4");
  assert_eq!(
    release["node_contributions"]["data_types"][0]["id"],
    format!("p{}.pkg-test-filter.sample@v0.1", uuid.replace('-', ""))
  );
  isos(&[
    "pkg",
    "verify",
    manifest.to_str().unwrap(),
    archive_dir.join("payload.tar.gz").to_str().unwrap(),
  ]);
  let denied = Command::new(binary)
    .args(["pkg", "add-path", checkout.to_str().unwrap()])
    .env("ISOS_HOME", temp.path().join("denied-home"))
    .output()
    .unwrap();
  assert!(!denied.status.success());
  assert!(String::from_utf8_lossy(&denied.stderr).contains("--allow-source-build"));
  assert!(!temp.path().join("denied-home").exists());

  isos(&[
    "pkg",
    "add-path",
    "./filter",
    "--id",
    "test/filter",
    "--allow-source-build",
  ]);
  let bindings: Value = serde_json::from_slice(
    &fs::read(temp.path().join("home/config/package-sources.json")).unwrap(),
  )
  .unwrap();
  assert_eq!(
    bindings["sources"]["test/filter"],
    checkout.to_str().unwrap()
  );
  let source_path = checkout.join("isos-package.json");
  let source_text = fs::read_to_string(&source_path).unwrap();
  let different_uuid = "18c78aec-ab04-4f05-a6b7-b5f193613f1a";
  fs::write(&source_path, source_text.replace(uuid, different_uuid)).unwrap();
  let refresh = invoke(&["pkg", "add-path", "./filter", "--allow-source-build"]);
  assert!(!refresh.status.success());
  assert!(String::from_utf8_lossy(&refresh.stderr).contains("source package lineage changed"));
  let sources: Value = serde_json::from_slice(&isos(&["pkg", "list", "--json"])).unwrap();
  assert_eq!(sources[0]["package_uuid"], uuid);
  assert_eq!(sources[0]["status"], "verified");
  let prebuilt_root = temp.path().join("standalone");
  fs::create_dir(&prebuilt_root).unwrap();
  let invoke_standalone = |args: &[&str]| {
    Command::new(binary)
      .current_dir(&prebuilt_root)
      .args(args)
      .env("ISOS_HOME", prebuilt_root.join("home"))
      .env("PATH", "")
      .env_remove("ISOS_CLI")
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_PROFILE")
      .env_remove("ISOS_MODE")
      .output()
      .unwrap()
  };
  let standalone = |args: &[&str]| {
    let output = invoke_standalone(args);
    assert!(
      output.status.success(),
      "{args:?}\n{}",
      String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
  };
  let asset = archive_dir.join("payload.tar.gz");
  let mut install = vec![
    "pkg",
    "install",
    "--manifest",
    manifest.to_str().unwrap(),
    "--asset",
    asset.to_str().unwrap(),
    "--allow-unapproved",
  ];
  let preview = invoke_standalone(&install);
  assert!(!preview.status.success());
  let diagnostics = String::from_utf8_lossy(&preview.stderr);
  let approval = diagnostics
    .lines()
    .find_map(|line| line.split_once("--approve-plan ").map(|(_, digest)| digest))
    .expect("local archive plan approval digest");
  install.extend(["--approve-plan", approval]);
  standalone(&install);
  let installed: Value = serde_json::from_slice(&standalone(&["pkg", "list", "--json"])).unwrap();
  assert_eq!(installed[0]["status"], "verified");
  assert_eq!(installed[0]["package_uuid"], uuid);
  assert_eq!(installed[0]["version"], "0.2.1");
  let store = prebuilt_root.join("home/data/isos/state/packages/test/filter/0.2.1");
  let receipt_path = store.join("receipt.json");
  let mut receipt: Value = serde_json::from_slice(&fs::read(&receipt_path).unwrap()).unwrap();
  assert_eq!(receipt["package_uuid"], uuid);

  // An older manager omitted this field. Recover the claim from the verified archive.
  receipt.as_object_mut().unwrap().remove("package_uuid");
  fs::write(&receipt_path, serde_json::to_vec(&receipt).unwrap()).unwrap();
  let legacy: Value = serde_json::from_slice(&standalone(&["pkg", "list", "--json"])).unwrap();
  assert_eq!(legacy[0]["package_uuid"], uuid);

  fs::write(store.join("package-lineage.json"), b"{}").unwrap();
  let damaged: Value = serde_json::from_slice(&standalone(&["pkg", "list", "--json"])).unwrap();
  assert_eq!(damaged[0]["status"], "unavailable");
  assert!(damaged[0].get("package_uuid").is_none());
  let aggregate = temp.path().join("multiple-targets");
  let mut source: Value = serde_json::from_str(&source_text).unwrap();
  source["nodes"]
    .as_array_mut()
    .unwrap()
    .push(serde_json::json!({"interface":"isos.ui.external.v1","target":"alpha"}));
  fs::write(&source_path, serde_json::to_vec_pretty(&source).unwrap()).unwrap();
  let cargo_dir = checkout.join("src/bin");
  fs::create_dir(&cargo_dir).unwrap();
  let worker = fs::read_to_string(checkout.join("src/main.rs")).unwrap();
  fs::write(
    cargo_dir.join("alpha.rs"),
    worker.replace(".scale@v0.2", ".alpha@v0.2"),
  )
  .unwrap();
  authoring_metadata::declare(&checkout, "");
  let source_commit = authoring_metadata::commit(&checkout);
  isos(&[
    "pkg",
    "build",
    "--source",
    checkout.to_str().unwrap(),
    "--output",
    aggregate.to_str().unwrap(),
    "--version",
    "0.2.7",
  ]);
  let combined: Value =
    serde_json::from_slice(&fs::read(aggregate.join("release.json")).unwrap()).unwrap();
  authoring_metadata::assert_metadata(&combined, "0.2.7", &source_commit);
  assert_eq!(
    combined["compatibility"]["isos_min_inclusive"],
    env!("CARGO_PKG_VERSION")
  );
  assert_eq!(
    combined["compatibility"]["required_owner_capabilities"],
    serde_json::json!([])
  );
  let contributions = &combined["node_contributions"];
  assert_eq!(contributions["node_types"].as_array().unwrap().len(), 2);
  assert_eq!(
    contributions["node_types"][0]["id"],
    "isos.ui.pkg-test-filter.alpha@v0.2"
  );
  assert_eq!(contributions["data_types"].as_array().unwrap().len(), 1);
  assert_eq!(contributions["processes"][0]["entrypoint"], "bin/alpha");
  assert_eq!(
    contributions["processes"][1]["entrypoint"],
    "bin/isos-worker"
  );
  let checked = temp.path().join("candidate");
  let unqualified = invoke(&[
    "pkg",
    "check",
    "--source",
    checkout.to_str().unwrap(),
    "--output",
    checked.to_str().unwrap(),
    "--version",
    "0.2.7",
  ]);
  assert!(
    !unqualified.status.success(),
    "a public manifest alone cannot qualify a release"
  );
  let report: Value = serde_json::from_slice(&unqualified.stdout)
    .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&unqualified.stderr)));
  assert_eq!(report["qualified"], false);
  assert!(!checked.join("qualification.json").exists());
  let candidate: Value =
    serde_json::from_slice(&fs::read(checked.join("release.json")).unwrap()).unwrap();
  authoring_metadata::assert_metadata(&candidate, "0.2.7", &source_commit);
  let archive = fs::File::open(aggregate.join("payload.tar.gz")).unwrap();
  let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(archive));
  let paths: Vec<_> = archive
    .entries()
    .unwrap()
    .map(|entry| entry.unwrap().path().unwrap().into_owned())
    .collect();
  assert!(paths.contains(&Path::new("bin/alpha").to_path_buf()));
  assert!(paths.contains(&Path::new("bin/isos-worker").to_path_buf()));
}
