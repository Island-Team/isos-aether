//! Capability nodes own canonical inference processing; providers own only transport.
use std::{collections::BTreeMap, sync::LazyLock};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};

mod media;
pub const MAX_PAYLOAD_BYTES: usize = 24 * 1024 * 1024;

pub struct Definition {
  pub type_id: &'static str,
  pub capability: &'static str,
  pub name: &'static str,
  pub group: &'static str,
  pub frame: bool,
  frame_operation: Option<&'static str>,
  validate_request: fn(&Value, bool) -> Result<(), String>,
  validate_result: fn(&Value, &Value) -> Result<(), String>,
  request: &'static str,
  response: &'static str,
}
macro_rules! node_definition {
  ($name:literal, $group:literal, $cap:literal, $schema:literal, $frame:literal, $operation:expr, $request_check:path, $result_check:path) => {
    $crate::inference::Definition {
      type_id: concat!("eos.inference.", $group, ".", $name, "@v0.2"),
      capability: $cap,
      name: $name,
      group: $group,
      frame: $frame,
      frame_operation: $operation,
      validate_request: $request_check,
      validate_result: $result_check,
      request: include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../contract/foundation/schemas/models/",
        $schema,
        "_request.v1.json"
      )),
      response: include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../contract/foundation/schemas/models/",
        $schema,
        "_response.v1.json"
      )),
    }
  };
}
pub(crate) use node_definition;

fn accept_request(_: &Value, _: bool) -> Result<(), String> {
  Ok(())
}
fn accept_result(_: &Value, _: &Value) -> Result<(), String> {
  Ok(())
}

include!(concat!(env!("OUT_DIR"), "/inference_nodes.rs"));

pub fn definitions() -> impl Iterator<Item = &'static Definition> {
  definition_entries().into_iter()
}
pub fn definition(type_id: &str) -> Option<&'static Definition> {
  definitions().find(|definition| definition.type_id == type_id)
}

fn sample_schema() -> Value {
  crate::contracts::data_type("inference_asr_request@v0.2").expect("canonical inference sample")
    ["schema"]["properties"]["sample"]
    .clone()
}
fn schema(source: &str) -> Value {
  let root: Value = serde_json::from_str(source).expect("embedded provider schema JSON");
  fn inline(value: &Value, root: &Value) -> Value {
    if let Some(reference) = value.get("$ref").and_then(Value::as_str) {
      return inline(
        root
          .pointer(reference.strip_prefix('#').expect("local schema ref"))
          .expect("schema ref exists"),
        root,
      );
    }
    match value {
      Value::Object(fields) => Value::Object(
        fields
          .iter()
          .filter(|(key, _)| !matches!(key.as_str(), "$id" | "$schema" | "$defs"))
          .map(|(key, value)| (key.clone(), inline(value, root)))
          .collect(),
      ),
      Value::Array(values) => {
        Value::Array(values.iter().map(|value| inline(value, root)).collect())
      }
      _ => value.clone(),
    }
  }
  inline(&root, &root)
}
impl Definition {
  pub fn request_type(&self) -> String {
    format!("inference_{}_request@v0.2", self.name)
  }
  pub fn result_type(&self) -> String {
    format!("inference_{}_result@v0.2", self.name)
  }
  pub fn request_schema(&self) -> Value {
    schema(self.request)
  }
  pub fn response_schema(&self) -> Value {
    schema(self.response)
  }
}

/// Registry and runtime construction consume the same node definitions.
pub fn node_types() -> Vec<Value> {
  crate::declarations::registry()
    .metadata()
    .into_iter()
    .filter(|metadata| {
      metadata["id"]
        .as_str()
        .is_some_and(|id| crate::runtime::uses(id, crate::runtime::Host::Inference))
    })
    .collect()
}
pub fn data_types() -> Vec<Value> {
  crate::contracts::data_types("inference")
}

/// Implementations must enforce the node deadline and bound response bytes before decoding.
pub trait Provider {
  fn call(&mut self, capability: &str, request: &Value) -> Result<Value, String>;
}

static VALIDATORS: LazyLock<BTreeMap<String, jsonschema::Validator>> = LazyLock::new(|| {
  let mut validators = BTreeMap::new();
  for d in definitions() {
    validators.insert(
      d.request_type(),
      jsonschema::validator_for(&d.request_schema()).expect("request schema"),
    );
    validators.insert(
      d.result_type(),
      jsonschema::validator_for(&d.response_schema()).expect("response schema"),
    );
  }
  validators.insert(
    "sample".into(),
    jsonschema::validator_for(&sample_schema()).expect("sample schema"),
  );
  validators
});
type SourceIdentity = (String, String, String, String, String);
const MAX_SOURCES: usize = 64;

pub struct Node {
  definition: &'static Definition,
  provider_id: String,
  timeout_ms: u64,
  node_path: String,
  run_id: String,
  revision: String,
  stopped: bool,
  last_sequences: BTreeMap<SourceIdentity, u64>,
}
impl Node {
  pub fn new(
    type_id: &str,
    settings: &Value,
    node_path: &str,
    run_id: &str,
    revision: &str,
  ) -> Result<Self, String> {
    let definition = definition(type_id).ok_or("unsupported inference node")?;
    let settings = settings.as_object().ok_or("invalid inference settings")?;
    if settings
      .keys()
      .any(|key| !matches!(key.as_str(), "provider_id" | "timeout_ms"))
    {
      return Err("unknown inference setting".into());
    }
    let provider_id = settings
      .get("provider_id")
      .and_then(Value::as_str)
      .filter(|s| {
        !s.is_empty()
          && s.len() <= 128
          && s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
      })
      .ok_or("invalid provider_id")?
      .to_owned();
    let timeout_ms = match settings.get("timeout_ms") {
      Some(v) => v
        .as_u64()
        .filter(|n| (1..=1000).contains(n))
        .ok_or("invalid timeout_ms")?,
      None => 1000,
    };
    if run_id.is_empty()
      || run_id.len() > 128
      || node_path.is_empty()
      || node_path.len() > 512
      || revision.is_empty()
      || revision.len() > 128
    {
      return Err("missing node run identity".into());
    }
    Ok(Self {
      definition,
      provider_id,
      timeout_ms,
      node_path: node_path.into(),
      run_id: run_id.into(),
      revision: revision.into(),
      stopped: false,
      last_sequences: BTreeMap::new(),
    })
  }
  fn source_identity(&self, envelope: &Value, sample: &Value) -> Result<SourceIdentity, String> {
    let token = |value: &Value, max: usize| {
      value
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= max)
        .map(str::to_owned)
        .ok_or("invalid inference source identity".to_owned())
    };
    let (source_node, source_port) =
      match (envelope.get("source_node"), envelope.get("source_port")) {
        (Some(node), Some(port)) => (token(node, 512)?, token(port, 128)?),
        (None, None) => (String::new(), String::new()),
        _ => return Err("incomplete inference source identity".into()),
      };
    Ok((
      source_node,
      source_port,
      token(&envelope["port"], 128)?,
      token(&sample["clock"], 128)?,
      token(&sample["frame_id"], 128)?,
    ))
  }
  pub fn provider_id(&self) -> &str {
    &self.provider_id
  }
  pub fn timeout_ms(&self) -> u64 {
    self.timeout_ms
  }
  pub fn health(&self) -> bool {
    !self.stopped
  }
  pub fn stop(&mut self) {
    self.stopped = true;
  }
  pub fn input(
    &mut self,
    envelope: &Value,
    provider: &mut dyn Provider,
  ) -> Result<Vec<Value>, String> {
    if self.stopped {
      return Err("inference node stopped".into());
    }
    if envelope["run_id"].as_str() != Some(self.run_id.as_str())
      || envelope["revision"].as_str() != Some(self.revision.as_str())
    {
      return Err("inference run mismatch".into());
    }
    bounded(envelope)?;
    let payload = &envelope["payload"];
    let sample = &payload["sample"];
    if !VALIDATORS["sample"].is_valid(sample) {
      return Err("invalid inference source sample".into());
    }
    let sequence = sample["sequence"]
      .as_u64()
      .ok_or("invalid source sequence")?;
    let source = self.source_identity(envelope, sample)?;
    if self
      .last_sequences
      .get(&source)
      .is_some_and(|previous| sequence <= *previous)
    {
      return Err("stale inference sample".into());
    }
    if self.last_sequences.len() >= MAX_SOURCES && !self.last_sequences.contains_key(&source) {
      return Err("inference source limit exceeded".into());
    }
    let (request_id, request) = match envelope["port"].as_str() {
      Some("request") => {
        if payload.as_object().is_none_or(|o| o.len() != 3) {
          return Err("invalid request envelope".into());
        }
        let id = payload["request_id"]
          .as_str()
          .filter(|s| !s.trim().is_empty() && s.len() <= 128)
          .ok_or("invalid request_id")?;
        (id.to_owned(), payload["request"].clone())
      }
      Some("frame") if self.definition.frame => {
        if payload["encoding"] != "jpeg"
          || payload["width_px"].as_u64().is_none_or(|n| n == 0)
          || payload["height_px"].as_u64().is_none_or(|n| n == 0)
        {
          return Err("inference requires JPEG image frame".into());
        }
        let dimensions = media::jpeg(&payload["data"])?;
        if dimensions
          != (
            payload["width_px"].as_u64().unwrap(),
            payload["height_px"].as_u64().unwrap(),
          )
        {
          return Err("JPEG frame dimensions mismatch".into());
        }
        if payload.as_object().is_none_or(|object| object.len() != 5) {
          return Err("invalid image frame fields".into());
        }
        let mut request = json!({"input":{"data_b64":payload["data"],"media_type":"image/jpeg"}});
        if let Some(operation) = self.definition.frame_operation {
          request["operation"] = json!(operation);
        }
        (format!("frame:{sequence}"), request)
      }
      _ => return Err("invalid inference input port".into()),
    };
    if !VALIDATORS[&self.definition.request_type()].is_valid(&request) {
      return Err("invalid inference request".into());
    }
    if request["stream"] == true {
      return Err("streaming inference unsupported".into());
    }
    semantic(&request)?;
    (self.definition.validate_request)(&request, envelope["port"] == "frame")?;
    // Each producer and sample clock has its own sequence domain. Consume a valid
    // delivery before calling the provider so failures cannot duplicate side effects.
    self.last_sequences.insert(source, sequence);
    let result = provider
      .call(self.definition.capability, &request)
      .map_err(|_| "inference provider failed".to_owned())?;
    bounded(&result)?;
    if !VALIDATORS[&self.definition.result_type()].is_valid(&result) {
      return Err("invalid inference response".into());
    }
    semantic(&result)?;
    (self.definition.validate_result)(&request, &result)?;
    Ok(vec![
      json!({"port":"result","payload":{"sample":sample,"request_id":request_id,"capability":self.definition.capability,"provider_id":self.provider_id,"source_node":self.node_path,"run_id":self.run_id,"revision":self.revision,"result":result}}),
    ])
  }
}
fn bounded(value: &Value) -> Result<(), String> {
  if serde_json::to_vec(value)
    .map_err(|_| "invalid inference JSON")?
    .len()
    > MAX_PAYLOAD_BYTES
  {
    return Err("inference payload exceeds byte limit".into());
  }
  Ok(())
}
fn semantic(value: &Value) -> Result<(), String> {
  match value {
    Value::Object(fields) => {
      for (array, count) in [
        ("objects", "object_count"),
        ("persons", "person_count"),
        ("faces", "face_count"),
      ] {
        if let (Some(rows), Some(count)) = (value[array].as_array(), value[count].as_u64()) {
          if rows.len() as u64 != count {
            return Err("inference count mismatch".into());
          }
        }
      }
      if let Some(bbox) = value["bbox"].as_array() {
        if bbox.len() == 4
          && (bbox[0].as_f64() > bbox[2].as_f64()
            || bbox[1].as_f64() > bbox[3].as_f64()
            || bbox.iter().any(|v| v.as_f64().is_none_or(|n| n < 0.0)))
        {
          return Err("invalid inference bounding box".into());
        }
      }
      if let Some(segments) = value["segments"].as_array() {
        let mut end = 0.0;
        let mut max = 0.0_f64;
        for segment in segments {
          let start = segment["start_s"].as_f64().ok_or("invalid segment")?;
          let next = segment["end_s"].as_f64().ok_or("invalid segment")?;
          if start < end || next <= start {
            return Err("invalid inference segment ordering".into());
          }
          end = next;
          max = max.max(segment["confidence"].as_f64().unwrap_or(0.0));
        }
        if let Some(speech) = value["speech"].as_bool() {
          if speech == segments.is_empty()
            || value["probability"]
              .as_f64()
              .is_none_or(|p| (p - max).abs() > 1e-9)
          {
            return Err("inconsistent voice activity result".into());
          }
        }
      }
      for (key, child) in fields {
        if matches!(
          key.as_str(),
          "data_b64" | "reference_audio_b64" | "annotated_image"
        ) {
          let encoded = child.as_str().ok_or("invalid base64 media")?;
          if STANDARD.decode(encoded).is_err() {
            return Err("invalid base64 media".into());
          }
        }
        semantic(child)?;
      }
    }
    Value::Array(values) => {
      for child in values {
        semantic(child)?;
      }
    }
    _ => (),
  }
  Ok(())
}

#[cfg(test)]
#[path = "../../../tests/rust/aether-node/inference_unit.rs"]
mod tests;

include!(concat!(env!("OUT_DIR"), "/inference_modules.rs"));
