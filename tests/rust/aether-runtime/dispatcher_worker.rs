use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixListener;
use std::process::{Child, Command, Stdio};
use serde_json::{Value, json};

fn exchange(
  child: &mut Child,
  reader: &mut BufReader<std::process::ChildStdout>,
  request: Value,
) -> Value {
  let input = child.stdin.as_mut().unwrap();
  writeln!(input, "{request}").unwrap();
  input.flush().unwrap();
  let mut line = String::new();
  reader.read_line(&mut line).unwrap();
  serde_json::from_str(&line).unwrap()
}

fn start(journal: &std::path::Path, node: &str) -> (Child, BufReader<std::process::ChildStdout>) {
  let mut child = Command::new(env!("CARGO_BIN_EXE_aether-runtime"))
    .arg("dispatcher-worker")
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .unwrap();
  let output = BufReader::new(child.stdout.take().unwrap());
  let mut pair = (child, output);
  let init = json!({"op":"init","journal":journal,"run_id":"run_1",
    "revision":"a".repeat(64),"robot_id":"robot",
    "dispatcher_id":journal.file_stem().unwrap().to_str().unwrap(),
    "worker_socket":"/does/not/exist",
    "admission_token":"token","bindings":[{"node":node,"port":"command","part_port":"part"}]});
  assert_eq!(exchange(&mut pair.0, &mut pair.1, init)["ok"], true);
  pair
}

#[test]
fn dispatcher_workers_have_independent_journals_and_failure_fences() {
  let dir = tempfile::tempdir().unwrap();
  let a = "eos/hardware/base/a";
  let b = "eos/hardware/base/b";
  let (mut child_a, mut output_a) = start(&dir.path().join("a.jsonl"), a);
  let (mut child_b, mut output_b) = start(&dir.path().join("b.jsonl"), b);
  let command = |node, id| {
    json!({"op":"submit","command_id":id,"node":node,"port":"command","part_port":"part",
    "raw_payload":{},"body":{"op":"command","node":node,"port":"command"}})
  };
  assert_eq!(
    exchange(&mut child_a, &mut output_a, command(a, "cmd_a"))["outcome"],
    "unknown"
  );
  assert_eq!(
    exchange(&mut child_a, &mut output_a, command(a, "next"))["outcome"],
    "rejected"
  );
  assert_eq!(
    exchange(&mut child_b, &mut output_b, command(a, "wrong"))["outcome"],
    "rejected"
  );
  let mut wrong_port = command(b, "wrong_part");
  wrong_port["part_port"] = json!("other");
  assert_eq!(
    exchange(&mut child_b, &mut output_b, wrong_port)["outcome"],
    "rejected"
  );
  assert_eq!(
    exchange(&mut child_b, &mut output_b, json!({"op":"close"}))["ok"],
    true
  );
  assert!(dir.path().join("a.jsonl").exists());
  assert!(dir.path().join("b.jsonl").exists());
  let first: Value = serde_json::from_str(
    std::fs::read_to_string(dir.path().join("a.jsonl"))
      .unwrap()
      .lines()
      .next()
      .unwrap(),
  )
  .unwrap();
  assert_eq!(first["robot_id"], "robot");
  assert_eq!(first["dispatcher_id"], "a");
  assert_eq!(first["part_port"], "part");
  child_a.kill().unwrap();
  child_a.wait().unwrap();
  child_b.kill().unwrap();
  child_b.wait().unwrap();
}

#[test]
fn one_step_releases_mock_and_native_parts_through_one_journal() {
  let dir = tempfile::tempdir().unwrap();
  let mock_socket = dir.path().join("mock.sock");
  let native_socket = dir.path().join("native.sock");
  let journal = dir.path().join("combined.jsonl");
  let mock = "eos/hardware/mock/arm";
  let native = "eos/hardware/base/drive";
  let mock_listener = UnixListener::bind(&mock_socket).unwrap();
  let native_listener = UnixListener::bind(&native_socket).unwrap();
  let arrivals = std::sync::Arc::new(std::sync::Barrier::new(2));
  let serve_once = |listener: UnixListener| {
    let arrivals = arrivals.clone();
    std::thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      let mut bytes = Vec::new();
      stream.read_to_end(&mut bytes).unwrap();
      let body: Value = serde_json::from_slice(&bytes).unwrap();
      arrivals.wait();
      let reply = json!({"ok":true,"outputs":[{"node":body["node"],
        "output":{"port":"command_result","payload":{"accepted":true}}}]});
      stream.write_all(reply.to_string().as_bytes()).unwrap();
      body["node"].as_str().unwrap().to_owned()
    })
  };
  let mock_request = serve_once(mock_listener);
  let native_request = serve_once(native_listener);
  let mut child = Command::new(env!("CARGO_BIN_EXE_aether-runtime"))
    .arg("dispatcher-worker")
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .spawn()
    .unwrap();
  let mut output = BufReader::new(child.stdout.take().unwrap());
  let init = json!({"op":"init","journal":journal,"run_id":"run_1",
    "revision":"a".repeat(64),"robot_id":"robot","dispatcher_id":"combined",
    "worker_socket":native_socket,"mock_worker_socket":mock_socket,
    "admission_token":"token","bindings":[
      {"node":mock,"port":"command","part_port":"arm"},
      {"node":native,"port":"command","part_port":"base"}]});
  assert_eq!(exchange(&mut child, &mut output, init)["ok"], true);
  let actions = [(mock, "arm", "mock_1"), (native, "base", "native_1")].map(|(node, part, id)| {
    json!({"command_id":id,"node":node,"port":"command","part_port":part,
      "raw_payload":{"value":1},"body":{"op":"command","node":node,"port":"command"}})
  });
  let result = exchange(
    &mut child,
    &mut output,
    json!({"op":"submit_step","step_id":"first","actions":actions}),
  );
  assert_eq!(result["outcome"], "completed", "{result}");
  assert_eq!(result["actions"].as_array().unwrap().len(), 2);
  assert_eq!(mock_request.join().unwrap(), mock);
  assert_eq!(native_request.join().unwrap(), native);
  let records = std::fs::read_to_string(&journal).unwrap();
  let lines: Vec<Value> = records
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  assert_eq!(lines.len(), 4);
  assert!(lines
    .iter()
    .any(|line| line["part_port"] == "arm" && line["node"] == mock));
  assert!(lines
    .iter()
    .any(|line| line["part_port"] == "base" && line["node"] == native));
  child.kill().unwrap();
  child.wait().unwrap();
}

#[test]
fn package_mock_group_cannot_claim_trusted_mock_rejection() {
  for error in ["joint_limit", "rejected:joint_limit"] {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("worker.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = std::thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      let mut bytes = Vec::new();
      stream.read_to_end(&mut bytes).unwrap();
      stream
        .write_all(json!({"ok":false,"error":error}).to_string().as_bytes())
        .unwrap();
    });
    let node = "eos/hardware/mock/vendor";
    let mut child = Command::new(env!("CARGO_BIN_EXE_aether-runtime"))
      .arg("dispatcher-worker")
      .stdin(Stdio::piped())
      .stdout(Stdio::piped())
      .spawn()
      .unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let init = json!({"op":"init","journal":dir.path().join("journal"),"run_id":"run_1","revision":"a".repeat(64),"robot_id":"robot","dispatcher_id":"part","worker_socket":socket,"trusted_mock_nodes":[],"admission_token":"token","bindings":[{"node":node,"port":"command","part_port":"command"}]});
    assert_eq!(exchange(&mut child, &mut output, init)["ok"], true);
    let reply = exchange(
      &mut child,
      &mut output,
      json!({"op":"submit","command_id":"cmd","node":node,"port":"command","part_port":"command","raw_payload":{},"body":{"op":"command","node":node,"port":"command"}}),
    );
    assert_eq!(reply["outcome"], "unknown", "{reply}");
    assert_eq!(reply["reason"], error);
    child.kill().unwrap();
    child.wait().unwrap();
    server.join().unwrap();
  }
}
