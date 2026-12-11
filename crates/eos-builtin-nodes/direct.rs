//! Shared direct-call host; concrete processing stays beside each node declaration.
use std::{collections::BTreeMap, sync::LazyLock};
use serde_json::Value;

#[derive(Debug)]
pub struct DirectError(pub String);
impl std::fmt::Display for DirectError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_str(&self.0)
  }
}
impl std::error::Error for DirectError {}

static PAYLOAD_VALIDATORS: LazyLock<BTreeMap<String, (u64, jsonschema::Validator)>> =
  LazyLock::new(|| {
    crate::contracts::data_types("isolated")
      .into_iter()
      .chain(crate::contracts::data_types("registry"))
      .map(|descriptor| {
        let id = descriptor["id"]
          .as_str()
          .expect("canonical datatype identity")
          .to_owned();
        let bound = descriptor["max_payload_bytes"]
          .as_u64()
          .expect("canonical payload bound");
        let validator =
          jsonschema::validator_for(&descriptor["schema"]).expect("canonical payload schema");
        (id, (bound, validator))
      })
      .collect()
  });
pub(crate) struct CanonicalPayloads;
impl CanonicalPayloads {
  pub(crate) fn validate_data_payload(&self, id: &str, payload: &Value) -> Result<(), DirectError> {
    let (bound, validator) = PAYLOAD_VALIDATORS
      .get(id)
      .ok_or_else(|| DirectError(format!("unknown data type: {id}")))?;
    let bytes = serde_json::to_vec(payload)
      .map_err(|error| DirectError(format!("invalid data payload: {error}")))?;
    if bytes.len() as u64 > *bound {
      return Err(DirectError(format!("payload exceeds bound for {id}")));
    }
    if !validator.is_valid(payload) {
      return Err(DirectError(format!("payload does not match {id}")));
    }
    Ok(())
  }
}
pub(crate) const MAX_AGE_NS: u64 = 1_000_000_000;

#[derive(Clone, Debug, PartialEq)]
pub struct TypedOutput {
  pub port: &'static str,
  pub data_type: &'static str,
  pub payload: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IsolatedHealth {
  pub state: &'static str,
  pub reason: Option<&'static str>,
  pub generation: u64,
  pub source_time_ns: Option<u64>,
}

/// The caller supplies a trusted run identity and current time. No graph setting can set either.
pub struct IsolatedNode {
  definition: &'static DirectDefinition,
  run_id: String,
  frame_id: String,
  generation: u64,
  stopped: bool,
  latest: Option<TypedOutput>,
  source_time_ns: Option<u64>,
}

pub(crate) struct DirectDefinition {
  pub declaration: fn() -> Value,
  pub input_port: &'static str,
  pub input_type: &'static str,
  pub nested_sample: bool,
  pub process: fn(&Value, &str, u64, &str) -> Result<TypedOutput, DirectError>,
}

include!(concat!(env!("OUT_DIR"), "/direct_nodes.rs"));

impl IsolatedNode {
  pub fn start(
    type_id: &str,
    run_id: &str,
    settings: &BTreeMap<String, toml::Value>,
  ) -> Result<Self, DirectError> {
    if run_id.is_empty() || run_id.len() > 128 {
      return Err(DirectError("invalid run identity".into()));
    }
    let definition = definitions()
      .into_iter()
      .find(|definition| (definition.declaration)()["id"] == type_id)
      .ok_or_else(|| DirectError("isolated implementation unavailable".into()))?;
    let allowed = &["frame_id"];
    if settings.keys().any(|key| !allowed.contains(&key.as_str())) {
      return Err(DirectError("unknown isolated node setting".into()));
    }
    let frame_id = settings
      .get("frame_id")
      .and_then(toml::Value::as_str)
      .ok_or_else(|| DirectError("frame_id setting required".into()))?;
    if !valid_identity(frame_id, 128) {
      return Err(DirectError("invalid frame_id setting".into()));
    }
    Ok(Self {
      definition,
      run_id: run_id.to_owned(),
      frame_id: frame_id.to_owned(),
      generation: 1,
      stopped: false,
      latest: None,
      source_time_ns: None,
    })
  }

  pub fn input(
    &mut self,
    port: &str,
    payload: &Value,
    now_ns: u64,
  ) -> Result<Vec<TypedOutput>, DirectError> {
    if self.stopped {
      return Err(DirectError("node stopped".into()));
    }
    let registry = CanonicalPayloads;
    let expected_port = self.definition.input_port;
    let data_type = self.definition.input_type;
    if port != expected_port {
      return Err(DirectError("undeclared input port".into()));
    }
    registry.validate_data_payload(data_type, payload)?;
    let sample = if !self.definition.nested_sample {
      payload
    } else {
      &payload["sample"]
    };
    let source_time_ns = sample["source_time_ns"]
      .as_u64()
      .ok_or_else(|| DirectError("source time missing".into()))?;
    if source_time_ns > now_ns || now_ns - source_time_ns > MAX_AGE_NS {
      return Err(DirectError("stale or future input".into()));
    }
    let frame_id = sample["frame_id"]
      .as_str()
      .ok_or_else(|| DirectError("frame missing".into()))?;
    if frame_id != self.frame_id {
      return Err(DirectError("frame mismatch".into()));
    }
    if self.definition.nested_sample && sample["clock"] != "monotonic" {
      return Err(DirectError("source clock mismatch".into()));
    }
    if self
      .source_time_ns
      .is_some_and(|last| source_time_ns <= last)
    {
      return Err(DirectError("non-increasing source time".into()));
    }
    let output = (self.definition.process)(payload, &self.run_id, source_time_ns, frame_id)?;
    registry.validate_data_payload(output.data_type, &output.payload)?;
    self.source_time_ns = Some(source_time_ns);
    self.latest = Some(output.clone());
    Ok(vec![output])
  }

  pub fn read(&self) -> Option<&TypedOutput> {
    self.latest.as_ref()
  }

  pub fn health(&self) -> IsolatedHealth {
    IsolatedHealth {
      state: if self.stopped { "unavailable" } else { "ready" },
      reason: self.stopped.then_some("stopped"),
      generation: self.generation,
      source_time_ns: self.source_time_ns,
    }
  }

  pub fn health_at(&self, now_ns: u64) -> IsolatedHealth {
    let mut health = self.health();
    if !self.stopped
      && self
        .source_time_ns
        .is_some_and(|time| time > now_ns || now_ns - time > MAX_AGE_NS)
    {
      health.state = "degraded";
      health.reason = Some("sample_stale");
    }
    health
  }

  pub fn stop(&mut self) -> bool {
    self.stopped = true;
    true
  }
}

pub(crate) fn valid_identity(value: &str, max: usize) -> bool {
  !value.is_empty()
    && value.len() <= max
    && value
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
}
