use crate::{NodeLogLevel, Result, Runtime, SdkError, Setup};
use serde::{Serialize, Deserialize};
use serde_json::{json, Value};
use std::{
  collections::BTreeMap,
  sync::{
    Arc, Condvar, Mutex,
    atomic::{AtomicBool, Ordering},
  },
  time::{Instant, Duration},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EndpointRole {
  Service,
  Action,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EndpointDescriptor {
  pub name: String,
  pub role: EndpointRole,
  pub input: String,
  pub output: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub feedback: Option<String>,
}
/// Operations a declaration can expose to an owner. Availability and permission
/// are resolved separately against the applied instance and live runtime.
pub fn declared_operations(definition: &Value) -> Vec<Value> {
  let roles = definition["interaction_roles"].as_array();
  let mut operations = Vec::new();
  for (direction, role, op) in [
    ("inputs", "subscriber", "pub"),
    ("outputs", "publisher", "echo"),
  ] {
    if roles.is_some_and(|roles| !roles.iter().any(|r| r == role)) {
      continue;
    }
    for port in definition[direction].as_array().into_iter().flatten() {
      if port["transport"] != "none" && port["delivery_mode"] != "declaration" {
        operations
          .push(json!({"name":port["name"],"role":role,"op":op,"data_type":port["data_type"]}));
      }
    }
  }
  for endpoint in definition["endpoints"].as_array().into_iter().flatten() {
    let verbs: &[&str] = match endpoint["role"].as_str() {
      Some("service") => &["call"],
      Some("action") => &["action_send", "action_status", "action_cancel"],
      _ => continue,
    };
    for verb in verbs {
      let mut entry = endpoint.clone();
      entry["op"] = json!(verb);
      operations.push(entry);
    }
  }
  operations
}

// Match a named port in its own direction. A service response and an action
// result can share a port. Endpoint order never determines the primary type.
fn port_types(definition: &Value, direction: &str, name: &str) -> &'static [&'static str] {
  let mut service = false;
  let mut action = direction == "inputs"
    && definition["core"] == "ei"
    && definition.get("package").is_none()
    && definition["capabilities"]
      .as_array()
      .is_some_and(|capabilities| {
        let binding = format!("action_result_binding_v1:{name}");
        capabilities.iter().any(|value| value == &binding)
      });
  for endpoint in definition["endpoints"].as_array().into_iter().flatten() {
    let linked = if direction == "inputs" {
      endpoint["input"] == name
    } else {
      endpoint["output"] == name || endpoint["feedback"] == name
    };
    if linked {
      service |= endpoint["role"] == "service";
      action |= endpoint["role"] == "action";
    }
  }
  match (action, service) {
    (true, true) => &["action", "service"],
    (true, false) => &["action"],
    (false, true) => &["service"],
    _ if direction == "inputs" => &["sub"],
    _ => &["pub"],
  }
}

/// Add communication types to a validated definition for inspection. Apply
/// this to a copy of an installed declaration, never its signed identity.
pub fn project_port_types(definition: &mut Value) {
  let declaration = definition.clone();
  for direction in ["inputs", "outputs"] {
    let Some(ports) = definition.get_mut(direction).and_then(Value::as_array_mut) else {
      continue;
    };
    for port in ports {
      let Some(name) = port["name"].as_str() else {
        continue;
      };
      let types = port_types(&declaration, direction, name);
      port["port_type"] = json!(types[0]);
      if types.len() > 1 {
        port["port_types"] = json!(types);
      }
    }
  }
}

fn validate_port_types(definition: &Value) -> Result<()> {
  for direction in ["inputs", "outputs"] {
    for port in definition[direction].as_array().into_iter().flatten() {
      if port.get("port_type").is_none() && port.get("port_types").is_none() {
        continue;
      }
      let name = port["name"].as_str().unwrap_or_default();
      let types = port_types(definition, direction, name);
      if port["port_type"] != types[0]
        || port.get("port_types") != (types.len() > 1).then(|| json!(types)).as_ref()
      {
        return Err(SdkError(format!(
          "inconsistent port type for {direction}.{name}: expected {}",
          types.join(", ")
        )));
      }
    }
  }
  Ok(())
}

/// Validate the declaration against existing ports and interaction roles on any owner.
pub fn validate_endpoints(definition: &Value) -> Result<()> {
  let Some(raw) = definition.get("endpoints") else {
    return validate_port_types(definition);
  };
  let descriptors: Vec<EndpointDescriptor> = serde_json::from_value(raw.clone())?;
  if descriptors.len() > 64 {
    return Err(SdkError("more than 64 node endpoints".into()));
  }
  let valid_name = |s: &str| {
    s.len() <= 48
      && s.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
      && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
  };
  let mut names = std::collections::BTreeSet::new();
  // Older declarations authorize the endpoint role through the node list.
  // New declarations may omit that list when all bound ports are typed.
  let legacy = definition["interaction_roles"].as_array();
  let exists = |direction: &str, name: &str| {
    definition[direction].as_array().is_some_and(|ports| {
      ports
        .iter()
        .any(|p| p["name"] == name && (legacy.is_some() || p.get("port_type").is_some()))
    })
  };
  for endpoint in descriptors {
    if !valid_name(&endpoint.name)
      || !valid_name(&endpoint.input)
      || !valid_name(&endpoint.output)
      || endpoint
        .feedback
        .as_ref()
        .is_some_and(|name| !valid_name(name))
      || !names.insert(endpoint.name.clone())
      || legacy.is_some_and(|roles| !roles.contains(&json!(endpoint.role)))
      || !exists("inputs", &endpoint.input)
      || !exists("outputs", &endpoint.output)
      || endpoint
        .feedback
        .as_ref()
        .is_some_and(|name| endpoint.role != EndpointRole::Action || !exists("outputs", name))
    {
      return Err(SdkError(format!(
        "invalid endpoint declaration: {}",
        endpoint.name
      )));
    }
  }
  validate_port_types(definition)
}
struct Feedback {
  validator: Arc<jsonschema::Validator>,
  max_bytes: usize,
  latest: Mutex<Option<Value>>,
  closed: AtomicBool,
}
#[derive(Clone)]
pub struct EndpointContext {
  feedback: Option<Arc<Feedback>>,
  cancelled_cleanly: Arc<AtomicBool>,
  cancel: Arc<AtomicBool>,
  deadline: Instant,
}
impl EndpointContext {
  pub fn feedback(&self, value: Value) -> Result<()> {
    let feedback = self
      .feedback
      .as_ref()
      .ok_or_else(|| SdkError("feedback is not declared".into()))?;
    if self.cancelled()
      || self.expired()
      || serde_json::to_vec(&value)?.len() > feedback.max_bytes
      || !feedback.validator.is_valid(&value)
    {
      return Err(SdkError("feedback rejected".into()));
    }
    let mut latest = feedback.latest.lock().unwrap();
    if feedback.closed.load(Ordering::Acquire) {
      return Err(SdkError("action has finished".into()));
    }
    *latest = Some(value);
    Ok(())
  }
  /// Return this error only after the action has honored cancellation.
  pub fn confirm_cancelled(&self) -> SdkError {
    self
      .cancelled_cleanly
      .store(self.cancelled(), Ordering::Release);
    SdkError("action cancelled".into())
  }
  pub fn cancelled(&self) -> bool {
    self.cancel.load(Ordering::Acquire)
  }
  pub fn deadline(&self) -> Instant {
    self.deadline
  }
  pub fn expired(&self) -> bool {
    Instant::now() >= self.deadline
  }
}
pub type EndpointTask = Box<dyn FnOnce(EndpointContext) -> Result<Value> + Send + 'static>;
#[derive(Clone)]
pub struct EndpointReceipt {
  id: String,
  context: EndpointContext,
  state: Arc<(Mutex<Option<Value>>, Condvar)>,
}
impl EndpointReceipt {
  fn snapshot(&self, result: &Option<Value>) -> Value {
    let status = if self.context.expired() {
      "timed_out"
    } else if self.context.cancelled() {
      "cancel_requested"
    } else {
      "running"
    };
    let mut value = result
      .clone()
      .unwrap_or_else(|| json!({"id":self.id,"status":status,"result":null}));
    if let Some(latest) = self
      .context
      .feedback
      .as_ref()
      .and_then(|f| f.latest.lock().unwrap().clone())
    {
      value["feedback"] = latest;
    }
    value
  }
  pub fn status(&self) -> Value {
    self.snapshot(&self.state.0.lock().unwrap())
  }
  pub fn wait(&self) -> Value {
    let guard = self.state.0.lock().unwrap();
    let (guard, _) = self
      .state
      .1
      .wait_timeout_while(
        guard,
        self
          .context
          .deadline
          .saturating_duration_since(Instant::now()),
        |r| r.is_none(),
      )
      .unwrap();
    guard
      .clone()
      .unwrap_or_else(|| json!({"id":self.id,"status":"timed_out","result":null}))
  }
}
struct Entry {
  name: String,
  value: Value,
  deadline_ms: u64,
  receipt: EndpointReceipt,
}
pub(crate) struct Endpoints {
  runtime: Runtime,
  setup: Arc<Setup>,
  entries: BTreeMap<String, Entry>,
}
impl Endpoints {
  pub fn new(setup: Arc<Setup>, runtime: Runtime) -> Self {
    Self {
      runtime,
      setup,
      entries: BTreeMap::new(),
    }
  }
  pub fn begin(
    &mut self,
    name: &str,
    role: EndpointRole,
    id: &str,
    value: Value,
    deadline_ms: u64,
    prepare: impl FnOnce(Value) -> Result<EndpointTask>,
  ) -> Result<EndpointReceipt> {
    let descriptor = self
      .setup
      .endpoints
      .get(name)
      .ok_or_else(|| SdkError("unknown endpoint".into()))?;
    if descriptor.role != role
      || id.is_empty()
      || id.len() > 128
      || !id
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
      || !(1..=60000).contains(&deadline_ms)
    {
      return Err(SdkError(
        "invalid endpoint identity, role or deadline".into(),
      ));
    }
    if let Some(entry) = self.entries.get(id) {
      if entry.name == name && entry.value == value && entry.deadline_ms == deadline_ms {
        return Ok(entry.receipt.clone());
      }
      return Err(SdkError("endpoint ID conflict".into()));
    }
    // Retain IDs for the run. At capacity reject new work so an old retry cannot execute twice.
    if self.entries.len() >= 1024
      || self
        .entries
        .values()
        .filter(|e| e.receipt.state.0.lock().unwrap().is_none())
        .count()
        >= 16
    {
      return Err(SdkError("endpoint capacity exhausted".into()));
    }
    let ty = &self.setup.inputs[&descriptor.input].datatype;
    if serde_json::to_vec(&value)?.len() > ty.max_bytes || !ty.validator()?.is_valid(&value) {
      return Err(SdkError("invalid endpoint input".into()));
    }
    let output = self.setup.outputs[&descriptor.output].datatype.clone();
    let validator = output.validator()?;
    let feedback = descriptor
      .feedback
      .as_ref()
      .map(|name| -> Result<_> {
        let datatype = &self.setup.outputs[name].datatype;
        Ok(Arc::new(Feedback {
          validator: datatype.validator()?,
          max_bytes: datatype.max_bytes,
          latest: Mutex::new(None),
          closed: AtomicBool::new(false),
        }))
      })
      .transpose()?;
    let context = EndpointContext {
      feedback,
      cancelled_cleanly: Arc::new(AtomicBool::new(false)),
      cancel: Arc::new(AtomicBool::new(false)),
      deadline: Instant::now() + Duration::from_millis(deadline_ms),
    };
    let receipt = EndpointReceipt {
      id: id.into(),
      context: context.clone(),
      state: Arc::new((Mutex::new(None), Condvar::new())),
    };
    let task = prepare(value.clone())?;
    let pending = receipt.clone();
    let runtime = self.runtime.clone();
    let endpoint = name.to_owned();
    std::thread::Builder::new().spawn(move || {
      let outcome = if context.cancelled() {
        let _ = context.confirm_cancelled();
        None
      } else if context.expired() {
        None
      } else {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| task(context.clone())))
          .ok()
          .and_then(Result::ok)
      };
      let mut state = pending.state.0.lock().unwrap();
      if let Some(feedback) = &context.feedback {
        let _guard = feedback.latest.lock().unwrap();
        feedback.closed.store(true, Ordering::Release);
      }
      let (status, result) = if context.expired() {
        ("timed_out", Value::Null)
      } else if let Some(result) = outcome {
        if validator.is_valid(&result)
          && serde_json::to_vec(&result).is_ok_and(|v| v.len() <= output.max_bytes)
        {
          ("succeeded", result)
        } else {
          ("failed", Value::Null)
        }
      } else if context.cancelled_cleanly.load(Ordering::Acquire) {
        ("cancelled", Value::Null)
      } else {
        ("failed", Value::Null)
      };
      *state = Some(json!({"id":pending.id,"status":status,"result":result}));
      pending.state.1.notify_all();
      drop(state);
      match status {
        "failed" => runtime.diagnostic(
          NodeLogLevel::Error,
          "node_endpoint_failed",
          "Endpoint work failed",
          Some(&endpoint),
        ),
        "timed_out" => runtime.diagnostic(
          NodeLogLevel::Warn,
          "node_endpoint_timed_out",
          "Endpoint work exceeded its deadline",
          Some(&endpoint),
        ),
        _ => {}
      }
    })?;
    self.entries.insert(
      id.into(),
      Entry {
        name: name.into(),
        value,
        deadline_ms,
        receipt: receipt.clone(),
      },
    );
    Ok(receipt)
  }
  pub fn action_state(&self, name: &str, id: &str, cancel: bool) -> Result<Value> {
    let entry = self
      .entries
      .get(id)
      .filter(|e| e.name == name && self.setup.endpoints[name].role == EndpointRole::Action)
      .ok_or_else(|| SdkError("unknown action goal".into()))?;
    let guard = entry.receipt.state.0.lock().unwrap();
    if cancel && guard.is_none() {
      entry.receipt.context.cancel.store(true, Ordering::Release)
    }
    Ok(entry.receipt.snapshot(&guard))
  }
  pub fn stop(&self) -> Result<()> {
    let limit = Instant::now() + Duration::from_secs(1);
    for entry in self.entries.values() {
      entry.receipt.context.cancel.store(true, Ordering::Release)
    }
    for entry in self.entries.values() {
      let state = &entry.receipt.state;
      let guard = state.0.lock().unwrap();
      let (guard, _) = state
        .1
        .wait_timeout_while(
          guard,
          limit.saturating_duration_since(Instant::now()),
          |r| r.is_none(),
        )
        .unwrap();
      if guard.is_none() {
        return Err(SdkError("endpoint task did not stop".into()));
      }
    }
    Ok(())
  }
}
