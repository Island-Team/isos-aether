//! EOS owner client for the private Dispatcher worker.
use std::{
  collections::BTreeMap,
  io::{BufRead, BufReader, Read, Write},
  os::unix::process::CommandExt,
  path::Path,
  process::{Child, ChildStdin, ChildStdout, Command, Stdio},
  sync::Mutex,
};
use serde_json::Value;
pub(super) use crate::dispatcher_contract::{ExternalBinding, ExternalOutcome, ExternalResult};

struct ClientInner {
  child: Child,
  input: ChildStdin,
  output: BufReader<ChildStdout>,
  uncertain: bool,
  worker_failed: bool,
}

/// One OS process per dispatcher. The child owns the journal and admission
/// state; a failed child cannot release another dispatcher's hardware part.
pub struct DispatcherClient {
  inner: Mutex<ClientInner>,
}

pub struct DispatcherWorkerConfig<'a> {
  pub executable: &'a Path,
  pub path: &'a Path,
  pub run_id: &'a str,
  pub revision: &'a str,
  pub robot_id: &'a str,
  pub dispatcher_id: &'a str,
  pub bindings: Vec<ExternalBinding>,
  pub part_ports: &'a BTreeMap<(String, String), (String, String)>,
  pub worker_socket: &'a Path,
  pub mock_worker_socket: Option<&'a Path>,
  pub admission_token: &'a str,
  pub trusted_mock_nodes: Vec<String>,
}

fn child_exchange(inner: &mut ClientInner, request: &Value) -> Result<Value, String> {
  let bytes = serde_json::to_vec(request).map_err(|error| error.to_string())?;
  if bytes.len() > 1024 * 1024 {
    return Err("dispatcher request too large".into());
  }
  inner
    .input
    .write_all(&bytes)
    .and_then(|_| inner.input.write_all(b"\n"))
    .and_then(|_| inner.input.flush())
    .map_err(|error| error.to_string())?;
  let mut line = String::new();
  inner
    .output
    .by_ref()
    .take(1024 * 1024 + 1)
    .read_line(&mut line)
    .map_err(|error| error.to_string())?;
  if line.is_empty() || line.len() > 1024 * 1024 || !line.ends_with('\n') {
    return Err("dispatcher worker unavailable".into());
  }
  serde_json::from_str(&line).map_err(|error| error.to_string())
}

impl DispatcherClient {
  pub(super) fn pid(&self) -> u32 {
    self.inner.lock().unwrap().child.id()
  }

  pub fn spawn(config: DispatcherWorkerConfig<'_>) -> Result<Self, String> {
    let mut command = Command::new(config.executable);
    command
      .arg("dispatcher-worker")
      .stdin(Stdio::piped())
      .stdout(Stdio::piped())
      .stderr(Stdio::null());
    let parent_pid = unsafe { libc::getpid() };
    unsafe {
      command.pre_exec(move || {
        if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
          return Err(std::io::Error::last_os_error());
        }
        if libc::getppid() != parent_pid {
          return Err(std::io::Error::other(
            "EOS owner exited during dispatcher spawn",
          ));
        }
        Ok(())
      });
    }
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    let input = child.stdin.take().ok_or("dispatcher stdin unavailable")?;
    let output = BufReader::new(child.stdout.take().ok_or("dispatcher stdout unavailable")?);
    let mut inner = ClientInner {
      child,
      input,
      output,
      uncertain: false,
      worker_failed: false,
    };
    let request = serde_json::json!({"op":"init","journal":config.path,
      "run_id":config.run_id,"revision":config.revision,"robot_id":config.robot_id,
      "dispatcher_id":config.dispatcher_id,"worker_socket":config.worker_socket,
      "mock_worker_socket":config.mock_worker_socket,"trusted_mock_nodes":config.trusted_mock_nodes,
      "admission_token":config.admission_token,
      "bindings":config.bindings.iter().map(|binding| serde_json::json!({"node":binding.node,
        "port":binding.port,"part_port":config.part_ports.get(&(binding.node.clone(),binding.port.clone()))
          .map(|(_,part)|part.as_str()).unwrap_or("")})).collect::<Vec<_>>()});
    let ready = match child_exchange(&mut inner, &request) {
      Ok(ready) => ready,
      Err(error) => {
        let _ = inner.child.kill();
        let _ = inner.child.wait();
        return Err(error);
      }
    };
    if ready["ok"] != true {
      let _ = inner.child.kill();
      let _ = inner.child.wait();
      return Err("dispatcher worker initialization failed".into());
    }
    inner.uncertain = ready["uncertain"] == true;
    Ok(Self {
      inner: Mutex::new(inner),
    })
  }
  pub fn submit(
    &self,
    command_id: &str,
    node: &str,
    port: &str,
    part_port: &str,
    raw_payload: &Value,
    body: &Value,
  ) -> ExternalResult {
    let rejected = |reason: String| ExternalResult {
      command_id: command_id.into(),
      outcome: ExternalOutcome::Unknown,
      reason: Some(reason),
    };
    let Ok(mut inner) = self.inner.lock() else {
      return rejected("dispatcher lock poisoned".into());
    };
    if inner.worker_failed {
      return rejected("dispatcher worker failed".into());
    }
    match child_exchange(
      &mut inner,
      &serde_json::json!({"op":"submit","command_id":command_id,
      "node":node,"port":port,"part_port":part_port,"raw_payload":raw_payload,"body":body}),
    ) {
      Ok(reply) => match serde_json::from_value::<ExternalResult>(reply) {
        Ok(result) => {
          if result.outcome == ExternalOutcome::Unknown {
            inner.uncertain = true;
          }
          result
        }
        Err(error) => {
          inner.uncertain = true;
          inner.worker_failed = true;
          rejected(error.to_string())
        }
      },
      Err(error) => {
        inner.uncertain = true;
        inner.worker_failed = true;
        rejected(error)
      }
    }
  }
  pub(super) fn submit_step(&self, step_id: &Value, actions: &[Value]) -> Result<Value, String> {
    let mut inner = self
      .inner
      .lock()
      .map_err(|_| "dispatcher lock poisoned".to_owned())?;
    if inner.worker_failed {
      return Err("dispatcher worker failed".into());
    }
    let response = child_exchange(
      &mut inner,
      &serde_json::json!({"op":"submit_step","step_id":step_id,"actions":actions}),
    )
    .and_then(|reply| {
      let received: Vec<ExternalResult> = serde_json::from_value(reply["actions"].clone())
        .map_err(|_| "invalid Dispatcher step results".to_owned())?;
      let outcome = reply["outcome"].as_str().unwrap_or_default();
      let full = received.len() == actions.len()
        && received.iter().zip(actions).all(|(result, action)| {
          action["command_id"].as_str() == Some(result.command_id.as_str())
        });
      let valid = match outcome {
        "completed" => {
          full
            && received
              .iter()
              .all(|result| result.outcome == ExternalOutcome::Completed)
        }
        "rejected" => {
          received.is_empty()
            || (full
              && received
                .iter()
                .all(|result| result.outcome == ExternalOutcome::Rejected))
        }
        "outcome_unknown" => received.is_empty() || full,
        _ => false,
      };
      if !valid {
        return Err("invalid Dispatcher step outcome or action identities".into());
      }
      Ok(reply)
    });
    match &response {
      Ok(reply) if reply["outcome"] == "outcome_unknown" => inner.uncertain = true,
      Err(_) => {
        inner.uncertain = true;
        inner.worker_failed = true;
      }
      _ => {}
    }
    response
  }

  pub fn close(&self) -> Result<(), String> {
    let mut inner = self.inner.lock().map_err(|_| "dispatcher lock poisoned")?;
    let result = child_exchange(&mut inner, &serde_json::json!({"op":"close"}));
    if result.as_ref().is_ok_and(|value| value["ok"] == true) {
      Ok(())
    } else {
      inner.uncertain = true;
      inner.worker_failed = true;
      Err("dispatcher admission close failed".into())
    }
  }
  pub fn uncertain(&self) -> bool {
    self.inner.lock().map_or(true, |inner| inner.uncertain)
  }
}

impl Drop for DispatcherClient {
  fn drop(&mut self) {
    if let Ok(mut inner) = self.inner.lock() {
      let _ = inner.child.kill();
      let _ = inner.child.wait();
    }
  }
}
