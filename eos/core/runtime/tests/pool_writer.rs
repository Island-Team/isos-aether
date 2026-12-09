//! General writer qualification through the actual EOS owner, native worker and ABI.
use std::{
  fs,
  io::{Read, Write},
  os::unix::{fs::PermissionsExt, net::UnixStream},
  path::Path,
  process::Command,
  thread,
  time::{Duration, Instant},
};
use aether_node_profile::NodeTypeRegistry;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn digest(path: &Path) -> String {
  format!("{:x}", Sha256::digest(fs::read(path).unwrap()))
}
fn wait_socket(path: &Path) {
  for _ in 0..100 {
    if path.exists() {
      return;
    }
    thread::sleep(Duration::from_millis(20));
  }
  panic!("socket absent: {}", path.display());
}
fn exchange(socket: &Path, op: &str, body: Value) -> Value {
  let bytes = serde_json::to_vec(&body).unwrap();
  let mut stream = UnixStream::connect(socket).unwrap();
  write!(
    stream,
    "POST /v1/{op} HTTP/1.1\r\nHost: owner\r\nContent-Length: {}\r\n\r\n",
    bytes.len()
  )
  .unwrap();
  stream.write_all(&bytes).unwrap();
  let mut reply = Vec::new();
  stream.read_to_end(&mut reply).unwrap();
  let split = reply
    .windows(4)
    .position(|part| part == b"\r\n\r\n")
    .unwrap()
    + 4;
  serde_json::from_slice(&reply[split..]).unwrap()
}

fn camera_writer_case(width: usize, height: usize, rounds: usize) -> Value {
  writer_case(width, height, rounds, false, FailureCase::Malformed)
}

enum FailureCase {
  Malformed,
  Lost,
  Old,
}

fn writer_case(
  width: usize,
  height: usize,
  rounds: usize,
  status: bool,
  failure: FailureCase,
) -> Value {
  let evidence =
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/test/20261121-general-pool-writer");
  fs::create_dir_all(&evidence).unwrap();
  let directory = tempfile::Builder::new()
    .prefix("owner-fixture-")
    .tempdir()
    .unwrap()
    .keep();
  let root = directory.as_path();
  std::os::unix::fs::symlink(root, evidence.join(directory.file_name().unwrap())).unwrap();
  let store = root.join("store");
  let lib = root.join("lib");
  fs::create_dir_all(&store).unwrap();
  fs::create_dir_all(&lib).unwrap();
  let script = root.join("mock-process");
  fs::write(&script, b"#!/usr/bin/python3\nimport socket,sys,time\ns=socket.socket(socket.AF_UNIX)\ns.bind(sys.argv[2])\ns.listen(1)\nwhile True: time.sleep(1)\n").unwrap();
  fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
  let scene = root.join("scene.xml");
  fs::write(&scene, b"<scene/>").unwrap();
  let source = root.join("observer.c");
  let library = lib.join("observer.so");
  let raw_bytes = width * height * 3;
  let encoded_bytes = raw_bytes.div_ceil(3) * 4;
  let frame_file = root.join("frame.json");
  let enable_file = root.join("enable");
  let mut frame = json!({"port":"frame","payload":{"sample":{"source_time_ns":1,"clock":"simulation","sequence":1,"frame_id":"camera"},"width_px":width,"height_px":height,"encoding":"rgb8","data":"A".repeat(encoded_bytes)}});
  if status {
    frame["payload"] = json!({"sample":{"source_time_ns":1,"clock":"simulation","sequence":1,"frame_id":"gimbal"},"joint_names":["pan","tilt"],"position_rad":[0.1,0.2],"velocity_rad_s":[0,0]});
  }
  fs::write(&frame_file, frame.to_string()).unwrap();
  // The hardware fixture reads a complete encoded frame just as a native adapter
  // would emit it; no test-only direct broker publication bypasses graph routing.
  let source_code = r#"
#include "isos_node_v1.h"
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
struct isos_node_handle { const isos_node_host_v1 *host; unsigned long sequence; };
static int32_t create(const uint8_t *c,size_t l,const isos_node_host_v1 *h,isos_node_handle **out) { (void)c;(void)l;*out=malloc(sizeof(**out));(*out)->host=h;(*out)->sequence=0;return 0; }
static int32_t start(isos_node_handle *n) { return n?0:-1; }
static int32_t input(isos_node_handle *n,const uint8_t *b,size_t l) { (void)b;(void)l;FILE*gate=fopen("ENABLE_PATH","r");if(!gate)return 0;fclose(gate);FILE*f=fopen("FRAME_PATH","rb");if(!f)return -1;fseek(f,0,SEEK_END);size_t size=ftell(f);rewind(f);uint8_t*data=malloc(size+64);size_t got=fread(data,1,size,f);fclose(f);data[size]=0;char*at=strstr((char*)data,"\"sequence\":1");if(at){at+=11;char number[32];int len=snprintf(number,sizeof(number),"%lu",++n->sequence);size_t offset=at-(char*)data;memmove(at+len,at+1,size-offset);memcpy(at,number,len);size+=len-1;got=size;}int result=got==size?n->host->emit(n->host->context,data,size):-1;free(data);return result; }
static int32_t health(isos_node_handle *n) { return n?1:-1; }
static int32_t stop(isos_node_handle *n) { return n?0:-1; }
static void destroy(isos_node_handle *n) { free(n); }
static const isos_node_api_v1 api={1,sizeof(isos_node_api_v1),create,start,input,health,stop,destroy};
const isos_node_api_v1 *isos_node_v1(void) { return &api; }
"#.replace("FRAME_PATH",frame_file.to_str().unwrap()).replace("ENABLE_PATH",enable_file.to_str().unwrap());
  fs::write(&source, source_code).unwrap();
  let header = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../contract/node");
  let output = Command::new("cc")
    .args(["-shared", "-fPIC", "-I"])
    .arg(header)
    .arg(&source)
    .arg("-o")
    .arg(&library)
    .output()
    .unwrap();
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let package = json!({"id":"vendor/mock","version":"0.2.0"});
  let mut process_type = serde_json::to_value(
    NodeTypeRegistry::builtin()
      .get("eos.skill.demo.joint_position@v0.2")
      .unwrap(),
  )
  .unwrap();
  process_type["id"] = json!("eos.process.mock.service@v0.2");
  process_type["layer"] = json!("process");
  process_type["group"] = json!("mock");
  process_type["lifecycle"] = json!("process");
  process_type["capabilities"] = json!(["process"]);
  process_type["inputs"] = json!([]);
  process_type["outputs"] = json!([]);
  process_type["settings"] = json!([]);
  process_type["implementation"] = json!({"kind":"managed_process","interface":"mock-v1","version":"1","lifecycle_adapter":"mock-v1"});
  let mut camera_type = json!({
    "id":"eos.hardware.camera.device@v0.2","core":"eos","layer":"hardware",
    "group":"camera","kind":"camera","lifecycle":"adapter",
    "description":"Package camera observer","capabilities":["rgb8"],
    "settings":[],"inputs":[],
    "outputs":[{"name":"frame","data_type":"image_frame@v0.2","required":false,
      "description":"Observed camera frame","transport":"in_process","delivery_mode":"event",
      "data_class":"image","contract":{"owner":"eos","id":"image_frame@v0.2","version":"0.2"}}],
    "implementation":{"kind":"native_plugin","abi":"isos_node_v1","library":"lib/observer.so"}
  });
  let type_id = if status {
    "joint_state@v0.2"
  } else {
    "image_frame@v0.2"
  };
  if status {
    camera_type["outputs"][0]["data_type"] = json!(type_id);
    camera_type["outputs"][0]["contract"]["id"] = json!(type_id);
    camera_type["outputs"][0]["data_class"] = json!("observation");
  }
  let export_type = json!({"id":"eos.pool.custom.joints@v0.2","description":"Generic joint status export","core":"eos","layer":"pool","group":"custom","kind":"software","lifecycle":"internal","capabilities":["pool","export"],"settings":[],"inputs":[],"outputs":[{"name":"data","required":false,"description":"Joint state","data_type":"joint_state@v0.2","transport":"in_process","delivery_mode":"event","data_class":"observation","contract":{"owner":"eos","id":"joint_state@v0.2","version":"0.2"}}],"implementation":{"kind":"host_pool","interface":"pool_export","version":"1"}});
  let sidecar = store.join("node-types.json");
  fs::write(&sidecar, json!({"package":package,"libraries":[{"path":"lib/observer.so","sha256":digest(&library)}],
    "adapters":[{"family":"mock-v1","library":"lib/observer.so","sha256":digest(&library)}],
    "adapter_families":[{"id":"mock-v1","device_kinds":["camera"],"transport":"unix_socket","description":"Mock observer"}],
    "node_types":[process_type,camera_type,export_type]}).to_string()).unwrap();
  fs::write(
    store.join("receipt.json"),
    json!({"local_link":root,"payload_sha256":"b".repeat(64),"sidecar_sha256":digest(&sidecar)})
      .to_string(),
  )
  .unwrap();
  let release = store.join("release.json");
  fs::write(
    &release,
    json!({"contract":"isos.package@v1","schema_version":"0.1.0","id":"vendor/mock","kind":"backend","version":"0.2.0","source_commit":"a".repeat(40),
      "assets":[{"name":"mock-package.tar.gz","url":"https://github.com/vendor/mock/releases/download/v0.2.0/mock-package.tar.gz","sha256":"d".repeat(64),"size_bytes":1,"os":"linux","arch":"x86_64"}]}).to_string(),
  )
  .unwrap();
  let handoff = root.join("handoff.json");
  fs::write(&handoff, json!({"schema_version":1,"node_path":"eos/process/mock/sim","node_type":"eos.process.mock.service@v0.2",
    "package":package,"entrypoint":script,"entrypoint_sha256":digest(&script),"args":["--socket","${socket}","--scene","${resource.scene.path}"],
    "resources":{"scene":{"kind":"scene","id":"one","path":scene,"sha256":digest(&scene),"metadata":null}},
    "lifecycle_adapter":"mock-v1","release_sha256":digest(&release),"payload_sha256":"b".repeat(64)}).to_string()).unwrap();
  let owner_socket = root.join("owner.sock");
  let child = Command::new(env!("CARGO_BIN_EXE_aether-profile"))
    .env("ISOS_LOG_DIR", root)
    .args(["owner", "--socket"])
    .arg(&owner_socket)
    .arg("--node-types")
    .arg(&sidecar)
    .arg("--adapter-library")
    .arg(format!(
      "mock-v1={}@{}",
      library.display(),
      digest(&library)
    ))
    .arg("--package-process")
    .arg(&handoff)
    .spawn()
    .unwrap();
  let mut owner = OwnerProcess {
    child,
    socket: owner_socket.clone(),
  };
  wait_socket(&owner_socket);
  let revision = "a".repeat(64);
  let process_node = json!({"id":"sim","node_type":"eos.process.mock.service@v0.2","package":package,"label":"Mock service","description":"Mock child","capabilities":["process"],"observation":null,"movement":null});
  let camera_node = json!({"id":"front","node_type":"eos.hardware.camera.device@v0.2","package":package,"label":"Camera","description":"Mock camera","frame_id":"camera","capabilities":["rgb8"],"adapter":{"type":"mock-v1","package":package,"settings":{"socket_path":"${socket}","device_id":"cam-0","frequency_hz":0.01}},"health_timing":{"poll_interval_ms":100,"stale_after_ms":5000},"observation":{"max_rate_hz":30,"max_payload_bytes":20000000},"movement":null});
  let transfer_node = json!({"id":"front","node_type":"eos.interface.egress.camera_flow@v0.2","label":"Front vision","description":"Camera transfer",
    "inputs":{"frame":{"node":"eos/pool/vision/export","output":"data"}}});
  let mut graph = json!({"version":"0.2.1","robot":{"id":"robot","name":"Robot"},"cores":{"eos":{"layers":{
    "process":{"groups":{"mock":{"nodes":{"sim":process_node}}}},
    "hardware":{"groups":{"camera":{"nodes":{"front":camera_node}}}},
    "interface":{"groups":{"egress":{"nodes":{"front":transfer_node}}}}
  }}}});
  let packages = json!([{"id":"vendor/mock","version":"0.2.0","path":store,"payload_root":root}]);

  let export_path = if status {
    "eos/pool/custom/export"
  } else {
    "eos/pool/vision/export"
  };
  let max_sample = if status {
    4096
  } else {
    (encoded_bytes + 1024) as u64
  };
  graph["cores"]["eos"]["pools"] = json!({"camera":{"kind":if status {"status"}else{"vision"},"source_node":"eos/pool/ingest/front","source_port":"data","type_id":type_id,"max_sample_bytes":max_sample,"capacity_bytes":max_sample * 3,"max_age_ms":1000}});
  graph["cores"]["eos"]["layers"]["pool"] = json!({"groups":{
    "ingest":{"nodes":{"front":{"id":"front","node_type":"eos.pool.ingest.writer@v0.2","label":"Camera ingest","description":"Hardware independent writer","inputs":{"data":{"node":"eos/hardware/camera/front","output":"frame"}}}}},
    "vision":{"nodes":{"export":{"id":"export","node_type":"eos.pool.vision.export@v0.2","label":"Vision export","description":"Typed snapshot","resources":{"data":{"pool":"camera","access":"borrow","lease_ms":60000,"max_age_ms":1000,"max_borrowed_bytes":max_sample,"max_copy_bytes":(max_sample * 8).max(262144)}}}}}
  }});
  if status {
    graph["cores"]["eos"]["layers"]
      .as_object_mut()
      .unwrap()
      .remove("interface");
    let groups = graph["cores"]["eos"]["layers"]["pool"]["groups"]
      .as_object_mut()
      .unwrap();
    let mut export = groups.remove("vision").unwrap();
    export["nodes"]["export"]["node_type"] = json!("eos.pool.custom.joints@v0.2");
    export["nodes"]["export"]["package"] = package.clone();
    groups.insert("custom".into(), export);
  }
  graph["cores"]["eos"]["layers"]["hardware"]["groups"]["camera"]["nodes"]["front"]
    ["observation"]["max_payload_bytes"] = json!(max_sample);
  if width >= 3840 {
    graph["cores"]["eos"]["pool_budget_bytes"] = json!(8u64 * 1024 * 1024 * 1024);
    graph["cores"]["eos"]["pools"]["camera"]["max_age_ms"] = json!(60000);
    graph["cores"]["eos"]["layers"]["pool"]["groups"]["vision"]["nodes"]["export"]["resources"]
      ["data"]["max_age_ms"] = json!(60000);
  }
  let registry = NodeTypeRegistry::with_contribution_files(std::slice::from_ref(&sidecar)).unwrap();
  registry
    .validate_data_payload_with_limit(type_id, &frame["payload"], max_sample)
    .unwrap();
  let profile =
    aether_node_profile::Profile::from_json_with_registry(&graph.to_string(), &registry).unwrap();
  let budget = aether_node_profile::pool::runtime_budget(&profile, &registry).unwrap();
  let run = exchange(
    &owner_socket,
    "run",
    json!({"schema_version":1,"core":"eos","op":"run","run_id":"run_1","revision":revision,"graph":graph,"packages":packages,"launch":{"sha256":digest(Path::new(env!("CARGO_BIN_EXE_aether-runtime"))),"args":[],"env":{}}}),
  );
  assert_eq!(run["ok"], true, "{run}");
  let idle_memory = process_memory(owner.id());
  let idle_children = child_memory(owner.id());
  fs::write(&enable_file, b"enabled").unwrap();
  let read_request = json!({"schema_version":1,"core":"eos","op":"pool_read","run_id":"run_1","revision":revision,"node":export_path,"resource":"data","method":"latest"});
  let mut micros = Vec::new();
  let worker_socket = root.join("eos-run.sock");
  let start = Instant::now();
  for _ in 0..rounds {
    let round = Instant::now();
    let observed = exchange(
      &owner_socket,
      "observe",
      json!({"schema_version":1,"core":"eos","op":"observe","run_id":"run_1","revision":revision,"node":"eos/hardware/camera/front"}),
    );
    assert_eq!(observed["ok"], true, "{observed}");
    let snapshot = exchange(&owner_socket, "pool_read", read_request.clone());
    assert_eq!(snapshot["ok"], true, "{snapshot}");
    assert_payload(&snapshot["sample"]["payload"], &frame["payload"]);
    assert_eq!(snapshot["sample"]["type_id"], type_id);
    let exported = worker_exchange(
      &worker_socket,
      json!({"op":"latest_output","run_id":"run_1","revision":revision,"node":export_path,"port":"data","after_sequence":0}),
    );
    assert_eq!(exported["ok"], true, "{exported}");
    assert_payload(&exported["sample"]["output"]["payload"], &frame["payload"]);
    micros.push(round.elapsed().as_micros() as u64);
  }
  let elapsed = start.elapsed().as_secs_f64();
  let memory = process_memory(owner.id());
  let worker_memory = child_memory(owner.id());
  let mut denied = read_request.clone();
  denied["node"] = json!("eos/pool/vision/foreign");
  assert_eq!(exchange(&owner_socket, "pool_read", denied)["ok"], false);
  let mut stale = read_request.clone();
  stale["revision"] = json!("b".repeat(64));
  assert_eq!(exchange(&owner_socket, "pool_read", stale)["ok"], false);
  // The writer accepts only admitted graph delivery, never direct input calls.
  let bypass = worker_exchange(
    &worker_socket,
    json!({"op":"input","run_id":"run_1","revision":revision,"node":"eos/pool/ingest/front","port":"data","payload":{"invalid":true}}),
  );
  assert_eq!(bypass["ok"], false, "{bypass}");
  match failure {
    FailureCase::Old => {
      // Writer forwarding must not reset a qualified but old source timestamp.
      let mut old = frame.clone();
      old["payload"]["sample"]["clock"] = json!("system");
      fs::write(&frame_file, old.to_string()).unwrap();
      let _ = exchange(
        &owner_socket,
        "observe",
        json!({"schema_version":1,"core":"eos","op":"observe","run_id":"run_1","revision":revision,"node":"eos/hardware/camera/front"}),
      );
    }
    FailureCase::Malformed => {
      fs::write(
        &frame_file,
        b"{\"port\":\"frame\",\"payload\":{\"invalid\":true}}",
      )
      .unwrap();
      let invalid = exchange(
        &owner_socket,
        "observe",
        json!({"schema_version":1,"core":"eos","op":"observe","run_id":"run_1","revision":revision,"node":"eos/hardware/camera/front"}),
      );
      assert_eq!(invalid["ok"], false, "{invalid}");
    }
    FailureCase::Lost => {
      fs::remove_file(&frame_file).unwrap();
      let missing = exchange(
        &owner_socket,
        "observe",
        json!({"schema_version":1,"core":"eos","op":"observe","run_id":"run_1","revision":revision,"node":"eos/hardware/camera/front"}),
      );
      assert_eq!(missing["ok"], false, "{missing}");
    }
  }
  // Previously good data must be fenced immediately, without waiting for expiry.
  assert_eq!(
    exchange(&owner_socket, "pool_read", read_request.clone())["ok"],
    false
  );
  let invalid_export = worker_exchange(
    &worker_socket,
    json!({"op":"latest_output","run_id":"run_1","revision":revision,"node":export_path,"port":"data","after_sequence":0}),
  );
  assert!(
    invalid_export["ok"] == false || invalid_export["sample"].is_null(),
    "failed source retained an exported sample"
  );
  let stopped = exchange(
    &owner_socket,
    "stop",
    json!({"schema_version":1,"core":"eos","op":"stop","run_id":"run_1","revision":revision}),
  );
  assert_eq!(stopped["state"], "stopped", "{stopped}");
  assert_eq!(
    exchange(&owner_socket, "pool_read", read_request)["ok"],
    false
  );
  owner.kill().unwrap();
  owner.wait().unwrap();
  micros.sort_unstable();
  json!({"width":width,"height":height,"raw_bytes":raw_bytes,"base64_bytes":encoded_bytes,"rounds":rounds,"sample_max_age_ms":if width>=3840 {60000}else{1000},"elapsed_seconds":elapsed,"rounds_per_second":rounds as f64 / elapsed,"median_us":micros[micros.len()/2],"p99_us":micros[(micros.len()*99/100).min(micros.len()-1)],"admitted_runtime_budget_bytes":budget.required_bytes,"declared_payload_capacity_bytes":max_sample*3,"owner_memory":memory,"children":worker_memory,"idle_owner_memory":idle_memory,"idle_children":idle_children})
}

fn process_memory(pid: u32) -> Value {
  let text = fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
  let value = |key: &str| {
    text
      .lines()
      .find(|line| line.starts_with(key))
      .and_then(|line| line.split_whitespace().nth(1))
      .and_then(|n| n.parse::<u64>().ok())
  };
  json!({"rss_kib":value("VmRSS:"),"peak_rss_kib":value("VmHWM:"),"executable":fs::read_link(format!("/proc/{pid}/exe")).ok().and_then(|p|p.file_name().map(|n|n.to_string_lossy().to_string()))})
}

#[test]
fn hardware_camera_reaches_general_writer_pool_snapshot_and_vision_export() {
  eprintln!("{}", camera_writer_case(640, 480, 2));
}

#[test]
#[ignore = "large real owner/worker performance measurement; run release serially"]
fn large_vision_writer_performance() {
  let results: Vec<_> = [(640, 480), (1920, 1080)]
    .into_iter()
    .map(|(w, h)| camera_writer_case(w, h, 20))
    .collect();
  let evidence =
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/test/20261121-general-pool-writer");
  fs::create_dir_all(&evidence).unwrap();
  let report = json!({"path":"native hardware ABI emit -> graph writer -> pool -> owner private snapshot plus exported latest_output JSON","transport":"JSON/Base64 ABI and owner socket; trusted host borrowed resource, owned JSON read reply; RGB8 export JSON/Base64; binary Vision subscription is JPEG-only","build":"release","workload":"20 serial manual hardware observe + private pool snapshot + exported latest_output rounds, no warmup or CPU affinity; background source 0.01 Hz gated until post-Run memory baseline","results":results});
  fs::write(
    evidence.join("vision-owner-worker.json"),
    serde_json::to_vec_pretty(&report).unwrap(),
  )
  .unwrap();
  eprintln!("{}", serde_json::to_string_pretty(&report).unwrap());
}

#[test]
fn same_writer_ingests_non_arm_joint_status_with_exact_registered_type() {
  eprintln!("{}", writer_case(1, 1, 2, true, FailureCase::Old));
}

fn worker_exchange(socket: &Path, body: Value) -> Value {
  let mut stream = UnixStream::connect(socket).unwrap();
  stream
    .set_read_timeout(Some(Duration::from_secs(30)))
    .unwrap();
  stream.write_all(body.to_string().as_bytes()).unwrap();
  stream.shutdown(std::net::Shutdown::Write).unwrap();
  let mut reply = Vec::new();
  stream.read_to_end(&mut reply).unwrap();
  serde_json::from_slice(&reply).unwrap()
}

struct OwnerProcess {
  child: std::process::Child,
  socket: std::path::PathBuf,
}
impl std::ops::Deref for OwnerProcess {
  type Target = std::process::Child;
  fn deref(&self) -> &Self::Target {
    &self.child
  }
}
impl std::ops::DerefMut for OwnerProcess {
  fn deref_mut(&mut self) -> &mut Self::Target {
    &mut self.child
  }
}
impl Drop for OwnerProcess {
  fn drop(&mut self) {
    if let Ok(mut stream) = UnixStream::connect(&self.socket) {
      let body=json!({"schema_version":1,"core":"eos","op":"stop","run_id":"run_1","revision":"a".repeat(64)}).to_string();
      let _ = write!(
        stream,
        "POST /v1/stop HTTP/1.1\r\nHost: owner\r\nContent-Length: {}\r\n\r\n{}",
        body.len(),
        body
      );
      let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
      let _ = stream.read_to_end(&mut Vec::new());
    }
    // A panic may happen after a new run has replaced the known Stop fence.
    // Kill only direct children still owned by this fixture before reaping owner.
    for child in child_memory(self.child.id()) {
      if let Some(pid) = child["pid"].as_u64() {
        unsafe {
          libc::kill(pid as i32, libc::SIGKILL);
        }
      }
    }
    let _ = self.child.kill();
    let _ = self.child.wait();
    if let Some(root) = self.socket.parent() {
      let _ = fs::remove_file(root.join("frame.json"));
    }
  }
}

#[test]
#[ignore = "large full-owner JSON snapshot; qualify in release within the production I/O deadline"]
fn raw_4k_rgb_reaches_real_owner_snapshot_and_export_with_explicit_budget() {
  let result = camera_writer_case(3840, 2160, 1);
  assert_eq!(result["width"], 3840);
  let evidence =
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/test/20261121-pool-streaming");
  fs::create_dir_all(&evidence).unwrap();
  fs::write(
    evidence.join("writer-4k-owner-smoke.json"),
    serde_json::to_vec_pretty(&result).unwrap(),
  )
  .unwrap();
  eprintln!("{result}");
}

fn assert_payload(actual: &Value, expected: &Value) {
  assert!(actual["sample"]["sequence"].as_u64().unwrap() > 0);
  let mut actual = actual.clone();
  let mut expected = expected.clone();
  actual["sample"].as_object_mut().unwrap().remove("sequence");
  expected["sample"]
    .as_object_mut()
    .unwrap()
    .remove("sequence");
  assert!(
    actual == expected,
    "payload differs after ignoring capture sequence"
  );
}

#[test]
fn mock_observer_crosses_owner_worker_writer_boundary_and_restart_fences_cursor() {
  let directory = tempfile::tempdir().unwrap();
  let socket = directory.path().join("owner.sock");
  let child = Command::new(env!("CARGO_BIN_EXE_aether-profile"))
    .env("ISOS_LOG_DIR", directory.path())
    .args(["owner", "--socket"])
    .arg(&socket)
    .spawn()
    .unwrap();
  let mut owner = OwnerProcess {
    child,
    socket: socket.clone(),
  };
  wait_socket(&socket);
  let demo: Value = serde_json::from_str(include_str!(
    "../../../../tests/fixtures/graph/demo-only.nodes.json"
  ))
  .unwrap();
  let mut graph = json!({"version":"0.2.1","robot":{"id":"robot","name":"Robot"},"cores":{"eos":demo["cores"]["eos"]}});
  graph["cores"]["eos"]["pools"] = json!({"joints":{"kind":"status","source_node":"eos/pool/ingest/joints","source_port":"data","type_id":"arm_monitor_state@v0.2","max_sample_bytes":16384,"capacity_bytes":49152,"max_age_ms":1000}});
  graph["cores"]["eos"]["layers"]["pool"] = json!({"groups":{
    "ingest":{"nodes":{"joints":{"id":"joints","node_type":"eos.pool.ingest.writer@v0.2","label":"Joints writer","description":"Shared generic writer","inputs":{"data":{"node":"eos/hardware/mock/arm_observer","output":"observation"}}}}},
    "status":{"nodes":{"export":{"id":"export","node_type":"eos.pool.status.export@v0.2","label":"Status export","description":"Mock status snapshot","resources":{"data":{"pool":"joints","access":"borrow","max_age_ms":1000,"lease_ms":1000,"max_borrowed_bytes":16384,"max_copy_bytes":262144}}}}}
  }});
  let revision = "a".repeat(64);
  let run_request = json!({"schema_version":1,"core":"eos","op":"run","run_id":"run_1","revision":revision,"graph":graph,"launch":{"sha256":digest(Path::new(env!("CARGO_BIN_EXE_aether-runtime"))),"args":[],"env":{}}});
  let running = exchange(&socket, "run", run_request.clone());
  assert_eq!(running["ok"], true, "{running}");
  assert!(running["mock_worker_pid"].is_number(), "{running}");
  let mut read = json!({"schema_version":1,"core":"eos","op":"pool_read","run_id":"run_1","revision":revision,"node":"eos/pool/status/export","resource":"data","method":"latest"});
  let mut first = Value::Null;
  for _ in 0..100 {
    first = exchange(&socket, "pool_read", read.clone());
    if first["ok"] == true {
      break;
    }
    thread::sleep(Duration::from_millis(20));
  }
  assert_eq!(first["ok"], true, "{first}");
  assert_eq!(first["sample"]["type_id"], "arm_monitor_state@v0.2");
  assert_eq!(first["sample"]["payload"]["state"], "ready");
  assert_eq!(first["sample"]["source_node"], "eos/pool/ingest/joints");
  let stopped = exchange(
    &socket,
    "stop",
    json!({"schema_version":1,"core":"eos","op":"stop","run_id":"run_1","revision":revision}),
  );
  assert_eq!(stopped["state"], "stopped", "{stopped}");
  assert_eq!(exchange(&socket, "pool_read", read.clone())["ok"], false);
  let mut restarted = run_request;
  restarted["run_id"] = json!("run_2");
  let running = exchange(&socket, "run", restarted);
  assert_eq!(running["ok"], true, "{running}");
  read["run_id"] = json!("run_2");
  let mut fresh = Value::Null;
  for _ in 0..100 {
    fresh = exchange(&socket, "pool_read", read.clone());
    if fresh["ok"] == true {
      break;
    }
    thread::sleep(Duration::from_millis(20));
  }
  assert_eq!(fresh["ok"], true, "{fresh}");
  read["method"] = json!("newer");
  read["after"] = first["sample"]["cursor"].clone();
  let fenced = exchange(&socket, "pool_read", read);
  assert_eq!(fenced["ok"], false, "{fenced}");
  let stopped = exchange(
    &socket,
    "stop",
    json!({"schema_version":1,"core":"eos","op":"stop","run_id":"run_2","revision":revision}),
  );
  assert_eq!(stopped["state"], "stopped", "{stopped}");
  owner.kill().unwrap();
  owner.wait().unwrap();
}

fn child_memory(pid: u32) -> Vec<Value> {
  fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"))
    .unwrap_or_default()
    .split_whitespace()
    .filter_map(|p| p.parse::<u32>().ok())
    .map(|child| json!({"pid":child,"memory":process_memory(child)}))
    .collect()
}

#[test]
fn native_source_loss_invalidates_previously_good_writer_snapshot() {
  writer_case(64, 48, 2, false, FailureCase::Lost);
}
