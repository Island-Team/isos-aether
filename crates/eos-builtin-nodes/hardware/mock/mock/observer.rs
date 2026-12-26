use std::sync::{Arc, Mutex, atomic::Ordering};
use serde_json::{json, Value};
use super::{Arm, STOP};

/// Read-only hardware-layer endpoint bound to the graph's observation source.
/// It shares the sole mock arm adapter's sampler and cannot submit movement.
pub struct ArmObserver {
  pub node_path: String,
  pub payload_source_node: String,
  pub arm: Arc<Mutex<Arm>>,
}
impl ArmObserver {
  pub fn observe(&self, run_id: &str, revision: &str) -> Result<Value, &'static str> {
    let arm = self.arm.lock().map_err(|_| "arm state poisoned")?;
    if self.payload_source_node != self.node_path && self.payload_source_node != arm.source_node {
      return Err("observer source mismatch");
    }
    let mut observation = arm.observation(run_id, revision);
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
