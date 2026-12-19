//! Build with the EI SDK, install offline, and run the verified worker with EI.

#[path = "support/authoring_metadata.rs"]
mod authoring_metadata;
#[path = "support/ei_qualification.rs"]
mod ei_qualification;

use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn test_system_profile(root: &Path, python: &str) -> (std::path::PathBuf, String) {
  let version_output = Command::new(python)
    .args(["-c", "import sys; print(f'{sys.version_info.major}.{sys.version_info.minor}')"])
    .output()
    .unwrap();
  assert!(version_output.status.success());
  let python_version = String::from_utf8(version_output.stdout).unwrap().trim().to_owned();
  let profile_path = root.join("system-platform.json");
  fs::write(&profile_path, serde_json::to_vec(&serde_json::json!({
    "schema_version":"1", "os": "linux", "distribution":"ubuntu", "distribution_version":"22.04",
    "architecture": std::env::consts::ARCH, "python_version":python_version,
    "python_executable":python, "supported":true
  })).unwrap()).unwrap();
  (profile_path, python_version)
}

#[test]
fn explicit_python_scaffold_needs_no_home_or_sdk_path() {
  let fixture = tempfile::tempdir().unwrap();
  let home = fixture.path().join("home");
  let checkout = fixture.path().join("echo");
  let result = Command::new(env!("CARGO_BIN_EXE_isos"))
    .args([
      "pkg",
      "new",
      "test/echo",
      "--interface",
      "ei.owner.stage.v1",
      "--output",
    ])
    .arg(&checkout)
    .current_dir(fixture.path())
    .env_clear()
    .env("HOME", &home)
    .output()
    .unwrap();
  assert!(
    result.status.success(),
    "{}",
    String::from_utf8_lossy(&result.stderr)
  );
  let bytes = fs::read_to_string(checkout.join("isos-package.toml")).unwrap();
  let source: serde_json::Value = toml::from_str(&bytes).unwrap();
  let target = &source["nodes"][0];
  assert_eq!(target["interface"].as_str(), Some("ei.owner.stage.v1"));
  assert!(target.get("language").is_none());
  assert!(target.get("python").is_none());
  assert!(!home.exists());
}

#[test]
#[ignore = "requires ISOS_EI_TEST_PYTHON pointing to the prepared EI environment"]
fn python_sdk_package_installs_offline_and_completes_owner_lifecycle() {
  let temp = tempfile::tempdir().unwrap();
  let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../..")
    .canonicalize()
    .unwrap();
  let python = std::env::var("ISOS_EI_TEST_PYTHON").unwrap();
  let (profile_path, python_version) = test_system_profile(temp.path(), &python);
  let home = temp.path().join("home");
  let binary = env!("CARGO_BIN_EXE_isos");
  let invoke = |args: &[&str]| {
    let mut command = Command::new(binary);
    command
      .args(args)
      .current_dir(temp.path())
      .env("ISOS_HOME", &home)
      .env("ISOS_SYSTEM_PLATFORM_PROFILE", &profile_path)
      .env("PYTHONPATH", &repo)
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_PROFILE")
      .env_remove("ISOS_MODE");
    if !args.starts_with(&["pkg", "build"]) {
      command.env("PATH", "");
    }
    command.output().unwrap()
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
    "test/echo",
    "--interface",
    "ei.owner.stage.v1",
    "--sdk-source",
    &python,
  ]);
  let checkout = temp.path().join("echo");
  let probe_path = checkout.join("qualification/ei-worker.json");
  let mut probe: Value = serde_json::from_slice(&fs::read(&probe_path).unwrap()).unwrap();
  assert_eq!(
    probe,
    serde_json::json!({"schema_version":1,"cases":[{
      "node_type":"ei.cognition.pkg_test_echo.echo@v0.2",
      "input_port":"text","input":{"text":"hello"},"output_port":"result",
      "expected_output":{"text":"hello"},"invalid_input":{"text":7}
    }]})
  );
  probe["cases"][0]["input"]["text"] = "author probe".into();
  probe["cases"][0]["expected_output"]["text"] = "author probe".into();
  let mut authored_probe = serde_json::to_vec_pretty(&probe).unwrap();
  authored_probe.push(b'\n');
  fs::write(&probe_path, &authored_probe).unwrap();
  authoring_metadata::declare(
    &checkout,
    r#"
[compatibility]
isos_min_inclusive = "0.2.1"
isos_max_exclusive = "0.4.0"

[[compatibility.required_owner_capabilities]]
owner = "ei"
capability = "node-extensions-v1"
"#,
  );
  fs::write(
    checkout.join("pyproject.toml"),
    r#"[project]
requires-python = ">=3.10,<3.15"
"#,
  ).unwrap();
  let source_commit = authoring_metadata::commit(&checkout);
  let outside = temp.path().join("outside-probe.json");
  fs::rename(&probe_path, &outside).unwrap();
  isos(&["pkg", "build", "--source", "echo", "--output", "legacy"]);
  let legacy = fs::File::open(temp.path().join("legacy/payload.tar.gz")).unwrap();
  let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(legacy));
  let paths: Vec<_> = archive
    .entries()
    .unwrap()
    .map(|entry| entry.unwrap().path().unwrap().into_owned())
    .collect();
  assert!(
    paths
      .iter()
      .any(|path| path == Path::new("workers/worker.py"))
  );
  assert!(!paths.iter().any(|path| path.starts_with("qualification")));
  std::os::unix::fs::symlink(&outside, &probe_path).unwrap();
  let rejected = invoke(&["pkg", "build", "--source", "echo", "--output", "unsafe"]);
  assert!(!rejected.status.success());
  assert!(String::from_utf8_lossy(&rejected.stderr).contains("qualification/ei-worker.json"));
  assert!(!temp.path().join("unsafe/payload.tar.gz").exists());
  fs::remove_file(&probe_path).unwrap();
  fs::rename(outside, probe_path).unwrap();
  isos(&["pkg", "build", "--source", "echo", "--output", "bundle"]);
  let bundle = temp.path().join("bundle");
  let manifest = bundle.join("release.json");
  let release: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
  authoring_metadata::assert_metadata(&release, "0.2.0", &source_commit);
  assert_eq!(release["compatibility"]["isos_min_inclusive"], "0.2.1");
  assert_eq!(release["compatibility"]["python_versions"], serde_json::json!(["3.10","3.11","3.12","3.13","3.14"]));
  assert_eq!(release["compatibility"]["python_tested_versions"], serde_json::json!([python_version]));
  assert_eq!(release["compatibility"]["system_profiles"], serde_json::json!(["ubuntu-22.04"]));
  assert_eq!(release["compatibility"]["isos_max_exclusive"], "0.4.0");
  assert_eq!(
    release["node_contributions"]["processes"][0]["entrypoint"],
    "workers/worker.py"
  );
  assert_eq!(
    release["compatibility"]["required_owner_capabilities"],
    serde_json::json!([
      {"owner":"ei","capability":"node-extensions-v1"},
      {"owner":"ei","capability":"ei-python-worker-v1"}
    ])
  );

  let mut unsupported = release;
  unsupported.as_object_mut().unwrap().remove("compatibility");
  fs::write(
    bundle.join("unsupported.json"),
    serde_json::to_vec(&unsupported).unwrap(),
  )
  .unwrap();
  let rejected = invoke(&[
    "pkg",
    "verify",
    "bundle/unsupported.json",
    "bundle/payload.tar.gz",
  ]);
  assert!(!rejected.status.success());
  assert!(String::from_utf8_lossy(&rejected.stderr).contains("capability-gated owner declaration"));
  let install = [
    "pkg",
    "install",
    "--manifest",
    "bundle/release.json",
    "--asset",
    "bundle/payload.tar.gz",
    "--allow-unapproved",
  ];
  let preview = invoke(&install);
  assert!(!preview.status.success());
  let stderr = String::from_utf8_lossy(&preview.stderr);
  let approval = stderr
    .lines()
    .find_map(|line| line.split_once("--approve-plan ").map(|(_, digest)| digest))
    .unwrap_or_else(|| panic!("{stderr}"));
  let mut approved = install.to_vec();
  approved.extend(["--approve-plan", approval]);
  isos(&approved);
  let installed: Value = serde_json::from_slice(&isos(&["pkg", "list", "--json"])).unwrap();
  assert_eq!(installed[0]["status"], "verified");
  fs::remove_dir_all(temp.path().join("echo")).unwrap();

  let store = home.join("data/isos/state/packages/test/echo/0.2.0");
  assert_eq!(
    fs::read(store.join("qualification/ei-worker.json")).unwrap(),
    authored_probe,
  );
  let owner = Command::new(&python)
    .arg("-c")
    .arg(r#"
import os
import sys

from ei.core.system.node_registry import load_registry
from ei.core.system.node_runtime import ExternalNode

root = sys.argv[1]
node_type = "ei.cognition.pkg_test_echo.echo@v0.2"
definition = load_registry([{"id": "test/echo", "version": "0.2.0", "path": root}])[node_type]
outputs = []
os.environ["PYTHONPATH"] = "/missing/owner/override"
worker = ExternalNode(
    definition["_package_root"], definition["_entrypoint"],
    {"instance": {"node_type": node_type, "settings": {"prefix": "echo: "}}, "run_id": "python-e2e", "revision": "a" * 64},
    outputs.append, adapter=definition["implementation"]["lifecycle_adapter"],
)
try:
    assert worker.ready()
    try:
        worker.input({"port": "text", "payload": {"text": 7}})
    except ValueError:
        pass
    else:
        raise AssertionError("invalid typed input unexpectedly accepted")
    worker.input({"port": "text", "payload": {"text": "hello"}})
    assert outputs == [{"port": "result", "payload": {"text": "echo: hello"}}], outputs
finally:
    worker.stop()
assert not worker.ready()
"#)
    .arg(store)
    .env("PATH", "")
    .env("PYTHONPATH", &repo)
    .output()
    .unwrap();
  assert!(
    owner.status.success(),
    "{}\n{}",
    String::from_utf8_lossy(&owner.stdout),
    String::from_utf8_lossy(&owner.stderr)
  );
}

#[test]
#[ignore = "requires ISOS_EI_TEST_PYTHON pointing to the prepared EI environment"]
fn plain_package_ports_select_payloads_and_run_from_the_verified_archive() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let python = std::env::var("ISOS_EI_TEST_PYTHON").unwrap();
  let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../..")
    .canonicalize()
    .unwrap();
  let (profile_path, _) = test_system_profile(root, &python);
  let home = root.join("home");
  let run = |args: &[&str]| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .args(args)
      .current_dir(root)
      .env("ISOS_HOME", &home)
      .env("ISOS_SYSTEM_PLATFORM_PROFILE", &profile_path)
      .env("PYTHONPATH", &repo)
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_MODE")
      .output()
      .unwrap()
  };
  let pass = |args: &[&str]| {
    let result = run(args);
    assert!(
      result.status.success(),
      "{args:?}: {}",
      String::from_utf8_lossy(&result.stderr)
    );
  };

  pass(&[
    "pkg",
    "new",
    "test/proto-worker",
    "--interface",
    "ei.owner.stage.v1",
    "--with-proto",
    "--sdk-source",
    &python,
    "--output",
    "worker",
  ]);
  let source = root.join("worker");
  let worker = fs::read_to_string(source.join("worker.py")).unwrap();
  assert!(worker.contains("package_payload(\"vendor_test.package_proto_worker.Sample\")"));
  assert!(source.join("proto/types.proto").is_file());
  pass(&["proto", "generate", "--source", "worker", "--write-lock"]);
  let lock = source.join("contracts.lock.json");
  let initial: Value = serde_json::from_slice(&fs::read(&lock).unwrap()).unwrap();
  assert!(initial["exports"]["vendor_test.package_proto_worker.Sample"].is_object());
  pass(&[
    "pkg",
    "build",
    "--source",
    "worker",
    "--output",
    "scaffold-bundle",
  ]);
  fs::write(
    source.join("proto/types.proto"),
    r#"syntax = "proto3";
package example;
message Reading { int32 value = 1; }
message Result { bool positive = 1; }
message Unused { int32 value = 1; }
message Internal { string text = 1; }
"#,
  )
  .unwrap();
  fs::write(
    source.join("worker.py"),
    r#"from ei.lib.node import Node, node, package_payload

@node("ei.cognition.pkg_test_proto_worker.classify@v0.2")
class Classify(Node):
  def setup(self, setup):
    setup.input("reading", package_payload("example.Reading"), self.receive)
    self.result = setup.output("result", package_payload("example.Result"))

  def receive(self, reading):
    self.result.publish({"positive": reading["value"] > 0})
"#,
  )
  .unwrap();

  pass(&["proto", "generate", "--source", "worker", "--write-lock"]);
  pass(&["proto", "generate", "--source", "worker", "--check"]);
  let lock: Value =
    serde_json::from_slice(&fs::read(source.join("contracts.lock.json")).unwrap()).unwrap();
  let exports = lock["exports"].as_object().unwrap();
  assert_eq!(
    exports.keys().collect::<Vec<_>>(),
    ["example.Reading", "example.Result"]
  );
  assert_eq!(lock["standalone"], serde_json::json!([]));
  pass(&["pkg", "build", "--source", "worker", "--output", "bundle"]);
  let release: Value =
    serde_json::from_slice(&fs::read(root.join("bundle/release.json")).unwrap()).unwrap();
  assert!(
    release["compatibility"]["required_owner_capabilities"]
      .as_array()
      .unwrap()
      .contains(&serde_json::json!({"owner":"ei","capability":"ei-python-package-payloads-v1"}))
  );
  pass(&[
    "pkg",
    "verify",
    "bundle/release.json",
    "bundle/payload.tar.gz",
  ]);

  let descriptor = root.join("foundation.pb");
  let result = Command::new(&python)
    .args(["-m", "grpc_tools.protoc"])
    .arg(format!("-I{}", repo.join("contract/proto").display()))
    .arg(format!("--descriptor_set_out={}", descriptor.display()))
    .arg("foundation/catalog/v1/catalog.proto")
    .output()
    .unwrap();
  assert!(
    result.status.success(),
    "{}",
    String::from_utf8_lossy(&result.stderr)
  );
  let result = Command::new(&python)
    .arg("-c")
    .arg(
      r#"
import sys, tarfile
from google.protobuf import descriptor_pb2, descriptor_pool, json_format, message_factory
pool = descriptor_pool.DescriptorPool()
with open(sys.argv[1], "rb") as source:
    for file in descriptor_pb2.FileDescriptorSet.FromString(source.read()).file:
        pool.Add(file)
catalog_type = message_factory.GetMessageClass(
    pool.FindMessageTypeByName("isos.foundation.catalog.v1.Catalog")
)
with tarfile.open(sys.argv[2]) as archive:
    catalog = json_format.Parse(
        archive.extractfile("generated/foundation-catalog.json").read(), catalog_type()
    )
assert len(catalog.type_heads) == 2
profiles = list(catalog.node_profiles)
assert len(profiles) == 1 and profiles[0].interface == "ei.owner.stage.v1"
assert profiles[0].inputs[0].type_id.endswith(".example.Reading@v1.0")
assert profiles[0].outputs[0].type_id.endswith(".example.Result@v1.0")
"#,
    )
    .arg(descriptor)
    .arg(root.join("bundle/payload.tar.gz"))
    .output()
    .unwrap();
  assert!(
    result.status.success(),
    "{}",
    String::from_utf8_lossy(&result.stderr)
  );

  let install = [
    "pkg",
    "install",
    "--manifest",
    "bundle/release.json",
    "--asset",
    "bundle/payload.tar.gz",
    "--allow-unapproved",
  ];
  let preview = run(&install);
  let stderr = String::from_utf8_lossy(&preview.stderr);
  let approval = stderr
    .lines()
    .find_map(|line| line.split_once("--approve-plan ").map(|(_, digest)| digest))
    .unwrap_or_else(|| panic!("{stderr}"));
  let mut approved = install.to_vec();
  approved.extend(["--approve-plan", approval]);
  pass(&approved);
  fs::rename(&source, root.join("hidden-checkout")).unwrap();

  let result = Command::new(&python)
    .arg("-c")
    .arg(
      r#"
import sys
from ei.core.system.node_registry import load_registry
from ei.core.system.node_runtime import ExternalNode
node_type = "ei.cognition.pkg_test_proto_worker.classify@v0.2"
entry = load_registry([{"id":"test/proto-worker","version":"0.2.0","path":sys.argv[1]}])[node_type]
outputs = []
worker = ExternalNode(
    entry["_package_root"], entry["_entrypoint"],
    {"instance":{"node_type":node_type, "settings":{}}, "run_id":"plain-proto","revision":"a"*64},
    outputs.append, adapter=entry["implementation"]["lifecycle_adapter"],
)
try:
    assert worker.ready()
    worker.input({"port":"reading","payload":{"value":7}})
    assert outputs == [{"port":"result","payload":{"positive":True}}]
    try:
        worker.input({"port":"reading","payload":{"value":"7"}})
    except ValueError:
        pass
    else:
        raise AssertionError("invalid payload passed the verified descriptor")
finally:
    worker.stop()
assert not worker.ready()
"#,
    )
    .arg(home.join("data/isos/state/packages/test/proto-worker/0.2.0"))
    .env("PATH", "")
    .env("PYTHONPATH", &repo)
    .output()
    .unwrap();
  assert!(
    result.status.success(),
    "{}",
    String::from_utf8_lossy(&result.stderr)
  );
}
