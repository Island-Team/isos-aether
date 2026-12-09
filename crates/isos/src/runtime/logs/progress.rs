//! Bounded progress observations for slow, read-only setup and launch stages.
use super::{LogContext, LogStore};
use crate::app::config::Paths;
use serde_json::json;
use std::{
  sync::mpsc,
  thread,
  time::{Duration, Instant},
};

const INTERVAL: Duration = Duration::from_secs(2);

pub(crate) struct Progress {
  store: Option<LogStore>,
  stage: String,
  label: String,
  run_id: Option<String>,
  started: Instant,
  stop: Option<mpsc::Sender<()>>,
  task: Option<thread::JoinHandle<()>>,
  finished: bool,
}

impl Progress {
  pub(crate) fn start(
    paths: &Paths,
    deployment: &str,
    stage: &str,
    label: &str,
    run_id: Option<&str>,
  ) -> Self {
    Self::with_interval(
      LogStore::new(paths, deployment).ok(),
      stage,
      label,
      run_id,
      INTERVAL,
    )
  }

  fn with_interval(
    store: Option<LogStore>,
    stage: &str,
    label: &str,
    run_id: Option<&str>,
    interval: Duration,
  ) -> Self {
    let mut progress = Self {
      store,
      stage: stage.into(),
      label: label.into(),
      run_id: run_id.map(str::to_owned),
      started: Instant::now(),
      stop: None,
      task: None,
      finished: false,
    };
    progress.emit("started");
    if let Some(store) = progress.store.clone() {
      let (stop, receiver) = mpsc::channel();
      let stage = progress.stage.clone();
      let label = progress.label.clone();
      let run_id = progress.run_id.clone();
      let started = progress.started;
      progress.task = thread::Builder::new()
        .name("setup-progress".into())
        .spawn(move || {
          while matches!(
            receiver.recv_timeout(interval),
            Err(mpsc::RecvTimeoutError::Timeout)
          ) {
            emit(
              &store,
              &stage,
              &label,
              run_id.as_deref(),
              started,
              "waiting",
            );
          }
        })
        .ok();
      progress.stop = Some(stop);
    }
    progress
  }

  fn emit(&self, status: &str) {
    if let Some(store) = &self.store {
      emit(
        store,
        &self.stage,
        &self.label,
        self.run_id.as_deref(),
        self.started,
        status,
      );
    }
  }

  pub(crate) fn finish(mut self, ok: bool) {
    self.end(ok);
  }

  fn end(&mut self, ok: bool) {
    if self.finished {
      return;
    }
    if let Some(stop) = self.stop.take() {
      let _ = stop.send(());
    }
    if let Some(task) = self.task.take() {
      let _ = task.join();
    }
    self.emit(if ok { "completed" } else { "failed" });
    self.finished = true;
  }
}

impl Drop for Progress {
  fn drop(&mut self) {
    self.end(false);
  }
}

fn emit(
  store: &LogStore,
  stage: &str,
  label: &str,
  run_id: Option<&str>,
  started: Instant,
  status: &str,
) {
  let elapsed_ms = started.elapsed().as_millis() as u64;
  let action = match status {
    "started" => "started",
    "waiting" => "still in progress",
    "completed" => "completed",
    _ => "did not complete",
  };
  let message = format!("{label}: {action} ({:.1}s)", elapsed_ms as f64 / 1000.0);
  if let Err(error) = store.append_event_context(
    "isos",
    if status == "failed" { "warn" } else { "info" },
    "operation_progress",
    &message,
    LogContext {
      run_id,
      correlation_id: None,
      node_path: None,
      fields: json!({"stage":stage,"status":status,"elapsed_ms":elapsed_ms,"log_kind":if status == "waiting" {"flow"} else {"status"}}),
    },
  ) {
    eprintln!("progress log write failed: {error:#}");
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn reports_waiting_then_completion_without_late_heartbeats() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let store = LogStore::new(&paths, "default").unwrap();
    let progress = Progress::with_interval(
      Some(store),
      "graph_preparation",
      "Checking graph",
      Some("r-test"),
      Duration::from_millis(5),
    );
    let file = paths.log_base().join("isos.jsonl");
    let deadline = Instant::now() + Duration::from_secs(2);
    while !std::fs::read_to_string(&file)
      .unwrap()
      .contains("\"status\":\"waiting\"")
    {
      assert!(Instant::now() < deadline, "waiting heartbeat missing");
      thread::sleep(Duration::from_millis(2));
    }
    progress.finish(true);
    let before = std::fs::read_to_string(&file).unwrap();
    let rows: Vec<serde_json::Value> = before
      .lines()
      .map(|line| serde_json::from_str(line).unwrap())
      .collect();
    assert_eq!(rows.first().unwrap()["fields"]["status"], "started");
    assert!(rows.iter().any(|row| row["fields"]["status"] == "waiting"));
    assert_eq!(rows.last().unwrap()["fields"]["status"], "completed");
    assert!(rows.iter().all(|row| row["run_id"] == "r-test"));
    thread::sleep(Duration::from_millis(15));
    assert_eq!(std::fs::read_to_string(file).unwrap(), before);
  }
  #[test]
  fn early_return_reports_failure_without_claiming_success() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    drop(Progress::start(
      &paths,
      "default",
      "ei",
      "Starting EI",
      None,
    ));
    let text = std::fs::read_to_string(paths.log_base().join("isos.jsonl")).unwrap();
    let rows: Vec<serde_json::Value> = text
      .lines()
      .map(|line| serde_json::from_str(line).unwrap())
      .collect();
    assert_eq!(rows.last().unwrap()["fields"]["status"], "failed");
    assert_eq!(rows.last().unwrap()["level"], "warn");
    assert!(!text.contains("\"status\":\"completed\""));
  }
}
