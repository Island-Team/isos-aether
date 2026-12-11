//! Observational child state served by HTTP intake independently of the lifecycle actor.
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Default)]
pub(super) struct Inventory(Arc<Mutex<Run>>);

#[derive(Debug, Default)]
struct Run {
  launching: bool,
  setup_ready: bool,
  current: Option<String>,
  entries: Vec<Entry>,
}

#[derive(Debug)]
struct Entry {
  id: String,
  state: &'static str,
  pid: Option<u32>,
  identity: Option<String>,
}

fn identity(pid: u32) -> Option<String> {
  let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
  let mut fields = stat.rsplit_once(") ")?.1.split_ascii_whitespace();
  if fields.next()? == "Z" {
    return None;
  }
  Some(fields.nth(18)?.to_owned())
}

impl Inventory {
  pub(super) fn begin(&self) {
    let mut run = self.0.lock().unwrap();
    run.launching = true;
    run.entries.clear();
    run.current = None;
  }

  pub(super) fn setup_ready(&self) {
    self.0.lock().unwrap().setup_ready = true;
  }

  pub(super) fn queue(&self, id: &str) {
    let mut run = self.0.lock().unwrap();
    if !run.entries.iter().any(|entry| entry.id == id) {
      run.entries.push(Entry {
        id: id.into(),
        state: "queued",
        pid: None,
        identity: None,
      });
    }
  }

  pub(super) fn mark(&self, id: &str, state: &'static str, pid: Option<u32>) {
    self.queue(id);
    let mut run = self.0.lock().unwrap();
    if state == "starting" {
      run.current = Some(id.to_owned());
    } else if run.current.as_deref() == Some(id) {
      run.current = None;
    }
    if let Some(entry) = run.entries.iter_mut().find(|entry| entry.id == id) {
      entry.state = state;
      if let Some(pid) = pid {
        entry.pid = Some(pid);
        entry.identity = identity(pid);
      }
    }
  }

  pub(super) fn finish(&self, ok: bool) {
    let mut run = self.0.lock().unwrap();
    run.launching = false;
    run.current = None;
    if !ok {
      for entry in &mut run.entries {
        if matches!(entry.state, "queued" | "starting") {
          entry.state = "failed";
        }
      }
    }
  }

  pub(super) fn stopped(&self) {
    let mut run = self.0.lock().unwrap();
    for entry in &mut run.entries {
      entry.state = "stopped";
      entry.pid = None;
      entry.identity = None;
    }
  }

  pub(super) fn snapshot(&self) -> Value {
    let run = self.0.lock().unwrap();
    let setup = json!({"id":"setup","state":if run.setup_ready {"ready"} else {"starting"},"pid":std::process::id()});
    let processes: Vec<_> = std::iter::once(setup)
      .chain(run.entries.iter().map(|entry| {
        let state = if matches!(entry.state, "ready" | "starting")
          && entry
            .pid
            .is_some_and(|pid| entry.identity.is_none() || identity(pid) != entry.identity)
        {
          "exited"
        } else {
          entry.state
        };
        json!({"id":entry.id,"state":state,"pid":entry.pid})
      }))
      .collect();
    json!({"schema_version":1,"core":"eos","launching":run.launching,"setup_ready":run.setup_ready,"current_process": if !run.setup_ready {Some("setup")} else {run.current.as_deref()},"processes":processes})
  }
}
