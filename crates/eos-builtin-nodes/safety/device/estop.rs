//! eos.safety.device.estop@v0.2 declaration.

/// Authoritative graph declaration consumed by the compiled registry.
pub fn declaration() -> serde_json::Value {
  serde_json::json!({
    "capabilities": [],
    "core": "eos",
    "description": "Delegates an emergency Stop request to an injected EOS Stop service",
    "group": "device",
    "id": "eos.safety.device.estop@v0.2",
    "implementation": {
      "kind": "built_in"
    },
    "inputs": [
      {
        "cardinality": "one",
        "data_class": "command",
        "data_type": "stop_request@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated stop_request@v0.2 value",
        "name": "stop",
        "required": false,
        "transport": "none"
      }
    ],
    "kind": "software",
    "layer": "safety",
    "lifecycle": "internal",
    "outputs": [
      {
        "cardinality": "one",
        "data_class": "state",
        "data_type": "stop_latch@v0.2",
        "delivery_mode": "declaration",
        "description": "Isolated stop_latch@v0.2 value",
        "name": "latch",
        "required": false,
        "transport": "none"
      }
    ],
    "safety_adapter_type": null,
    "settings": []
  })
}

use crate::direct::{
  valid_identity, CanonicalPayloads, DirectError, IsolatedHealth, TypedOutput, MAX_AGE_NS,
};
use serde_json::{json, Value};

/// EOS owner service adapter; a proof reference must come from the real Stop boundary.
pub trait EmergencyStopService {
  fn request_stop(&mut self, run_id: &str, reason: &str) -> Result<String, DirectError>;
}

pub struct IsolatedEstop<S: EmergencyStopService> {
  run_id: String,
  service: S,
  latest: Option<TypedOutput>,
  stopped: bool,
}

impl<S: EmergencyStopService> IsolatedEstop<S> {
  pub fn start(run_id: &str, service: S) -> Result<Self, DirectError> {
    if !valid_identity(run_id, 128) {
      return Err(DirectError("invalid run identity".into()));
    }
    Ok(Self {
      run_id: run_id.into(),
      service,
      latest: None,
      stopped: false,
    })
  }

  pub fn input(
    &mut self,
    port: &str,
    payload: &Value,
    now_ns: u64,
  ) -> Result<TypedOutput, DirectError> {
    if self.stopped || self.latest.is_some() || port != "stop" {
      return Err(DirectError("Stop input closed or undeclared".into()));
    }
    CanonicalPayloads.validate_data_payload("stop_request@v0.2", payload)?;
    if payload["run_id"] != self.run_id
      || payload["source_time_ns"]
        .as_u64()
        .is_none_or(|time| time > now_ns || now_ns - time > MAX_AGE_NS)
    {
      return Err(DirectError("Stop run or source time stale".into()));
    }
    let reason = payload["reason"]
      .as_str()
      .ok_or_else(|| DirectError("Stop reason missing".into()))?;
    let proof = self.service.request_stop(&self.run_id, reason)?;
    if !valid_identity(&proof, 128) {
      return Err(DirectError(
        "Stop service returned invalid proof reference".into(),
      ));
    }
    let output = TypedOutput {
      port: "latch",
      data_type: "stop_latch@v0.2",
      payload: json!({"run_id":self.run_id,"latched":true,"proof_ref":proof}),
    };
    CanonicalPayloads.validate_data_payload(output.data_type, &output.payload)?;
    self.latest = Some(output.clone());
    Ok(output)
  }

  pub fn read(&self) -> Option<&TypedOutput> {
    self.latest.as_ref()
  }
  pub fn health(&self) -> IsolatedHealth {
    IsolatedHealth {
      state: if self.stopped { "unavailable" } else { "ready" },
      reason: self.stopped.then_some("stopped"),
      generation: 1,
      source_time_ns: None,
    }
  }
  pub fn stop(&mut self) -> bool {
    self.stopped = true;
    true
  }
}

pub const HOST: crate::runtime::Binding = crate::runtime::Binding {
  host: crate::runtime::Host::DirectOnly,
  mock_workspace: false,
  observation_output: None,
  command_output: None,
  dispatcher_part: false,
};
