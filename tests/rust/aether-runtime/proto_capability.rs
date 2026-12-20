//! Generated package commands through real owner/worker/Dispatcher, with no device I/O.
use std::{
  fs,
  io::{Read, Write},
  os::unix::net::{UnixListener, UnixStream},
  path::{Path, PathBuf},
  process::{Child, Command},
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
  },
  thread,
  time::{Duration, Instant},
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

struct Process(Child, PathBuf);
impl Drop for Process {
  fn drop(&mut self) {
    // A failed assertion must still ask the temporary owner to fence and reap
    // its direct worker before terminating the owner itself.
    if let Ok(mut stream) = UnixStream::connect(&self.1) {
      let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
      let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
      let body = json!({"schema_version":1,"core":"eos","op":"stop","run_id":"run_proto","revision":"a".repeat(64)}).to_string();
      let _ = write!(
        stream,
        "POST /v1/stop HTTP/1.1\r\nHost: owner\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
      );
      let mut reply = Vec::new();
      let _ = stream.read_to_end(&mut reply);
    }
    let _ = self.0.kill();
    let _ = self.0.wait();
  }
}
struct ServiceStop(Arc<AtomicBool>);
impl Drop for ServiceStop {
  fn drop(&mut self) {
    self.0.store(true, Ordering::SeqCst);
  }
}
fn digest(path: &Path) -> String {
  format!("{:x}", Sha256::digest(fs::read(path).unwrap()))
}
fn exchange(socket: &Path, op: &str, request: Value) -> Value {
  let mut stream = UnixStream::connect(socket).unwrap();
  stream
    .set_read_timeout(Some(Duration::from_secs(10)))
    .unwrap();
  let body = request.to_string();
  write!(
    stream,
    "POST /v1/{op} HTTP/1.1\r\nHost: owner\r\nContent-Length: {}\r\n\r\n{body}",
    body.len()
  )
  .unwrap();
  let mut reply = Vec::new();
  stream.read_to_end(&mut reply).unwrap();
  let body = reply.windows(4).position(|p| p == b"\r\n\r\n").unwrap() + 4;
  serde_json::from_slice(&reply[body..]).unwrap()
}

#[test]
fn generated_package_runs_deduplicates_rejects_and_confirms_stop() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
  let generated = root.join("generated");
  let build = Command::new(repo.join("ei/.venv/bin/python"))
    .current_dir(&repo)
    .env("PYTHONPATH", repo.join("crates/island-foundation/python"))
    .args([
      "-m",
      "ei.lib.node.proto",
      "--proto-root",
      "tests/fixtures/proto_capabilities",
      "--include",
      "contract/proto",
      "--output",
    ])
    .arg(&generated)
    .arg("posture.proto")
    .output()
    .unwrap();
  assert!(
    build.status.success(),
    "{}",
    String::from_utf8_lossy(&build.stderr)
  );
  let data_types: Value =
    serde_json::from_slice(&fs::read(generated.join("data_types.json")).unwrap()).unwrap();
  let store = root.join("package");
  fs::create_dir_all(store.join("lib")).unwrap();
  let trace = root.join("releases");
  let source = root.join("adapter.c");
  fs::write(&source, r#"
#include "isos_node.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
struct isos_node_v2_handle { const isos_node_host_v2 *host; int prone, stopped; };
static int32_t create(const uint8_t *c,size_t l,const isos_node_host_v2 *h,isos_node_v2_handle **o){(void)c;(void)l;*o=calloc(1,sizeof(**o));(*o)->host=h;return 0;}
static int32_t start(isos_node_v2_handle *n){return n?0:-1;}
static int32_t observe(isos_node_v2_handle *n,const uint8_t *b,size_t l){(void)b;(void)l;char out[256];int size=snprintf(out,sizeof(out),"{\"port\":\"observation\",\"payload\":{\"posture\":\"%s\"}}",n->prone?"prone":"stand");return n->host->emit(n->host->context,(const uint8_t*)out,(size_t)size);}
static int32_t command(isos_node_v2_handle *n,const uint8_t *b,size_t l){if(n->stopped)return -1;char *copy=calloc(l+1,1);memcpy(copy,b,l);if(strstr(copy,"\"posture\":\"prone\""))n->prone=1;else if(strstr(copy,"\"posture\":\"stand\""))n->prone=0;else{free(copy);return -1;}free(copy);FILE *f=fopen(TRACE,"a");if(!f)return -1;fputs("release\n",f);fclose(f);const uint8_t result[]="{\"port\":\"command_result\",\"payload\":{\"accepted\":true,\"status\":\"succeeded\"}}";return n->host->emit(n->host->context,result,sizeof(result)-1);}
static int32_t health(isos_node_v2_handle *n){return n&&!n->stopped?1:0;}
static int32_t stop(isos_node_v2_handle *n,const uint8_t *b,size_t l){(void)b;(void)l;n->stopped=1;const uint8_t proof[]="{\"run_id\":\"run_proto\",\"revision\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\",\"outcome\":\"stopped\",\"actuators\":{\"base\":\"stopped\"}}";return n->host->stop_proof(n->host->context,proof,sizeof(proof)-1);}
static void destroy(isos_node_v2_handle *n){free(n);}
static const isos_node_api_v2 api={2,sizeof(isos_node_api_v2),create,start,observe,command,health,stop,destroy};
const isos_node_api_v2 *isos_node_v2(void){return &api;}
"#).unwrap();
  let library = store.join("lib/adapter.so");
  let compiled = Command::new("cc")
    .args(["-shared", "-fPIC", "-I"])
    .arg(repo.join("contract/node"))
    .arg(format!("-DTRACE=\"{}\"", trace.display()))
    .arg(&source)
    .arg("-o")
    .arg(&library)
    .output()
    .unwrap();
  assert!(
    compiled.status.success(),
    "{}",
    String::from_utf8_lossy(&compiled.stderr)
  );
  let pin = json!({"id":"example/proto-hardware", "version":"0.1.0"});
  let datatype = "example.robot.posture@v0.1";
  let node_type = "eos.hardware.base.proto_fixture@v0.2";
  let hardware = "eos/hardware/base/device";
  let dispatcher = "eos/dispatcher/parts/control";
  let snapshot = "eos/pool/status/body";
  let command = json!({"name":"command", "description":"Generated command", "required":false,
    "data_type":datatype, "transport":"in_process", "delivery_mode":"event", "data_class":"command",
    "contract":{"owner":"isos", "id":datatype, "version":"1.1"}});
  let observation = json!({"name":"observation", "description":"Measured fixture posture", "required":false,
    "data_type":datatype, "transport":"in_process", "delivery_mode":"event", "data_class":"observation",
    "contract":{"owner":"eos", "id":datatype, "version":"0.1"}});
  let sidecar = store.join("node-types.json");
  fs::write(&sidecar, json!({"package":pin, "data_types":data_types,
    "libraries":[{"path":"lib/adapter.so", "sha256":digest(&library)}],
    "adapters":[{"family":"proto-fixture", "library":"lib/adapter.so", "sha256":digest(&library)}],
    "adapter_families":[{"id":"proto-fixture", "device_kinds":["base"], "transport":"unix_socket", "description":"Mock service adapter"}],
    "safety_adapters":[{"id":"proto_fixture_command", "kind":"base", "movement_modes":["declared_command"], "supports_stop":true}],
    "node_types":[{"id":node_type, "core":"eos", "layer":"hardware", "group":"base", "kind":"base", "lifecycle":"adapter",
      "description":"Generated package fixture", "capabilities":["declared_command"], "settings":[], "inputs":[command], "outputs":[observation],
      "safety_adapter_type":"proto_fixture_command", "implementation":{"kind":"native_plugin", "abi":"isos_node_v2", "library":"lib/adapter.so"}}]
  }).to_string()).unwrap();
  fs::write(
    store.join("receipt.json"),
    json!({"local_link":store, "payload_sha256":"b".repeat(64), "sidecar_sha256":digest(&sidecar)})
      .to_string(),
  )
  .unwrap();
  let mut graph = json!({"version":"0.2.1", "robot":{"id":"robot", "name":"Proto fixture"}, "cores":{"eos":{
    "pools":{"posture":{"kind":"status", "source_node":hardware, "source_port":"observation", "type_id":datatype,
      "max_sample_bytes":1024, "capacity_bytes":4096}}, "layers":{}
  }}});
  graph["cores"]["eos"]["layers"]["hardware"]["groups"]["base"]["nodes"]["device"] = json!({
    "id":"device", "node_type":node_type, "package":pin, "label":"Fixture", "frame_id":"body",
    "capabilities":["declared_command"], "adapter":{"type":"proto-fixture", "package":pin, "settings":{"service_instance":"device", "device_id":"device"}},
    "health_timing":{"poll_interval_ms":10, "stale_after_ms":100}, "observation":{"max_rate_hz":10, "max_payload_bytes":1024},
    "movement":{"modes":["declared_command"], "limits":{}}, "inputs":{"command":{"node":dispatcher, "output":"body"}}
  });
  graph["cores"]["eos"]["layers"]["dispatcher"]["groups"]["parts"]["nodes"]["control"] = json!({
    "id":"control", "node_type":"eos.dispatcher.parts.control_event@v0.2", "label":"Dispatcher",
    "settings":{"parts":[{"port":"body", "hardware_node":hardware, "hardware_input":"command"}]}
  });
  graph["cores"]["eos"]["layers"]["pool"]["groups"]["status"]["nodes"]["body"] = json!({
    "id":"body", "node_type":"eos.pool.status.status_snapshot@v0.2", "label":"Snapshot",
    "settings":{"capability_bindings":{"posture":{"dispatcher":dispatcher, "part_port":"body", "prerequisites":["posture"]}}},
    "resources":{"posture":{"pool":"posture", "max_borrowed_bytes":1024, "max_copy_bytes":262144}}
  });
  graph["cores"]["eos"]["instance_id"] = json!("primary");
  graph["cores"]["eos"]["layers"]["pool"]["groups"]["status"]["nodes"]["profile"] =
    json!({"id":"profile","label":"Robot profile","node_type":eos_profile::robot_profile::TYPE_ID});
  let registry =
    eos_profile::NodeTypeRegistry::with_contribution_files(std::slice::from_ref(&sidecar)).unwrap();
  let profile =
    eos_profile::Profile::from_json_with_registry(&graph.to_string(), &registry).unwrap();
  let fragment = eos_profile::robot_profile::fragment(&profile, &registry).unwrap();
  assert_eq!(fragment["controls"][0]["id"], "posture");
  assert_eq!(fragment["observations"][0]["source"], hardware);
  assert!(fragment["data_types"]
    .as_array()
    .unwrap()
    .iter()
    .any(|descriptor| descriptor["id"] == data_types[0]["id"]
      && descriptor["schema"] == data_types[0]["schema"]));
  let socket = root.join("owner.sock");
  let _owner = Process(
    Command::new(env!("CARGO_BIN_EXE_aether-profile"))
      .env("ISOS_LOG_DIR", root)
      .args(["owner", "--socket"])
      .arg(&socket)
      .arg("--node-types")
      .arg(&sidecar)
      .spawn()
      .unwrap(),
    socket.clone(),
  );
  let deadline = Instant::now() + Duration::from_secs(3);
  while !socket.exists() {
    assert!(Instant::now() < deadline);
    thread::sleep(Duration::from_millis(10));
  }
  let service_socket = root.join("service.sock");
  let listener = UnixListener::bind(&service_socket).unwrap();
  listener.set_nonblocking(true).unwrap();
  let closing = Arc::new(AtomicBool::new(false));
  let _service_stop = ServiceStop(closing.clone());
  let stop = closing.clone();
  let service = thread::spawn(move || {
    while !stop.load(Ordering::SeqCst) {
      let Ok((mut client, _)) = listener.accept() else {
        thread::sleep(Duration::from_millis(2));
        continue;
      };
      client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
      let mut header = [0u8; 8];
      client.read_exact(&mut header).unwrap();
      let mut bytes = vec![0; u32::from_le_bytes(header[..4].try_into().unwrap()) as usize];
      client.read_exact(&mut bytes).unwrap();
      let request: Value = serde_json::from_slice(&bytes).unwrap();
      let reply = json!({"version":"2.0.0", "id":request["id"], "generation_id":request["generation_id"], "ok":true,
        "accepted":true, "features":["strict-socket-v1"]}).to_string();
      header[..4].copy_from_slice(&(reply.len() as u32).to_le_bytes());
      client.write_all(&header).unwrap();
      client.write_all(reply.as_bytes()).unwrap();
    }
  });
  let revision = "a".repeat(64);
  let envelope = |op: &str| json!({"schema_version":1, "core":"eos", "op":op, "run_id":"run_proto", "revision":revision});
  let generation = format!(
    "{:x}",
    Sha256::digest(format!(
      "run_proto:{revision}:example/proto-hardware@0.1.0/device"
    ))
  );
  let mut run = envelope("run");
  let mut raw = json!({"format":"robot_profile@v0.1","robot":graph["robot"],"revision":revision,
    "devices":fragment["devices"],"observations":fragment["observations"],
    "controls":fragment["controls"],"data_types":fragment["data_types"]});
  raw["digest"] = json!(format!(
    "{:x}",
    Sha256::digest(serde_json::to_vec(&raw).unwrap())
  ));
  let markdown = "# Robot hardware reference";
  run["robot_profile"] = json!({"node":"eos/primary/pool/status/profile","profile_raw":raw,
    "profile_markdown":markdown,"markdown_digest":format!("{:x}", Sha256::digest(markdown.as_bytes()))});
  run["graph"] = graph;
  run["packages"] =
    json!([{"id":"example/proto-hardware", "version":"0.1.0", "path":store, "payload_root":store}]);
  run["endpoints"] = json!({"package_services":{(hardware):{"package":pin, "service_instance":"device", "socket_path":service_socket,
    "service_generation":generation, "config_digest":"c".repeat(64)}}});
  run["launch"] =
    json!({"sha256":digest(Path::new(env!("CARGO_BIN_EXE_aether-runtime"))), "args":[], "env":{}});
  let mut altered = run.clone();
  altered["robot_profile"]["profile_markdown"] = json!("changed");
  assert_eq!(
    exchange(&socket, "run", altered)["error"],
    "robot_profile_digest_mismatch"
  );
  let started = exchange(&socket, "run", run);
  assert_eq!(started["ok"], true, "{started}");
  let read_profile = |port: &str, after: u64| {
    let mut request = envelope("debug-read");
    request["node"] = json!("eos/pool/status/profile");
    request["port"] = json!(port);
    request["after_sequence"] = json!(after);
    request["payload"] = Value::Null;
    exchange(&socket, "debug-read", request)
  };
  assert_eq!(
    read_profile("profile_raw", 0)["sample"]["output"]["payload"],
    raw
  );
  assert_eq!(
    read_profile("profile_markdown", 0)["sample"]["output"]["payload"],
    markdown
  );
  assert!(read_profile("profile_markdown", 1)["sample"].is_null());
  for (index, posture) in ["prone", "stand"].into_iter().enumerate() {
    let mut request = envelope("command");
    request["node"] = json!(hardware);
    request["port"] = json!("command");
    request["dispatcher"] = json!(dispatcher);
    request["part_port"] = json!("body");
    request["command_id"] = json!(format!("command-{index}"));
    request["payload"] = json!({"posture":posture});
    let reply = exchange(&socket, "command", request.clone());
    assert_eq!(reply["outcome"], "completed", "{reply}");
    assert_eq!(exchange(&socket, "command", request.clone()), reply);
    request["payload"] = json!({"posture":if posture == "stand" {"prone"} else {"stand"}});
    assert_eq!(
      exchange(&socket, "command", request.clone())["outcome"],
      "rejected"
    );
    request["payload"] = json!({"posture":"down"});
    assert_eq!(exchange(&socket, "command", request.clone())["ok"], false);
    request["payload"] = json!({"posture":posture});
    request["run_id"] = json!("old_run");
    assert_eq!(exchange(&socket, "command", request)["ok"], false);
  }
  assert_eq!(fs::read_to_string(&trace).unwrap().lines().count(), 2);
  let mut read = envelope("observe");
  read["node"] = json!(snapshot);
  let deadline = Instant::now() + Duration::from_secs(2);
  loop {
    let view = exchange(&socket, "observe", read.clone());
    if view["ok"] == true {
      let payload = &view["outputs"][0]["output"]["payload"];
      assert_eq!(
        payload["capabilities"]["format"], "protobuf_capabilities/1",
        "{view}"
      );
      assert_eq!(
        payload["capabilities"]["controls"][0]["schema"],
        data_types[0]["schema"]
      );
      assert_eq!(
        payload["capabilities"]["availability"][0]["state"],
        "eligible"
      );
      break;
    }
    assert!(Instant::now() < deadline, "{view}");
    thread::sleep(Duration::from_millis(10));
  }
  assert_eq!(
    read_profile("profile_raw", 0)["sample"]["output"]["payload"],
    raw
  );
  let stopped = exchange(&socket, "stop", envelope("stop"));
  assert_eq!(stopped["state"], "stopped", "{stopped}");
  assert_eq!(
    read_profile("profile_raw", 0)["error"],
    "stale_or_missing_run"
  );
  let mut late = envelope("command");
  late["node"] = json!(hardware);
  late["port"] = json!("command");
  late["dispatcher"] = json!(dispatcher);
  late["part_port"] = json!("body");
  late["command_id"] = json!("after-stop");
  late["payload"] = json!({"posture":"prone"});
  assert_eq!(exchange(&socket, "command", late)["ok"], false);
  assert_eq!(fs::read_to_string(&trace).unwrap().lines().count(), 2);
  closing.store(true, Ordering::SeqCst);
  service.join().unwrap();
}
