//! Sustained source-to-target pool throughput through real owner/native worker processes.
use std::{
  fs,
  io::{Read, Write},
  os::unix::{fs::PermissionsExt, net::UnixStream},
  path::Path,
  process::Command,
  thread,
  time::{Duration, Instant},
};
use eos_profile::NodeTypeRegistry;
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
  stream
    .set_read_timeout(Some(Duration::from_secs(30)))
    .unwrap();
  stream
    .set_write_timeout(Some(Duration::from_secs(30)))
    .unwrap();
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

fn binary(name: &str) -> std::path::PathBuf {
  if let Ok(directory) = std::env::var("POOL_STREAM_BIN_DIR") {
    return Path::new(&directory).join(name);
  }
  Path::new(if name == "aether-profile" {
    env!("CARGO_BIN_EXE_aether-profile")
  } else {
    env!("CARGO_BIN_EXE_aether-runtime")
  })
  .to_owned()
}

#[derive(Clone)]
struct Workload {
  width: usize,
  height: usize,
  sources: usize,
  readers: usize,
  seconds: u64,
  slow_ms: u64,
  target_hz: usize,
  fail_after: u64,
  budget_bytes: u64,
  active_stop: bool,
  label: String,
}

fn stream_case(work: Workload) -> Value {
  assert!(
    work.sources > 0
      && work.sources <= 4
      && work.readers > 0
      && work.readers <= 8
      && work.seconds > 0
      && work.seconds <= 120
  );
  let evidence =
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/test/20261121-pool-streaming");
  fs::create_dir_all(&evidence).unwrap();
  let directory = tempfile::Builder::new()
    .prefix("stream-fixture-")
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
  fs::write(&script,b"#!/usr/bin/python3\nimport socket,sys,time\ns=socket.socket(socket.AF_UNIX)\ns.bind(sys.argv[2])\ns.listen(1)\nwhile True: time.sleep(1)\n").unwrap();
  fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
  let scene = root.join("scene.xml");
  fs::write(&scene, b"<scene/>").unwrap();
  let raw_bytes = work.width * work.height * 3;
  let base64_bytes = raw_bytes.div_ceil(3) * 4;
  let frame = json!({"port":"frame","payload":{"sample":{"source_time_ns":1000000000000000000u64,"clock":"monotonic","sequence":1000000000u64,"frame_id":"camera"},"width_px":work.width,"height_px":work.height,"encoding":"rgb8","data":"A".repeat(base64_bytes)}});
  let frame_file = root.join("frame.json");
  fs::write(&frame_file, frame.to_string()).unwrap();
  drop(frame);
  let source = root.join("stream.c");
  let library = lib.join("stream.so");
  let source_code=r#"
#define _GNU_SOURCE
#include "isos_node_v1.h"
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#define LIMIT 8192
struct isos_node_handle {const isos_node_host_v1*host;int source;char id[128];char*frame;size_t size;uint64_t count,success,last,gaps,duplicates,first_ns,last_ns;uint64_t latency[LIMIT];size_t samples;};
static uint64_t now_ns(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return (uint64_t)t.tv_sec*1000000000+t.tv_nsec;}
static uint64_t number(const uint8_t*b,size_t len,const char*key){const char*p=memmem(b,len,key,strlen(key));return p?strtoull(p+strlen(key),NULL,10):0;}
static int32_t create(const uint8_t*c,size_t l,const isos_node_host_v1*h,isos_node_handle**out){
 char*config=malloc(l+1);memcpy(config,c,l);config[l]=0;
 const char*p=strstr(config,"\"path\":\"");if(!p){free(config);return -1;}p+=8;const char*end=strchr(p,'"');if(!end||end-p>=127){free(config);return -1;}
 *out=calloc(1,sizeof(**out));isos_node_handle*n=*out;n->host=h;memcpy(n->id,p,end-p);n->source=strstr(n->id,"/hardware/")!=NULL;
 if(n->source){FILE*f=fopen("FRAME_PATH","rb");if(!f){free(config);return -1;}fseek(f,0,SEEK_END);n->size=ftell(f);rewind(f);n->frame=malloc(n->size+1);if(fread(n->frame,1,n->size,f)!=n->size){fclose(f);free(config);return -1;}fclose(f);n->frame[n->size]=0;}
 free(config);return 0;}
static int32_t start(isos_node_handle*n){return n?0:-1;}
static int32_t input(isos_node_handle*n,const uint8_t*b,size_t l){
 uint64_t received=now_ns();
 if(n->source){if(access("ENABLE_PATH",F_OK)!=0)return 0;if(access("FAIL_PATH",F_OK)==0)return -1;
  char*at=strstr(n->frame,"\"source_time_ns\":");char value[32];snprintf(value,sizeof(value),"%19llu",(unsigned long long)received);memcpy(at+17,value,19);
  at=strstr(n->frame,"\"sequence\":");snprintf(value,sizeof(value),"%10llu",(unsigned long long)++n->count);memcpy(at+11,value,10);
  if(!n->first_ns)n->first_ns=received;n->last_ns=received;int result=n->host->emit(n->host->context,(const uint8_t*)n->frame,n->size);if(result==0)n->success++;return result;
 }
 uint64_t stamp=number(b,l,"\"source_time_ns\":");uint64_t sequence=number(b,l,"\"sequence\":");
 if(!stamp||!sequence)return -1;if(!n->first_ns)n->first_ns=received;n->last_ns=received;n->count++;
 if(sequence==n->last)n->duplicates++;else {if(n->last&&sequence>n->last+1)n->gaps+=sequence-n->last-1;n->last=sequence;n->success++;}
 if(received>=stamp&&n->samples<LIMIT)n->latency[n->samples++]=received-stamp;
 if(SLOW_MS>0&&strstr(n->id,"target0")){struct timespec delay={SLOW_MS/1000,(SLOW_MS%1000)*1000000};nanosleep(&delay,NULL);}return 0;
}
static int32_t health(isos_node_handle*n){return n?1:-1;}
static int compare(const void*a,const void*b){uint64_t x=*(const uint64_t*)a,y=*(const uint64_t*)b;return x<y?-1:x>y;}
static int32_t stop(isos_node_handle*n){
 qsort(n->latency,n->samples,sizeof(uint64_t),compare);const char*id=strrchr(n->id,'/');id=id?id+1:n->id;char path[512];snprintf(path,sizeof(path),"ROOT_PATH/%s.json",id);FILE*f=fopen(path,"w");if(!f)return -1;
 uint64_t p50=n->samples?n->latency[n->samples/2]:0,p95=n->samples?n->latency[(n->samples*95)/100]:0,p99=n->samples?n->latency[(n->samples*99)/100]:0;
 fprintf(f,"{\"source\":%s,\"count\":%llu,\"successful\":%llu,\"gaps\":%llu,\"duplicates\":%llu,\"first_ns\":%llu,\"last_ns\":%llu,\"latency_samples\":%zu,\"p50_ns\":%llu,\"p95_ns\":%llu,\"p99_ns\":%llu}",n->source?"true":"false",(unsigned long long)n->count,(unsigned long long)n->success,(unsigned long long)n->gaps,(unsigned long long)n->duplicates,(unsigned long long)n->first_ns,(unsigned long long)n->last_ns,n->samples,(unsigned long long)p50,(unsigned long long)p95,(unsigned long long)p99);fclose(f);return 0;}
static void destroy(isos_node_handle*n){free(n->frame);free(n);}
static const isos_node_api_v1 api={1,sizeof(isos_node_api_v1),create,start,input,health,stop,destroy};
const isos_node_api_v1*isos_node_v1(void){return &api;}
"#.replace("FRAME_PATH",frame_file.to_str().unwrap()).replace("ROOT_PATH",root.to_str().unwrap()).replace("ENABLE_PATH",root.join("enable").to_str().unwrap()).replace("FAIL_PATH",root.join("fail").to_str().unwrap()).replace("SLOW_MS",&work.slow_ms.to_string());
  fs::write(&source, source_code).unwrap();
  let output = Command::new("cc")
    .args(["-shared", "-fPIC", "-O2", "-I"])
    .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/node"))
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
  let package = json!({"id":"vendor/stream","version":"0.2.0"});
  let mut process_type = serde_json::to_value(
    NodeTypeRegistry::builtin()
      .get("eos.skill.demo.joint_position@v0.2")
      .unwrap(),
  )
  .unwrap();
  for (key, value) in [
    ("id", json!("eos.process.mock.service@v0.2")),
    ("layer", json!("process")),
    ("group", json!("mock")),
    ("lifecycle", json!("process")),
    ("capabilities", json!(["process"])),
    ("bridge", serde_json::Value::Null),
    ("inputs", json!([])),
    ("outputs", json!([])),
    ("settings", json!([])),
    (
      "implementation",
      json!({"kind":"managed_process","interface":"mock-v1","version":"1","lifecycle_adapter":"mock-v1"}),
    ),
  ] {
    process_type[key] = value;
  }
  let frame_port = json!({"name":"frame","data_type":"image_frame@v0.2","required":false,"description":"Image","transport":"in_process","delivery_mode":"event","data_class":"image","contract":{"owner":"eos","id":"image_frame@v0.2","version":"0.2"}});
  let camera_type = json!({"id":"eos.hardware.camera.stream@v0.2","core":"eos","layer":"hardware","group":"camera","kind":"camera","lifecycle":"adapter","description":"Bounded timestamped camera fixture","capabilities":["rgb8"],"settings":[],"inputs":[],"outputs":[frame_port],"implementation":{"kind":"native_plugin","abi":"isos_node_v1","library":"lib/stream.so"}});
  let target_type = json!({"id":"eos.skill.measure.target@v0.2","core":"eos","layer":"skill","group":"measure","kind":"software","lifecycle":"internal","description":"Bounded receive measurement fixture","capabilities":[],"settings":[],"inputs":[frame_port],"outputs":[],"implementation":{"kind":"native_plugin","abi":"isos_node_v1","library":"lib/stream.so"}});
  let sidecar = store.join("node-types.json");
  fs::write(&sidecar,json!({"package":package,"libraries":[{"path":"lib/stream.so","sha256":digest(&library)}],"adapters":[{"family":"mock-v1","library":"lib/stream.so","sha256":digest(&library)}],"adapter_families":[{"id":"mock-v1","device_kinds":["camera"],"transport":"unix_socket","description":"Fixture service"}],"node_types":[process_type,camera_type,target_type]}).to_string()).unwrap();
  fs::write(
    store.join("receipt.json"),
    json!({"local_link":root,"payload_sha256":"b".repeat(64),"sidecar_sha256":digest(&sidecar)})
      .to_string(),
  )
  .unwrap();
  let release = store.join("release.json");
  fs::write(&release,json!({"contract":"isos.package@v1","schema_version":"0.2.0","id":"vendor/stream","kind":"backend","version":"0.2.0","source_commit":"a".repeat(40),"assets":[{"name":"stream.tar.gz","url":"https://github.com/vendor/stream/releases/download/v0.2.0/stream.tar.gz","sha256":"d".repeat(64),"size_bytes":1,"os":"linux","arch":"x86_64"}]}).to_string()).unwrap();
  let handoff = root.join("handoff.json");
  fs::write(&handoff,json!({"schema_version":1,"node_path":"eos/process/mock/sim","node_type":"eos.process.mock.service@v0.2","package":package,"entrypoint":script,"entrypoint_sha256":digest(&script),"args":["--socket","${socket}","--scene","${resource.scene.path}"],"resources":{"scene":{"kind":"scene","id":"one","path":scene,"sha256":digest(&scene),"metadata":null}},"lifecycle_adapter":"mock-v1","release_sha256":digest(&release),"payload_sha256":"b".repeat(64)}).to_string()).unwrap();
  let socket = root.join("owner.sock");
  let child = Command::new(binary("aether-profile"))
    .env("ISOS_LOG_DIR", root)
    .args(["owner", "--socket"])
    .arg(&socket)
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
  let owner = StreamOwner {
    child,
    socket: socket.clone(),
  };
  wait_socket(&socket);
  let mut cameras = serde_json::Map::new();
  let mut writers = serde_json::Map::new();
  let mut targets = serde_json::Map::new();
  let mut pools = serde_json::Map::new();
  let sample_bound = (base64_bytes + 2048) as u64;
  for source_index in 0..work.sources {
    let source_id = format!("source{source_index}");
    let writer_id = format!("writer{source_index}");
    let pool_id = format!("camera{source_index}");
    cameras.insert(source_id.clone(),json!({"id":source_id,"node_type":"eos.hardware.camera.stream@v0.2","package":package,"label":"Camera","description":"Timestamped source","frame_id":"camera","capabilities":["rgb8"],"adapter":{"type":"mock-v1","package":package,"settings":{"socket_path":"${socket}","device_id":source_id,"frequency_hz":30.0}},"health_timing":{"poll_interval_ms":100,"stale_after_ms":5000},"observation":{"max_rate_hz":30,"max_payload_bytes":sample_bound},"movement":null}));
    writers.insert(writer_id.clone(),json!({"id":writer_id,"node_type":"eos.pool.ingest.writer@v0.2","label":"Writer","description":"General writer","inputs":{"data":{"node":format!("eos/hardware/camera/{source_id}"),"output":"frame"}}}));
    pools.insert(pool_id.clone(),json!({"kind":"vision","source_node":format!("eos/pool/ingest/{writer_id}"),"source_port":"data","type_id":"image_frame@v0.2","max_sample_bytes":sample_bound,"capacity_bytes":sample_bound*2,"max_age_ms":5000}));
    for target_index in 0..work.readers {
      let target_id = format!("target{}", source_index * work.readers + target_index);
      let mut target = json!({"id":target_id,"node_type":"eos.skill.measure.target@v0.2","package":package,"label":"Target","description":"Measured target","resources":{"frame":{"pool":pool_id,"access":"copy","selection":"newer","max_age_ms":5000,"lease_ms":60000,"max_borrowed_bytes":sample_bound,"max_copy_bytes":sample_bound*4+65536}}});
      if work.target_hz > 0 {
        target["resources"]["frame"]["max_rate_hz"] = json!(work.target_hz);
      }
      targets.insert(target_id, target);
    }
  }
  let mut graph = json!({"version":"0.2.1","robot":{"id":"stream","name":"Streaming test"},"cores":{"eos":{"pools":pools,"layers":{"process":{"groups":{"mock":{"nodes":{"sim":{"id":"sim","node_type":"eos.process.mock.service@v0.2","package":package,"label":"Service","description":"Fixture service","capabilities":["process"],"observation":null,"movement":null}}}}},"hardware":{"groups":{"camera":{"nodes":cameras}}},"pool":{"groups":{"ingest":{"nodes":writers}}},"skill":{"groups":{"measure":{"nodes":targets}}}}}}});
  if work.budget_bytes > 0 {
    graph["cores"]["eos"]["pool_budget_bytes"] = json!(work.budget_bytes);
  }
  let registry = NodeTypeRegistry::with_contribution_files(std::slice::from_ref(&sidecar)).unwrap();
  let profile = eos_profile::Profile::from_json_with_registry(&graph.to_string(), &registry);
  let budget = profile
    .as_ref()
    .ok()
    .and_then(|p| eos_profile::pool::runtime_budget(p, &registry).ok());
  let revision = "a".repeat(64);
  let running = exchange(
    &socket,
    "run",
    json!({"schema_version":1,"core":"eos","op":"run","run_id":"run_1","revision":revision,"graph":graph,"packages":[{"id":"vendor/stream","version":"0.2.0","path":store,"payload_root":root}],"launch":{"sha256":digest(&binary("aether-runtime")),"args":[],"env":{}}}),
  );
  if running["ok"] != true {
    let report = json!({"label":work.label,"width":work.width,"height":work.height,"sources":work.sources,"readers_per_source":work.readers,"raw_bytes":raw_bytes,"base64_bytes":base64_bytes,"admission":running,"profile_error":profile.err().map(|e|e.to_string())});
    fs::write(
      evidence.join(format!("{}.json", work.label)),
      serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    return report;
  }
  let metrics_request = json!({"schema_version":1,"core":"eos","op":"pool_metrics","run_id":"run_1","revision":revision});
  let metrics_before = exchange(&socket, "pool_metrics", metrics_request.clone());
  let baseline = memory_tree(owner.child.id());
  let mut memory = Vec::new();
  fs::write(root.join("enable"), b"enabled").unwrap();
  let start = Instant::now();
  while start.elapsed() < Duration::from_secs(work.seconds) {
    thread::sleep(Duration::from_secs(1));
    if work.fail_after > 0 && start.elapsed().as_secs() >= work.fail_after {
      fs::write(root.join("fail"), b"failed").unwrap();
    }
    memory.push(json!({"elapsed_seconds":start.elapsed().as_secs_f64(),"processes":memory_tree(owner.child.id())}));
  }
  let duration = start.elapsed().as_secs_f64();
  let shutdown_start = Instant::now();
  let metrics_after = if work.active_stop {
    Value::Null
  } else {
    // Sealing still permits the current bounded callback to drain before Stop.
    fs::remove_file(root.join("enable")).unwrap();
    exchange(&socket, "pool_metrics", metrics_request)
  };
  let stop_started_monotonic_ns = monotonic_ns();
  let stop_start = Instant::now();
  let stopped = exchange(
    &socket,
    "stop",
    json!({"schema_version":1,"core":"eos","op":"stop","run_id":"run_1","revision":revision}),
  );
  let stop_ms = stop_start.elapsed().as_secs_f64() * 1000.0;
  let shutdown_total_ms = shutdown_start.elapsed().as_secs_f64() * 1000.0;
  let mut nodes = Vec::new();
  for entry in fs::read_dir(root).unwrap().flatten() {
    let name = entry.file_name().to_string_lossy().to_string();
    if (name.starts_with("source") || name.starts_with("target")) && name.ends_with(".json") {
      let mut node: Value = serde_json::from_slice(&fs::read(entry.path()).unwrap()).unwrap();
      node["id"] = json!(name.trim_end_matches(".json"));
      node["delivered_fps"] = json!(node["successful"].as_u64().unwrap_or(0) as f64 / duration);
      let interval = node["last_ns"]
        .as_u64()
        .unwrap_or(0)
        .saturating_sub(node["first_ns"].as_u64().unwrap_or(0));
      node["active_interval_fps"] = json!(if interval > 0 {
        (node["successful"].as_u64().unwrap_or(0).saturating_sub(1)) as f64 * 1e9 / interval as f64
      } else {
        0.0
      });
      nodes.push(node);
    }
  }
  nodes.sort_by_key(|v| v["id"].as_str().unwrap().to_owned());
  let produced: Vec<u64> = (0..work.sources)
    .map(|index| {
      nodes
        .iter()
        .find(|n| n["id"] == format!("source{index}"))
        .and_then(|n| n["successful"].as_u64())
        .unwrap_or(0)
    })
    .collect();
  for node in &mut nodes {
    if let Some(index) = node["id"]
      .as_str()
      .and_then(|id| id.strip_prefix("target"))
      .and_then(|n| n.parse::<usize>().ok())
    {
      node["missed_source_samples"] = json!(
        produced[index / work.readers].saturating_sub(node["successful"].as_u64().unwrap_or(0))
      );
    }
  }

  let active_callback_overlap = work.active_stop
    && work.slow_ms > 0
    && nodes.iter().any(|node| {
      node["id"] == "target0"
        && node["last_ns"].as_u64().is_some_and(|last| {
          last <= stop_started_monotonic_ns
            && stop_started_monotonic_ns <= last + work.slow_ms * 1_000_000
        })
    });
  let active_work_during_stop = work.active_stop
    && work.slow_ms > 0
    && nodes.iter().any(|node| {
      node["id"] == "target0"
        && node["last_ns"]
          .as_u64()
          .is_some_and(|last| last + work.slow_ms * 1_000_000 > stop_started_monotonic_ns)
    });
  let report = json!({"label":work.label,"width":work.width,"height":work.height,"sources":work.sources,"readers_per_source":work.readers,"slow_target_ms":work.slow_ms,"target_rate_hz":work.target_hz,"source_failure_after_seconds":work.fail_after,"configured_source_fps":30,"raw_bytes":raw_bytes,"base64_bytes":base64_bytes,"seconds":duration,"history":false,"fixture_latency_sample_capacity_per_node":8192,"fixture_latency_buffer_bytes_per_node":65536,"configured_pool_budget_bytes":work.budget_bytes,"budget_from_harness_registry_bytes":budget.map(|b|b.required_bytes),"owner_binary_sha256":digest(&binary("aether-profile")),"worker_binary_sha256":digest(&binary("aether-runtime")),"declared_payload_capacity_bytes":sample_bound*2*work.sources as u64,"baseline_processes":baseline,"metrics_before":metrics_before,"metrics_after":metrics_after,"memory_samples":memory,"nodes":nodes,"stop_ms":stop_ms,"shutdown_total_ms":shutdown_total_ms,"active_stop":work.active_stop,"stop_started_monotonic_ns":stop_started_monotonic_ns,"active_callback_overlap":active_callback_overlap,"active_work_during_stop":active_work_during_stop,"stop":stopped,"fixture":root,"transport":"automatic native hardware JSON/Base64 ABI -> generic writer -> pool copy resource -> native target; no per-frame control requests"});
  fs::write(
    evidence.join(format!("{}.json", work.label)),
    serde_json::to_vec_pretty(&report).unwrap(),
  )
  .unwrap();
  assert_eq!(stopped["state"], "stopped", "{stopped}");
  report
}

fn memory(pid: u32) -> Value {
  let status = fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
  let value = |key: &str| {
    status
      .lines()
      .find(|l| l.starts_with(key))
      .and_then(|l| l.split_whitespace().nth(1))
      .and_then(|n| n.parse::<u64>().ok())
  };
  json!({"pid":pid,"rss_kib":value("VmRSS:"),"peak_rss_kib":value("VmHWM:"),"executable":fs::read_link(format!("/proc/{pid}/exe")).ok().and_then(|p|p.file_name().map(|n|n.to_string_lossy().to_string()))})
}
fn memory_tree(pid: u32) -> Vec<Value> {
  let mut values = vec![memory(pid)];
  let children = fs::read_to_string(format!("/proc/{pid}/task/{pid}/children")).unwrap_or_default();
  for child in children
    .split_whitespace()
    .filter_map(|p| p.parse::<u32>().ok())
  {
    values.push(memory(child));
  }
  values
}
struct StreamOwner {
  child: std::process::Child,
  socket: std::path::PathBuf,
}
impl Drop for StreamOwner {
  fn drop(&mut self) {
    if let Ok(mut stream) = UnixStream::connect(&self.socket) {
      let body=json!({"schema_version":1,"core":"eos","op":"stop","run_id":"run_1","revision":"a".repeat(64)}).to_string();
      let _ = write!(
        stream,
        "POST /v1/stop HTTP/1.1\r\nHost: owner\r\nContent-Length: {}\r\n\r\n{}",
        body.len(),
        body
      );
      let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
      let _ = stream.read_to_end(&mut Vec::new());
    }
    for child in memory_tree(self.child.id()).into_iter().skip(1) {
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
fn automatic_pool_stream_reaches_target_without_control_polling() {
  let report = stream_case(Workload {
    width: 64,
    height: 48,
    sources: 1,
    readers: 2,
    seconds: 2,
    slow_ms: 0,
    target_hz: 0,
    fail_after: 0,
    budget_bytes: 0,
    active_stop: false,
    label: "ci-smoke".into(),
  });
  assert!(
    report["nodes"]
      .as_array()
      .unwrap()
      .iter()
      .all(|n| n["successful"].as_u64().unwrap() > 0),
    "no delivered samples"
  );
}
#[test]
#[ignore = "sustained real owner/native worker streaming measurement; configure POOL_STREAM_* and run release"]
fn sustained_pool_stream() {
  let number = |key: &str, default: usize| {
    std::env::var(key)
      .ok()
      .and_then(|s| s.parse().ok())
      .unwrap_or(default)
  };
  let report = stream_case(Workload {
    width: number("POOL_STREAM_WIDTH", 1920),
    height: number("POOL_STREAM_HEIGHT", 1080),
    sources: number("POOL_STREAM_SOURCES", 1),
    readers: number("POOL_STREAM_READERS", 1),
    seconds: number("POOL_STREAM_SECONDS", 60) as u64,
    slow_ms: number("POOL_STREAM_SLOW_MS", 0) as u64,
    target_hz: number("POOL_STREAM_TARGET_HZ", 0),
    fail_after: number("POOL_STREAM_FAIL_AFTER", 0) as u64,
    active_stop: std::env::var("POOL_STREAM_STOP_ACTIVE").as_deref() == Ok("1"),
    budget_bytes: std::env::var("POOL_STREAM_BUDGET_BYTES")
      .ok()
      .and_then(|s| s.parse().ok())
      .unwrap_or(0),
    label: std::env::var("POOL_STREAM_LABEL").unwrap_or_else(|_| "stream-1080p".into()),
  });
  let expect_rejection = std::env::var("POOL_STREAM_EXPECT_REJECT").as_deref() == Ok("1");
  if expect_rejection {
    assert_eq!(
      report["admission"]["ok"], false,
      "expected explicit budget rejection"
    );
  } else {
    assert!(
      report.get("admission").is_none(),
      "stream admission unexpectedly rejected: {}",
      report["admission"]
    );
    let nodes = report["nodes"]
      .as_array()
      .expect("admitted stream node summaries");
    let sources = report["sources"].as_u64().unwrap() as usize;
    let readers = report["readers_per_source"].as_u64().unwrap() as usize;
    assert_eq!(
      nodes.iter().filter(|node| node["source"] == true).count(),
      sources
    );
    assert_eq!(
      nodes.iter().filter(|node| node["source"] == false).count(),
      sources * readers
    );
    assert!(
      nodes
        .iter()
        .all(|node| node["successful"].as_u64().unwrap_or(0) > 0),
      "admitted source/target produced no frames"
    );
    assert!(
      nodes.iter().all(|node| node["duplicates"] == 0),
      "duplicate target deliveries"
    );
  }
  eprintln!("{}",serde_json::to_string(&json!({"label":report["label"],"nodes":report["nodes"],"admission":report["admission"],"stop_ms":report["stop_ms"]})).unwrap());
}

#[test]
fn rate_capped_target_skips_generations_without_duplicate_delivery() {
  let report = stream_case(Workload {
    width: 64,
    height: 48,
    sources: 1,
    readers: 1,
    seconds: 2,
    slow_ms: 0,
    target_hz: 5,
    fail_after: 0,
    budget_bytes: 0,
    active_stop: false,
    label: "ci-rate-cap".into(),
  });
  let target = report["nodes"]
    .as_array()
    .unwrap()
    .iter()
    .find(|node| node["id"] == "target0")
    .unwrap();
  assert!(target["successful"].as_u64().unwrap() > 0);
  assert!(target["missed_source_samples"].as_u64().unwrap() > 0);
  assert_eq!(target["duplicates"], 0);
}

fn monotonic_ns() -> u64 {
  let mut value = libc::timespec {
    tv_sec: 0,
    tv_nsec: 0,
  };
  assert_eq!(
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut value) },
    0
  );
  value.tv_sec as u64 * 1_000_000_000 + value.tv_nsec as u64
}
