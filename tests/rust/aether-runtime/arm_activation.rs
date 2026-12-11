use std::{
  fs,
  io::{Read, Write},
  os::unix::net::UnixStream,
  path::Path,
  process::Command,
  thread,
  time::Duration,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
fn wait_socket(path: &Path) {
  for _ in 0..100 {
    if path.exists() {
      return;
    }
    thread::sleep(Duration::from_millis(20));
  }
  panic!("socket absent: {}", path.display());
}
fn owner_request(path: &Path, op: &str, request: Value) -> Value {
  let bytes = serde_json::to_vec(&request).unwrap();
  let mut stream = UnixStream::connect(path).unwrap();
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
fn status_snapshot(path: &Path, run_id: &str, revision: &str) -> Value {
  for _ in 0..100 {
    let reply = owner_request(
      path,
      "status_snapshot",
      json!({"schema_version":1,"core":"eos","op":"status_snapshot","run_id":run_id,
        "revision":revision,"node":"eos/hardware/status/arm","port":"observation"}),
    );
    if reply["ok"] == true || reply["error"] == "stale_or_missing_run" {
      return reply;
    }
    thread::sleep(Duration::from_millis(10));
  }
  panic!("status pool did not become ready");
}
fn node(id: &str, ty: &str, input: Option<(&str, &str, &str)>) -> Value {
  let mut value = json!({"id":id,"node_type":ty,"label":id,"description":"Demo node","observation":null,"movement":null});
  if let Some((port, source, output)) = input {
    value["inputs"][port] = json!({"node":source,"output":output});
  }
  if id == "arm" && ty == "eos.hardware.mock.arm@v0.2" {
    value["frame_id"] = json!("mock_arm");
    value["joint_names"] =
      json!(["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]);
    value["adapter"] = json!({"type":"mock-arm","settings":{}});
    value["capabilities"] = json!(["joint_positions"]);
    value["health_timing"] = json!({"poll_interval_ms":100,"stale_after_ms":500});
    value["observation"] = json!({"max_rate_hz":10,"max_payload_bytes":1024});
    value["movement"] =
      json!({"modes":["joint_positions"],"limits":{"max_joint_position_rad":314.0 / 100.0}});
  }
  value
}
fn graph() -> Value {
  let mut graph = json!({"version":"0.2.1","robot":{"id":"robot","name":"Robot"},"cores":{"eos":{"layers":{
    "interface":{"groups":{"ingress":{"nodes":{"trigger":node("trigger","eos.interface.ingress.trigger@v0.2",Some(("activation","ei/bridge/output/main","activation")))}}}},
    "skill":{"groups":{"demo":{"nodes":{"joint_position":node("joint_position","eos.skill.demo.joint_position@v0.2",Some(("activation","eos/interface/ingress/trigger","activation")))}}}},
    "dispatcher":{"groups":{"parts":{"nodes":{"control":node("control","eos.dispatcher.parts.control_event@v0.2",Some(("arm","eos/skill/demo/joint_position","command")))}}}},
    "hardware":{"groups":{"mock":{"nodes":{"arm":node("arm","eos.hardware.mock.arm@v0.2",Some(("command","eos/dispatcher/parts/control","arm"))),"arm_observer":node("arm_observer","eos.hardware.mock.arm_observer@v0.2",None)}},
      "status":{"nodes":{"arm":node("arm","eos.hardware.status.pool@v0.2",None)}}}}
  }}}});
  graph["cores"]["eos"]["layers"]["dispatcher"]["groups"]["parts"]["nodes"]["control"]
    ["settings"] = json!({"parts":[{"port":"arm","hardware_node":"eos/hardware/mock/arm","hardware_input":"command"}]});
  graph["cores"]["eos"]["layers"]["hardware"]["groups"]["status"]["nodes"]["arm"]["settings"] = json!({"source_node":"eos/hardware/mock/arm_observer","source_port":"observation","max_age_ms":100});
  graph
}

#[test]
fn standard_command_reaches_mock_arm_without_activation() {
  let dir = tempfile::tempdir().unwrap();
  let socket = dir.path().join("owner.sock");
  let mut owner = Command::new(env!("CARGO_BIN_EXE_aether-profile"))
    .env("ISOS_LOG_DIR", dir.path())
    .arg("owner")
    .arg("--socket")
    .arg(&socket)
    .spawn()
    .unwrap();
  wait_socket(&socket);
  let revision = "a".repeat(64);
  let digest = format!(
    "{:x}",
    Sha256::digest(fs::read(env!("CARGO_BIN_EXE_aether-runtime")).unwrap())
  );
  let run = owner_request(
    &socket,
    "run",
    json!({"schema_version":1,"core":"eos","op":"run","run_id":"run_command",
      "revision":revision,"graph":graph(),"launch":{"sha256":digest,"args":[],"env":{}}}),
  );
  assert_eq!(run["ok"], true, "{run}");
  let names = json!(["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]);
  let target = json!([0.2, -0.1, 0.3, -0.2, 0.1, 0.0]);
  let command = |id: &str, payload: Value| {
    owner_request(
      &socket,
      "command",
      json!({"schema_version":1,"core":"eos","op":"command","run_id":"run_command",
        "revision":revision,"node":"eos/hardware/mock/arm","port":"command",
        "dispatcher":"eos/dispatcher/parts/control","part_port":"arm",
        "command_id":id,"payload":payload}),
    )
  };
  for (dispatcher, part_port) in [
    (Value::Null, json!("arm")),
    (json!("eos/dispatcher/parts/other"), json!("arm")),
    (json!("eos/dispatcher/parts/control"), json!("other")),
  ] {
    let rejected = owner_request(
      &socket,
      "command",
      json!({"schema_version":1,"core":"eos","op":"command","run_id":"run_command",
        "revision":revision,"node":"eos/hardware/mock/arm","port":"command",
        "dispatcher":dispatcher,"part_port":part_port,"command_id":"wrong-owner",
        "payload":{"joint_names":names,"position_rad":target}}),
    );
    assert_eq!(
      rejected["error"], "dispatcher_part_identity_mismatch",
      "{rejected}"
    );
  }
  assert_eq!(
    status_snapshot(&socket, "run_command", &revision)["observation"]["joint_positions_rad"],
    json!([0.0, 0.0, 0.0, 0.0, 0.0, 0.0])
  );
  let accepted = command("move-1", json!({"joint_names":names,"position_rad":target}));
  assert_eq!(accepted["outcome"], "completed", "{accepted}");
  assert_eq!(accepted["dispatcher"], "eos/dispatcher/parts/control");
  assert_eq!(accepted["part_port"], "arm");
  let monitor = || status_snapshot(&socket, "run_command", &revision);
  let observed = monitor();
  assert_eq!(
    observed["observation"]["joint_positions_rad"], target,
    "{observed}"
  );
  assert_eq!(
    command("move-1", json!({"joint_names":names,"position_rad":target}))["outcome"],
    "completed"
  );
  assert_eq!(monitor()["observation"]["joint_positions_rad"], target);
  let changed = command(
    "move-1",
    json!({"joint_names":names,"position_rad":[0.3,-0.1,0.3,-0.2,0.1,0.0]}),
  );
  assert_eq!(changed["outcome"], "rejected", "{changed}");
  assert_eq!(changed["error"], "command ID reused for another binding");
  for payload in [
    json!({"joint_names":["wrong","joint_2","joint_3","joint_4","joint_5","joint_6"],"position_rad":target}),
    json!({"joint_names":names,"position_rad":[0.1]}),
    json!({"joint_names":names,"position_rad":[3.2,0.0,0.0,0.0,0.0,0.0]}),
  ] {
    assert_eq!(
      command("invalid-1", payload)["error"],
      "command_joint_mismatch"
    );
  }
  assert_eq!(monitor()["observation"]["joint_positions_rad"], target);
  let stop = owner_request(
    &socket,
    "stop_dispatcher",
    json!({"schema_version":1,"core":"eos","op":"stop_dispatcher","run_id":"run_command",
      "revision":revision,"dispatcher":"eos/dispatcher/parts/control"}),
  );
  assert_eq!(stop["state"], "stopped", "{stop}");
  assert_eq!(
    command("move-2", json!({"joint_names":names,"position_rad":target}))["outcome"],
    "rejected"
  );
  let whole_stop = owner_request(
    &socket,
    "stop",
    json!({"schema_version":1,"core":"eos","op":"stop","run_id":"run_command","revision":revision}),
  );
  assert_eq!(whole_stop["state"], "stopped", "{whole_stop}");
  owner.kill().unwrap();
  owner.wait().unwrap();
}

#[test]
fn independent_part_direct_graph_reverses_joint_and_stops() {
  let dir = tempfile::tempdir().unwrap();
  let socket = dir.path().join("owner.sock");
  let mut owner = Command::new(env!("CARGO_BIN_EXE_aether-profile"))
    .env("ISOS_LOG_DIR", dir.path())
    .arg("owner")
    .arg("--socket")
    .arg(&socket)
    .spawn()
    .unwrap();
  wait_socket(&socket);
  let revision = "a".repeat(64);
  let digest = format!(
    "{:x}",
    Sha256::digest(fs::read(env!("CARGO_BIN_EXE_aether-runtime")).unwrap())
  );
  let mut part_graph = graph();
  let layers = &mut part_graph["cores"]["eos"]["layers"];
  let part = &mut layers["dispatcher"]["groups"]["parts"]["nodes"]["control"];
  part["node_type"] = json!("eos.dispatcher.parts.part@v0.2");
  part["inputs"] = json!({"command":{"node":"eos/skill/demo/joint_position","output":"command"}});
  part["settings"] = json!({"hardware_node":"eos/hardware/mock/arm","hardware_input":"command","directions":{"joint_1":-1}});
  layers["hardware"]["groups"]["mock"]["nodes"]["arm"]["inputs"]["command"]["output"] =
    json!("command");
  let run = owner_request(
    &socket,
    "run",
    json!({"schema_version":1,"core":"eos","op":"run",
    "run_id":"run_named","revision":revision,"graph":part_graph,
    "launch":{"sha256":digest,"args":[],"env":{}}}),
  );
  assert_eq!(run["ok"], true, "{run}");
  let activate = |event_id: &str| {
    owner_request(
      &socket,
      "activate",
      json!({"schema_version":1,"core":"eos",
    "op":"activate","run_id":"run_named","revision":revision,
    "source_node":"isos/ui/button/trigger","event_id":event_id,"kind":"activate"}),
    )
  };
  let first = activate("click-1");
  assert_eq!(first["status"], "accepted", "{first}");
  assert_eq!(first["dispatcher"], "eos/dispatcher/parts/control");
  assert_eq!(first["part_port"], "command");
  assert_eq!(activate("click-1")["status"], "accepted");
  let result = owner_request(
    &socket,
    "result",
    json!({"schema_version":1,"core":"eos",
    "op":"result","run_id":"run_named","revision":revision,"event_id":"click-1"}),
  );
  assert_eq!(result["status"], "succeeded", "{result}");
  assert_eq!(
    result["joint_positions_rad"],
    json!([-0.05, -0.04, 0.03, -0.02, 0.01, -0.01])
  );
  let direct = owner_request(
    &socket,
    "command",
    json!({"schema_version":1,"core":"eos","op":"command","run_id":"run_named","revision":revision,"node":"eos/hardware/mock/arm","port":"command","dispatcher":"eos/dispatcher/parts/control","part_port":"command","command_id":"direct_reversed","payload":{"joint_names":["joint_1","joint_2","joint_3","joint_4","joint_5","joint_6"],"position_rad":[0.1,0,0,0,0,0]}}),
  );
  assert_eq!(direct["outcome"], "completed", "{direct}");
  assert_eq!(
    status_snapshot(&socket, "run_named", &revision)["observation"]["joint_positions_rad"][0],
    json!(-0.1)
  );
  let stop = owner_request(
    &socket,
    "stop_dispatcher",
    json!({"schema_version":1,"core":"eos",
    "op":"stop_dispatcher","run_id":"run_named","revision":revision,
    "dispatcher":"eos/dispatcher/parts/control"}),
  );
  assert_eq!(stop["state"], "stopped", "{stop}");
  let journal = fs::read_to_string(
    dir
      .path()
      .join("eos-external-commands-run_named-control.jsonl"),
  )
  .unwrap();
  let records: Vec<Value> = journal
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  assert!(records.iter().any(|record| record["phase"] == "prepared"
    && record["robot_id"] == "robot"
    && record["dispatcher_id"] == "control"
    && record["part_port"] == "command"));
  assert!(records.iter().any(|record| record["phase"] == "result"));
  assert!(records.iter().any(|record| record["phase"] == "closed"));
  assert_eq!(activate("click-2")["ok"], false);
  let status = owner_request(
    &socket,
    "status",
    json!({"schema_version":1,"core":"eos",
    "op":"status","run_id":"run_named","revision":revision}),
  );
  assert_eq!(status["state"], "stopped");
  let whole_stop = owner_request(
    &socket,
    "stop",
    json!({"schema_version":1,"core":"eos",
    "op":"stop","run_id":"run_named","revision":revision}),
  );
  assert_eq!(whole_stop["ok"], true, "{whole_stop}");
  owner.kill().unwrap();
  owner.wait().unwrap();
}
#[test]
fn owner_runs_real_worker_and_activation_moves_mock_once() {
  let dir = tempfile::tempdir().unwrap();
  let socket = dir.path().join("owner.sock");
  let mut owner = Command::new(env!("CARGO_BIN_EXE_aether-profile"))
    .env("ISOS_LOG_DIR", dir.path())
    .arg("owner")
    .arg("--socket")
    .arg(&socket)
    .spawn()
    .unwrap();
  wait_socket(&socket);
  let revision = "a".repeat(64);
  let digest = format!(
    "{:x}",
    Sha256::digest(fs::read(env!("CARGO_BIN_EXE_aether-runtime")).unwrap())
  );
  let options = owner_request(
    &socket,
    "options",
    json!({"schema_version":1,"core":"eos","op":"options","revision":revision,"graph":graph(),"endpoints":{},"packages":[]}),
  );
  assert_eq!(options["ok"], true, "{options}");
  let adapter = &options["catalog"]["setting_options"][0];
  assert_eq!(adapter["node_path"], "eos/hardware/mock/arm");
  assert_eq!(adapter["setting"], "adapter.type");
  assert_eq!(adapter["selected"], "mock-arm");
  assert_eq!(adapter["options"][0]["available"], true);
  let mut configured_graph = graph();
  configured_graph["cores"]["eos"]["layers"]["hardware"]["groups"]["mock"]["nodes"]["arm"]
    ["settings"] = json!({"sample_interval_ms":20,"freshness_timeout_ms":80});
  let run = owner_request(
    &socket,
    "run",
    json!({"schema_version":1,"core":"eos","op":"run","run_id":"run_1","revision":revision,"graph":configured_graph,"launch":{"sha256":digest,"args":[],"env":{}}}),
  );
  assert_eq!(run["ok"], true, "{run}");
  let status = owner_request(
    &socket,
    "status",
    json!({"schema_version":1,"core":"eos","op":"status","run_id":"run_1","revision":revision}),
  );
  assert_eq!(status["state"], "ready");
  assert_eq!(status["mock_hardware"], "ready");
  let monitor = || status_snapshot(&socket, "run_1", &revision);
  let initial = monitor();
  assert_eq!(initial["ok"], true, "{initial}");
  assert_eq!(initial["observation"]["state"], "ready");
  assert_eq!(
    initial["observation"]["joint_positions_rad"],
    json!([0.0, 0.0, 0.0, 0.0, 0.0, 0.0])
  );
  assert_eq!(
    initial["observation"]["source_node"],
    "eos/hardware/mock/arm_observer"
  );
  assert_eq!(
    initial["observation"]["joint_names"],
    json!(["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"])
  );
  assert!(
    initial["observation"]["sampled_at_monotonic_ns"]
      .as_u64()
      .unwrap()
      > 0
  );
  thread::sleep(Duration::from_millis(35));
  let sampled = monitor();
  assert!(
    sampled["observation"]["sequence"].as_u64().unwrap()
      > initial["observation"]["sequence"].as_u64().unwrap()
  );
  let activation = |event: &str| json!({"schema_version":1,"core":"eos","op":"activate","run_id":"run_1","revision":revision,"source_node":"isos/ui/button/trigger","event_id":event,"kind":"activate"});
  let result = |event: &str| {
    owner_request(
      &socket,
      "result",
      json!({"schema_version":1,"core":"eos","op":"result","run_id":"run_1","revision":revision,"event_id":event}),
    )
  };
  let await_result = |event: &str| {
    for _ in 0..100 {
      let reply = result(event);
      if !matches!(reply["status"].as_str(), Some("accepted" | "running")) {
        return reply;
      }
      thread::sleep(Duration::from_millis(10));
    }
    panic!("result timed out for {event}");
  };
  let first = owner_request(&socket, "activate", activation("click-1"));
  assert_eq!(first["status"], "accepted", "{first}");
  assert!(first.get("joint_positions_rad").is_none());
  assert_eq!(
    owner_request(&socket, "activate", activation("click-1")),
    first
  );
  let completed = await_result("click-1");
  assert_eq!(completed["status"], "succeeded", "{completed}");
  let moved = monitor();
  assert_eq!(
    moved["observation"]["joint_positions_rad"],
    json!([0.05, -0.04, 0.03, -0.02, 0.01, -0.01])
  );
  assert!(
    moved["observation"]["sequence"].as_u64().unwrap()
      > sampled["observation"]["sequence"].as_u64().unwrap()
  );
  assert_eq!(
    completed["joint_positions_rad"],
    json!([0.05, -0.04, 0.03, -0.02, 0.01, -0.01])
  );
  assert_eq!(
    owner_request(&socket, "activate", activation("click-1")),
    first
  );
  let second = owner_request(&socket, "activate", activation("click-2"));
  assert_eq!(second["status"], "accepted");
  assert_eq!(
    await_result("click-2")["joint_positions_rad"],
    json!([0.1, -0.08, 0.06, -0.04, 0.02, -0.02])
  );
  let mut other_button = activation("click-3");
  other_button["source_node"] = json!("isos/ui/button/other");
  let third = owner_request(&socket, "activate", other_button);
  assert_eq!(third["status"], "accepted");
  assert!(
    (await_result("click-3")["joint_positions_rad"][0]
      .as_f64()
      .unwrap()
      - 0.15)
      .abs()
      < 1e-12
  );
  assert_eq!(result("missing")["error"], "event_not_found");
  let mut invalid_button = activation("click-4");
  invalid_button["source_node"] = json!("isos/ui/button/invalid.dot");
  assert_eq!(
    owner_request(&socket, "activate", invalid_button)["error"],
    "invalid_activation"
  );
  let mut stale = activation("click-4");
  stale["revision"] = json!("b".repeat(64));
  assert_eq!(
    owner_request(&socket, "activate", stale)["error"],
    "stale_or_missing_run"
  );
  let stop = owner_request(
    &socket,
    "stop",
    json!({"schema_version":1,"core":"eos","op":"stop","run_id":"run_1","revision":revision}),
  );
  assert_eq!(stop["state"], "stopped");
  assert_eq!(monitor()["error"], "stale_or_missing_run");
  assert_eq!(
    owner_request(&socket, "activate", activation("click-3"))["error"],
    "stale_or_missing_run"
  );
  let mut incomplete = graph();
  incomplete["cores"]["eos"]["layers"]["skill"]["groups"]["demo"]["nodes"]["joint_position"] =
    Value::Null;
  let invalid_run = owner_request(
    &socket,
    "run",
    json!({"schema_version":1,"core":"eos","op":"run","run_id":"run_2","revision":revision,"graph":incomplete,"launch":{"sha256":digest,"args":[],"env":{}}}),
  );
  assert_eq!(invalid_run["error"], "invalid_eos_graph");
  let mut missing_monitor = graph();
  missing_monitor["cores"]["eos"]["layers"]["hardware"]["groups"]["status"]["nodes"]["arm"] =
    Value::Null;
  let invalid_monitor_run = owner_request(
    &socket,
    "run",
    json!({"schema_version":1,"core":"eos","op":"run","run_id":"run_2","revision":revision,"graph":missing_monitor,"launch":{"sha256":digest,"args":[],"env":{}}}),
  );
  assert_eq!(invalid_monitor_run["error"], "invalid_eos_graph");
  owner.kill().unwrap();
  owner.wait().unwrap();
}

#[test]
fn independent_part_delta_resolves_once_and_preserves_stop() {
  let dir = tempfile::tempdir().unwrap();
  let socket = dir.path().join("owner.sock");
  let mut owner = Command::new(env!("CARGO_BIN_EXE_aether-profile"))
    .env("ISOS_LOG_DIR", dir.path())
    .arg("owner")
    .arg("--socket")
    .arg(&socket)
    .spawn()
    .unwrap();
  wait_socket(&socket);
  let revision = "d".repeat(64);
  let digest = format!(
    "{:x}",
    Sha256::digest(fs::read(env!("CARGO_BIN_EXE_aether-runtime")).unwrap())
  );
  let mut graph = graph();
  let layers = &mut graph["cores"]["eos"]["layers"];
  let part = &mut layers["dispatcher"]["groups"]["parts"]["nodes"]["control"];
  part["node_type"] = json!("eos.dispatcher.parts.part@v0.2");
  part.as_object_mut().unwrap().remove("inputs");
  part["settings"] = json!({"hardware_node":"eos/hardware/mock/arm","hardware_input":"command","input_mode":"delta","directions":{"joint_1":-1.0}});
  layers["hardware"]["groups"]["mock"]["nodes"]["arm"]["inputs"]["command"]["output"] =
    json!("command");
  let run = owner_request(
    &socket,
    "run",
    json!({"schema_version":1,"core":"eos","op":"run","run_id":"part_delta","revision":revision,"graph":graph,"launch":{"sha256":digest,"args":[],"env":{}}}),
  );
  assert_eq!(run["ok"], true, "{run}");
  let names = json!(["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]);
  let command = |id: &str, delta: f64| {
    owner_request(
      &socket,
      "command",
      json!({"schema_version":1,"core":"eos","op":"command","run_id":"part_delta","revision":revision,"node":"eos/hardware/mock/arm","port":"command","dispatcher":"eos/dispatcher/parts/control","part_port":"command","command_id":id,"payload":{"joint_names":names,"delta_rad":[delta,0,0,0,0,0]}}),
    )
  };
  let first = command("increment", 0.2);
  assert_eq!(first["outcome"], "completed", "{first}");
  assert_eq!(command("increment", 0.2)["outcome"], "completed");
  assert_eq!(
    status_snapshot(&socket, "part_delta", &revision)["observation"]["joint_positions_rad"][0],
    json!(-0.2)
  );
  assert_eq!(command("increment", 0.3)["outcome"], "rejected");
  let limit = command("over_limit", 4.0);
  assert_eq!(limit["outcome"], "rejected", "{limit}");
  assert_eq!(limit["error"], "joint_limit");
  assert_eq!(command("increment_2", 0.1)["outcome"], "completed");
  let stop = owner_request(
    &socket,
    "stop_dispatcher",
    json!({"schema_version":1,"core":"eos","op":"stop_dispatcher","run_id":"part_delta","revision":revision,"dispatcher":"eos/dispatcher/parts/control"}),
  );
  assert_eq!(stop["state"], "stopped", "{stop}");
  assert_eq!(command("after_stop", 0.1)["outcome"], "rejected");
  let stopped = owner_request(
    &socket,
    "stop",
    json!({"schema_version":1,"core":"eos","op":"stop","run_id":"part_delta","revision":revision}),
  );
  assert_eq!(stopped["state"], "stopped", "{stopped}");
  owner.kill().unwrap();
  owner.wait().unwrap();
}
