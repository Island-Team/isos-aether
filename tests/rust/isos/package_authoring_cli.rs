//! Verify SDK scaffold, build, archive verification and source installation.

#[path = "support/authoring_metadata.rs"]
mod authoring_metadata;
use serde_json::Value;
use std::{fs, path::Path, process::Command};

#[cfg(target_os = "linux")]
#[test]
fn offline_source_install_isolates_builder_and_preserves_slot_on_missing_dependency() {
  use std::os::unix::fs::PermissionsExt;
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  if !Command::new("unshare")
    .args(["--user", "--map-current-user", "--net", "--", "true"])
    .output()
    .is_ok_and(|output| output.status.success())
  {
    eprintln!("test host does not support unprivileged network namespaces");
    return;
  }
  let net = fs::read_link("/proc/self/ns/net").unwrap();
  let home = root.join("home");
  let main = |args: &[&str]| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .current_dir(root)
      .env("ISOS_HOME", &home)
      .env("ISOS_CLI", env!("CARGO_BIN_EXE_isos"))
      .env("EXPECTED_PARENT_NET", &net)
      .args(args)
      .output()
      .unwrap()
  };
  let created = main(&["pkg", "new", "test/offline"]);
  assert!(created.status.success());
  let source = root.join("checkout");
  fs::create_dir(&source).unwrap();
  fs::rename(root.join("offline"), source.join("package")).unwrap();
  let script = source.join("build.sh");
  fs::write(
    &script,
    concat!(
      "#!/bin/sh\nset -eu\n",
      "test \"$(readlink /proc/self/ns/net)\" != \"$EXPECTED_PARENT_NET\"\n",
      "exec \"$ISOS_CLI\" pkg build --source package \"$@\"\n",
    ),
  )
  .unwrap();
  let service = source.join("package/bin/service");
  fs::write(&service, "#!/bin/sh\nexit 0\n").unwrap();
  for executable in [script, service] {
    fs::set_permissions(executable, fs::Permissions::from_mode(0o755)).unwrap();
  }
  let args = [
    "pkg",
    "install",
    "test/offline@source",
    "--source",
    source.to_str().unwrap(),
    "--offline",
  ];
  let installed = main(&args);
  assert!(
    installed.status.success(),
    "{}",
    String::from_utf8_lossy(&installed.stderr)
  );
  let receipt_path = home.join("data/isos/state/packages/test/offline/source/receipt.json");
  let receipt = fs::read(&receipt_path).unwrap();
  let manifest = source.join("package/isos-package.toml");
  let mut document = fs::read_to_string(&manifest).unwrap();
  document.push_str("\n[[dependencies]]\nid = \"test/missing\"\nversion = \"1.0.0\"\nuuid = \"5e16f74b-ff53-4eb3-a849-1f49b2ead970\"\n");
  fs::write(manifest, document).unwrap();
  let missing = main(&args);
  assert!(!missing.status.success());
  assert!(String::from_utf8_lossy(&missing.stderr).contains("test/missing"));
  assert_eq!(fs::read(receipt_path).unwrap(), receipt);
  assert!(
    !main(&["pkg", "install", "test/offline@source", "--offline"])
      .status
      .success()
  );
}

#[test]
fn default_scaffold_creates_external_service_configuration_without_source() {
  use std::os::unix::fs::PermissionsExt;

  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let invoke = |args: &[&str]| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .current_dir(root)
      .env_clear()
      .env("HOME", root.join("home"))
      .args(args)
      .output()
      .unwrap()
  };
  let created = invoke(&["pkg", "new", "test/camera"]);
  assert!(
    created.status.success(),
    "{}",
    String::from_utf8_lossy(&created.stderr)
  );
  assert_eq!(created.stdout, b"camera\n");
  let checkout = root.join("camera");
  let files = fs::read_dir(&checkout)
    .unwrap()
    .map(|entry| entry.unwrap().file_name().into_string().unwrap())
    .collect::<std::collections::BTreeSet<_>>();
  assert_eq!(
    files,
    [
      ".gitignore",
      "bin",
      "config",
      "isos-package.toml",
      "launch.json"
    ]
    .map(str::to_owned)
    .into_iter()
    .collect()
  );
  assert_eq!(fs::read_dir(checkout.join("bin")).unwrap().count(), 0);
  let build = ["pkg", "build", "--source", "camera", "--output", "bundle"];
  assert!(!invoke(&build).status.success());
  assert!(!root.join("bundle/release.json").exists());

  let program = checkout.join("bin/service");
  fs::write(&program, "#!/bin/sh\nexit 0\n").unwrap();
  fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
  let built = invoke(&build);
  assert!(
    built.status.success(),
    "{}",
    String::from_utf8_lossy(&built.stderr)
  );
  let release: Value =
    serde_json::from_slice(&fs::read(root.join("bundle/release.json")).unwrap()).unwrap();
  let services = release["node_contributions"]["runtime_services"]
    .as_array()
    .unwrap();
  assert_eq!(services[0]["entrypoint"], "bin/service");
  assert_eq!(services[0]["args"][0], "${socket}");
  assert_eq!(services[0]["config_service_type"], "camera");
  assert!(!root.join("home").exists());
}

#[test]
fn package_init_lists_service_requirements_and_saves_only_valid_local_inputs() {
  use std::os::unix::fs::PermissionsExt;
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let cli = |args: &[&str]| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .current_dir(root)
      .env("ISOS_HOME", root.join("home"))
      .args(args)
      .output()
      .unwrap()
  };
  let success = |output: std::process::Output| {
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
  };
  success(cli(&["pkg", "new", "test/camera"]));
  let checkout = root.join("camera");
  let launch_path = checkout.join("launch.json");
  let mut launch: Value = serde_json::from_slice(&fs::read(&launch_path).unwrap()).unwrap();
  launch[0]["requirements"] =
    serde_json::json!([{"path":"${config.service.device_id}", "kind":"file"}]);
  fs::write(launch_path, serde_json::to_vec(&launch).unwrap()).unwrap();
  let program = checkout.join("bin/service");
  fs::write(&program, "#!/bin/sh\nexit 0\n").unwrap();
  fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
  success(cli(&["pkg", "add-path", "camera"]));
  let pin = "test/camera@source";
  let before = success(cli(&["pkg", "config", "show", pin]));
  let missing = cli(&["pkg", "init", pin, "--service", "camera"]);
  assert!(!missing.status.success());
  let report = String::from_utf8_lossy(&missing.stdout);
  assert!(report.contains("${config.service.device_id} (file)"));
  assert!(report.contains("CAMERA_DEVICE_ID <- ${config.service.device_id}"));

  fs::write(root.join("draft.toml"), &before).unwrap();
  assert!(
    !cli(&["pkg", "init", pin, "--values", "draft.toml"])
      .status
      .success()
  );
  assert_eq!(success(cli(&["pkg", "config", "show", pin])), before);
  let device = root.join("device");
  fs::write(&device, "prepared fixture").unwrap();
  let ready = String::from_utf8(before).unwrap().replace(
    "device_id = \"camera0\"",
    &format!("device_id = {:?}", device),
  );
  fs::write(root.join("draft.toml"), &ready).unwrap();
  success(cli(&["pkg", "init", pin, "--values", "draft.toml"]));
  assert_eq!(
    success(cli(&["pkg", "config", "show", pin])),
    format!("{ready}\n").as_bytes()
  );
  let repeat = success(cli(&["pkg", "init", pin, "--service", "camera"]));
  assert!(String::from_utf8_lossy(&repeat).contains("Local package prerequisites ready"));
}

#[test]
fn scaffold_build_verify_and_install_source() {
  let temp = tempfile::tempdir().unwrap();
  let checkout = temp.path().join("filter");
  let archive_dir = temp.path().join("bundle");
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
    "--interface",
    "isos_node_v1",
    "--output",
    checkout.to_str().unwrap(),
  ]);
  assert!(!temp.path().join("home").exists());
  // Linked native modules can contain holes on architectures with large page alignment.
  fs::File::create(checkout.join("sparse.bin"))
    .unwrap()
    .set_len(128 * 1024)
    .unwrap();
  let source_path = checkout.join("isos-package.toml");
  let manifest = fs::read_to_string(&source_path).unwrap();
  fs::write(source_path, format!("files = [\"sparse.bin\"]\n{manifest}")).unwrap();
  let removed = invoke(&[
    "pkg",
    "new",
    "test/obsolete",
    "--interface",
    "isos.ui.external.v1",
  ]);
  assert!(!removed.status.success());
  assert!(!temp.path().join("obsolete").exists());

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
    "eos.software.pkg-test-filter.count@v0.2"
  );
  let source: serde_json::Value =
    toml::from_str(&fs::read_to_string(checkout.join("isos-package.toml")).unwrap()).unwrap();
  assert_eq!(source["nodes"][0]["interface"], "isos_node_v1");
  assert!(source["nodes"][0].get("language").is_none());
  assert_eq!(
    release["node_contributions"]["libraries"][0]["path"],
    "lib/eos-node.so"
  );
  let uuid = source["package"]["uuid"].as_str().unwrap();
  assert_eq!(release["contracts"][1], format!("isos.package-uuid.{uuid}"));
  assert_eq!(uuid.len(), 36);
  assert_eq!(&uuid[14..15], "4");
  assert_eq!(
    release["node_contributions"]["data_types"][0]["id"],
    format!("p{}.pkg-test-filter.sample@v0.1", uuid.replace('-', ""))
  );
  let archive = fs::File::open(archive_dir.join("payload.tar.gz")).unwrap();
  let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(archive));
  let usage = archive
    .entries()
    .unwrap()
    .map(Result::unwrap)
    .find(|entry| entry.path().unwrap() == Path::new("generated/type-usage.json"))
    .unwrap();
  let usage: Value = serde_json::from_reader(usage).unwrap();
  let node = &release["node_contributions"]["node_types"][0];
  for direction in ["inputs", "outputs"] {
    for port in node[direction].as_array().unwrap() {
      let datatype = port["data_type"].as_str().unwrap();
      assert!(usage[datatype].as_array().unwrap().iter().any(|entry| {
        entry["node_type"] == node["id"]
          && entry["port"] == port["name"]
          && entry["direction"] == direction
      }));
    }
  }
  isos(&[
    "pkg",
    "verify",
    manifest.to_str().unwrap(),
    archive_dir.join("payload.tar.gz").to_str().unwrap(),
  ]);
  isos(&["pkg", "add-path", "./filter", "--id", "test/filter"]);
  let bindings: Value = serde_json::from_slice(
    &fs::read(temp.path().join("home/config/package-sources.json")).unwrap(),
  )
  .unwrap();
  assert_eq!(
    bindings["sources"]["test/filter"],
    checkout.to_str().unwrap()
  );
  let source_path = checkout.join("isos-package.toml");
  let source_text = fs::read_to_string(&source_path).unwrap();
  let json_entry = checkout.join("isos-package.json");
  fs::write(&json_entry, r#"{"package":{"id":"ignored/old-source"}}"#).unwrap();
  isos(&[
    "pkg",
    "build",
    "--source",
    "./filter",
    "--output",
    "toml-bundle",
    "--version",
    "0.2.1",
  ]);
  assert!(temp.path().join("toml-bundle/release.json").is_file());
  fs::remove_file(&source_path).unwrap();
  let retired = invoke(&[
    "pkg",
    "build",
    "--source",
    "./filter",
    "--output",
    "retired-source",
  ]);
  assert!(!retired.status.success());
  let stderr = String::from_utf8_lossy(&retired.stderr);
  assert!(
    stderr.contains("locate package source manifest isos-package.toml"),
    "{stderr}"
  );
  assert!(!temp.path().join("retired-source/release.json").exists());
  let retired = invoke(&["pkg", "add-path", "./filter"]);
  assert!(!retired.status.success());
  let stderr = String::from_utf8_lossy(&retired.stderr);
  assert!(
    stderr.contains("locate package source entry isos-package.toml"),
    "{stderr}"
  );
  fs::remove_file(json_entry).unwrap();
  let different_uuid = "18c78aec-ab04-4f05-a6b7-b5f193613f1a";
  fs::write(&source_path, source_text.replace(uuid, different_uuid)).unwrap();
  let refresh = invoke(&["pkg", "add-path", "./filter"]);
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
  let mut source: Value = toml::from_str(&source_text).unwrap();
  source["nodes"]
    .as_array_mut()
    .unwrap()
    .push(serde_json::json!({"interface":"isos_node_v1","target":"alpha"}));
  fs::write(&source_path, toml::to_string_pretty(&source).unwrap()).unwrap();
  let counter = fs::read_to_string(checkout.join("node.cpp")).unwrap();
  fs::write(
    checkout.join("alpha.cpp"),
    counter.replace("\"count\",", "\"alpha\","),
  )
  .unwrap();
  let cmake = checkout.join("CMakeLists.txt");
  let cmake_source = fs::read_to_string(&cmake).unwrap();
  fs::write(cmake, cmake_source + "isos_add_eos_node(alpha alpha.cpp)\n").unwrap();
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
    "eos.software.pkg-test-filter.alpha@v0.2"
  );
  assert_eq!(contributions["data_types"].as_array().unwrap().len(), 1);
  assert_eq!(contributions["libraries"][0]["path"], "lib/alpha.so");
  assert_eq!(contributions["libraries"][1]["path"], "lib/eos-node.so");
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
  assert!(paths.contains(&Path::new("lib/alpha.so").to_path_buf()));
  assert!(paths.contains(&Path::new("lib/eos-node.so").to_path_buf()));
}

#[test]
fn toml_protobuf_only_package_builds_verified_catalogs() {
  let root = tempfile::tempdir().unwrap();
  let source = root.path().join("source");
  fs::create_dir_all(source.join("proto")).unwrap();
  fs::write(
    source.join("isos-package.toml"),
    r#"format_version = 2
[package]
id = "test/proto-only"
version = "0.2.0"
uuid = "f36fd32f-936b-4417-8ba9-9d57807a25ac"

[protobuf]
sources = ["sample.proto"]
"#,
  )
  .unwrap();
  fs::write(
    source.join("proto/sample.proto"),
    r#"syntax = "proto3";
package qualification;
import "options/capability.proto";
message Sample {
  option (island.node.v1.payload) = {
    id: "qualification.sample@v0.1" version: "0.1" description: "Sample"
    max_payload_bytes: 1024 capability: "qualification.sample"
    stop_semantics: "Run-bound Stop" completion_semantics: "Separate evidence"
  };
  bool ready = 1;
}
"#,
  )
  .unwrap();
  let pool = root.path().join("contract-pool");
  let config = root.path().join("isos.toml");
  fs::write(
    &config,
    format!("[contracts]\nroot = {:?}\n", pool.to_str().unwrap()),
  )
  .unwrap();
  let invoke = |arguments: &[&str]| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .args(arguments)
      .env("ISOS_CONFIG", &config)
      .current_dir(root.path())
      .output()
      .unwrap()
  };
  let built = invoke(&["pkg", "build", "--source", "source", "--output", "output"]);
  assert!(
    built.status.success(),
    "{}",
    String::from_utf8_lossy(&built.stderr)
  );
  let read_catalog = |path: &str| -> Value {
    let archive = fs::File::open(root.path().join(path).join("payload.tar.gz")).unwrap();
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    let entry = archive
      .entries()
      .unwrap()
      .map(Result::unwrap)
      .find(|entry| entry.path().unwrap() == Path::new("generated/catalog.json"))
      .unwrap();
    serde_json::from_reader(entry).unwrap()
  };
  let catalog = read_catalog("output");
  let release: Value =
    serde_json::from_slice(&fs::read(root.path().join("output/release.json")).unwrap()).unwrap();
  assert_eq!(
    release["node_contributions"]["data_types"][0]["id"],
    "qualification.sample@v0.1"
  );
  assert!(release.get("generated_catalog").is_none());
  assert_eq!(catalog["proto_sources"][0]["path"], "proto/sample.proto");
  assert_eq!(catalog["node_types"]["path"], "generated/node-types.json");
  let verified = invoke(&[
    "pkg",
    "verify",
    "output/release.json",
    "output/payload.tar.gz",
  ]);
  assert!(
    verified.status.success(),
    "{}",
    String::from_utf8_lossy(&verified.stderr)
  );
  let rebuilt = invoke(&["pkg", "build", "--source", "source", "--output", "rebuild"]);
  assert!(
    rebuilt.status.success(),
    "{}",
    String::from_utf8_lossy(&rebuilt.stderr)
  );
  assert_eq!(read_catalog("rebuild"), catalog);
  let snapshots = fs::read_dir(pool.join("snapshots"))
    .unwrap()
    .collect::<Vec<_>>();
  assert_eq!(
    snapshots.len(),
    1,
    "unchanged inputs must reuse the snapshot"
  );
  let snapshot = snapshots
    .into_iter()
    .next()
    .unwrap()
    .unwrap()
    .path()
    .join("proto");
  assert!(snapshot.join("options/capability.proto").is_file());
  assert!(snapshot.join("google/protobuf/descriptor.proto").is_file());
  let staged = snapshot.join("sample.proto");
  assert!(fs::metadata(&staged).unwrap().permissions().readonly());
  assert_eq!(
    fs::read(&staged).unwrap(),
    fs::read(source.join("proto/sample.proto")).unwrap()
  );
  assert!(fs::read_dir(pool.join("sources/sha256")).unwrap().count() > 1);

  let unexpected = snapshot.join("unlisted.proto");
  fs::write(&unexpected, "syntax = \"proto3\";").unwrap();
  let corrupted = invoke(&[
    "pkg",
    "build",
    "--source",
    "source",
    "--output",
    "corrupted",
  ]);
  assert!(!corrupted.status.success());
  assert!(
    String::from_utf8_lossy(&corrupted.stderr).contains("unexpected file in Protobuf snapshot")
  );
  assert!(!root.path().join("corrupted/release.json").exists());
  fs::remove_file(unexpected).unwrap();

  let sample = source.join("proto/sample.proto");
  let original = fs::read_to_string(&sample).unwrap();
  fs::write(
    &sample,
    original.replace(
      "package qualification;",
      "package qualification;\nimport \"unlisted.proto\";",
    ),
  )
  .unwrap();
  fs::write(
    source.join("proto/unlisted.proto"),
    "syntax = \"proto3\";\nmessage Unlisted {}\n",
  )
  .unwrap();
  let rejected = invoke(&["pkg", "build", "--source", "source", "--output", "rejected"]);
  assert!(!rejected.status.success());
  let error = String::from_utf8_lossy(&rejected.stderr);
  assert!(error.contains("unlisted.proto"), "{error}");
  assert!(!root.path().join("rejected/payload.tar.gz").exists());
  assert!(!root.path().join("rejected/release.json").exists());
}

#[test]
fn plain_protobuf_generation_reviews_locks_and_builds_exact_payloads() {
  let root = tempfile::tempdir().unwrap();
  let source = root.path().join("source");
  fs::create_dir_all(source.join("proto")).unwrap();
  fs::write(
    source.join("isos-package.toml"),
    r#"format_version = 2
[package]
id = "test/plain-proto"
version = "0.2.0"
uuid = "f36fd32f-936b-4417-8ba9-9d57807a25ac"
"#,
  )
  .unwrap();
  let proto = source.join("proto/types.proto");
  let original = r#"syntax = "proto3";
package counter;
message Reading {
  int32 value = 1;
  optional bool ready = 2;
}
message PrivateHelper {
  string internal = 1;
}
"#;
  fs::write(&proto, original).unwrap();
  let run = |args: &[&str]| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .args(args)
      .current_dir(&source)
      .env("ISOS_HOME", root.path().join("home"))
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_MODE")
      .output()
      .unwrap()
  };
  let pass = |args: &[&str]| {
    let output = run(args);
    assert!(
      output.status.success(),
      "{args:?}: {}",
      String::from_utf8_lossy(&output.stderr)
    );
  };
  let fail = |args: &[&str], message: &str| {
    let output = run(args);
    assert!(!output.status.success(), "{args:?}");
    assert!(
      String::from_utf8_lossy(&output.stderr).contains(message),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
  };
  let lock = source.join("contracts.lock.json");
  pass(&["proto", "generate", "--export", "counter.Reading"]);
  assert!(!lock.exists());
  assert!(
    source
      .join("build/contracts/contracts.lock.candidate.json")
      .is_file()
  );
  fail(
    &[
      "proto",
      "generate",
      "--export",
      "counter.Reading",
      "--output",
      ".",
    ],
    "separate output directory",
  );
  assert!(!lock.exists());
  fail(
    &["pkg", "build", "--source", ".", "--output", "unreviewed"],
    "require contracts.lock.json",
  );
  pass(&[
    "proto",
    "generate",
    "--export",
    "counter.Reading",
    "--write-lock",
  ]);
  pass(&["proto", "generate", "--check"]);
  let descriptor: Value = serde_json::from_slice(
    &fs::read(source.join("build/contracts/descriptors/counter.Reading.json")).unwrap(),
  )
  .unwrap();
  assert_eq!(
    descriptor["id"],
    "pkg.pf36fd32f936b44178ba99d57807a25ac.counter.Reading@v1.0"
  );
  let preview: Value =
    serde_json::from_slice(&fs::read(source.join("build/contracts/catalog.json")).unwrap())
      .unwrap();
  let id = descriptor["id"].as_str().unwrap();
  let bindings = preview["bindings"][id]["directory"].as_str().unwrap();
  let bindings = source.join("build/contracts").join(bindings);
  for artifact in ["bindings.rs", "bindings.hpp", "bindings.py"] {
    assert!(bindings.join(artifact).is_file());
  }
  assert_eq!(
    descriptor["schema"]["required"],
    serde_json::json!(["value"])
  );
  assert_eq!(
    descriptor["schema"]["properties"]["ready"]["type"],
    "boolean"
  );
  assert!(
    !source
      .join("build/contracts/schemas/counter.PrivateHelper.json")
      .exists()
  );
  pass(&["pkg", "build", "--source", ".", "--output", "release"]);
  pass(&[
    "pkg",
    "verify",
    "release/release.json",
    "release/payload.tar.gz",
  ]);
  let archive = fs::File::open(source.join("release/payload.tar.gz")).unwrap();
  let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(archive));
  let entry = archive
    .entries()
    .unwrap()
    .map(Result::unwrap)
    .find(|entry| {
      entry.path().unwrap() == Path::new("generated/proto/descriptors/counter.Reading.json")
    })
    .unwrap();
  assert_eq!(
    serde_json::from_reader::<_, Value>(entry).unwrap(),
    descriptor
  );

  fs::remove_dir_all(source.join("build/contracts")).unwrap();
  pass(&["proto", "generate", "--check"]);
  assert!(!source.join("build/contracts").exists());
  pass(&[
    "proto",
    "generate",
    "--output",
    "separate-preview",
    "--write-lock",
  ]);
  pass(&["proto", "generate", "--check"]);
  assert!(source.join("separate-preview/catalog.json").is_file());
  assert!(!source.join("build/contracts/catalog.json").exists());
  let accepted = fs::read(&lock).unwrap();
  fs::write(&proto, original.replace("value = 1", "value = 3")).unwrap();
  fail(
    &["pkg", "build", "--source", ".", "--output", "changed"],
    "differs from the generated contract",
  );
  assert!(!source.join("changed/payload.tar.gz").exists());
  fail(
    &["proto", "generate", "--write-lock"],
    "requires an explicit new export version",
  );
  assert_eq!(fs::read(&lock).unwrap(), accepted);
  pass(&[
    "proto",
    "generate",
    "--export",
    "counter.Reading@v1.1",
    "--write-lock",
  ]);
  pass(&["proto", "generate", "--check"]);
}
