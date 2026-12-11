//! Two instances of one authored SDK node, exported as a pinned package, through the real owner.
//! Build the native fixture first: cargo build -p eos-node-interface --example single_file_native
use std::{
  fs,
  io::{Read, Write},
  os::unix::net::UnixStream,
  path::{Path, PathBuf},
  process::{Command, Stdio},
  thread,
  time::{Duration, Instant},
};
use island_foundation::bridge::Channel;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[allow(dead_code)]
#[path = "../../../crates/eos-node-interface/examples/single_file.rs"]
mod single_file;

struct Owner(std::process::Child);
impl Drop for Owner {
  fn drop(&mut self) {
    let _ = self.0.kill();
    let _ = self.0.wait();
  }
}
fn exchange(socket: &Path, op: &str, body: Value) -> Value {
  let mut stream = UnixStream::connect(socket).unwrap();
  stream
    .set_read_timeout(Some(Duration::from_secs(4)))
    .unwrap();
  let bytes = serde_json::to_vec(&body).unwrap();
  write!(
    stream,
    "POST /v1/{op} HTTP/1.1\r\nHost: owner\r\nContent-Length: {}\r\n\r\n",
    bytes.len()
  )
  .unwrap();
  stream.write_all(&bytes).unwrap();
  let mut response = Vec::new();
  stream.read_to_end(&mut response).unwrap();
  let split = response.windows(4).position(|x| x == b"\r\n\r\n").unwrap() + 4;
  serde_json::from_slice(&response[split..]).unwrap()
}
fn native_fixture() -> PathBuf {
  std::env::var_os("EOS_SDK_NATIVE_FIXTURE")
    .map(PathBuf::from)
    .unwrap_or_else(|| {
      Path::new(env!("CARGO_BIN_EXE_aether-profile"))
        .parent()
        .unwrap()
        .join("examples/libsingle_file_native.so")
    })
}
#[test]
fn exported_sdk_package_runs_validates_inputs_and_stops_real_worker() {
  let directory = tempfile::tempdir().unwrap();
  let root = directory.path();
  let library = native_fixture();
  assert!(
    library.is_file(),
    "build SDK fixture first: cargo build -p eos-node-interface --example single_file_native ({})",
    library.display()
  );
  let package = json!({"id":"example/sdk","version":"0.2.3"});
  let stage = root.join("package");
  eos_node_interface::export_native(
    &single_file::compiled().unwrap(),
    &package,
    &library,
    &stage,
  )
  .unwrap();
  let sidecar = stage.join("node-types.json");
  eos_profile::NodeTypeRegistry::with_contribution_files(std::slice::from_ref(&sidecar)).unwrap();
  let sidecar_digest = format!("{:x}", Sha256::digest(fs::read(&sidecar).unwrap()));
  fs::write(
    stage.join("receipt.json"),
    json!({"local_link":stage,
    "payload_sha256":"b".repeat(64),"sidecar_sha256":sidecar_digest})
    .to_string(),
  )
  .unwrap();
  let mut graph = json!({"version":"0.2.1","robot":{"id":"robot","name":"Robot"},"cores":{"eos":{"layers":{
    "software":{"groups":{"example":{"nodes":{"scale":{"id":"scale","node_type":"eos.software.example.scale@v0.2",
      "package":package,"label":"Scale","settings":{"scale":3},
      "inputs":{"sample":{"node":"ei/interface/operator/request","output":"sample"}}}}}}}
  }}}});
  graph["cores"]["eos"]["layers"]["software"]["groups"]["example"]["nodes"]["second"] = json!({"id":"second","node_type":"eos.software.example.scale@v0.2","package":package,
      "label":"Second scale","settings":{"scale":2},
      "inputs":{"reading":{"node":"eos/software/example/scale","output":"scaled"}}});
  let packages = json!([{"id":"example/sdk","version":"0.2.3","path":stage,"payload_root":stage}]);
  let validate = |graph: &Value| -> Value {
    let mut setup = Command::new(env!("CARGO_BIN_EXE_aether-profile"))
      .args(["setup", "--json", "--node-types"])
      .arg(&sidecar)
      .stdin(Stdio::piped())
      .stdout(Stdio::piped())
      .spawn()
      .unwrap();
    setup
      .stdin
      .take()
      .unwrap()
      .write_all(
        json!({"schema_version":3,"core":"eos","op":"validate",
      "revision":"a","endpoints":{},"packages":packages,"graph":graph})
        .to_string()
        .as_bytes(),
      )
      .unwrap();
    serde_json::from_slice(&setup.wait_with_output().unwrap().stdout).unwrap()
  };
  let validated = validate(&graph);
  assert_eq!(validated["ok"], true, "{validated}");
  let mut bad_settings = graph.clone();
  bad_settings["cores"]["eos"]["layers"]["software"]["groups"]["example"]["nodes"]["scale"]
    ["settings"]["scale"] = json!(-1);
  assert_eq!(validate(&bad_settings)["ok"], false);
  let mut bad_route = graph.clone();
  bad_route["cores"]["eos"]["layers"]["software"]["groups"]["example"]["nodes"]["second"]
    ["inputs"]["reading"]["output"] = json!("missing");
  assert_eq!(validate(&bad_route)["ok"], false);

  let socket = root.join("owner.sock");
  let owner = Owner(
    Command::new(env!("CARGO_BIN_EXE_aether-profile"))
      .args(["owner", "--socket"])
      .arg(&socket)
      .arg("--node-types")
      .arg(&sidecar)
      .env("ISOS_LOG_DIR", root)
      .spawn()
      .unwrap(),
  );
  for _ in 0..100 {
    if socket.exists() {
      break;
    }
    thread::sleep(Duration::from_millis(20));
  }
  assert!(socket.exists());
  let revision = "a".repeat(64);
  let worker_digest = format!(
    "{:x}",
    Sha256::digest(fs::read(env!("CARGO_BIN_EXE_aether-runtime")).unwrap())
  );
  let run = exchange(
    &socket,
    "run",
    json!({"schema_version":1,"core":"eos","op":"run","run_id":"sdk_1",
    "revision":revision,"graph":graph,"packages":packages,"endpoints":{},"launch":{"sha256":worker_digest,"args":[],"env":{}}}),
  );
  assert_eq!(run["ok"], true, "{run}");
  let response = island_foundation::http::request(
    &socket,
    "GET",
    "/v1/processes",
    b"",
    8192,
    Duration::from_secs(1),
  )
  .unwrap();
  let inventory: Value = serde_json::from_slice(&response.body).unwrap();
  assert_eq!(inventory["launching"], false);
  let processes = inventory["processes"].as_array().unwrap();
  assert!(
    processes.iter().any(|process| {
      process["id"] == "eos-runtime"
        && process["state"] == "ready"
        && process["pid"] == run["worker_pid"]
    }),
    "{inventory}"
  );

  assert_eq!(
    exchange(
      &socket,
      "status",
      json!({"schema_version":1,"core":"eos","op":"status","run_id":"sdk_1","revision":revision})
    )["state"],
    "ready"
  );
  let bridge = socket.with_file_name("owner.sock.bridge");
  let hello = island_foundation::session::hello("ei", "eos", "sdk_1", &revision);
  let mut channel = Channel::connect(
    &bridge,
    &serde_json::to_vec(&hello).unwrap(),
    island_foundation::contract::EI_REPLY_LIMIT,
    Duration::from_secs(3),
  )
  .unwrap();
  let metadata = serde_json::to_vec(&json!({"run_id":"sdk_1","revision":revision})).unwrap();
  let request = json!({"schema_version":1,"core":"eos","op":"input","run_id":"sdk_1","revision":revision,
    "source_node":"ei/interface/operator/request","source_port":"sample","node":"eos/software/example/scale","port":"sample","payload":{"value":7.0}});
  let send = |channel: &mut Channel, request: &Value| -> Value {
    let frame = channel
      .request(&metadata, &serde_json::to_vec(request).unwrap(), None)
      .unwrap_or_else(|error| panic!("request {request}: {error}"));
    serde_json::from_slice(frame.payload.as_bytes()).unwrap()
  };
  let mut invalid = request.clone();
  invalid["payload"] = json!({"value":"wrong"});
  assert_eq!(send(&mut channel, &invalid)["ok"], false);
  let output = send(&mut channel, &request);
  assert_eq!(output["ok"], true, "{output}");
  assert_eq!(output["outputs"][0]["output"]["port"], "scaled");
  assert_eq!(
    output["outputs"][0]["output"]["payload"],
    json!({"value":21.0})
  );
  assert!(
    output["outputs"]
      .as_array()
      .unwrap()
      .iter()
      .any(|output| output["node"] == "eos/software/example/second"
        && output["output"]["port"] == "scaled"
        && output["output"]["payload"] == json!({"value":42.0})),
    "{output}"
  );
  let mut stale = request.clone();
  stale["run_id"] = json!("old_run");
  let mut stale_channel = Channel::connect(
    &bridge,
    &serde_json::to_vec(&hello).unwrap(),
    island_foundation::contract::EI_REPLY_LIMIT,
    Duration::from_secs(3),
  )
  .unwrap();
  assert!(stale_channel
    .request(&metadata, &serde_json::to_vec(&stale).unwrap(), None)
    .is_err());
  let mut incomplete = UnixStream::connect(root.join("eos-run.sock")).unwrap();
  incomplete.write_all(b"{").unwrap();
  let start = Instant::now();
  let stopped = exchange(
    &socket,
    "stop",
    json!({"schema_version":1,"core":"eos","op":"stop","run_id":"sdk_1","revision":revision}),
  );
  assert_eq!(stopped["ok"], true, "{stopped}");
  assert!(
    start.elapsed() < Duration::from_secs(2),
    "partial worker request delayed Stop"
  );
  drop(incomplete);
  assert!(channel
    .request(&metadata, &serde_json::to_vec(&request).unwrap(), None)
    .is_err());
  assert!(!root.join("eos-run.sock").exists());
  let deadline = Instant::now() + Duration::from_secs(2);
  loop {
    let records = fs::read_to_string(root.join("eos.jsonl")).unwrap();
    let records = records
      .lines()
      .filter_map(|line| serde_json::from_str::<Value>(line).ok())
      .collect::<Vec<_>>();
    let missing = ["scale", "second"].into_iter().find_map(|node| {
      let path = format!("/cores/eos/layers/software/groups/example/nodes/{node}");
      [
        "node_admitted",
        "node_started",
        "node_message",
        "node_stopped",
        "node_retired",
      ]
      .into_iter()
      .find(|event| {
        !records.iter().any(|record| {
          record["node_path"] == path
            && record["event_code"] == *event
            && record["run_id"] == "sdk_1"
            && record["fields"]["revision"] == revision
            && (*event != "node_message"
              || record["message"] == "Scale is ready to accept numeric samples")
        })
      })
      .map(|event| (path, event))
    });
    let Some((path, event)) = missing else { break };
    assert!(Instant::now() < deadline, "missing {event} for {path}");
    thread::sleep(Duration::from_millis(10));
  }
  drop(owner);
}
