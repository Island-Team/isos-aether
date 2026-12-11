//! Verify the C++ scaffold through a prebuilt archive and the EOS native host.

#[path = "support/authoring_metadata.rs"]
mod authoring_metadata;
#[path = "support/eos_software_qualification.rs"]
mod eos_software_qualification;
use serde_json::{Value, json};
use std::{
  fs,
  io::{Read, Write},
  net::Shutdown,
  os::unix::net::UnixStream,
  path::{Path, PathBuf},
  process::{Child, Command, Output, Stdio},
  thread,
  time::{Duration, Instant},
};

fn command(root: &Path, args: &[&str], offline: bool) -> Output {
  let mut command = Command::new(env!("CARGO_BIN_EXE_isos"));
  command
    .args(args)
    .current_dir(root)
    .env(
      "ISOS_HOME",
      root.join(if offline { "offline" } else { "developer" }),
    )
    .env_remove("ISOS_CONFIG")
    .env_remove("ISOS_PROFILE")
    .env_remove("ISOS_MODE");
  if offline {
    command.env("PATH", "");
  }
  command.output().unwrap()
}

fn success(output: Output) -> Vec<u8> {
  assert!(
    output.status.success(),
    "{}\n{}",
    String::from_utf8_lossy(&output.stdout),
    String::from_utf8_lossy(&output.stderr)
  );
  output.stdout
}

#[test]
fn build_uses_current_schema_and_requires_bound_dependency_edges() {
  let work = tempfile::tempdir().unwrap();
  let root = work.path();
  success(command(
    root,
    &[
      "pkg",
      "new",
      "test/dependent",
      "--interface",
      "isos_node_v1",
    ],
    false,
  ));
  assert!(root.join("dependent/sdk/isos_package_check.hpp").is_file());
  let source = root.join("dependent/isos-package.toml");
  let mut spec: Value = toml::from_str(&fs::read_to_string(&source).unwrap()).unwrap();
  assert_eq!(spec["nodes"][0]["interface"], "isos_node_v1");
  assert!(spec["nodes"][0].get("language").is_none());
  success(command(
    root,
    &[
      "pkg",
      "build",
      "--source",
      "dependent",
      "--output",
      "standalone",
    ],
    false,
  ));
  let standalone: Value =
    serde_json::from_slice(&fs::read(root.join("standalone/release.json")).unwrap()).unwrap();
  assert_eq!(standalone["schema_version"], "0.2.4");
  assert_eq!(standalone["dependencies"], json!([]));
  let uuid = "18c78aec-ab04-4f05-a6b7-b5f193613f1a";
  let dependency = json!({"id":"test/library","version":"1.2.3","uuid":uuid});
  spec["dependencies"] = json!([dependency, {"id":"test/older","version":"1.2.3"}]);
  fs::write(&source, toml::to_string_pretty(&spec).unwrap()).unwrap();
  let build = [
    "pkg",
    "build",
    "--source",
    "dependent",
    "--output",
    "bundle",
  ];
  let mixed = command(root, &build, false);
  assert!(!mixed.status.success());
  assert!(String::from_utf8_lossy(&mixed.stderr).contains("UUID on each dependency"));
  assert!(!root.join("bundle").exists());

  spec["dependencies"] = json!([dependency]);
  fs::write(&source, toml::to_string_pretty(&spec).unwrap()).unwrap();
  success(command(root, &build, false));
  let release: Value =
    serde_json::from_slice(&fs::read(root.join("bundle/release.json")).unwrap()).unwrap();
  assert_eq!(release["schema_version"], "0.2.4");
  assert_eq!(
    release["dependencies"],
    json!([{"id":"test/library","version":"1.2.3","uuid":uuid}])
  );
  success(command(
    root,
    &[
      "pkg",
      "verify",
      "bundle/release.json",
      "bundle/payload.tar.gz",
    ],
    true,
  ));
}

struct Package {
  release: Value,
  store: PathBuf,
}

fn use_generated_payload(root: &Path, checkout: &Path, type_id: &str) -> Value {
  let descriptor = json!({
    "id":type_id, "version":"0.1", "purpose":"Count and phase of admitted sample events",
    "media_type":"application/json", "codec":"json_v1", "max_payload_bytes":128,
    "schema":{
      "type":"object","required":["samples"],"additionalProperties":false,
      "properties":{
        "samples":{
          "type":"array","minItems":1,
          "items":{
            "type":"object","required":["count","phase"],"additionalProperties":false,
            "properties":{
              "count":{"type":["null","integer"],"minimum":0},
              "note":{"type":["string","null"]},
              "phase":{"type":"string","enum":["idle","ready"]}
            }
          }
        }
      }
    }
  });
  fs::write(
    checkout.join("count.json"),
    serde_json::to_vec(&descriptor).unwrap(),
  )
  .unwrap();
  success(command(
    root,
    &[
      "pkg",
      "bindings",
      "counter/count.json",
      "--output",
      "counter/generated",
    ],
    true,
  ));
  let node = checkout.join("node.cpp");
  let source = fs::read_to_string(&node).unwrap();
  let implementation = source.split_once("\nclass Counter").unwrap().1;
  let implementation = implementation.replace(
    "std::int32_t input(std::string_view) { return host_.emit(count_, Sample{++count}); }",
    r#"std::int32_t input(std::string_view envelope) {
    auto payload = sample_.decode(envelope);
    if (!payload || payload->field_samples.size() != 1) return -1;
    auto& sample = payload->field_samples[0];
    using Phase = decltype(sample.field_phase)::Value;
    auto& phase = sample.field_phase.value;
    phase = phase == Phase::ValueIdle ? Phase::ValueReady : Phase::ValueIdle;
    auto& value = sample.field_count.value;
    if (value) {
      if (++count == 3) {
        value = std::int64_t{-1};
      } else {
        ++std::get<std::uint64_t>(*value);
      }
    }
    return host_.emit(count_, *payload);
  }"#,
  );
  fs::write(
    node,
    format!(
      "#include \"generated/bindings.hpp\"\n\nusing Sample = isos::bindings::type_{}::Payload;\n\nclass Counter{implementation}",
      hex::encode(type_id),
    ),
  )
  .unwrap();
  descriptor
}

fn archive(root: &Path, generated_payload: bool) -> Package {
  success(command(
    root,
    &["pkg", "new", "test/counter", "--interface", "isos_node_v1"],
    true,
  ));
  assert!(!root.join("offline").exists());
  let checkout = root.join("counter");
  let probe_relative = "qualification/eos-software.json";
  let probe_path = checkout.join(probe_relative);
  let mut probe: Value = serde_json::from_slice(&fs::read(&probe_path).unwrap()).unwrap();
  assert_eq!(
    probe,
    json!({"schema_version":1,"cases":[{
      "node_type":"eos.software.pkg-test-counter.count@v0.2",
      "input_port":"sample","input":{"value":0},"output_port":"count",
      "expected_output":{"value":1},"invalid_input":{"value":-1}
    }]})
  );
  let authored_probe = if generated_payload {
    fs::remove_file(&probe_path).unwrap();
    None
  } else {
    probe["cases"][0]["input"]["value"] = 12.into();
    let mut bytes = serde_json::to_vec_pretty(&probe).unwrap();
    bytes.push(b'\n');
    fs::write(&probe_path, &bytes).unwrap();
    Some(bytes)
  };
  let source: Value =
    toml::from_str(&fs::read_to_string(checkout.join("isos-package.toml")).unwrap()).unwrap();
  let uuid = source["package"]["uuid"].as_str().unwrap();
  let dtype = format!("p{}.pkg-test-counter.sample@v0.1", uuid.replace('-', ""));
  let generated = generated_payload.then(|| use_generated_payload(root, &checkout, &dtype));
  authoring_metadata::declare(
    &checkout,
    r#"
[compatibility]
isos_min_inclusive = "0.2.1"
isos_max_exclusive = "0.4.0"
"#,
  );
  let source_commit = authoring_metadata::commit(&checkout);
  success(command(
    root,
    &["pkg", "build", "--source", "counter", "--output", "dist"],
    false,
  ));
  let manifest = root.join("dist/release.json");
  let release: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
  authoring_metadata::assert_metadata(&release, "0.2.0", &source_commit);
  assert_eq!(release["compatibility"]["isos_min_inclusive"], "0.2.1");
  assert_eq!(release["compatibility"]["isos_max_exclusive"], "0.4.0");
  let node = &release["node_contributions"]["node_types"][0];
  let data = &release["node_contributions"]["data_types"][0];
  assert_eq!(node["id"], "eos.software.pkg-test-counter.count@v0.2");
  assert_eq!(node["implementation"]["abi"], "isos_node_v1");
  assert_eq!(node["inputs"][0]["data_type"], data["id"]);
  assert_eq!(node["outputs"][0]["data_type"], data["id"]);
  assert_eq!(data["max_payload_bytes"], 128);
  assert_eq!(
    release["node_contributions"]["libraries"][0]["path"],
    "lib/eos-node.so"
  );

  assert_eq!(data["id"], dtype);
  if let Some(generated) = generated {
    assert_eq!(data, &generated);
  }
  fs::remove_dir_all(checkout).unwrap();

  // Verify and install from the archive after removing the author checkout.
  success(command(
    root,
    &["pkg", "verify", "dist/release.json", "dist/payload.tar.gz"],
    true,
  ));
  let mut install = vec![
    "pkg",
    "install",
    "--manifest",
    "dist/release.json",
    "--asset",
    "dist/payload.tar.gz",
    "--allow-unapproved",
  ];
  let preview = command(root, &install, true);
  assert!(!preview.status.success());
  let diagnostics = String::from_utf8(preview.stderr).unwrap();
  let approval = diagnostics
    .lines()
    .find_map(|line| line.split_once("--approve-plan ").map(|(_, digest)| digest))
    .expect("local archive plan approval");
  install.extend(["--approve-plan", approval]);
  success(command(root, &install, true));
  let installed: Value =
    serde_json::from_slice(&success(command(root, &["pkg", "list", "--json"], true))).unwrap();
  assert_eq!(installed[0]["status"], "verified");
  let store = root.join("offline/data/isos/state/packages/test/counter/0.2.0");
  assert!(store.join("lib/eos-node.so").is_file());
  assert!(!store.join("eos-node_inventory").exists());
  if let Some(bytes) = authored_probe {
    assert_eq!(fs::read(store.join(probe_relative)).unwrap(), bytes);
  } else {
    assert!(!store.join(probe_relative).exists());
  }
  Package { release, store }
}

#[test]
fn scaffold_build_verify_and_install_cpp_archive() {
  let root = tempfile::tempdir().unwrap();
  archive(root.path(), false);
}

struct Worker(Child);

impl Drop for Worker {
  fn drop(&mut self) {
    let _ = self.0.kill();
    let _ = self.0.wait();
  }
}

fn exchange(socket: &Path, request: &[u8]) -> Value {
  let mut client = UnixStream::connect(socket).unwrap();
  client
    .set_read_timeout(Some(Duration::from_secs(2)))
    .unwrap();
  client
    .set_write_timeout(Some(Duration::from_secs(2)))
    .unwrap();
  client.write_all(request).unwrap();
  client.shutdown(Shutdown::Write).unwrap();
  let mut reply = Vec::new();
  client.read_to_end(&mut reply).unwrap();
  serde_json::from_slice(&reply).unwrap()
}

#[test]
#[ignore = "requires prebuilt EOS binaries in ISOS_TEST_EOS_BIN_DIR"]
fn installed_cpp_archive_enters_eos_catalog_and_processes_events() {
  let root = tempfile::tempdir().unwrap();
  let pkg = archive(root.path(), true);
  let eos = PathBuf::from(std::env::var_os("ISOS_TEST_EOS_BIN_DIR").unwrap());
  let reply = success(
    Command::new(eos.join("aether-profile"))
      .args(["--node-types"])
      .arg(pkg.store.join("node-types.json"))
      .arg("catalog")
      .output()
      .unwrap(),
  );
  let catalog: Value = serde_json::from_slice(&reply).unwrap();
  let contributions = &pkg.release["node_contributions"];
  let counter = &contributions["node_types"][0]["id"];
  assert!(
    catalog["types"]
      .as_array()
      .unwrap()
      .iter()
      .any(|entry| entry["id"] == *counter)
  );
  assert!(
    catalog["port_routes"]
      .as_array()
      .unwrap()
      .iter()
      .any(|route| {
        route["source_type"] == *counter
          && route["output"] == "count"
          && route["target_type"] == *counter
          && route["input"] == "sample"
      })
  );

  let socket = root.path().join("node.sock");
  let run = "r-cpp-test";
  let revision = "a".repeat(64);
  let first = "eos/software/pkg-test-counter/first";
  let second = "eos/software/pkg-test-counter/second";
  let library = pkg.store.join("lib/eos-node.so");
  let dtype = &contributions["data_types"][0]["id"];
  let config = json!({
    "run_id":run, "revision":revision,
    "nodes":[{"path":first,"library":library,"node":{"node_type":counter}},
             {"path":second,"library":library,"node":{"node_type":counter}}],
    "edges":[{"source":first,"output":"count","target":second,"input":"sample"}],
    "data_types":contributions["data_types"],
    "output_types":[{"node":first,"port":"count","data_type":dtype},
                    {"node":second,"port":"count","data_type":dtype}]
  });
  let mut worker = Worker(
    Command::new(eos.join("aether-runtime"))
      .arg("--native-graph")
      .arg(&socket)
      .args([run, &revision])
      .env("ISOS_LOG_DIR", root.path().join("logs"))
      .stdin(Stdio::piped())
      .spawn()
      .unwrap(),
  );
  worker
    .0
    .stdin
    .take()
    .unwrap()
    .write_all(config.to_string().as_bytes())
    .unwrap();
  let deadline = Instant::now() + Duration::from_secs(8);
  while !socket.exists() {
    assert!(
      worker.0.try_wait().unwrap().is_none(),
      "EOS worker exited before listening"
    );
    assert!(Instant::now() < deadline, "EOS worker did not listen");
    thread::sleep(Duration::from_millis(10));
  }
  assert_eq!(exchange(&socket, b"status\n")["state"], "ready");
  let input = |revision: &str, sample: Value| {
    exchange(
      &socket,
      json!({
        "op":"input","run_id":run,"revision":revision,"node":first,
        "port":"sample","payload":{"samples":[sample]}
      })
      .to_string()
      .as_bytes(),
    )
  };
  assert_eq!(
    input(&"b".repeat(64), json!({"count":42,"phase":"idle"}))["error"],
    "stale_run"
  );
  for malformed in [
    json!({"phase":"idle"}),
    json!({"count":1.5,"phase":"idle"}),
    json!({"count":null,"note":2,"phase":"idle"}),
    json!({"count":42}),
    json!({"count":42,"phase":"unrecognized"}),
  ] {
    let rejected = input(&revision, malformed);
    assert_eq!(rejected["ok"], false, "{rejected}");
    assert_eq!(rejected["error"], "native_graph_input_failed", "{rejected}");
  }
  let reply = input(&revision, json!({"count":42,"phase":"idle"}));
  assert_eq!(reply["ok"], true);
  for (entry, (node, count, phase)) in reply["outputs"]
    .as_array()
    .unwrap()
    .iter()
    .zip([(first, 43, "ready"), (second, 44, "idle")])
  {
    assert_eq!(entry["node"], node);
    assert_eq!(
      entry["output"]["payload"],
      json!({"samples":[{"count":count,"phase":phase}]})
    );
  }
  assert_eq!(reply["outputs"].as_array().unwrap().len(), 2);
  assert_eq!(
    input(&revision, json!({"count":42,"note":null,"phase":"idle"}))["outputs"][1]["output"]["payload"],
    json!({"samples":[{"count":44,"note":null,"phase":"idle"}]})
  );
  let nullable = input(
    &revision,
    json!({"count":null,"note":"reported","phase":"ready"}),
  );
  assert_eq!(nullable["ok"], true, "{nullable}");
  assert_eq!(nullable["outputs"].as_array().unwrap().len(), 2);
  for (entry, phase) in nullable["outputs"]
    .as_array()
    .unwrap()
    .iter()
    .zip(["idle", "ready"])
  {
    assert_eq!(
      entry["output"]["payload"],
      json!({"samples":[{"count":null,"note":"reported","phase":phase}]})
    );
  }
  assert_eq!(
    input(&revision, json!({"count":42,"phase":"idle"}))["error"],
    "native_graph_input_failed"
  );
  assert_eq!(exchange(&socket, b"stop\n")["ok"], true);
  let deadline = Instant::now() + Duration::from_secs(5);
  loop {
    if let Some(status) = worker.0.try_wait().unwrap() {
      assert!(status.success(), "EOS Stop failed: {status}");
      break;
    }
    assert!(Instant::now() < deadline, "EOS worker did not stop");
    thread::sleep(Duration::from_millis(10));
  }
  assert!(!socket.exists());
}

#[test]
fn plain_protobuf_selects_native_ports_and_builds_without_checkout_bindings() {
  let work = tempfile::tempdir().unwrap();
  let root = work.path();
  success(command(
    root,
    &[
      "pkg",
      "new",
      "test/counter",
      "--interface",
      "isos_node_v1",
      "--with-proto",
    ],
    false,
  ));
  let source = root.join("counter");
  let proto = source.join("proto/types.proto");
  let draft = fs::read_to_string(&proto).unwrap()
    + "message Unused { bool valid = 1; }\nmessage Internal { bytes opaque = 1; }\n";
  fs::write(&proto, draft).unwrap();

  for args in [
    &["proto", "generate", "--source", "counter", "--write-lock"][..],
    &["proto", "generate", "--source", "counter", "--check"],
    &["pkg", "build", "--source", "counter", "--output", "bundle"],
    &[
      "pkg",
      "verify",
      "bundle/release.json",
      "bundle/payload.tar.gz",
    ],
  ] {
    success(command(root, args, false));
  }
  let lock: Value =
    serde_json::from_slice(&fs::read(source.join("contracts.lock.json")).unwrap()).unwrap();
  assert_eq!(
    lock["exports"]
      .as_object()
      .unwrap()
      .keys()
      .collect::<Vec<_>>(),
    ["vendor_test.package_counter.Sample"]
  );
  let release: Value =
    serde_json::from_slice(&fs::read(root.join("bundle/release.json")).unwrap()).unwrap();
  let contributions = &release["node_contributions"];
  let id = contributions["data_types"][0]["id"].as_str().unwrap();
  assert!(id.ends_with(".vendor_test.package_counter.Sample@v1.0"));
  assert_eq!(contributions["node_types"][0]["inputs"][0]["data_type"], id);
  assert_eq!(
    contributions["node_types"][0]["outputs"][0]["data_type"],
    id
  );
  assert!(!source.join("generated").exists());

  let identity = contributions["node_types"][0]["id"].as_str().unwrap();
  assert_eq!(lock["node_profiles"][identity].as_str().unwrap().len(), 64);
  let implementation = source.join("node.cpp");
  let draft = fs::read_to_string(&implementation).unwrap();
  let description_edit = draft.replace("Sample event to count", "An event for the counter");
  assert_ne!(draft, description_edit);
  fs::write(&implementation, &description_edit).unwrap();
  success(command(
    root,
    &["proto", "generate", "--source", "counter", "--check"],
    false,
  ));

  let renamed_port = description_edit.replace("count_{\"count\"", "count_{\"total\"");
  assert_ne!(description_edit, renamed_port);
  fs::write(&implementation, renamed_port).unwrap();
  for (args, expected) in [
    (
      &["pkg", "build", "--source", "counter", "--output", "changed"][..],
      "public node ports differ",
    ),
    (
      &["proto", "generate", "--source", "counter", "--write-lock"],
      "public port profile changed",
    ),
  ] {
    let rejected = command(root, args, false);
    assert!(!rejected.status.success());
    assert!(
      String::from_utf8_lossy(&rejected.stderr).contains(expected),
      "{expected}: {}",
      String::from_utf8_lossy(&rejected.stderr)
    );
    assert_eq!(
      serde_json::from_slice::<Value>(&fs::read(source.join("contracts.lock.json")).unwrap())
        .unwrap(),
      lock
    );
  }
}
