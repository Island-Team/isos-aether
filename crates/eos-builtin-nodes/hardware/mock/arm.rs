//! Built-in mock arm and its graph-bound observation endpoint.
use std::{
  collections::BTreeMap,
  fs::File,
  path::Path,
  sync::atomic::Ordering,
  time::{Duration, Instant},
};
use serde_json::{json, Value};

pub use super::{MAX_EVENTS_PER_RUN, STOP, valid_button_source, valid_dispatcher_source, valid_id};
const MAX_ABS_JOINT_RAD: f64 = 314.0 / 100.0;
pub struct Arm {
  pub joints: [f64; 6],
  pub joint_limit_rad: f64,
  pub joint_names: [String; 6],
  pub source_node: String,
  pub sequence: u64,
  pub sampled_at_monotonic_ns: u64,
  pub sampled_at: Instant,
  pub freshness_timeout: Duration,
  pub sample_state: &'static str,
  pub sample_reason: Option<&'static str>,
  pub previous: BTreeMap<String, (String, Value)>,
  pub journal: Option<File>,
  pub recovery_uncertain: bool,
  pub prepared: BTreeMap<String, [f64; 6]>,
  pub part_stopped: bool,
}
impl Default for Arm {
  fn default() -> Self {
    let mut arm = Self {
      joints: [0.0; 6],
      joint_limit_rad: MAX_ABS_JOINT_RAD,
      joint_names: std::array::from_fn(|index| format!("joint_{}", index + 1)),
      source_node: "eos/hardware/mock/arm".into(),
      sequence: 0,
      sampled_at_monotonic_ns: 0,
      sampled_at: Instant::now(),
      freshness_timeout: Duration::from_millis(50),
      sample_state: "stale",
      sample_reason: Some("not_sampled"),
      previous: BTreeMap::new(),
      journal: None,
      recovery_uncertain: false,
      prepared: BTreeMap::new(),
      part_stopped: false,
    };
    arm.sample();
    arm
  }
}
fn monotonic_ns() -> Option<u64> {
  let mut time = libc::timespec {
    tv_sec: 0,
    tv_nsec: 0,
  };
  if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) } != 0 {
    return None;
  }
  u64::try_from(time.tv_sec)
    .ok()?
    .checked_mul(1_000_000_000)?
    .checked_add(u64::try_from(time.tv_nsec).ok()?)
}
impl Arm {
  /// Resolve a part command while holding the sampled hardware state lock. The
  /// caller reserves the raw command identity durably before entering this method.
  pub fn part_target(&self, payload: &Value, conversion: &Value) -> Result<[f64; 6], &'static str> {
    if conversion.is_null() {
      return self.command_target(payload);
    }
    if STOP.load(Ordering::SeqCst) || self.part_stopped {
      return Err("stopping");
    }
    if self.monitor_state().0 != "ready" {
      return Err("monitor_unavailable");
    }
    let delta = conversion["input_mode"] == "delta";
    let field = if delta { "delta_rad" } else { "position_rad" };
    let values = payload[field].as_array().ok_or("command_invalid")?;
    if payload.as_object().is_none_or(|fields| fields.len() != 2) || values.len() != 6 {
      return Err("command_invalid");
    }
    let mut mapped = payload.clone();
    let mut target = Vec::with_capacity(6);
    for (index, value) in values.iter().enumerate() {
      let value = value
        .as_f64()
        .filter(|v| v.is_finite())
        .ok_or("command_invalid")?;
      let direction = conversion["directions"][&self.joint_names[index]]
        .as_f64()
        .unwrap_or(1.0);
      if direction != -1.0 && direction != 1.0 {
        return Err("command_invalid");
      }
      target.push(value * direction + if delta { self.joints[index] } else { 0.0 });
    }
    mapped
      .as_object_mut()
      .ok_or("command_invalid")?
      .remove(field);
    mapped["position_rad"] = json!(target);
    self.command_target(&mapped)
  }
  pub fn command_target(&self, payload: &Value) -> Result<[f64; 6], &'static str> {
    let fields = payload.as_object().ok_or("command_invalid")?;
    if fields.len() != 2
      || !fields.contains_key("joint_names")
      || !fields.contains_key("position_rad")
    {
      return Err("command_invalid");
    }
    let names = payload["joint_names"].as_array().ok_or("command_invalid")?;
    let positions = payload["position_rad"]
      .as_array()
      .ok_or("command_invalid")?;
    if names.len() != 6
      || positions.len() != 6
      || names
        .iter()
        .zip(&self.joint_names)
        .any(|(name, expected)| name.as_str() != Some(expected))
    {
      return Err("joint_names_invalid");
    }
    let mut target = [0.0; 6];
    for (slot, position) in target.iter_mut().zip(positions) {
      *slot = position
        .as_f64()
        .filter(|value| value.is_finite())
        .ok_or("command_invalid")?;
      if slot.abs() > self.joint_limit_rad {
        return Err("joint_limit");
      }
    }
    Ok(target)
  }
  pub fn execute_direct_command(
    &mut self,
    command_id: &str,
    dispatcher: &str,
    target: [f64; 6],
    run_id: &str,
    revision: &str,
  ) -> Value {
    if !valid_id(command_id, 128) || !valid_dispatcher_source(dispatcher) {
      return json!({"ok":false,"error":"dispatcher_admission_required"});
    }
    if let Some((prior_source, prior)) = self.previous.get(command_id) {
      return if prior_source == dispatcher
        && prior["target_position_rad"] == json!(target)
        && prior["status"] == "succeeded"
      {
        prior.clone()
      } else {
        json!({"ok":false,"error":"command_conflict"})
      };
    }
    if STOP.load(Ordering::SeqCst) || self.part_stopped {
      return json!({"ok":false,"error":"stopping"});
    }
    if self.recovery_uncertain {
      return json!({"ok":false,"error":"outcome_unknown"});
    }
    if self.monitor_state().0 != "ready" {
      return json!({"ok":false,"error":"monitor_unavailable"});
    }
    if self.previous.len() >= MAX_EVENTS_PER_RUN {
      return json!({"ok":false,"error":"event_capacity"});
    }
    let make = |status: &str| json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"event_id":command_id,"command_id":command_id,"status":status,"target_position_rad":target});
    let accepted = make("accepted");
    if self.record(command_id, dispatcher, &accepted).is_err() {
      self.recovery_uncertain = true;
      return json!({"ok":false,"error":"outcome_unknown"});
    }
    self
      .previous
      .insert(command_id.into(), (dispatcher.into(), accepted));
    let running = make("running");
    if self.record(command_id, dispatcher, &running).is_err() {
      self.recovery_uncertain = true;
      return json!({"ok":false,"error":"outcome_unknown"});
    }
    self
      .previous
      .insert(command_id.into(), (dispatcher.into(), running));
    self.joints = target;
    self.sample();
    let mut succeeded = make("succeeded");
    succeeded["joint_positions_rad"] = json!(self.joints);
    if self.record(command_id, dispatcher, &succeeded).is_err() {
      self.recovery_uncertain = true;
      return json!({"ok":false,"error":"outcome_unknown"});
    }
    self
      .previous
      .insert(command_id.into(), (dispatcher.into(), succeeded.clone()));
    succeeded
  }
  pub fn stop_part(&mut self, run_id: &str, revision: &str) -> bool {
    self.part_stopped = true;
    self.prepared.clear();
    let pending: Vec<_> = self
      .previous
      .iter()
      .filter(|(_, (_, result))| matches!(result["status"].as_str(), Some("accepted" | "running")))
      .map(|(event_id, (source, result))| {
        (
          event_id.clone(),
          source.clone(),
          result["command_id"].clone(),
        )
      })
      .collect();
    for (event_id, source, command_id) in pending {
      let cancelled = json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,
        "revision":revision,"event_id":event_id,"command_id":command_id,
        "status":"cancelled"});
      if self.record(&event_id, &source, &cancelled).is_err() {
        self.recovery_uncertain = true;
        return false;
      }
      self.previous.insert(event_id, (source, cancelled));
    }
    true
  }
  pub fn sample(&mut self) {
    self.sequence = self.sequence.saturating_add(1);
    self.sampled_at = Instant::now();
    self.sampled_at_monotonic_ns = monotonic_ns().unwrap_or(0);
    let healthy = self.sampled_at_monotonic_ns > 0
      && self
        .joints
        .iter()
        .all(|value| value.is_finite() && value.abs() <= self.joint_limit_rad);
    self.sample_state = if healthy { "ready" } else { "degraded" };
    self.sample_reason = if healthy {
      None
    } else {
      Some("invalid_joint_sample")
    };
  }
  pub fn monitor_state(&self) -> (&'static str, Option<&'static str>) {
    if STOP.load(Ordering::SeqCst) || self.part_stopped {
      ("stopped", Some("stopped"))
    } else if self.sampled_at.elapsed() > self.freshness_timeout {
      ("stale", Some("sample_timeout"))
    } else {
      (self.sample_state, self.sample_reason)
    }
  }
  pub fn observation(&self, run_id: &str, revision: &str) -> Value {
    let (state, reason_code) = self.monitor_state();
    json!({"run_id":run_id,"revision":revision,"source_node":self.source_node,
      "sequence":self.sequence,"sampled_at_monotonic_ns":self.sampled_at_monotonic_ns,
      "joint_names":self.joint_names,"joint_positions_rad":if state == "ready" { json!(self.joints) } else { Value::Null },
      "state":state,"reason_code":reason_code})
  }
  fn record(&mut self, event_id: &str, source_node: &str, result: &Value) -> std::io::Result<()> {
    eos_foundation::command_journal::append(self.journal.as_mut(), event_id, source_node, result)
  }
  pub fn load_journal(&mut self, path: &Path, run_id: &str, revision: &str) -> std::io::Result<()> {
    if !path.exists() {
      return Ok(());
    }
    eos_foundation::command_journal::replay(path, |event_id, source, result| {
      if !valid_id(
        event_id,
        if valid_dispatcher_source(source) {
          128
        } else {
          64
        },
      ) || !(valid_button_source(source) || valid_dispatcher_source(source))
        || result["run_id"] != run_id
        || result["revision"] != revision
        || result["event_id"] != event_id
        || result["command_id"]
          != if valid_dispatcher_source(source) {
            event_id.to_string()
          } else {
            format!("arm-{event_id}")
          }
        || result["ok"] != true
      {
        return Err(std::io::Error::other("journal identity mismatch"));
      }
      if result["status"] == "succeeded" {
        let values = result["joint_positions_rad"]
          .as_array()
          .ok_or_else(|| std::io::Error::other("journal positions missing"))?;
        if values.len() != 6 {
          return Err(std::io::Error::other("journal positions invalid"));
        }
        let mut positions = [0.0; 6];
        for (index, value) in values.iter().enumerate() {
          positions[index] = value
            .as_f64()
            .filter(|value| value.is_finite() && value.abs() <= self.joint_limit_rad)
            .ok_or_else(|| std::io::Error::other("journal positions invalid"))?;
        }
        self.joints = positions;
      }
      self
        .previous
        .insert(event_id.into(), (source.into(), result.clone()));
      Ok(())
    })?;
    for (_, result) in self.previous.values_mut() {
      if matches!(result["status"].as_str(), Some("accepted" | "running")) {
        let event_id = result["event_id"].as_str().unwrap_or("");
        let command_id = result["command_id"].clone();
        *result = json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"event_id":event_id,"command_id":command_id,"status":"outcome_unknown"});
        self.recovery_uncertain = true;
      }
    }
    self.sample();
    Ok(())
  }
  pub fn reserve(&mut self, request: &Value, run_id: &str, revision: &str) -> Value {
    let event_id = request["event_id"].as_str().unwrap_or("");
    let source_node = request["source_node"].as_str().unwrap_or("");
    if request["schema_version"] != 1
      || request["op"] != "activate"
      || request["core"] != "eos"
      || request["run_id"] != run_id
      || request["revision"] != revision
      || request["kind"] != "activate"
      || !valid_id(event_id, 64)
      || !valid_button_source(source_node)
      || request.as_object().is_none_or(|fields| fields.len() != 8)
    {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_activation"});
    }
    if let Some((prior_source, _)) = self.previous.get(event_id) {
      return if prior_source == source_node {
        json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"event_id":event_id,"command_id":format!("arm-{event_id}"),"status":"accepted"})
      } else {
        json!({"schema_version":1,"core":"eos","ok":false,"error":"event_conflict"})
      };
    }
    if STOP.load(Ordering::SeqCst) || self.part_stopped {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"stopping"});
    }
    if self.recovery_uncertain {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"outcome_unknown"});
    }
    let (state, _) = self.monitor_state();
    if state != "ready" {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":if state == "stale" {"monitor_stale"} else {"monitor_unavailable"}});
    }
    if self.previous.len() >= MAX_EVENTS_PER_RUN {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"event_capacity"});
    }
    let accepted = json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"event_id":event_id,"command_id":format!("arm-{event_id}"),"status":"accepted"});
    if self.record(event_id, source_node, &accepted).is_err() {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"outcome_unknown"});
    }
    self
      .previous
      .insert(event_id.into(), (source_node.into(), accepted.clone()));
    accepted
  }
  pub fn execute_reserved<F>(
    &mut self,
    event_id: &str,
    run_id: &str,
    revision: &str,
    demo_joint_position: F,
  ) where
    F: FnOnce(&Value, &[String; 6], &[f64; 6]) -> Result<[f64; 6], Box<dyn std::error::Error>>,
  {
    let Some((source_node, prior)) = self.previous.get(event_id).cloned() else {
      return;
    };
    if prior["status"] != "accepted" {
      return;
    }
    if self.recovery_uncertain {
      let unknown = json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"event_id":event_id,"command_id":format!("arm-{event_id}"),"status":"outcome_unknown"});
      let _ = self.record(event_id, &source_node, &unknown);
      self
        .previous
        .insert(event_id.into(), (source_node, unknown));
      return;
    }
    let status = if STOP.load(Ordering::SeqCst) || self.part_stopped {
      "cancelled"
    } else {
      "running"
    };
    let running = json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"event_id":event_id,"command_id":format!("arm-{event_id}"),"status":status});
    if self.record(event_id, &source_node, &running).is_err() {
      self.recovery_uncertain = true;
      let unknown = json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"event_id":event_id,"command_id":format!("arm-{event_id}"),"status":"outcome_unknown"});
      self
        .previous
        .insert(event_id.into(), (source_node, unknown));
      return;
    }
    self
      .previous
      .insert(event_id.into(), (source_node.clone(), running));
    if status == "cancelled" {
      return;
    }
    let target = demo_joint_position(
      &json!({"run_id":run_id,"revision":revision,"event_id":event_id,"source_node":source_node}),
      &self.joint_names,
      &self.joints,
    );
    let result = if target.is_err() {
      json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"event_id":event_id,"command_id":format!("arm-{event_id}"),"status":"failed","error":"skill_unavailable"})
    } else if self.monitor_state().0 != "ready" {
      json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"event_id":event_id,"command_id":format!("arm-{event_id}"),"status":"failed","error":"monitor_unavailable"})
    } else {
      match target {
        Ok(target)
          if target
            .iter()
            .any(|joint| !joint.is_finite() || joint.abs() > self.joint_limit_rad) =>
        {
          json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"event_id":event_id,"command_id":format!("arm-{event_id}"),"status":"failed","error":"joint_limit"})
        }
        Ok(target) => {
          self.joints = target;
          self.sample();
          json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"event_id":event_id,"command_id":format!("arm-{event_id}"),"status":"succeeded","joint_positions_rad":self.joints})
        }
        Err(_) => unreachable!(),
      }
    };
    if self.record(event_id, &source_node, &result).is_err() {
      self.recovery_uncertain = true;
      let uncertain = json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"event_id":event_id,"command_id":format!("arm-{event_id}"),"status":"outcome_unknown"});
      self
        .previous
        .insert(event_id.into(), (source_node, uncertain));
    } else {
      self.previous.insert(event_id.into(), (source_node, result));
    }
  }
  pub fn result(&self, request: &Value, run_id: &str, revision: &str) -> Value {
    let event_id = request["event_id"].as_str().unwrap_or("");
    if request["schema_version"] != 1
      || request["core"] != "eos"
      || request["op"] != "result"
      || request["run_id"] != run_id
      || request["revision"] != revision
      || !valid_id(event_id, 64)
      || request.as_object().is_none_or(|fields| fields.len() != 6)
    {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"invalid_result_request"});
    }
    self
      .previous
      .get(event_id)
      .map(|(_, result)| result.clone())
      .unwrap_or_else(
        || json!({"schema_version":1,"core":"eos","ok":false,"error":"event_not_found"}),
      )
  }
}

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "capabilities": [
      "joint_positions"
    ],
    "core": "eos",
    "description": "Holds six mock arm joint positions and applies admitted position commands",
    "group": "mock",
    "id": "eos.hardware.mock.arm@v0.2",
    "inputs": [
      {
        "cardinality": "one",
        "contract": {
          "id": "joint_position_command@v0.2",
          "owner": "isos",
          "version": "1.0"
        },
        "data_class": "command",
        "data_type": "joint_position_command@v0.2",
        "delivery_mode": "event",
        "description": "joint_position_command@v0.2 delivery",
        "name": "command",
        "required": true,
        "transport": "in_process"
      }
    ],
    "kind": "manipulator",
    "layer": "hardware",
    "lifecycle": "adapter",
    "outputs": [
      {
        "cardinality": "one",
        "contract": {
          "id": "arm-monitor-local",
          "owner": "eos",
          "version": "1"
        },
        "data_class": "observation",
        "data_type": "arm_monitor_state@v0.2",
        "delivery_mode": "event",
        "description": "arm_monitor_state@v0.2 delivery",
        "name": "observation",
        "required": true,
        "transport": "in_process"
      }
    ],
    "safety_adapter_type": "mock_arm",
    "settings": [
      {
        "data_type": "positive_integer",
        "default": 10,
        "description": "Mock joint sampling period (10 ms = 100 Hz)",
        "max": 1000,
        "min": 1,
        "name": "sample_interval_ms",
        "required": false,
        "unit": "ms"
      },
      {
        "data_type": "positive_integer",
        "default": 50,
        "description": "Maximum sample age before movement is blocked",
        "max": 5000,
        "min": 2,
        "name": "freshness_timeout_ms",
        "required": false,
        "unit": "ms"
      }
    ]
  })
}

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::Demo,
  mock_workspace: true,
  observation_output: None,
  command_output: None,
  dispatcher_part: false,
};
