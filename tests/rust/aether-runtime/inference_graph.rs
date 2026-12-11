//! Inference crosses the real EOS owner/worker boundary with private transport configuration.
use std::{
  fs,
  io::{Read, Write},
  net::TcpListener,
  os::unix::net::UnixStream,
  path::Path,
  process::{Command, Stdio},
  thread,
  time::{Duration, Instant},
};
use serde_json::{json, Value};
use island_foundation::bridge::Channel;
use sha2::{Digest, Sha256};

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
#[test]
fn owner_admits_selected_inference_executes_validates_and_stops() {
  let dir = tempfile::tempdir().unwrap();
  let listener = TcpListener::bind("127.0.0.1:0").unwrap();
  let endpoint = format!("http://{}/call", listener.local_addr().unwrap());
  let provider = thread::spawn(move || {
    for index in 0..3 {
      let (mut stream, _) = listener.accept().unwrap();
      stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
      let mut buffer = [0; 8192];
      let count = stream.read(&mut buffer).unwrap();
      assert!(String::from_utf8_lossy(&buffer[..count]).starts_with("POST /call"));
      let body = if index == 1 {
        r#"{"unexpected":true}"#
      } else {
        r#"{"text":"hello"}"#
      };
      if index == 2 {
        thread::sleep(Duration::from_millis(150));
      }
      let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
      );
    }
  });
  let configuration = dir.path().join("providers.json");
  fs::write(&configuration,json!({"providers":{"local":{"transport":"http","endpoint":endpoint,"capabilities":["audio.asr"]}}}).to_string()).unwrap();
  let socket = dir.path().join("owner.sock");
  let owner = Command::new(env!("CARGO_BIN_EXE_aether-profile"))
    .args(["owner", "--socket"])
    .arg(&socket)
    .env("EOS_PROVIDERS_CONFIG", &configuration)
    .env("ISOS_LOG_DIR", dir.path())
    .spawn()
    .unwrap();
  let _owner = Owner(owner);
  for _ in 0..100 {
    if socket.exists() {
      break;
    }
    thread::sleep(Duration::from_millis(20));
  }
  assert!(socket.exists());
  let graph = json!({"version":"0.2.1","robot":{"id":"robot","name":"Robot"},"cores":{"eos":{"layers":{"inference":{"groups":{"audio":{"nodes":{"speech":{"id":"speech","node_type":"eos.inference.audio.asr@v0.2","label":"Speech","description":"Transcription","settings":{"provider_id":"local","timeout_ms":50},"inputs":{"request":{"node":"ei/interface/operator/request","output":"request"}}}}}}}}}}});
  let mut setup = Command::new(env!("CARGO_BIN_EXE_aether-profile"))
    .args(["setup", "--json"])
    .env("EOS_PROVIDERS_CONFIG", &configuration)
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .spawn()
    .unwrap();
  setup.stdin.take().unwrap().write_all(json!({"schema_version":3,"core":"eos","op":"validate","revision":"a","endpoints":{},"packages":[],"graph":graph}).to_string().as_bytes()).unwrap();
  let validated: Value = serde_json::from_slice(&setup.wait_with_output().unwrap().stdout).unwrap();
  assert_eq!(validated["ok"], true, "{validated}");
  let revision = "a".repeat(64);
  let digest = format!(
    "{:x}",
    Sha256::digest(fs::read(env!("CARGO_BIN_EXE_aether-runtime")).unwrap())
  );
  let run = exchange(
    &socket,
    "run",
    json!({"schema_version":1,"core":"eos","op":"run","run_id":"inference_1","revision":revision,"graph":graph,"packages":[],"endpoints":{},"launch":{"sha256":digest,"args":[],"env":{}}}),
  );
  assert_eq!(run["ok"], true, "{run}");
  let mut input = json!({"schema_version":1,"core":"eos","op":"input","run_id":"inference_1","revision":revision,"source_node":"ei/interface/operator/request","source_port":"request","node":"eos/inference/audio/speech","port":"request","payload":{"sample":{"source_time_ns":1,"clock":"simulation","sequence":1,"frame_id":"microphone"},"request_id":"request-1","request":{"input":{"data_b64":"AAAA"}}}});
  let bridge_path = socket.with_file_name("owner.sock.bridge");
  let hello = island_foundation::session::hello("ei", "eos", "inference_1", &revision);
  for (field, value) in [
    ("schema_version", json!(1)),
    ("schema_version", json!(true)),
    ("schema_version", json!(2.0)),
    ("contract_digest", json!("0".repeat(64))),
    ("extra", json!(true)),
  ] {
    let mut incompatible = hello.clone();
    incompatible[field] = value;
    assert!(Channel::connect(
      &bridge_path,
      &serde_json::to_vec(&incompatible).unwrap(),
      island_foundation::contract::EI_REPLY_LIMIT,
      Duration::from_secs(2)
    )
    .is_err());
  }
  let mut stale = hello.clone();
  stale["revision"] = json!("b".repeat(64));
  assert!(Channel::connect(
    &bridge_path,
    &serde_json::to_vec(&stale).unwrap(),
    4 * 1024 * 1024,
    Duration::from_secs(2)
  )
  .is_err());
  let mut channel = Channel::connect(
    &bridge_path,
    &serde_json::to_vec(&hello).unwrap(),
    4 * 1024 * 1024,
    Duration::from_secs(2),
  )
  .unwrap();
  assert_eq!(
    serde_json::from_slice::<Value>(channel.hello_metadata()).unwrap()["memory"],
    json!(["inline", "cpu_shm"])
  );
  let metadata = serde_json::to_vec(&json!({"run_id":"inference_1","revision":revision})).unwrap();
  let frame = channel
    .request(&metadata, &serde_json::to_vec(&input).unwrap(), None)
    .unwrap();
  assert_eq!(
    serde_json::from_slice::<Value>(&frame.metadata).unwrap()["status"],
    200
  );
  let output: Value = serde_json::from_slice(frame.payload.as_bytes()).unwrap();
  // A partial data frame must not occupy the lifecycle listener.
  let mut incomplete = UnixStream::connect(&bridge_path).unwrap();
  incomplete.write_all(b"A").unwrap();
  let status_started = Instant::now();
  let status = exchange(
    &socket,
    "status",
    json!({"schema_version":1,"core":"eos","op":"status","run_id":"inference_1","revision":revision}),
  );
  assert_eq!(status["ok"], true);
  assert!(status_started.elapsed() < Duration::from_secs(1));
  // An idle persistent session remains reusable beyond a frame deadline.
  thread::sleep(Duration::from_millis(2100));
  assert_eq!(output["ok"], true, "{output}");
  assert_eq!(
    output["outputs"][0]["output"]["payload"]["result"]["text"], "hello",
    "{output}"
  );
  let duplicate = exchange(&socket, "input", input.clone());
  assert_eq!(duplicate["ok"], false, "{duplicate}");
  input["run_id"] = json!("wrong_run");
  assert_eq!(exchange(&socket, "input", input.clone())["ok"], false);
  input["run_id"] = json!("inference_1");
  input["payload"]["sample"]["sequence"] = json!(2);
  input["payload"]["request_id"] = json!("request-2");
  let frame = channel
    .request(&metadata, &serde_json::to_vec(&input).unwrap(), Some(1))
    .unwrap();
  let malformed: Value = serde_json::from_slice(frame.payload.as_bytes()).unwrap();
  assert_eq!(malformed["ok"], false, "{malformed}");
  input["payload"]["sample"]["sequence"] = json!(3);
  input["payload"]["request_id"] = json!("request-3");
  let start = Instant::now();
  let timeout = exchange(&socket, "input", input);
  assert_eq!(timeout["ok"], false, "{timeout}");
  assert!(start.elapsed() < Duration::from_secs(1));
  let stopped = exchange(
    &socket,
    "stop",
    json!({"schema_version":1,"core":"eos","op":"stop","run_id":"inference_1","revision":revision}),
  );
  assert_eq!(stopped["ok"], true, "{stopped}");
  assert!(
    channel.request(&metadata, b"{}", None).is_err(),
    "Stop must fence the established bridge session"
  );
  provider.join().unwrap();
  drop(incomplete);
  unsafe {
    libc::kill(_owner.0.id() as i32, libc::SIGTERM);
  }
  for _ in 0..100 {
    if !bridge_path.exists() {
      break;
    }
    thread::sleep(Duration::from_millis(20));
  }
  assert!(
    !bridge_path.exists(),
    "owner shutdown must remove its data endpoint"
  );
}
