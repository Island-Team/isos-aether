//! Fenced node diagnostics in the manager's rotating operational files.

use super::{LogContext, LogStore};
use crate::app::config::Paths;
use crate::runtime::owners::event_policy;
use serde_json::{Value, json};
use std::{
  collections::BTreeMap,
  path::PathBuf,
  sync::{Mutex, OnceLock},
  time::Instant,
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
}
