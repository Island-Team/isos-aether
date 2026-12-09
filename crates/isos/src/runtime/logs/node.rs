//! Fenced node diagnostics in the manager's rotating operational files.

use super::{LogContext, LogStore, read_bounded_lines};
use crate::app::config::Paths;
use crate::runtime::owners::event_policy;
use serde_json::{Value, json};
use std::{
  collections::BTreeMap,
  io::Read,
  path::PathBuf,
  sync::{Mutex, OnceLock},
  time::{Duration, Instant},
};

#[derive(Clone)]
pub(crate) struct NodeLog {
  store: LogStore,
  run_id: String,
  node_pointer: String,
}

impl NodeLog {
  pub(crate) fn open(paths: &Paths, deployment: &str, run_id: &str, path: &str) -> Option<Self> {
    let ["isos", layer, group, node] = path.split('/').collect::<Vec<_>>()[..] else {
      return None;
    };
    let node_pointer = format!("/cores/isos/layers/{layer}/groups/{group}/nodes/{node}");
    event_policy::node_pointer(&node_pointer, "isos").then_some(())?;
    Some(Self {
      store: LogStore::new(paths, deployment).ok()?,
      run_id: run_id.to_owned(),
      node_pointer,
    })
  }

  pub(crate) fn record(&self, level: &str, code: &str, message: &str, fields: Value) {
    let _ = self.store.append_event_context(
      "isos",
      level,
      code,
      message,
      LogContext {
        run_id: Some(&self.run_id),
        correlation_id: None,
        node_path: Some(&self.node_pointer),
        fields,
      },
    );
  }

  /// Emit the first observation and changes, without logging every poll or frame.
  pub(crate) fn observe(&self, channel: &'static str, ready: bool, failure: &'static str) {
    type Key = (PathBuf, String, String, &'static str);
    type Observations = BTreeMap<Key, (bool, Instant)>;
    static OBSERVATIONS: OnceLock<Mutex<Observations>> = OnceLock::new();
    let key = (
      self.store.root().to_owned(),
      self.run_id.clone(),
      self.node_pointer.clone(),
      channel,
    );
    let now = Instant::now();
    let changed = {
      let Ok(mut previous) = OBSERVATIONS.get_or_init(Mutex::default).lock() else {
        return;
      };
      if previous.len() >= 512
        && !previous.contains_key(&key)
        && let Some(oldest) = previous
          .iter()
          .min_by_key(|(_, (_, time))| *time)
          .map(|(key, _)| key.clone())
      {
        previous.remove(&oldest);
      }
      previous
        .insert(key, (ready, now))
        .is_none_or(|(status, _)| status != ready)
    };
    if changed {
      let (level, code, message) = if ready {
        (
          "info",
          "node_observation_ready",
          "Node operation is available",
        )
      } else {
        ("warn", "node_observation_unavailable", failure)
      };
      self.record(level, code, message, json!({"channel":channel}));
    }
  }

  pub(crate) fn capture(&self, reader: impl Read + Send + 'static, stream: &'static str) {
    let log = self.clone();
    std::thread::spawn(move || {
      let mut window = Instant::now();
      let mut accepted = 0_u8;
      let mut suppressed = 0_u64;
      let report_suppressed = |count| {
        if count > 0 {
          log.record(
            "warn",
            "node_output_sampled",
            "External node output exceeded the capture rate",
            json!({"stream":stream,"dropped":count}),
          );
        }
      };
      read_bounded_lines(reader, |message| {
        if window.elapsed() >= Duration::from_secs(1) {
          report_suppressed(suppressed);
          window = Instant::now();
          accepted = 0;
          suppressed = 0;
        }
        if accepted >= 16 {
          suppressed = suppressed.saturating_add(1);
          return;
        }
        accepted += 1;
        let default_level = if stream == "stderr" { "warn" } else { "info" };
        if let Some(event) = message
          .strip_prefix("ISOS_NODE_LOG ")
          .and_then(|line| serde_json::from_str::<Value>(line).ok())
          && let (Some(level @ ("trace" | "debug" | "info" | "warn" | "error")), Some(message)) =
            (event["level"].as_str(), event["message"].as_str())
        {
          let field = |name| {
            event[name].as_str().filter(|value| {
              value.len() <= 128
                && value
                  .bytes()
                  .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
            })
          };
          log.record(
            level,
            "external_node_log",
            message,
            json!({"stream":stream,"worker_event":field("event"),"port":field("port")}),
          );
        } else {
          log.record(
            default_level,
            "external_node_output",
            message,
            json!({"stream":stream}),
          );
        }
      });
      report_suppressed(suppressed);
    });
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn external_output_is_attributed_to_the_fenced_node() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let log = NodeLog::open(&paths, "default", "run_test", "isos/ui/test/node").unwrap();
    let payload = b"ISOS_NODE_LOG {\"level\":\"info\",\"event\":\"developer\",\"message\":\"handled sample\",\"node_path\":\"forged\"}\n";
    log.capture(&payload[..], "stderr");
    let logfile = log.store.root().join("isos.jsonl");
    for _ in 0..100 {
      let lines = std::fs::read_to_string(&logfile).unwrap_or_default();
      if let Some(event) = lines
        .lines()
        .find_map(|line| serde_json::from_str::<Value>(line).ok())
      {
        assert_eq!(event["run_id"], "run_test");
        assert_eq!(
          event["node_path"],
          "/cores/isos/layers/ui/groups/test/nodes/node"
        );
        assert_eq!(event["level"], "info");
        assert_eq!(event["event_code"], "external_node_log");
        assert_eq!(event["fields"]["worker_event"], "developer");
        assert_eq!(event["message"], "handled sample");
        let readable =
          std::fs::read_to_string(log.store.root().join("isos.log")).unwrap_or_default();
        if readable.contains("[/cores/isos/layers/ui/groups/test/nodes/node] handled sample") {
          return;
        }
      }
      std::thread::sleep(Duration::from_millis(10));
    }
    panic!(
      "external node output was not written to {}",
      logfile.display()
    );
  }
}
