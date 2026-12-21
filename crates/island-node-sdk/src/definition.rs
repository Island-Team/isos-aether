use std::{
  collections::{BTreeMap, BTreeSet},
  sync::{Arc, LazyLock},
};
use serde::{de::DeserializeOwned, Serialize, Deserialize};
use serde_json::{json, Value};
use crate::{Host, Result, Runtime, SdkError};

/// Execution owner controls declaration defaults; it grants no runtime authority.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
  Eos,
  Isos,
}
impl Owner {
  pub fn core(self) -> &'static str {
    match self {
      Self::Eos => "eos",
      Self::Isos => "isos",
    }
  }
  pub fn inventory_format(self) -> &'static str {
    match self {
      Self::Eos => "eos.sdk.inventory.v1",
      Self::Isos => "isos.sdk.inventory.v1",
    }
  }
}

static NODE_IDL: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
  let schema: Value = serde_json::from_str(include_str!(
    "../../../contract/foundation/schemas/graph/node-type.v3.schema.json"
  ))
  .expect("embedded node IDL");
  jsonschema::validator_for(&schema).expect("valid embedded node IDL")
});
fn valid_segment(segment: &str) -> bool {
  !segment.is_empty()
    && segment
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
}

/// Explicit schemas keep the authoring crate independent of a schema derive.
/// Deserialize must agree with the schema; both checks run before callbacks.
pub trait Settings: DeserializeOwned + Send + 'static {
  fn schema() -> Value;
}

pub trait Payload: Serialize + DeserializeOwned + Send + 'static {
  fn datatype() -> Datatype;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Datatype {
  pub id: String,
  pub schema: Value,
  pub max_bytes: usize,
  pub canonical: bool,
  descriptor: Option<Value>,
}
impl Datatype {
  pub fn local(id: impl Into<String>, schema: Value, max_bytes: usize) -> Self {
    Self {
      id: id.into(),
      schema,
      max_bytes,
      canonical: false,
      descriptor: None,
    }
  }
  /// Read an already admitted descriptor. The registry checks exact equality
  /// against its canonical inventory, never writes or manufactures one.
  pub fn shared(id: impl Into<String>, schema: Value, max_bytes: usize) -> Self {
    Self {
      id: id.into(),
      schema,
      max_bytes,
      canonical: true,
      descriptor: None,
    }
  }
  /// Preserve the exact canonical descriptor, including codec and purpose.
  pub fn from_shared_descriptor(descriptor: Value) -> Result<Self> {
    Self::from_descriptor(descriptor, true)
  }
  /// Keep the package's full JSON descriptor when declaring a typed port.
  pub fn from_contributed_descriptor(descriptor: Value) -> Result<Self> {
    Self::from_descriptor(descriptor, false)
  }
  fn from_descriptor(descriptor: Value, canonical: bool) -> Result<Self> {
    let id = descriptor["id"]
      .as_str()
      .ok_or_else(|| SdkError("datatype requires id".into()))?
      .to_owned();
    let max_bytes = descriptor["max_payload_bytes"]
      .as_u64()
      .and_then(|bound| usize::try_from(bound).ok())
      .ok_or_else(|| SdkError("datatype requires byte bound".into()))?;
    if descriptor["codec"] != "json_v1"
      || descriptor["media_type"] != "application/json"
      || descriptor["purpose"].as_str().is_none_or(str::is_empty)
      || descriptor["version"].as_str().is_none_or(str::is_empty)
    {
      return Err(SdkError(
        "SDK control payload requires a complete JSON descriptor".into(),
      ));
    }
    let datatype = Self {
      id,
      schema: descriptor["schema"].clone(),
      max_bytes,
      canonical,
      descriptor: Some(descriptor),
    };
    datatype.validator()?;
    Ok(datatype)
  }
  pub fn read_shared(path: &std::path::Path) -> Result<Self> {
    use std::io::Read;
    let file =
      std::fs::File::open(path).map_err(|e| SdkError(format!("canonical descriptor read: {e}")))?;
    let mut bytes = Vec::new();
    file
      .take(1024 * 1024 + 1)
      .read_to_end(&mut bytes)
      .map_err(|e| SdkError(format!("canonical descriptor read: {e}")))?;
    if bytes.len() > 1024 * 1024 {
      return Err(SdkError("canonical descriptor exceeds 1 MiB".into()));
    }
    Self::from_shared_descriptor(serde_json::from_slice(&bytes)?)
  }
  pub fn descriptor(&self) -> Value {
    if let Some(descriptor) = &self.descriptor {
      return descriptor.clone();
    }

    {
      let (identity, version) = self.id.rsplit_once("@v").unwrap_or((&self.id, "1"));
      json!({"id":self.id,"version":version,"purpose":identity,"media_type":"application/json","codec":"json_v1","schema":self.schema,"max_payload_bytes":self.max_bytes})
    }
  }
  pub(crate) fn validator(&self) -> Result<Arc<jsonschema::Validator>> {
    let descriptor: crate::DataTypeDescriptor = serde_json::from_value(self.descriptor())?;
    if descriptor.id != self.id
      || descriptor.schema != self.schema
      || descriptor.max_payload_bytes != self.max_bytes as u64
    {
      return Err(SdkError(
        "datatype fields differ from its preserved descriptor".into(),
      ));
    }
    crate::validate_data_type_descriptor(
      &descriptor,
      if self.canonical {
        crate::DataTypeOrigin::Canonical
      } else {
        crate::DataTypeOrigin::Contributed
      },
    )?;
    if self.schema["type"] != "object" && !(self.canonical && self.schema["type"] == "string") {
      return Err(SdkError(
        "SDK payloads require an object or canonical string schema".into(),
      ));
    }
    crate::compiled_data_schema(&self.schema)
  }
}
pub(crate) fn validator(schema: &Value) -> Result<Arc<jsonschema::Validator>> {
  jsonschema::validator_for(schema)
    .map(Arc::new)
    .map_err(|e| SdkError(format!("invalid schema: {e}")))
}

/// Exact endpoint protocol identity. It is separate from the payload schema;
/// Core still admits the concrete source, destination and carrier.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortContract {
  pub owner: String,
  pub id: String,
  pub version: String,
}
/// Graph-facing endpoint options. Local Router delivery validates payloads;
/// these options never grant pool leases or authorize Dispatcher commands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortOptions {
  pub transport: String,
  pub data_class: String,
  pub required: bool,
  pub cardinality: String,
  pub contract: Option<PortContract>,
}
impl Default for PortOptions {
  fn default() -> Self {
    Self {
      transport: "in_process".into(),
      data_class: "event".into(),
      required: true,
      cardinality: "one".into(),
      contract: None,
    }
  }
}
impl PortOptions {
  fn validate(&self) -> Result<()> {
    if !["in_process", "unix_socket"].contains(&self.transport.as_str())
      || ![
        "image",
        "observation",
        "command",
        "event",
        "state",
        "opaque",
      ]
      .contains(&self.data_class.as_str())
      || !["one", "many"].contains(&self.cardinality.as_str())
    {
      return Err(SdkError(
        "unsupported port carrier, data class or cardinality".into(),
      ));
    }
    if self.contract.as_ref().is_some_and(|contract| {
      [&contract.owner, &contract.id, &contract.version]
        .iter()
        .any(|value| value.trim().is_empty())
    }) {
      return Err(SdkError(
        "port contract requires nonblank owner, id and version".into(),
      ));
    }
    Ok(())
  }
}
#[derive(Clone, Debug)]
pub struct Port {
  pub name: String,
  pub datatype: Datatype,
  pub options: PortOptions,
}
/// Owner-admitted pool dependency. This is a requirement, never a lease or a
/// promise that arbitrary mapped memory can cross an execution boundary.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoolRequirement {
  pub type_id: String,
  pub max_sample_bytes: usize,
  pub access: PoolAccess,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PoolAccess {
  Read,
  Write,
}
/// Catalog delivery intent; the owning host must admit a matching carrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliveryMode {
  Event,
  Stream,
}

const DEFERRED_INPUT_PREFIX: &str = "eos_sdk_deferred_input_v1_";

/// Catalog capability identifying a particular asynchronous event input.
pub fn deferred_input_capability(name: &str) -> String {
  format!("{DEFERRED_INPUT_PREFIX}{name}")
}
impl DeliveryMode {
  fn as_str(self) -> &'static str {
    match self {
      Self::Event => "event",
      Self::Stream => "stream",
    }
  }
}
#[derive(Default)]
pub struct Setup {
  pub(crate) endpoints: BTreeMap<String, crate::EndpointDescriptor>,
  pub(crate) dispatcher_receipt: Option<String>,
  input_descriptions: BTreeMap<String, String>,
  output_descriptions: BTreeMap<String, String>,
  input_delivery: BTreeMap<String, DeliveryMode>,
  output_delivery: BTreeMap<String, DeliveryMode>,
  deferred_inputs: BTreeSet<String>,
  pub(crate) pools: BTreeMap<String, PoolRequirement>,
  pub(crate) inputs: BTreeMap<String, Port>,
  pub(crate) outputs: BTreeMap<String, Port>,
}
impl Setup {
  pub fn endpoint(
    &mut self,
    name: &str,
    role: crate::EndpointRole,
    input: &str,
    output: &str,
  ) -> Result<()> {
    Self::require_port(&self.inputs, input)?;
    Self::require_port(&self.outputs, output)?;
    if !valid_segment(name) || self.endpoints.contains_key(name) {
      return Err(SdkError("invalid or duplicate endpoint".into()));
    }
    self.endpoints.insert(
      name.into(),
      crate::EndpointDescriptor {
        name: name.into(),
        role,
        input: input.into(),
        output: output.into(),
        feedback: None,
      },
    );
    Ok(())
  }
  pub fn action_feedback(&mut self, name: &str, port: &str) -> Result<()> {
    Self::require_port(&self.outputs, port)?;
    let endpoint = self
      .endpoints
      .get_mut(name)
      .filter(|e| e.role == crate::EndpointRole::Action && e.feedback.is_none())
      .ok_or_else(|| SdkError("unknown action or duplicate feedback".into()))?;
    endpoint.feedback = Some(port.into());
    Ok(())
  }
  /// Declare a deferred Dispatcher capability and its actual admission receipt output.
  pub fn dispatcher(&mut self, receipt_output: &str) -> Result<()> {
    Self::require_port(&self.outputs, receipt_output)?;
    if self.dispatcher_receipt.is_some() {
      return Err(SdkError("duplicate Dispatcher requirement".into()));
    }
    self.dispatcher_receipt = Some(receipt_output.into());
    Ok(())
  }
  pub fn input_description(&mut self, name: &str, description: &str) -> Result<()> {
    Self::require_port(&self.inputs, name)?;
    self
      .input_descriptions
      .insert(name.into(), description.into());
    Ok(())
  }
  pub fn output_description(&mut self, name: &str, description: &str) -> Result<()> {
    Self::require_port(&self.outputs, name)?;
    self
      .output_descriptions
      .insert(name.into(), description.into());
    Ok(())
  }
  pub fn input_delivery(&mut self, name: &str, delivery: DeliveryMode) -> Result<()> {
    Self::require_port(&self.inputs, name)?;
    self.input_delivery.insert(name.into(), delivery);
    Ok(())
  }
  pub fn output_delivery(&mut self, name: &str, delivery: DeliveryMode) -> Result<()> {
    Self::require_port(&self.outputs, name)?;
    self.output_delivery.insert(name.into(), delivery);
    Ok(())
  }
  fn require_port(ports: &BTreeMap<String, Port>, name: &str) -> Result<()> {
    if !ports.contains_key(name) {
      return Err(SdkError(format!("unknown declared port: {name}")));
    }
    Ok(())
  }
  pub fn pool(&mut self, name: &str, requirement: PoolRequirement) -> Result<()> {
    if name.is_empty()
      || requirement.type_id.is_empty()
      || requirement.max_sample_bytes == 0
      || self.pools.contains_key(name)
    {
      return Err(SdkError("invalid or duplicate pool requirement".into()));
    }
    self.pools.insert(name.into(), requirement);
    Ok(())
  }
  pub fn input<P: Payload>(&mut self, name: &str) -> Result<()> {
    self.input_with::<P>(name, PortOptions::default())
  }
  pub fn input_with<P: Payload>(&mut self, name: &str, options: PortOptions) -> Result<()> {
    Self::add(&mut self.inputs, name, P::datatype(), options)
  }
  /// Declare a local event input whose callback queues work and returns
  /// without publishing. Its results are emitted through `Node::poll` by a
  /// poll-capable built-in EOS software node.
  pub fn deferred_input<P: Payload>(&mut self, name: &str) -> Result<()> {
    self.deferred_input_with::<P>(name, PortOptions::default())
  }
  pub fn deferred_input_with<P: Payload>(
    &mut self,
    name: &str,
    options: PortOptions,
  ) -> Result<()> {
    if options.transport != "in_process"
      || !matches!(
        options.data_class.as_str(),
        "event" | "state" | "observation"
      )
    {
      return Err(SdkError(
        "deferred input requires a local nonphysical event port".into(),
      ));
    }
    self.input_with::<P>(name, options)?;
    self.deferred_inputs.insert(name.into());
    Ok(())
  }
  pub fn output<P: Payload>(&mut self, name: &str) -> Result<()> {
    self.output_with::<P>(name, PortOptions::default())
  }
  pub fn output_with<P: Payload>(&mut self, name: &str, options: PortOptions) -> Result<()> {
    Self::add(&mut self.outputs, name, P::datatype(), options)
  }
  /// Declare the existing owner-admitted Unix-socket bridge explicitly.
  pub fn bridge_input<P: Payload>(&mut self, name: &str) -> Result<()> {
    self.input_with::<P>(
      name,
      PortOptions {
        transport: "unix_socket".into(),
        ..PortOptions::default()
      },
    )
  }
  pub fn bridge_output<P: Payload>(&mut self, name: &str) -> Result<()> {
    self.output_with::<P>(
      name,
      PortOptions {
        transport: "unix_socket".into(),
        ..PortOptions::default()
      },
    )
  }
  fn add(
    ports: &mut BTreeMap<String, Port>,
    name: &str,
    datatype: Datatype,
    options: PortOptions,
  ) -> Result<()> {
    options.validate()?;
    if name.is_empty()
      || !name
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
      || ports.contains_key(name)
    {
      return Err(SdkError(format!("invalid or duplicate port: {name}")));
    }
    datatype.validator()?;
    ports.insert(
      name.into(),
      Port {
        name: name.into(),
        datatype,
        options,
      },
    );
    Ok(())
  }
}
/// Declaration runs without constructing the node. Resource acquisition belongs
/// in start; stop must release resources before returning success.
pub trait Node: Send + Sized + 'static {
  type Settings: Settings;
  fn metadata() -> Value;
  fn declare(setup: &mut Setup) -> Result<()>;
  fn create(settings: Self::Settings, runtime: Runtime) -> Result<Self>;
  fn start(&mut self) -> Result<()> {
    Ok(())
  }
  fn input(&mut self, port: &str, value: Value) -> Result<()>;
  /// Poll node-owned asynchronous work on the synchronous host callback lane.
  /// An EOS node opts in with `eos_sdk_poll_v1`, emits only during the
  /// callback, and returns true while more polling is needed. Poll must not
  /// block. The host re-arms polling after start or successful input.
  fn poll(&mut self) -> Result<bool> {
    Ok(false)
  }
  /// Return true only after the node is safe to accept fresh input after an
  /// error on this port. The failed input is never replayed. The default fences.
  fn recover_input(&mut self, _port: &str) -> bool {
    false
  }
  /// Prepare independent cooperative work. Blocking work belongs in the returned task.
  fn endpoint(&mut self, _name: &str, _value: Value) -> Result<crate::EndpointTask> {
    Err(SdkError("endpoint handler unavailable".into()))
  }
  fn stop(&mut self) -> Result<()> {
    Ok(())
  }
}
type Factory = Arc<dyn Fn(Value, Runtime) -> Result<Host> + Send + Sync>;
#[derive(Clone)]
pub struct CompiledNode {
  metadata: Value,
  pub(crate) setup: Arc<Setup>,
  settings_schema: Value,
  factory: Option<Factory>,
}
impl CompiledNode {
  /// Metadata-only declarations preserve gated/direct-library catalog entries.
  /// They cannot be started through the SDK host.
  pub fn declaration(mut metadata: Value) -> Result<Self> {
    if let Some(alias) = metadata.get("type_id").cloned() {
      if metadata.get("id").is_some_and(|id| id != &alias) {
        return Err(SdkError("conflicting id and type_id".into()));
      }
      if let Some(object) = metadata.as_object_mut() {
        object.remove("type_id");
        object.insert("id".into(), alias);
      }
    }
    let id = metadata
      .get("type_id")
      .or_else(|| metadata.get("id"))
      .and_then(Value::as_str);
    if !metadata.is_object() || id.is_none_or(str::is_empty) {
      return Err(SdkError(
        "node declaration requires an id or type_id".into(),
      ));
    }
    Ok(Self {
      metadata,
      setup: Arc::new(Setup::default()),
      settings_schema: json!({"type":"object"}),
      factory: None,
    })
  }
  pub fn compile<N: Node>() -> Result<Self> {
    Self::compile_for::<N>(Owner::Eos)
  }
  /// Compile for a supported owner without changing that owner's admission authority.
  pub fn compile_for<N: Node>(owner: Owner) -> Result<Self> {
    let core = owner.core();
    let mut compiled = Self::declaration(N::metadata())?;
    let mut setup = Setup::default();
    N::declare(&mut setup)?;
    let settings_schema = N::Settings::schema();
    let settings_validator = validator(&settings_schema)?;
    let ports = |ports: &BTreeMap<String, Port>,
                 descriptions: &BTreeMap<String, String>,
                 delivery: &BTreeMap<String, DeliveryMode>| {
      ports
        .values()
        .map(|port| {
          let descriptor = port.datatype.descriptor();
          json!({
            "name":port.name,"description":descriptions.get(&port.name).unwrap_or(&port.name),"data_type":port.datatype.id,
            "required":port.options.required,"cardinality":port.options.cardinality,"transport":port.options.transport,
            "delivery_mode":delivery.get(&port.name).copied().unwrap_or(DeliveryMode::Event).as_str(),"data_class":port.options.data_class,
            "contract":port.options.contract.as_ref().map(|contract|json!(contract)).unwrap_or_else(||json!({"owner":core,"id":port.datatype.id,"version":descriptor["version"]}))
          })
        })
        .collect::<Vec<_>>()
    };
    compiled.settings_schema = settings_schema.clone();
    compiled.metadata["settings"] = json!(catalog_settings(&settings_schema)?);
    compiled.metadata["inputs"] = json!(ports(
      &setup.inputs,
      &setup.input_descriptions,
      &setup.input_delivery
    ));
    compiled.metadata["outputs"] = json!(ports(
      &setup.outputs,
      &setup.output_descriptions,
      &setup.output_delivery
    ));
    if compiled.metadata.get("endpoints").is_some() {
      return Err(SdkError(
        "executable endpoints must be declared with Setup::endpoint".into(),
      ));
    }
    if !setup.endpoints.is_empty() {
      compiled.metadata["endpoints"] = json!(setup.endpoints.values().collect::<Vec<_>>());
    }
    let id = compiled.id().to_owned();
    let segments: Vec<_> = id.split('.').collect();
    for (key, value) in [
      ("core", json!(core)),
      ("layer", json!(segments.get(1).unwrap_or(&"custom"))),
      ("group", json!(segments.get(2).unwrap_or(&"custom"))),
      ("kind", json!("software")),
      ("lifecycle", json!("internal")),
      ("description", json!(id)),
      ("capabilities", json!([])),
      ("implementation", json!({"kind":"built_in"})),
    ] {
      compiled
        .metadata
        .as_object_mut()
        .expect("metadata object")
        .entry(key)
        .or_insert(value);
    }
    if !(compiled.metadata["kind"] == "software"
      || (owner == Owner::Isos && compiled.metadata["kind"] == "ui"))
      || compiled.metadata["lifecycle"] != "internal"
    {
      return Err(SdkError("ordinary executable SDK nodes require software kind and internal lifecycle; specialized hosts use declaration-only metadata".into()));
    }
    let metadata = &compiled.metadata;
    let layer = metadata["layer"].as_str().unwrap_or("");
    let group = metadata["group"].as_str().unwrap_or("");
    let prefix = format!("{core}.{layer}.{group}.");
    if metadata["core"] != core
      || !valid_segment(layer)
      || !valid_segment(group)
      || !id
        .strip_prefix(&prefix)
        .and_then(|name| name.strip_suffix("@v0.2"))
        .is_some_and(valid_segment)
    {
      return Err(SdkError(format!(
        "node identity must match {core} core/layer/group and current @v0.2 contract"
      )));
    }
    let socket_ports = |ports: &BTreeMap<String, Port>| {
      ports
        .values()
        .filter(|port| port.options.transport == "unix_socket")
        .map(|port| port.name.clone())
        .collect::<Vec<_>>()
    };
    let bridge_inputs = socket_ports(&setup.inputs);
    let bridge_outputs = socket_ports(&setup.outputs);
    let is_software = compiled.metadata["kind"] == "software";
    let built_in_sdk = owner == Owner::Eos
      && is_software
      && compiled.metadata["implementation"]["kind"] == "built_in";
    let capabilities = compiled.metadata["capabilities"]
      .as_array_mut()
      .ok_or_else(|| SdkError("capabilities must be an array".into()))?;
    if owner == Owner::Eos && is_software && !capabilities.contains(&json!("eos_sdk_sync_v1")) {
      capabilities.push(json!("eos_sdk_sync_v1"));
    }
    if capabilities.iter().any(|capability| {
      capability
        .as_str()
        .is_some_and(|capability| capability.starts_with(DEFERRED_INPUT_PREFIX))
    }) {
      return Err(SdkError(
        "deferred input capabilities must be declared with Setup::deferred_input".into(),
      ));
    }
    if !setup.deferred_inputs.is_empty() {
      if !built_in_sdk
        || !capabilities.contains(&json!("eos_sdk_poll_v1"))
        || setup.deferred_inputs.iter().any(|name| {
          setup
            .input_delivery
            .get(name)
            .is_some_and(|delivery| *delivery != DeliveryMode::Event)
        })
      {
        return Err(SdkError(
          "deferred input requires a poll-capable built-in EOS software event node".into(),
        ));
      }
      capabilities.extend(
        setup
          .deferred_inputs
          .iter()
          .map(|name| json!(deferred_input_capability(name))),
      );
    }
    if !bridge_inputs.is_empty() || !bridge_outputs.is_empty() {
      if !capabilities.contains(&json!("bridge")) {
        capabilities.push(json!("bridge"));
      }
      if owner == Owner::Eos
        && is_software
        && !capabilities.contains(&json!("peer_event_bridge_v1"))
      {
        capabilities.push(json!("peer_event_bridge_v1"));
      }
      let bridge = json!({"adapter":"unix_socket","inputs":bridge_inputs,"outputs":bridge_outputs});
      if compiled
        .metadata
        .get("bridge")
        .is_some_and(|existing| existing != &bridge)
      {
        return Err(SdkError(
          "bridge metadata disagrees with authored ports".into(),
        ));
      }
      compiled.metadata["bridge"] = bridge;
    } else if compiled.metadata.get("bridge").is_some() {
      return Err(SdkError(
        "bridge metadata requires authored socket ports".into(),
      ));
    }
    let mut types = BTreeMap::new();
    for port in setup.inputs.values().chain(setup.outputs.values()) {
      if let Some(previous) = types.insert(port.datatype.id.clone(), port.datatype.clone()) {
        if previous != port.datatype {
          return Err(SdkError("conflicting node-local datatype".into()));
        }
      }
    }
    crate::project_port_types(&mut compiled.metadata);
    crate::validate_endpoints(&compiled.metadata)?;
    NODE_IDL
      .validate(&compiled.metadata)
      .map_err(|error| SdkError(format!("compiled node violates shared IDL: {error}")))?;
    compiled.setup = Arc::new(setup);
    let declared = Arc::clone(&compiled.setup);
    compiled.factory = Some(Arc::new(move |settings, runtime| {
      let settings = settings_defaults(settings, &settings_schema);
      settings_validator
        .validate(&settings)
        .map_err(|e| SdkError(format!("settings rejected: {e}")))?;
      let settings = serde_json::from_value(settings)?;
      runtime.validate(&declared)?;
      // A constructor may retain a publisher before failing or panicking. Fence
      // those clones on every unsuccessful exit, including unwinding.
      struct ConstructionFence(Runtime, bool);
      impl Drop for ConstructionFence {
        fn drop(&mut self) {
          if !self.1 {
            self.0.stop();
          }
        }
      }
      let mut fence = ConstructionFence(runtime.clone(), false);
      let node = N::create(settings, runtime.clone()).inspect_err(|_| {
        runtime.diagnostic(
          crate::NodeLogLevel::Error,
          "node_create_failed",
          "Node construction failed",
          None,
        );
      })?;
      let host = Host::new(node, runtime, Arc::clone(&declared));
      fence.1 = true;
      Ok(host)
    }));
    Ok(compiled)
  }
  /// Whether construction requires an explicitly owner-injected pool capability.
  pub fn requires_pools(&self) -> bool {
    !self.setup.pools.is_empty()
  }
  pub fn id(&self) -> &str {
    self
      .metadata
      .get("type_id")
      .or_else(|| self.metadata.get("id"))
      .and_then(Value::as_str)
      .expect("validated identity")
  }
  /// Package-local descriptors; canonical references remain registry-owned.
  pub fn local_datatypes(&self) -> Vec<Value> {
    let types: BTreeMap<_, _> = self
      .setup
      .inputs
      .values()
      .chain(self.setup.outputs.values())
      .filter(|p| !p.datatype.canonical)
      .map(|p| (p.datatype.id.clone(), p.datatype.descriptor()))
      .collect();
    types.into_values().collect()
  }
  pub fn inventory(&self) -> Value {
    let types: BTreeMap<_, _> = self
      .setup
      .inputs
      .values()
      .chain(self.setup.outputs.values())
      .map(|p| (p.datatype.id.clone(), p.datatype.descriptor()))
      .collect();
    json!({"node_type":self.metadata,"settings_schema":self.settings_schema,"pool_requirements":self.setup.pools,"data_types":types.values().collect::<Vec<_>>()})
  }
  pub fn metadata(&self) -> &Value {
    &self.metadata
  }
  pub fn inputs(&self) -> impl Iterator<Item = &Port> {
    self.setup.inputs.values()
  }
  pub fn deferred_inputs(&self) -> &BTreeSet<String> {
    &self.setup.deferred_inputs
  }
  pub fn outputs(&self) -> impl Iterator<Item = &Port> {
    self.setup.outputs.values()
  }
  pub fn dispatcher_receipt(&self) -> Option<&str> {
    self.setup.dispatcher_receipt.as_deref()
  }
  pub fn pool_requirements(&self) -> &BTreeMap<String, PoolRequirement> {
    &self.setup.pools
  }
  pub fn settings_schema(&self) -> &Value {
    &self.settings_schema
  }
  pub fn validate_settings(&self, settings: &Value) -> Result<()> {
    self.resolve_settings(settings).map(|_| ())
  }
  /// Resolve the declaration's defaults and validate effective owner settings.
  pub fn resolve_settings(&self, settings: &Value) -> Result<Value> {
    let effective = settings_defaults(settings.clone(), &self.settings_schema);
    validator(&self.settings_schema)?
      .validate(&effective)
      .map_err(|e| SdkError(format!("settings rejected: {e}")))?;
    Ok(effective)
  }
  pub fn executable(&self) -> bool {
    self.factory.is_some()
  }
  pub fn instantiate(&self, settings: Value, runtime: Runtime) -> Result<Host> {
    self
      .factory
      .as_ref()
      .ok_or_else(|| SdkError("metadata-only node has no SDK factory".into()))?(
      settings, runtime
    )
  }
}
#[derive(Default)]
pub struct Registry {
  nodes: BTreeMap<String, CompiledNode>,
  types: crate::DataTypeRegistry,
}
impl Registry {
  pub fn new() -> Self {
    Self::default()
  }
  pub fn with_canonical(types: impl IntoIterator<Item = Datatype>) -> Result<Self> {
    let mut registry = Self::new();
    for mut datatype in types {
      datatype.validator()?;
      datatype.canonical = true;
      registry.types.insert(
        serde_json::from_value(datatype.descriptor())?,
        crate::DataTypeOrigin::Canonical,
      )?;
    }
    Ok(registry)
  }
  pub fn insert(&mut self, node: CompiledNode) -> Result<()> {
    if self.nodes.contains_key(node.id()) {
      return Err(SdkError(format!("duplicate node: {}", node.id())));
    }
    let mut types = self.types.clone();
    for port in node
      .setup
      .inputs
      .values()
      .chain(node.setup.outputs.values())
    {
      let datatype = &port.datatype;
      let origin = if datatype.canonical {
        crate::DataTypeOrigin::Canonical
      } else {
        crate::DataTypeOrigin::Contributed
      };
      if datatype.canonical && types.origin(&datatype.id) != Some(crate::DataTypeOrigin::Canonical)
      {
        return Err(SdkError(format!(
          "unknown canonical datatype: {}",
          datatype.id
        )));
      }
      types.insert(serde_json::from_value(datatype.descriptor())?, origin)?;
    }
    self.types = types;
    self.nodes.insert(node.id().into(), node);
    Ok(())
  }
  pub fn get(&self, id: &str) -> Option<&CompiledNode> {
    self.nodes.get(id)
  }
  pub fn inventory(&self) -> Vec<Value> {
    self.nodes.values().map(CompiledNode::inventory).collect()
  }
  pub fn metadata(&self) -> Vec<Value> {
    self.nodes.values().map(|n| n.metadata.clone()).collect()
  }
}

fn catalog_settings(schema: &Value) -> Result<Vec<Value>> {
  if schema["type"] != "object" || schema.get("additionalProperties") != Some(&json!(false)) {
    return Err(SdkError("settings require a closed object schema".into()));
  }
  let allowed = [
    "type",
    "properties",
    "required",
    "additionalProperties",
    "description",
    "title",
    "$schema",
  ];
  if schema
    .as_object()
    .is_none_or(|object| object.keys().any(|key| !allowed.contains(&key.as_str())))
  {
    return Err(SdkError("unsupported root settings constraints".into()));
  }
  let empty = serde_json::Map::new();
  let properties = schema
    .get("properties")
    .and_then(Value::as_object)
    .unwrap_or(&empty);
  let required = schema
    .get("required")
    .and_then(Value::as_array)
    .cloned()
    .unwrap_or_default();
  if required.iter().any(|name| {
    name
      .as_str()
      .is_none_or(|name| !properties.contains_key(name))
  }) {
    return Err(SdkError("required setting has no declared property".into()));
  }
  let mut fields = Vec::new();
  for (name, property) in properties {
    if !valid_segment(name) {
      return Err(SdkError("invalid setting name".into()));
    }
    let kind = match property["type"].as_str() {
      Some("string") => "string",
      Some("integer") if property["minimum"].as_i64().is_some_and(|n| n >= 1) => "positive_integer",
      Some("integer") if property["minimum"].as_i64().is_some_and(|n| n >= 0) => {
        "nonnegative_integer"
      }
      Some("object") => "object",
      Some("array") if property["items"]["type"] == "string" => "string_array",
      Some("array") if property["items"]["type"] == "object" => "object_array",
      _ => {
        return Err(SdkError(format!(
          "setting {name} cannot be represented by the node catalog"
        )));
      }
    };
    let mut allowed = vec!["type", "description", "title", "default"];
    match kind {
      "string" => allowed.push("enum"),
      "positive_integer" | "nonnegative_integer" => allowed.extend(["minimum", "maximum"]),
      "string_array" | "object_array" => allowed.extend(["items", "minItems", "maxItems"]),
      _ => {}
    }
    if property
      .as_object()
      .is_none_or(|object| object.keys().any(|key| !allowed.contains(&key.as_str())))
    {
      return Err(SdkError(format!(
        "setting {name} has unsupported catalog constraints"
      )));
    }
    if kind == "string_array"
      && (property.get("minItems").is_some() || property.get("maxItems").is_some())
    {
      return Err(SdkError(
        "string array entry bounds cannot be represented".into(),
      ));
    }
    if kind == "object_array"
      && property["maxItems"]
        .as_u64()
        .is_none_or(|bound| bound > 256)
    {
      return Err(SdkError(
        "object array settings require maxItems <= 256".into(),
      ));
    }
    if kind == "string_array"
      && property["items"]
        .as_object()
        .is_none_or(|items| items.len() != 1)
    {
      return Err(SdkError(
        "string array item constraints cannot be represented".into(),
      ));
    }
    for bound in ["minimum", "maximum"] {
      if property
        .get(bound)
        .is_some_and(|value| value.as_i64().is_none())
      {
        return Err(SdkError(
          "catalog integer bounds must fit signed 64 bits".into(),
        ));
      }
    }
    let mut field = json!({"name":name,"description":name,"data_type":kind,"required":required.contains(&json!(name))});
    for (source, destination) in [
      ("description", "description"),
      ("default", "default"),
      ("minimum", "min"),
      ("maximum", "max"),
      ("minItems", "min_items"),
      ("maxItems", "max_items"),
    ] {
      if let Some(value) = property.get(source) {
        field[destination] = value.clone();
      }
    }
    if let Some(default) = property.get("default") {
      validator(property)?
        .validate(default)
        .map_err(|e| SdkError(format!("invalid setting default: {e}")))?;
      if !toml_value(default) {
        return Err(SdkError(
          "setting defaults must be representable by TOML".into(),
        ));
      }
    }
    if let Some(choices) = property.get("enum") {
      if kind != "string"
        || choices
          .as_array()
          .is_none_or(|values| values.iter().any(|value| !value.is_string()))
      {
        return Err(SdkError("catalog choices require strings".into()));
      }
      field["choices"] = choices.clone();
    }
    if kind == "object_array" {
      field["items_schema"] = property["items"].clone();
    }
    fields.push(field);
  }
  Ok(fields)
}
fn toml_value(value: &Value) -> bool {
  match value {
    Value::Null => false,
    Value::Number(number) => number.as_i64().is_some() || number.is_f64(),
    Value::Array(values) => values.iter().all(toml_value),
    Value::Object(values) => values.values().all(toml_value),
    _ => true,
  }
}
fn settings_defaults(mut settings: Value, schema: &Value) -> Value {
  if let (Some(object), Some(properties)) =
    (settings.as_object_mut(), schema["properties"].as_object())
  {
    for (name, property) in properties {
      if let Some(default) = property.get("default") {
        object
          .entry(name.clone())
          .or_insert_with(|| default.clone());
      }
    }
  }
  settings
}
