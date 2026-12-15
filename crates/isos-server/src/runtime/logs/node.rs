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

type PortRunKey = (PathBuf, String, String);
type PortRuns = BTreeMap<PortRunKey, PortRun>;

struct PortRun {
  rates: island_foundation::port_rate::PortRates,
  last_observation: BTreeMap<(String, &'static str, &'static str), PortObservation>,
}

pub(crate) enum PortObservation {
  Sequence(u64),
  Snapshot(String),
}

impl PortObservation {
  fn already_seen(&self, previous: &Self) -> bool {
    match (self, previous) {
      (Self::Sequence(current), Self::Sequence(old)) => current <= old,
      (Self::Snapshot(current), Self::Snapshot(old)) => current == old,
      _ => false,
    }
  }
}

fn port_runs() -> &'static Mutex<PortRuns> {
  static RUNS: OnceLock<Mutex<PortRuns>> = OnceLock::new();
  RUNS.get_or_init(Mutex::default)
}

impl NodeLog {
  pub(crate) fn count_port(
    &self,
    paths: &Paths,
    deployment: &str,
    revision: &str,
    direction: &'static str,
    port: &'static str,
    observation: Option<PortObservation>,
  ) {
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
      return;
    };
    let key = (
      self.store.root().to_owned(),
      self.run_id.clone(),
      revision.to_owned(),
    );
    let Ok(mut runs) = port_runs().lock() else {
      return;
    };
    if !runs.contains_key(&key) {
      let Ok(policy) = island_foundation::port_rate::Policy::from_env() else {
        return;
      };
      runs.insert(
        key.clone(),
        PortRun {
          rates: island_foundation::port_rate::PortRates::new(policy, Instant::now()),
          last_observation: BTreeMap::new(),
        },
      );
      runtime.spawn(sample_ports(
        key.clone(),
        self.store.clone(),
        paths.clone(),
        deployment.to_owned(),
      ));
    }
    let state = runs.get_mut(&key).expect("port run registered");
    if let Some(observation) = observation {
      let key = (self.node_pointer.clone(), direction, port);
      if state
        .last_observation
        .get(&key)
        .is_some_and(|last| observation.already_seen(last))
      {
        return;
      }
      state.last_observation.insert(key, observation);
    }
    state.rates.count(&self.node_pointer, direction, port);
  }
}

async fn sample_ports(key: PortRunKey, store: LogStore, paths: Paths, deployment: String) {
  loop {
    let deadline = {
      let Ok(runs) = port_runs().lock() else {
        break;
      };
      let Some(state) = runs.get(&key) else {
        break;
      };
      state.rates.deadline()
    };
    tokio::time::sleep_until(deadline.into()).await;
    let (key, store, paths, deployment) = (
      key.clone(),
      store.clone(),
      paths.clone(),
      deployment.clone(),
    );
    let active = tokio::task::spawn_blocking(move || {
      let (_, run_id, revision) = &key;
      if !crate::runtime::manager::owner_deployment::data_admitted(
        &paths,
        &deployment,
        run_id,
        revision,
      )
      .unwrap_or(false)
      {
        if let Ok(mut runs) = port_runs().lock() {
          runs.remove(&key);
        }
        return false;
      }
      let mut samples = Vec::new();
      if let Ok(mut runs) = port_runs().lock()
        && let Some(state) = runs.get_mut(&key)
      {
        state.rates.flush(Instant::now(), |sample| {
          samples.push((
            sample.node.to_owned(),
            json!({
              "port":sample.port, "direction":sample.direction, "count":sample.count,
              "window_seconds":sample.window_seconds, "rate_hz":sample.rate_hz,
              "stability":sample.stability, "revision":revision, "log_kind":"measurement",
            }),
          ));
        });
      }
      for (node_pointer, fields) in samples {
        let log = NodeLog {
          store: store.clone(),
          run_id: run_id.clone(),
          node_pointer,
        };
        log.record("info", "port_rate_sample", "Measured port rate", fields);
      }
      true
    })
    .await;
    if !matches!(active, Ok(true)) {
      break;
    }
  }
}
