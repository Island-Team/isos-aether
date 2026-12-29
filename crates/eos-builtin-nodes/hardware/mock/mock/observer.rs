use std::sync::{Arc, Mutex, atomic::Ordering};
use serde_json::{json, Value};
use super::{ObservationSampler, STOP};

/// Read-only hardware-layer endpoint bound to the graph's observation source.
/// It shares the sole mock arm adapter's sampler and cannot submit movement.
pub struct ArmObserver {
  pub node_path: String,
  pub payload_source_node: String,
  pub sampler: Arc<Mutex<dyn ObservationSampler>>,
}
impl ArmObserver {
  pub fn observe(&self, run_id: &str, revision: &str) -> Result<Value, &'static str> {
    let sampler = self.sampler.lock().map_err(|_| "arm state poisoned")?;
    let mut observation = sampler.observation(run_id, revision);
    if observation["run_id"] != run_id || observation["revision"] != revision {
      return Err("observer sample identity mismatch");
    }
    let source = observation["source_node"]
      .as_str()
      .ok_or("missing observation source")?;
    if self.payload_source_node != self.node_path && source != self.payload_source_node {
      return Err("observer source mismatch");
    }
    observation["source_node"] = json!(self.payload_source_node);
    Ok(observation)
  }

  pub fn output(&self, request: &Value, run_id: &str, revision: &str) -> Value {
    if STOP.load(Ordering::SeqCst) {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"worker_stopping"});
    }
    if request.as_object().is_none_or(|fields| fields.len() != 7)
      || request["schema_version"] != 1
      || request["core"] != "eos"
      || request["op"] != "observe_output"
      || request["run_id"] != run_id
      || request["revision"] != revision
    {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"observation_fence_stale"});
    }
    if request["node"] != self.node_path || request["port"] != "observation" {
      return json!({"schema_version":1,"core":"eos","ok":false,"error":"observation_route_unsupported"});
    }
    match self.observe(run_id, revision) {
      Ok(payload) if !STOP.load(Ordering::SeqCst) => {
        json!({"schema_version":1,"core":"eos","ok":true,"run_id":run_id,"revision":revision,"node":self.node_path,"port":"observation","payload":payload})
      }
      Ok(_) => json!({"schema_version":1,"core":"eos","ok":false,"error":"worker_stopping"}),
      Err(_) => {
        json!({"schema_version":1,"core":"eos","ok":false,"error":"observation_unavailable"})
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  struct Sample;
  impl ObservationSampler for Sample {
    fn observation(&self, run_id: &str, revision: &str) -> Value {
      json!({"source_node":"adapter","run_id":run_id,"revision":revision})
    }
  }

  struct FixedSample(Value);
  impl ObservationSampler for FixedSample {
    fn observation(&self, _: &str, _: &str) -> Value {
      self.0.clone()
    }
  }

  #[test]
  fn observer_rejects_malformed_or_stale_samples_before_attribution() {
    for payload in [
      json!(1),
      json!({"run_id":"old","revision":"rev","source_node":"adapter"}),
      json!({"run_id":"run","revision":"rev"}),
    ] {
      let observer = ArmObserver {
        node_path: "observer".into(),
        payload_source_node: "observer".into(),
        sampler: Arc::new(Mutex::new(FixedSample(payload))),
      };
      assert!(observer.observe("run", "rev").is_err());
    }
  }

  #[test]
  fn observer_accepts_only_its_own_or_the_sampled_source() {
    let mut observer = ArmObserver {
      node_path: "observer".into(),
      payload_source_node: "adapter".into(),
      sampler: Arc::new(Mutex::new(Sample)),
    };
    let sample = observer.observe("run", "rev").unwrap();
    assert_eq!(
      sample,
      json!({"source_node":"adapter","run_id":"run","revision":"rev"})
    );
    observer.payload_source_node = "observer".into();
    assert_eq!(
      observer.observe("run", "rev").unwrap()["source_node"],
      "observer"
    );
    observer.payload_source_node = "other".into();
    assert_eq!(
      observer.observe("run", "rev"),
      Err("observer source mismatch")
    );
  }
}
