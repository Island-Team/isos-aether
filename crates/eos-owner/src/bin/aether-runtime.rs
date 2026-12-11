//! EOS event worker: ingress, built-in skill, dispatcher admission, and mock arm.
use std::{
  env,
  error::Error,
  fs::{self, OpenOptions},
  io::{Read, Write},
  os::unix::{
    fs::PermissionsExt,
    net::{UnixListener, UnixStream},
  },
  path::{Path, PathBuf},
  sync::{atomic::Ordering, mpsc, Arc, Mutex},
  time::Duration,
};
use serde_json::{json, Value};
#[path = "aether_runtime/native_node.rs"]
mod native_node;
use crate::node_diagnostics;
#[path = "aether_runtime/dispatcher.rs"]
mod dispatcher;
use crate::eos_log;
use eos_builtin_nodes::hardware::mock::{Arm, ArmObserver, MAX_EVENTS_PER_RUN, STOP, valid_id};
struct SamplingConfig {
  interval_ms: u64,
  freshness_timeout_ms: u64,
  admission_token: String,
}
struct SocketGuard(PathBuf);
impl Drop for SocketGuard {
  fn drop(&mut self) {
    let _ = fs::remove_file(&self.0);
  }
}
extern "C" fn on_signal(_: libc::c_int) {
  STOP.store(true, Ordering::SeqCst);
}
fn valid_revision(value: &str) -> bool {
  value.len() == 64
    && value
      .bytes()
      .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
struct DemoSkills {
  joint_position: native_node::NativeNode,
}
impl DemoSkills {
  fn load() -> Result<Self, Box<dyn Error>> {
    let executable = env::current_exe()?;
    let library = executable.with_file_name("libaether_runtime.so");
    let mut joint_position = native_node::NativeNode::open(
      &library,
      br#"{"node_type":"eos.skill.demo.joint_position@v0.2"}"#,
    )?;
    if joint_position.health() != 1 {
      let _ = joint_position.stop();
      return Err("demo skill library is not ready".into());
    }
    Ok(Self { joint_position })
  }
  fn target(
    &mut self,
    request: &Value,
    names: &[String; 6],
    current: &[f64; 6],
  ) -> Result<[f64; 6], Box<dyn Error>> {
    let outputs = self
      .joint_position
      .input(&json!({"payload":{"event_id":request["event_id"],"kind":"activate"},"context":{"joint_state":{"joint_names":names,"position_rad":current}},"port":"activation"}))?;
    let value = outputs
      .iter()
      .find(|output| output["port"] == "command")
      .ok_or("demo skill command output missing")?;
    if value["payload"]["joint_names"] != json!(names) {
      return Err("demo skill joint names mismatch".into());
    }
    let values = value["payload"]["position_rad"]
      .as_array()
      .ok_or("demo skill command malformed")?;
    if values.len() != 6 {
      return Err("demo skill command length invalid".into());
    }
    let mut target = [0.0; 6];
    for (slot, value) in target.iter_mut().zip(values) {
      *slot = value.as_f64().ok_or("demo skill command not numeric")?;
    }
    if target
      .iter()
      .zip(current)
      .any(|(value, old)| !value.is_finite() || (*value - old).abs() > 0.25)
    {
      return Err("demo skill command exceeds dispatcher limit".into());
    }
    Ok(target)
  }
  fn stop(&mut self) -> bool {
    self.joint_position.stop()
  }
}
fn demo_joint_position(
  input: &Value,
  names: &[String; 6],
  current: &[f64; 6],
) -> Result<[f64; 6], Box<dyn Error>> {
  let mut skills = DemoSkills::load()?;
  let target = skills.target(input, names, current);
  if !skills.stop() {
    return Err("demo skill Stop failed".into());
  }
  target
}
fn respond(
  stream: &mut UnixStream,
  run_id: &str,
  revision: &str,
  arm: &Arc<Mutex<Arm>>,
  observer: &ArmObserver,
  commands: Option<&mpsc::SyncSender<String>>,
  admission_token: &str,
) -> Result<(), Box<dyn Error>> {
  stream.set_read_timeout(Some(Duration::from_secs(2)))?;
  stream.set_write_timeout(Some(Duration::from_secs(2)))?;
  let mut request = Vec::new();
  let mut chunk = [0u8; 1024];
  loop {
    let count = stream.read(&mut chunk)?;
    if count == 0 {
      break;
    }
    request.extend_from_slice(&chunk[..count]);
    if request.len() > 4096 || (request.first() != Some(&b'{') && request.contains(&b'\n')) {
      break;
    }
  }
  let reply = if request.len() > 4096 {
    json!({"ok":false,"error":"request_too_large"})
  } else if request == b"status\n" {
    let arm = arm.lock().map_err(|_| "arm state poisoned")?;
    let (state, _) = arm.monitor_state();
    json!({"ok":true,"core":"eos","run_id":run_id,"state":state,"mock_hardware":state,"joint_positions_rad":arm.joints})
  } else if request == b"stop\n" {
    STOP.store(true, Ordering::SeqCst);
    json!({"ok":true,"core":"eos","run_id":run_id,"state":"stopping"})
  } else {
    match serde_json::from_slice::<Value>(&request) {
      Ok(value) if value["op"] == "observe_output" => observer.output(&value, run_id, revision),
      Ok(value) if value["op"] == "result" => arm
        .lock()
        .map_err(|_| "arm state poisoned")?
        .result(&value, run_id, revision),
      Ok(value) if value["op"] == "prepare" && !admission_token.is_empty() => {
        if value["admission_token"] != admission_token {
          json!({"ok":false,"error":"dispatcher_admission_required"})
        } else {
          let mut arm = arm.lock().map_err(|_| "arm state poisoned")?;
          let event_id = value["event_id"].as_str().unwrap_or("");
          let mut activation = value.clone();
          activation["op"] = json!("activate");
          activation
            .as_object_mut()
            .unwrap()
            .remove("admission_token");
          activation.as_object_mut().unwrap().remove("conversion");
          let reserved = arm.reserve(&activation, run_id, revision);
          if reserved["ok"] != true {
            reserved
          } else if arm
            .previous
            .get(event_id)
            .is_some_and(|(_, result)| result["status"] != "accepted")
          {
            json!({"ok":true,"already_terminal":true,"event_id":event_id,
              "command_id":format!("arm-{event_id}")})
          } else {
            match demo_joint_position(
              &json!({"run_id":run_id,"revision":revision,
              "event_id":event_id,"source_node":value["source_node"]}),
              &arm.joint_names,
              &arm.joints,
            )
            .and_then(|target| {
              arm
                .part_target(
                  &json!({"joint_names":arm.joint_names,"position_rad":target}),
                  &value["conversion"],
                )
                .map_err(Into::into)
            }) {
              Ok(target)
                if target
                  .iter()
                  .all(|joint| joint.abs() <= arm.joint_limit_rad) =>
              {
                arm.prepared.insert(event_id.into(), target);
                json!({"ok":true,"run_id":run_id,"revision":revision,
                  "event_id":event_id,"command_id":format!("arm-{event_id}"),
                  "payload":{"joint_names":arm.joint_names,"position_rad":target}})
              }
              Ok(_) => json!({"ok":false,"error":"joint_limit"}),
              Err(_) => {
                arm.execute_reserved(event_id, run_id, revision, |_, _, _| {
                  Err("skill unavailable".into())
                });
                json!({"ok":false,"error":"skill_unavailable"})
              }
            }
          }
        }
      }
      Ok(value) if value["op"] == "command" && !admission_token.is_empty() => {
        let event_id = value["event_id"].as_str().unwrap_or("");
        let mut arm = arm.lock().map_err(|_| "arm state poisoned")?;
        let dispatcher = value["dispatcher"].as_str().unwrap_or("");
        let target = arm.part_target(&value["payload"], &value["conversion"]);
        if value["admission_token"] != admission_token
          || value["run_id"] != run_id
          || value["revision"] != revision
          || value["node"] != arm.source_node
          || value["port"] != "command"
          || !eos_builtin_nodes::hardware::mock::valid_dispatcher_source(dispatcher)
        {
          json!({"ok":false,"error":"dispatcher_admission_required"})
        } else if let Err(error) = target {
          json!({"ok":false,"error":error})
        } else {
          let target = target.unwrap();
          let command_id = value["command_id"].as_str().unwrap_or("");
          let demo = !event_id.is_empty()
            && command_id == format!("arm-{event_id}")
            && arm.prepared.get(event_id) == Some(&target);
          let result = if !event_id.is_empty() && !demo {
            json!({"ok":false,"error":"prepared_command_mismatch"})
          } else if demo {
            arm.prepared.remove(event_id);
            arm.execute_reserved(event_id, run_id, revision, move |_, _, _| Ok(target));
            arm
              .previous
              .get(event_id)
              .map(|(_, result)| result.clone())
              .unwrap_or(Value::Null)
          } else {
            arm.execute_direct_command(command_id, dispatcher, target, run_id, revision)
          };
          let succeeded = result["status"] == "succeeded";
          json!({"ok":succeeded,"run_id":run_id,"revision":revision,
            "outputs":if succeeded {vec![json!({"node":arm.source_node,
              "output":{"port":"command_result","payload":{"accepted":true}}})]} else {vec![]},
            "error":if succeeded {Value::Null} else {result["error"].clone()}})
        }
      }
      Ok(value) if value["op"] == "stop_parts" && !admission_token.is_empty() => {
        let mut arm = arm.lock().map_err(|_| "arm state poisoned")?;
        let nodes = value["nodes"].as_array();
        if value["admission_token"] != admission_token
          || value["run_id"] != run_id
          || value["revision"] != revision
          || nodes.is_none_or(|nodes| nodes.len() != 1 || nodes[0] != arm.source_node)
        {
          json!({"ok":false,"error":"invalid_stop_parts"})
        } else {
          let proven = arm.stop_part(run_id, revision);
          json!({"ok":proven,"run_id":run_id,"revision":revision,"stopped_nodes":[arm.source_node]})
        }
      }
      Ok(value) if value["op"] == "activate" && !admission_token.is_empty() => {
        json!({"ok":false,"error":"dispatcher_admission_required"})
      }
      Ok(value) if value["op"] == "activate" && commands.is_some() => {
        let mut arm = arm.lock().map_err(|_| "arm state poisoned")?;
        let was_known = arm
          .previous
          .contains_key(value["event_id"].as_str().unwrap_or(""));
        let reply = arm.reserve(&value, run_id, revision);
        if !was_known
          && reply["ok"] == true
          && arm
            .previous
            .get(value["event_id"].as_str().unwrap_or(""))
            .is_some_and(|(_, result)| result["status"] == "accepted")
        {
          // Each reserved ID enters the bounded executor queue once.
          if commands
            .unwrap()
            .send(value["event_id"].as_str().unwrap().into())
            .is_err()
          {
            return Err("command executor unavailable".into());
          }
        }
        reply
      }
      Ok(_) => json!({"ok":false,"error":"unknown_command"}),
      Err(_) => json!({"ok":false,"error":"unknown_command"}),
    }
  };
  stream.write_all(serde_json::to_string(&reply)?.as_bytes())?;
  Ok(())
}

fn serve(
  socket: &Path,
  run_id: &str,
  revision: &str,
  joint_limit_rad: f64,
  source_nodes: (&str, &str, &str),
  joint_names: [String; 6],
  sampling: SamplingConfig,
) -> Result<(), Box<dyn Error>> {
  if !socket.is_absolute()
    || !valid_id(run_id, 128)
    || !valid_revision(revision)
    || socket.exists()
    || !(1..=1000).contains(&sampling.interval_ms)
    || !(2..=5000).contains(&sampling.freshness_timeout_ms)
    || sampling.freshness_timeout_ms < sampling.interval_ms * 2
    || (!sampling.admission_token.is_empty()
      && (sampling.admission_token.len() != 64
        || !sampling
          .admission_token
          .bytes()
          .all(|byte| byte.is_ascii_hexdigit())))
  {
    return Err("invalid worker socket or run identity".into());
  }
  let mut skills = DemoSkills::load()?;
  if !skills.stop() {
    return Err("demo skill Stop failed during readiness check".into());
  }
  STOP.store(false, Ordering::SeqCst);
  unsafe {
    libc::signal(libc::SIGTERM, on_signal as *const () as libc::sighandler_t);
  }
  let listener = UnixListener::bind(socket)?;
  let _guard = SocketGuard(socket.to_path_buf());
  fs::set_permissions(socket, fs::Permissions::from_mode(0o600))?;
  let _flush = node_diagnostics::FlushOnExit;
  let _ = eos_log::append_with_run(
    "info",
    "eos.aether_runtime.worker",
    "EOS arm worker started",
    Some(run_id),
  );
  let instance = env::var("EOS_LOG_STEM")
    .ok()
    .and_then(|stem| stem.strip_prefix("eos-").map(str::to_owned))
    .unwrap_or_else(|| "eos".into());
  let arm_log = node_diagnostics::NodeDiagnostics::new(source_nodes.0, run_id, revision, &instance);
  let observer_log =
    node_diagnostics::NodeDiagnostics::new(source_nodes.1, run_id, revision, &instance);
  for log in [&arm_log, &observer_log].into_iter().flatten() {
    log.record(
      "info",
      "node_started",
      "EOS mock hardware node started",
      None,
    );
  }
  listener.set_nonblocking(true)?;
  let arm = Arc::new(Mutex::new(Arm {
    joint_limit_rad,
    source_node: source_nodes.0.into(),
    joint_names,
    freshness_timeout: Duration::from_millis(sampling.freshness_timeout_ms),
    ..Arm::default()
  }));
  let observer = ArmObserver {
    node_path: source_nodes.1.into(),
    payload_source_node: source_nodes.2.into(),
    arm: Arc::clone(&arm),
  };
  let journal_path = socket.with_file_name(format!("eos-commands-{run_id}.jsonl"));
  {
    let mut arm = arm.lock().map_err(|_| "arm state poisoned")?;
    arm.load_journal(&journal_path, run_id, revision)?;
    arm.journal = Some(
      OpenOptions::new()
        .append(true)
        .create(true)
        .open(&journal_path)?,
    );
  }
  let (command_tx, command_rx) = mpsc::sync_channel::<String>(MAX_EVENTS_PER_RUN);
  let executor_arm = Arc::clone(&arm);
  let executor_run = run_id.to_owned();
  let executor_revision = revision.to_owned();
  let executor = std::thread::spawn(move || {
    while let Ok(event_id) = command_rx.recv() {
      let Ok(mut arm) = executor_arm.lock() else {
        break;
      };
      if arm
        .previous
        .get(&event_id)
        .is_some_and(|(_, result)| result["status"] == "accepted")
      {
        arm.execute_reserved(
          &event_id,
          &executor_run,
          &executor_revision,
          demo_joint_position,
        );
      }
    }
  });
  let sampler = Arc::clone(&arm);
  let admission_token = sampling.admission_token.clone();
  let sample_log = arm_log.clone();
  let sampling = std::thread::spawn(move || {
    let mut previous = "ready";
    while !STOP.load(Ordering::SeqCst) {
      if let Ok(mut arm) = sampler.lock() {
        arm.sample();
        let (state, reason) = arm.monitor_state();
        drop(arm);
        if let Some(log) = sample_log
          .as_ref()
          .filter(|_| state != previous && state != "stopped")
        {
          if state == "ready" {
            log.record(
              "info",
              "node_health_recovered",
              "Mock arm sampling recovered",
              None,
            );
          } else {
            log.record(
              "warn",
              "node_health_degraded",
              reason.unwrap_or("Mock arm sampling degraded"),
              None,
            );
          }
        }
        previous = state;
      } else {
        break;
      }
      std::thread::sleep(Duration::from_millis(sampling.interval_ms));
    }
  });
  while !STOP.load(Ordering::SeqCst) {
    match listener.accept() {
      Ok((mut stream, _)) => {
        if let Err(error) = respond(
          &mut stream,
          run_id,
          revision,
          &arm,
          &observer,
          Some(&command_tx),
          &admission_token,
        ) {
          let _ = eos_log::append_with_run(
            "error",
            "eos.aether_runtime.worker",
            &format!("Worker request failed: {error}"),
            Some(run_id),
          );
        }
      }
      Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
        std::thread::sleep(Duration::from_millis(20))
      }
      Err(error) => return Err(error.into()),
    }
  }
  drop(command_tx);
  let _ = executor.join();
  let _ = sampling.join();
  for log in [&arm_log, &observer_log].into_iter().flatten() {
    log.record(
      "info",
      "node_stopped",
      "EOS mock hardware node stopped",
      None,
    );
  }
  let _ = eos_log::append_with_run(
    "info",
    "eos.aether_runtime.worker",
    "EOS arm worker stopped",
    Some(run_id),
  );
  Ok(())
}
pub fn main() -> Result<(), Box<dyn Error>> {
  eos_foundation::diagnostics::initialize()?;
  let args: Vec<_> = env::args().collect();
  if args.get(1).is_some_and(|arg| arg == "dispatcher-worker") {
    return dispatcher::serve_worker().map_err(Into::into);
  }
  if args.get(1).is_some_and(|arg| arg == "--probe-adapter") {
    if args.len() != 3 {
      return Err("usage: aether-runtime --probe-adapter <absolute .so>".into());
    }
    let abi = native_node::probe(Path::new(&args[2]))?;
    println!("{}", json!({"ok":true,"abi":abi}));
    return Ok(());
  }
  if args.get(1).is_some_and(|arg| arg == "--native-graph") {
    if args.len() != 5 {
      return Err("usage: aether-runtime --native-graph <socket> <run-id> <revision>".into());
    }
    let mut bytes = Vec::new();
    std::io::stdin()
      .take(1024 * 1024 + 1)
      .read_to_end(&mut bytes)?;
    if bytes.len() > 1024 * 1024 {
      return Err("native graph config exceeds 1 MiB".into());
    }
    let config: Value = serde_json::from_slice(&bytes)?;
    return native_node::serve_graph(Path::new(&args[2]), &args[3], &args[4], &config);
  }
  if (args.len() != 21 && args.len() != 23)
    || args[1] != "--serve"
    || args[3] != "--run-id"
    || args[5] != "--revision"
    || args[7] != "--joint-limit"
    || args[9] != "--source-node"
    || args[11] != "--observer-node"
    || args[13] != "--observation-source-node"
    || args[15] != "--joint-names"
    || args[17] != "--sample-interval-ms"
    || args[19] != "--freshness-timeout-ms"
    || (args.len() == 23 && args[21] != "--admission-token")
  {
    return Err("usage: aether-runtime --serve <socket> --run-id <id> --revision <sha256> --joint-limit <rad> --source-node <path> --observer-node <path> --observation-source-node <path> --joint-names <csv> --sample-interval-ms <ms> --freshness-timeout-ms <ms>".into());
  }
  let names: Vec<String> = args[16].split(',').map(str::to_owned).collect();
  let joint_names: [String; 6] = names.try_into().map_err(|_| "six joint names required")?;
  if !args[10].starts_with("eos/hardware/mock/")
    || !args[12].starts_with("eos/hardware/mock/")
    || args[12] == args[10]
    || (args[14] != args[10] && args[14] != args[12])
    || !args[12]
      .split('/')
      .next_back()
      .is_some_and(|id| valid_id(id, 48))
    || joint_names.iter().any(|name| !valid_id(name, 48))
  {
    return Err("invalid mock arm identity".into());
  }
  serve(
    &PathBuf::from(&args[2]),
    &args[4],
    &args[6],
    args[8].parse()?,
    (&args[10], &args[12], &args[14]),
    joint_names,
    SamplingConfig {
      interval_ms: args[18].parse()?,
      freshness_timeout_ms: args[20].parse()?,
      admission_token: if args.len() == 23 {
        args[22].clone()
      } else {
        String::new()
      },
    },
  )
}
#[cfg(test)]
mod tests {
  use std::{fs::File, time::Instant};
  const DEMO_DELTA: [f64; 6] = [0.05, -0.04, 0.03, -0.02, 0.01, -0.01];
  use super::*;
  static TEST_LOCK: Mutex<()> = Mutex::new(());
  #[test]
  fn part_conversion_rejects_stale_state_bad_axes_limits_and_stop() {
    let _lock = TEST_LOCK.lock().unwrap();
    STOP.store(false, Ordering::SeqCst);
    let mut arm = Arm::default();
    arm.joints[0] = 0.5;
    arm.sample();
    let payload = json!({"joint_names":arm.joint_names,"delta_rad":[0.2,0,0,0,0,0]});
    let conversion = json!({"input_mode":"delta","directions":{"joint_1":-1.0}});
    assert_eq!(arm.part_target(&payload, &conversion).unwrap()[0], 0.3);
    arm.sampled_at = Instant::now() - Duration::from_secs(1);
    assert_eq!(
      arm.part_target(&payload, &conversion),
      Err("monitor_unavailable")
    );
    arm.sample();
    let invalid = json!({"joint_names":arm.joint_names,"delta_rad":[4,0,0,0,0,0]});
    assert_eq!(arm.part_target(&invalid, &conversion), Err("joint_limit"));
    let invalid_names = json!({"joint_names":["bad","joint_2","joint_3","joint_4","joint_5","joint_6"],"delta_rad":[0,0,0,0,0,0]});
    assert_eq!(
      arm.part_target(&invalid_names, &conversion),
      Err("joint_names_invalid")
    );
    arm.part_stopped = true;
    assert_eq!(arm.part_target(&payload, &conversion), Err("stopping"));
  }
  #[test]
  fn direct_standard_command_is_durable_deduped_and_stopped() {
    let _lock = TEST_LOCK.lock().unwrap();
    STOP.store(false, Ordering::SeqCst);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("commands.jsonl");
    let revision = "a".repeat(64);
    let mut arm = Arm {
      journal: Some(
        OpenOptions::new()
          .create_new(true)
          .write(true)
          .open(&path)
          .unwrap(),
      ),
      ..Arm::default()
    };
    let names = json!(arm.joint_names);
    let payload = json!({"joint_names":names,"position_rad":[0.1,0.0,0.0,0.0,0.0,0.0]});
    let target = arm.command_target(&payload).unwrap();
    let mut wrong_names = names.clone();
    wrong_names[0] = json!("unexpected_joint");
    assert_eq!(
      arm
        .command_target(
          &json!({"joint_names":wrong_names,"position_rad":[0.0,0.0,0.0,0.0,0.0,0.0]})
        )
        .unwrap_err(),
      "joint_names_invalid"
    );
    assert_eq!(
      arm
        .command_target(&json!({"joint_names":names,"position_rad":[0.0,0.0,0.0,0.0,0.0]}))
        .unwrap_err(),
      "joint_names_invalid"
    );
    let command_id = "c".repeat(128);
    assert_eq!(
      arm.execute_direct_command(
        &command_id,
        "eos/dispatcher/parts/arm",
        target,
        "run_1",
        &revision
      )["status"],
      "succeeded"
    );
    assert_eq!(
      arm.execute_direct_command(
        &command_id,
        "eos/dispatcher/parts/arm",
        target,
        "run_1",
        &revision
      )["status"],
      "succeeded"
    );
    assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 3);
    assert_eq!(
      arm.execute_direct_command(
        &command_id,
        "eos/dispatcher/parts/arm",
        [0.2; 6],
        "run_1",
        &revision
      )["error"],
      "command_conflict"
    );
    assert_eq!(
      arm
        .command_target(&json!({"joint_names":names,"position_rad":[4.0,0,0,0,0,0]}))
        .unwrap_err(),
      "joint_limit"
    );
    drop(arm);
    let mut restarted = Arm::default();
    restarted.load_journal(&path, "run_1", &revision).unwrap();
    assert_eq!(restarted.joints, target);
    assert!(restarted.stop_part("run_1", &revision));
    assert_eq!(
      restarted.execute_direct_command(
        "cmd-2",
        "eos/dispatcher/parts/arm",
        target,
        "run_1",
        &revision
      )["error"],
      "stopping"
    );
  }
  #[test]
  fn interrupted_direct_command_replay_is_uncertain() {
    let _lock = TEST_LOCK.lock().unwrap();
    STOP.store(false, Ordering::SeqCst);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("commands.jsonl");
    let revision = "a".repeat(64);
    let command_id = "c".repeat(128);
    let result = json!({"schema_version":1,"core":"eos","ok":true,"run_id":"run_1","revision":revision,"event_id":command_id,"command_id":command_id,"status":"running","target_position_rad":[0.1,0.0,0.0,0.0,0.0,0.0]});
    fs::write(
      &path,
      format!(
        "{}\n",
        json!({"event_id":command_id,"source_node":"eos/dispatcher/parts/arm","result":result})
      ),
    )
    .unwrap();
    let mut restarted = Arm::default();
    restarted.load_journal(&path, "run_1", &revision).unwrap();
    assert_eq!(
      restarted.previous[&command_id].1["status"],
      "outcome_unknown"
    );
    assert_eq!(restarted.previous[&command_id].1["command_id"], command_id);
    assert_eq!(
      restarted.execute_direct_command(
        "fresh",
        "eos/dispatcher/parts/arm",
        [0.1; 6],
        "run_1",
        &revision
      )["error"],
      "outcome_unknown"
    );
    assert_eq!(restarted.joints, [0.0; 6]);
  }
  #[test]
  fn named_mock_part_requires_admission_and_stops_without_killing_worker() {
    let _lock = TEST_LOCK.lock().unwrap();
    STOP.store(false, Ordering::SeqCst);
    let revision = "a".repeat(64);
    let token = "b".repeat(64);
    let arm = Arc::new(Mutex::new(Arm::default()));
    let observer = ArmObserver {
      node_path: "eos/hardware/mock/arm_observer".into(),
      payload_source_node: "eos/hardware/mock/arm_observer".into(),
      arm: Arc::clone(&arm),
    };
    let event = json!({"schema_version":1,"core":"eos","op":"activate","run_id":"run_1",
      "revision":revision,"source_node":"isos/ui/button/trigger","event_id":"click-1","kind":"activate"});
    {
      let mut arm = arm.lock().unwrap();
      assert_eq!(
        arm.reserve(&event, "run_1", &revision)["status"],
        "accepted"
      );
      arm.prepared.insert("click-1".into(), DEMO_DELTA);
    }
    let exchange = |request: Value| -> Value {
      let (mut client, mut server) = UnixStream::pair().unwrap();
      client.write_all(request.to_string().as_bytes()).unwrap();
      client.shutdown(std::net::Shutdown::Write).unwrap();
      respond(
        &mut server,
        "run_1",
        &revision,
        &arm,
        &observer,
        None,
        &token,
      )
      .unwrap();
      drop(server);
      let mut bytes = Vec::new();
      client.read_to_end(&mut bytes).unwrap();
      serde_json::from_slice(&bytes).unwrap()
    };
    let mut command = json!({"op":"command","run_id":"run_1","revision":revision,
      "node":"eos/hardware/mock/arm","port":"command","event_id":"click-1",
      "dispatcher":"eos/dispatcher/parts/arm","command_id":"arm-click-1","payload":{"joint_names":["joint_1","joint_2","joint_3","joint_4","joint_5","joint_6"],"position_rad":DEMO_DELTA}});
    assert_eq!(
      exchange(command.clone())["error"],
      "dispatcher_admission_required"
    );
    assert_eq!(arm.lock().unwrap().joints, [0.0; 6]);
    command["admission_token"] = json!(token);
    assert_eq!(
      exchange(command.clone())["outputs"][0]["output"]["payload"]["accepted"],
      true
    );
    assert_eq!(arm.lock().unwrap().joints, DEMO_DELTA);
    assert_eq!(exchange(command)["error"], "prepared_command_mismatch");
    let mut pending = event.clone();
    pending["event_id"] = json!("click-2");
    assert_eq!(
      arm.lock().unwrap().reserve(&pending, "run_1", &revision)["status"],
      "accepted"
    );
    let stopped = exchange(
      json!({"op":"stop_parts","run_id":"run_1","revision":revision,
      "nodes":["eos/hardware/mock/arm"],"admission_token":token}),
    );
    assert_eq!(stopped["ok"], true);
    assert_eq!(arm.lock().unwrap().monitor_state().0, "stopped");
    assert_eq!(
      arm.lock().unwrap().result(
        &json!({"schema_version":1,"core":"eos","op":"result",
      "run_id":"run_1","revision":revision,"event_id":"click-2"}),
        "run_1",
        &revision
      )["status"],
      "cancelled"
    );
    assert_eq!(
      exchange(json!({"schema_version":1,"core":"eos","op":"result",
      "run_id":"run_1","revision":revision,"event_id":"click-1"}))["status"],
      "succeeded"
    );
    let mut next = event;
    next["event_id"] = json!("click-3");
    assert_eq!(
      arm.lock().unwrap().reserve(&next, "run_1", &revision)["error"],
      "stopping"
    );
    STOP.store(false, Ordering::SeqCst);
  }
  #[test]
  fn observer_output_is_typed_fenced_and_closed_on_stop() {
    let _lock = TEST_LOCK.lock().unwrap();
    STOP.store(false, Ordering::SeqCst);
    let revision = "a".repeat(64);
    let arm = Arc::new(Mutex::new(Arm::default()));
    let observer = ArmObserver {
      node_path: "eos/hardware/mock/arm_observer".into(),
      payload_source_node: "eos/hardware/mock/arm_observer".into(),
      arm: Arc::clone(&arm),
    };
    let request = json!({"schema_version":1,"core":"eos","op":"observe_output","run_id":"run_1","revision":revision,"node":"eos/hardware/mock/arm_observer","port":"observation"});
    let read = |request: &Value| {
      let (mut client, mut server) = UnixStream::pair().unwrap();
      client
        .write_all(&serde_json::to_vec(request).unwrap())
        .unwrap();
      client.shutdown(std::net::Shutdown::Write).unwrap();
      respond(&mut server, "run_1", &revision, &arm, &observer, None, "").unwrap();
      drop(server);
      let mut bytes = Vec::new();
      client.read_to_end(&mut bytes).unwrap();
      serde_json::from_slice::<Value>(&bytes).unwrap()
    };
    let first = read(&request);
    assert_eq!(first["ok"], true);
    assert_eq!(first["node"], request["node"]);
    assert_eq!(first["port"], "observation");
    assert_eq!(first["payload"]["source_node"], request["node"]);
    assert_eq!(first["payload"]["run_id"], "run_1");
    assert_eq!(first["payload"]["revision"], revision);
    assert_eq!(
      first["payload"]["joint_positions_rad"],
      json!([0.0, 0.0, 0.0, 0.0, 0.0, 0.0])
    );
    let mut stale = request.clone();
    stale["run_id"] = json!("run_2");
    assert_eq!(read(&stale)["error"], "observation_fence_stale");
    stale = request.clone();
    stale["revision"] = json!("b".repeat(64));
    assert_eq!(read(&stale)["error"], "observation_fence_stale");
    stale = request.clone();
    stale["extra"] = json!(true);
    assert_eq!(read(&stale)["error"], "observation_fence_stale");
    let mut wrong_route = request.clone();
    wrong_route["node"] = json!("eos/hardware/mock/arm");
    assert_eq!(read(&wrong_route)["error"], "observation_route_unsupported");
    wrong_route = request.clone();
    wrong_route["port"] = json!("command");
    assert_eq!(read(&wrong_route)["error"], "observation_route_unsupported");
    assert_eq!(arm.lock().unwrap().joints, [0.0; 6]);
    STOP.store(true, Ordering::SeqCst);
    assert_eq!(read(&request)["error"], "worker_stopping");
    STOP.store(false, Ordering::SeqCst);
  }
  #[test]
  fn observation_is_fenced_and_fails_closed_until_recovery() {
    let _lock = TEST_LOCK.lock().unwrap();
    STOP.store(false, Ordering::SeqCst);
    let revision = "a".repeat(64);
    let mut arm = Arm::default();
    let initial = arm.observation("run_1", &revision);
    assert_eq!(initial["state"], "ready");
    assert_eq!(initial["reason_code"], Value::Null);
    assert_eq!(
      initial["joint_positions_rad"],
      json!([0.0, 0.0, 0.0, 0.0, 0.0, 0.0])
    );
    assert_eq!(
      initial["joint_names"],
      json!(["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"])
    );
    assert_eq!(initial["source_node"], "eos/hardware/mock/arm");
    assert_eq!(initial["run_id"], "run_1");
    assert_eq!(initial["revision"], revision);
    assert!(initial["sampled_at_monotonic_ns"].as_u64().unwrap() > 0);
    let request = json!({"schema_version":1,"core":"eos","op":"activate","run_id":"run_1","revision":revision,"source_node":"isos/ui/button/trigger","event_id":"click-1","kind":"activate"});

    arm.sampled_at = Instant::now() - Duration::from_millis(51);
    let stale = arm.observation("run_1", &revision);
    assert_eq!(stale["state"], "stale");
    assert_eq!(stale["reason_code"], "sample_timeout");
    assert!(stale["joint_positions_rad"].is_null());
    assert_eq!(
      arm.reserve(&request, "run_1", &revision)["error"],
      "monitor_stale"
    );

    arm.sample();
    assert_eq!(arm.observation("run_1", &revision)["state"], "ready");
    arm.joints[0] = f64::NAN;
    arm.sample();
    let degraded = arm.observation("run_1", &revision);
    assert_eq!(degraded["state"], "degraded");
    assert_eq!(degraded["reason_code"], "invalid_joint_sample");
    assert!(degraded["joint_positions_rad"].is_null());
    assert_eq!(
      arm.reserve(&request, "run_1", &revision)["error"],
      "monitor_unavailable"
    );

    arm.joints = [0.0; 6];
    arm.sample();
    let recovered = arm.observation("run_1", &revision);
    assert_eq!(recovered["state"], "ready");
    assert!(recovered["sequence"].as_u64().unwrap() > initial["sequence"].as_u64().unwrap());
    assert!(
      recovered["sampled_at_monotonic_ns"].as_u64().unwrap()
        >= initial["sampled_at_monotonic_ns"].as_u64().unwrap()
    );
    assert_eq!(arm.reserve(&request, "run_1", &revision)["ok"], true);
    arm.execute_reserved("click-1", "run_1", &revision, demo_joint_position);
    let moved = arm.observation("run_1", &revision);
    assert_eq!(moved["joint_positions_rad"], json!(DEMO_DELTA));
    assert!(moved["sequence"].as_u64().unwrap() > recovered["sequence"].as_u64().unwrap());

    STOP.store(true, Ordering::SeqCst);
    let stopped = arm.observation("run_1", &revision);
    assert_eq!(stopped["state"], "stopped");
    assert_eq!(stopped["reason_code"], "stopped");
    assert!(stopped["joint_positions_rad"].is_null());
    let mut stopped_request = request.clone();
    stopped_request["event_id"] = json!("click-stopped");
    assert_eq!(
      arm.reserve(&stopped_request, "run_1", &revision)["error"],
      "stopping"
    );
    STOP.store(false, Ordering::SeqCst);
  }
  #[test]
  fn activation_moves_once_and_rejects_stale_or_limit() {
    let _lock = TEST_LOCK.lock().unwrap();
    STOP.store(false, Ordering::SeqCst);
    let revision = "a".repeat(64);
    let mut arm = Arm::default();
    let request = json!({"schema_version":1,"core":"eos","op":"activate","run_id":"run_1","revision":revision,"source_node":"isos/ui/button/trigger","event_id":"click-1","kind":"activate"});
    let first = arm.reserve(&request, "run_1", &revision);
    assert_eq!(first["status"], "accepted");
    assert_eq!(arm.reserve(&request, "run_1", &revision), first);
    arm.execute_reserved("click-1", "run_1", &revision, demo_joint_position);
    assert_eq!(arm.joints, DEMO_DELTA);
    let mut stale = request.clone();
    stale["revision"] = json!("b".repeat(64));
    assert_eq!(
      arm.reserve(&stale, "run_1", &revision)["error"],
      "invalid_activation"
    );
    let mut bounded = Arm {
      joint_limit_rad: 0.06,
      ..Arm::default()
    };
    assert_eq!(bounded.reserve(&request, "run_1", &revision)["ok"], true);
    bounded.execute_reserved("click-1", "run_1", &revision, demo_joint_position);
    let mut second = request.clone();
    second["event_id"] = json!("click-2");
    assert_eq!(bounded.reserve(&second, "run_1", &revision)["ok"], true);
    bounded.execute_reserved("click-2", "run_1", &revision, demo_joint_position);
    assert_eq!(bounded.previous["click-2"].1["error"], "joint_limit");
    arm.joints = [3.13; 6];
    let mut next = request.clone();
    next["event_id"] = json!("click-2");
    arm.sample();
    assert_eq!(arm.reserve(&next, "run_1", &revision)["ok"], true);
    arm.execute_reserved("click-2", "run_1", &revision, demo_joint_position);
    assert_eq!(arm.previous["click-2"].1["error"], "joint_limit");
  }

  #[test]
  fn reserved_event_is_durable_and_repeated_once() {
    let _lock = TEST_LOCK.lock().unwrap();
    STOP.store(false, Ordering::SeqCst);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("commands.jsonl");
    let mut arm = Arm {
      journal: Some(
        OpenOptions::new()
          .create_new(true)
          .write(true)
          .open(&path)
          .unwrap(),
      ),
      ..Arm::default()
    };
    let revision = "a".repeat(64);
    let request = json!({"schema_version":1,"core":"eos","op":"activate","run_id":"run_1","revision":revision,"source_node":"isos/ui/button/trigger","event_id":"click-1","kind":"activate"});
    let first = arm.reserve(&request, "run_1", &revision);
    assert_eq!(first["status"], "accepted");
    assert_eq!(arm.joints, [0.0; 6]);
    assert_eq!(arm.reserve(&request, "run_1", &revision), first);
    assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 1);
    // This case tests durable identity, independent of filesystem sync latency.
    arm.sample();
    arm.execute_reserved("click-1", "run_1", &revision, demo_joint_position);
    assert_eq!(arm.result(&json!({"schema_version":1,"core":"eos","op":"result","run_id":"run_1","revision":revision,"event_id":"click-1"}), "run_1", &revision)["status"], "succeeded");
    assert_eq!(arm.joints, DEMO_DELTA);
    assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 3);
    arm.execute_reserved("click-1", "run_1", &revision, demo_joint_position);
    assert_eq!(arm.joints, DEMO_DELTA);
    let mut conflict = request.clone();
    conflict["source_node"] = json!("isos/ui/button/other");
    assert_eq!(
      arm.reserve(&conflict, "run_1", &revision)["error"],
      "event_conflict"
    );
  }

  #[test]
  fn journal_replay_marks_interrupted_command_unknown() {
    let _lock = TEST_LOCK.lock().unwrap();
    STOP.store(false, Ordering::SeqCst);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("commands.jsonl");
    let revision = "a".repeat(64);
    let request = json!({"schema_version":1,"core":"eos","op":"activate","run_id":"run_1","revision":revision,"source_node":"isos/ui/button/trigger","event_id":"click-1","kind":"activate"});
    let mut first = Arm {
      journal: Some(
        OpenOptions::new()
          .create_new(true)
          .write(true)
          .open(&path)
          .unwrap(),
      ),
      ..Arm::default()
    };
    assert_eq!(
      first.reserve(&request, "run_1", &revision)["status"],
      "accepted"
    );
    drop(first);
    let mut restarted = Arm::default();
    restarted.load_journal(&path, "run_1", &revision).unwrap();
    let result_request = json!({"schema_version":1,"core":"eos","op":"result","run_id":"run_1","revision":revision,"event_id":"click-1"});
    assert_eq!(
      restarted.result(&result_request, "run_1", &revision)["status"],
      "outcome_unknown"
    );
    assert_eq!(
      restarted.reserve(&request, "run_1", &revision)["status"],
      "accepted"
    );
    let mut fresh = request.clone();
    fresh["event_id"] = json!("click-2");
    assert_eq!(
      restarted.reserve(&fresh, "run_1", &revision)["error"],
      "outcome_unknown"
    );
    restarted.execute_reserved("click-1", "run_1", &revision, demo_joint_position);
    assert_eq!(restarted.joints, [0.0; 6]);
  }

  #[test]
  fn running_journal_failure_fences_movement() {
    let _lock = TEST_LOCK.lock().unwrap();
    STOP.store(false, Ordering::SeqCst);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("commands.jsonl");
    let revision = "a".repeat(64);
    let request = json!({"schema_version":1,"core":"eos","op":"activate","run_id":"run_1","revision":revision,"source_node":"isos/ui/button/trigger","event_id":"click-1","kind":"activate"});
    let mut arm = Arm {
      journal: Some(
        OpenOptions::new()
          .create_new(true)
          .write(true)
          .open(&path)
          .unwrap(),
      ),
      ..Arm::default()
    };
    assert_eq!(
      arm.reserve(&request, "run_1", &revision)["status"],
      "accepted"
    );
    arm.journal = Some(File::open(&path).unwrap());
    arm.execute_reserved("click-1", "run_1", &revision, demo_joint_position);
    assert_eq!(arm.joints, [0.0; 6]);
    assert_eq!(arm.previous["click-1"].1["status"], "outcome_unknown");
    let mut fresh = request.clone();
    fresh["event_id"] = json!("click-2");
    assert_eq!(
      arm.reserve(&fresh, "run_1", &revision)["error"],
      "outcome_unknown"
    );
  }

  #[test]
  fn duplicate_receipts_enqueue_only_one_command() {
    let _lock = TEST_LOCK.lock().unwrap();
    STOP.store(false, Ordering::SeqCst);
    let revision = "a".repeat(64);
    let arm = Arc::new(Mutex::new(Arm::default()));
    let observer = ArmObserver {
      node_path: "eos/hardware/mock/arm_observer".into(),
      payload_source_node: "eos/hardware/mock/arm_observer".into(),
      arm: Arc::clone(&arm),
    };
    let (sender, receiver) = mpsc::sync_channel(2);
    let request = json!({"schema_version":1,"core":"eos","op":"activate","run_id":"run_1","revision":revision,"source_node":"isos/ui/button/trigger","event_id":"click-1","kind":"activate"});
    for _ in 0..20 {
      let (mut client, mut server) = UnixStream::pair().unwrap();
      client
        .write_all(&serde_json::to_vec(&request).unwrap())
        .unwrap();
      client.shutdown(std::net::Shutdown::Write).unwrap();
      respond(
        &mut server,
        "run_1",
        &revision,
        &arm,
        &observer,
        Some(&sender),
        "",
      )
      .unwrap();
      drop(server);
      let mut reply = Vec::new();
      client.read_to_end(&mut reply).unwrap();
      assert_eq!(
        serde_json::from_slice::<Value>(&reply).unwrap()["status"],
        "accepted"
      );
    }
    assert_eq!(receiver.try_recv().unwrap(), "click-1");
    assert!(receiver.try_recv().is_err());
  }

  #[test]
  fn activation_waits_for_complete_socket_request() {
    let _lock = TEST_LOCK.lock().unwrap();
    STOP.store(false, Ordering::SeqCst);
    let revision = "a".repeat(64);
    let request = json!({"schema_version":1,"core":"eos","op":"activate","run_id":"run_1","revision":revision,"source_node":"isos/ui/button/trigger","event_id":"click-split","kind":"activate"});
    let bytes = serde_json::to_vec(&request).unwrap();
    let (mut client, mut server) = UnixStream::pair().unwrap();
    let worker_revision = revision.clone();
    let thread = std::thread::spawn(move || {
      let arm = Arc::new(Mutex::new(Arm::default()));
      let observer = ArmObserver {
        node_path: "eos/hardware/mock/arm_observer".into(),
        payload_source_node: "eos/hardware/mock/arm_observer".into(),
        arm: Arc::clone(&arm),
      };
      respond(
        &mut server,
        "run_1",
        &worker_revision,
        &arm,
        &observer,
        None,
        "",
      )
      .unwrap();
      let joints = arm.lock().unwrap().joints;
      joints
    });
    let middle = bytes.len() / 2;
    client.write_all(&bytes[..middle]).unwrap();
    std::thread::sleep(Duration::from_millis(20));
    client.write_all(&bytes[middle..]).unwrap();
    client.shutdown(std::net::Shutdown::Write).unwrap();
    let mut reply = Vec::new();
    client.read_to_end(&mut reply).unwrap();
    assert_eq!(
      serde_json::from_slice::<Value>(&reply).unwrap()["error"],
      "unknown_command"
    );
    assert_eq!(thread.join().unwrap(), [0.0; 6]);
  }

  #[test]
  fn managed_worker_rejects_activation_before_reservation_or_queueing() {
    let _lock = TEST_LOCK.lock().unwrap();
    STOP.store(false, Ordering::SeqCst);
    let revision = "a".repeat(64);
    let token = "b".repeat(64);
    let arm = Arc::new(Mutex::new(Arm::default()));
    arm.lock().unwrap().sample();
    let observer = ArmObserver {
      node_path: "eos/hardware/mock/arm_observer".into(),
      payload_source_node: "eos/hardware/mock/arm_observer".into(),
      arm: Arc::clone(&arm),
    };
    let (sender, receiver) = mpsc::sync_channel(2);
    for supplied_token in [Value::Null, json!(token)] {
      let mut request = json!({"schema_version":1,"core":"eos","op":"activate",
        "run_id":"run_1","revision":revision,"source_node":"isos/ui/button/trigger",
        "event_id":"unadmitted","kind":"activate","admission_token":supplied_token});
      if request["admission_token"].is_null() {
        request.as_object_mut().unwrap().remove("admission_token");
      }
      let (mut client, mut server) = UnixStream::pair().unwrap();
      client
        .write_all(&serde_json::to_vec(&request).unwrap())
        .unwrap();
      client.shutdown(std::net::Shutdown::Write).unwrap();
      respond(
        &mut server,
        "run_1",
        &revision,
        &arm,
        &observer,
        Some(&sender),
        &token,
      )
      .unwrap();
      drop(server);
      let mut reply = Vec::new();
      client.read_to_end(&mut reply).unwrap();
      assert_eq!(
        serde_json::from_slice::<Value>(&reply).unwrap()["error"],
        "dispatcher_admission_required"
      );
      let arm = arm.lock().unwrap();
      assert!(arm.previous.is_empty());
      assert!(arm.prepared.is_empty());
      assert_eq!(arm.joints, [0.0; 6]);
      assert!(receiver.try_recv().is_err());
    }
  }

  #[test]
  fn activation_history_has_fixed_capacity_and_keeps_duplicate_result() {
    let _lock = TEST_LOCK.lock().unwrap();
    STOP.store(false, Ordering::SeqCst);
    let revision = "a".repeat(64);
    let mut arm = Arm::default();
    let previous = json!({"schema_version":1,"core":"eos","ok":true,"event_id":"click-old"});
    arm.previous.insert(
      "click-old".into(),
      ("isos/ui/button/trigger".into(), previous.clone()),
    );
    for index in 1..MAX_EVENTS_PER_RUN {
      arm.previous.insert(
        format!("click-{index}"),
        ("isos/ui/button/trigger".into(), previous.clone()),
      );
    }
    let old = json!({"schema_version":1,"core":"eos","op":"activate","run_id":"run_1","revision":revision,"source_node":"isos/ui/button/trigger","event_id":"click-old","kind":"activate"});
    assert_eq!(arm.reserve(&old, "run_1", &revision)["status"], "accepted");
    let mut fresh = old.clone();
    fresh["event_id"] = json!("click-new");
    assert_eq!(
      arm.reserve(&fresh, "run_1", &revision)["error"],
      "event_capacity"
    );
    assert_eq!(arm.joints, [0.0; 6]);
  }
}
