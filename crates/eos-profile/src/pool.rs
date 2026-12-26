//! Apply-time resource declarations. Storage and lease enforcement belong to the EOS broker.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use crate::{DataClass, NodeTypeRegistry, Profile, ProfileError};

pub const MAX_EOS_POOL_BYTES: u64 = 1024 * 1024 * 1024;
pub fn default_budget() -> u64 {
  MAX_EOS_POOL_BYTES
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PoolKind {
  Status,
  Vision,
  PointCloud,
  Custom,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PoolAccess {
  #[default]
  Auto,
  Borrow,
  Copy,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PoolSelection {
  #[default]
  Latest,
  Newer,
  History,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PoolHistory {
  #[serde(default)]
  pub max_samples: u32,
  #[serde(default)]
  pub max_bytes: u64,
  #[serde(default)]
  pub max_age_ms: u64,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PoolDefinition {
  pub kind: PoolKind,
  pub source_node: String,
  pub source_port: String,
  pub type_id: String,
  pub max_sample_bytes: u64,
  pub capacity_bytes: u64,
  #[serde(default)]
  pub history: PoolHistory,
  #[serde(default = "default_age")]
  pub max_age_ms: u64,
  #[serde(default)]
  pub require_source_age: bool,
}
fn default_age() -> u64 {
  1000
}
fn default_lease() -> u64 {
  100
}
fn default_handles() -> u32 {
  1
}
fn default_bytes() -> u64 {
  24 * 1024 * 1024
}
fn default_waiters() -> u32 {
  1
}
fn default_grace() -> u64 {
  100
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceBinding {
  pub pool: String,
  #[serde(default)]
  pub access: PoolAccess,
  #[serde(default)]
  pub selection: PoolSelection,
  #[serde(default = "default_age")]
  pub max_age_ms: u64,
  #[serde(default = "default_lease")]
  pub lease_ms: u64,
  #[serde(default)]
  pub timeout_ms: u64,
  #[serde(default = "default_bytes")]
  pub max_borrowed_bytes: u64,
  #[serde(default = "default_handles")]
  pub max_handles: u32,
  #[serde(default = "default_bytes")]
  pub max_copy_bytes: u64,
  #[serde(default = "default_handles")]
  pub max_copy_handles: u32,
  #[serde(default = "default_handles")]
  pub max_tasks: u32,
  #[serde(default = "default_waiters")]
  pub max_waiters: u32,
  #[serde(default = "default_grace")]
  pub release_grace_ms: u64,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub max_rate_hz: Option<f64>,
}
impl ResourceBinding {
  pub fn latest(pool: impl Into<String>) -> Self {
    Self {
      pool: pool.into(),
      access: PoolAccess::Auto,
      selection: PoolSelection::Latest,
      max_age_ms: default_age(),
      lease_ms: default_lease(),
      timeout_ms: 0,
      max_borrowed_bytes: default_bytes(),
      max_handles: 1,
      max_copy_bytes: default_bytes(),
      max_copy_handles: 1,
      max_tasks: 1,
      max_waiters: 1,
      release_grace_ms: default_grace(),
      max_rate_hz: None,
    }
  }
}
pub use eos_builtin_nodes::pool::ingest::WRITER_TYPE as INGEST_TYPE;
pub fn is_ingest(node_type: &str) -> bool {
  eos_builtin_nodes::declarations::registry()
    .get(node_type)
    .is_some_and(|node| {
      let host = &node.metadata()["implementation"];
      host["kind"] == "host_pool" && host["interface"] == "pool_ingest" && host["version"] == "1"
    })
}
/// A writer has exactly one graph-selected source; it copies the complete port contract.
pub fn ingest_ports(
  profile: &Profile,
  node: &crate::NodeProfile,
  registry: &NodeTypeRegistry,
) -> Result<(Vec<crate::Port>, Vec<crate::Port>), ProfileError> {
  fn resolve(
    profile: &Profile,
    node: &crate::NodeProfile,
    registry: &NodeTypeRegistry,
    active: &mut BTreeSet<String>,
  ) -> Result<crate::Port, ProfileError> {
    if !active.insert(node.path().into()) {
      return Err(fail("ingest dependency cycle"));
    }
    if node.inputs.len() != 1 || !node.inputs.contains_key("data") || !node.resources.is_empty() {
      return Err(fail(
        "ingest requires exactly one data input and no resources",
      ));
    }
    let sources = node.inputs["data"].values();
    if sources.len() != 1 {
      return Err(fail("ingest requires exactly one source"));
    }
    let source = &sources[0];
    let producer = profile
      .node(&source.node)
      .ok_or_else(|| fail("missing ingest source"))?;
    if !producer.path().starts_with("eos/") {
      return Err(fail("ingest source must belong to EOS"));
    }
    let output = if is_ingest(&producer.node_type) {
      if source.output != "data" {
        return Err(fail("unknown ingest output"));
      }
      resolve(profile, producer, registry, active)?
    } else {
      profile
        .effective_ports(producer, registry)?
        .1
        .into_iter()
        .find(|port| port.name == source.output)
        .ok_or_else(|| fail("unknown ingest source output"))?
    };
    if !matches!(
      output.data_class,
      Some(DataClass::Image | DataClass::Observation | DataClass::State | DataClass::Event)
    ) || output.transport != Some(crate::PortTransport::InProcess)
      || output.delivery_mode == crate::DeliveryMode::Declaration
      || registry.data_type(output.data_type.id()).is_none()
    {
      return Err(fail(
        "ingest requires registered in-process non-command data",
      ));
    }
    active.remove(node.path());
    Ok(output)
  }
  let mut output = resolve(profile, node, registry, &mut BTreeSet::new())?;
  output.name = "data".into();
  output.cardinality = crate::PortCardinality::One;
  output.required = false;
  let mut input = output.clone();
  input.required = true;
  Ok((vec![input], vec![output]))
}

/// Exact data type consumed by a declared resource; arbitrary blob bindings are not admitted.
pub fn resource_type(node_type: &str, resource: &str) -> Option<&'static str> {
  if resource == "frame"
    && eos_builtin_nodes::inference::definition(node_type).is_some_and(|d| d.frame)
  {
    return Some("image_frame@v0.2");
  }
  if resource == "data" {
    return export_type(node_type);
  }
  None
}
pub fn is_image_snapshot(node_type: &str) -> bool {
  eos_builtin_nodes::pool::exports_port(node_type, "frame", "image_frame@v0.2")
}
pub fn export_type(node_type: &str) -> Option<&'static str> {
  if is_image_snapshot(node_type) {
    return Some("image_frame@v0.2");
  }
  eos_builtin_nodes::pool::export_type(node_type)
}
/// Host export contributions are exact typed declarations, never executable package code.
pub fn is_snapshot(node_type: &str) -> bool {
  eos_builtin_nodes::pool::exports_port(node_type, "snapshot", "robot_snapshot@v0.1")
}
pub fn is_export_definition(definition: &crate::NodeType) -> bool {
  if is_snapshot(&definition.id) {
    return true;
  }
  export_type(&definition.id).is_some()
    || (definition.core == "eos"
      && definition.layer == "pool"
      && definition.group == "custom"
      && definition.kind == crate::NodeKind::Software
      && definition.lifecycle == crate::Lifecycle::Internal
      && definition.inputs.is_empty()
      && definition.outputs.len() == 1
      && definition.outputs[0].name == "data"
      && definition.outputs[0].transport == Some(crate::PortTransport::InProcess)
      && definition.outputs[0].delivery_mode == crate::DeliveryMode::Event
      && definition.capabilities.iter().any(|c| c == "pool")
      && definition.capabilities.iter().any(|c| c == "export")
      && matches!(
        definition.outputs[0].data_class,
        Some(DataClass::Image | DataClass::Observation | DataClass::Event | DataClass::State)
      )
      && definition.settings.is_empty()
      && definition.bridge.is_none()
      && definition.implementation.as_ref().is_some_and(|i| {
        i.kind == "host_pool"
          && i.version.as_deref() == Some("1")
          && i.interface.as_deref() == Some("pool_export")
          && i.library.is_none()
          && i.abi.is_none()
          && i.lifecycle_adapter.is_none()
      }))
}
pub fn is_export(node_type: &str, registry: &NodeTypeRegistry) -> bool {
  registry.get(node_type).is_some_and(is_export_definition)
}
pub fn bound_resource_type<'a>(
  node_type: &str,
  resource: &str,
  registry: &'a NodeTypeRegistry,
) -> Option<&'a str> {
  if let Some(ty) = resource_type(node_type, resource) {
    return Some(ty);
  }
  let definition = registry.get(node_type)?;
  if resource == "data" && is_export_definition(definition) {
    return Some(definition.outputs[0].data_type.id());
  }
  definition
    .inputs
    .iter()
    .find(|p| {
      p.name == resource
        && matches!(
          p.data_class,
          Some(DataClass::Image | DataClass::Observation | DataClass::Event | DataClass::State)
        )
    })
    .map(|p| p.data_type.id())
}
fn fail(message: impl Into<String>) -> ProfileError {
  ProfileError(format!("pool: {}", message.into()))
}
/// Validates resolved declarations and inserts unique optional inference frame bindings.
pub fn validate(profile: &mut Profile, registry: &NodeTypeRegistry) -> Result<(), ProfileError> {
  for node in profile.all_nodes().filter(|n| is_snapshot(&n.node_type)) {
    crate::capability::resolve(profile, registry, node)?;
  }
  let mut budget = crate::robot_profile::reservation(profile);
  let configured_budget = profile
    .cores
    .get("eos")
    .map_or(MAX_EOS_POOL_BYTES, |core| core.pool_budget_bytes);
  if configured_budget == 0 || configured_budget > isize::MAX as u64 {
    return Err(fail("invalid EOS pool budget"));
  }
  for (core_id, core) in &profile.cores {
    if core.instance_id.as_ref().is_some_and(|id| {
      core_id != "eos"
        || id.is_empty()
        || id.len() > 48
        || !id
          .bytes()
          .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    }) {
      return Err(fail("invalid owner instance identity"));
    }
    if core_id != "eos" && !core.pools.is_empty() {
      return Err(fail("pools must belong to the EOS core"));
    }
    if core.pools.len() > 256 {
      return Err(fail("at most 256 pools per EOS core"));
    }
    for (id, pool) in &core.pools {
      if !crate::valid_segment(id)
        || id.len() > 48
        || pool.max_sample_bytes == 0
        || pool.max_sample_bytes > configured_budget
        || pool.max_age_ms == 0
        || pool.max_age_ms > 60_000
      {
        return Err(fail(format!("invalid bounds for {id}")));
      }
      let descriptor = registry
        .data_type(&pool.type_id)
        .ok_or_else(|| fail(format!("unknown type {}", pool.type_id)))?;
      if pool.kind == PoolKind::Custom
        && (descriptor
          .schema
          .get("type")
          .and_then(serde_json::Value::as_str)
          != Some("object")
          || descriptor.schema.get("additionalProperties") != Some(&serde_json::Value::Bool(false))
          || descriptor
            .schema
            .get("required")
            .and_then(serde_json::Value::as_array)
            .is_none_or(Vec::is_empty))
      {
        return Err(fail(format!(
          "custom pool {id} requires a strict registered object schema"
        )));
      }
      if descriptor.codec != "json_v1" || descriptor.media_type != "application/json" {
        return Err(fail(format!("unsupported pool codec for {id}")));
      }
      if pool.type_id != "image_frame@v0.2" && pool.max_sample_bytes > descriptor.max_payload_bytes
      {
        return Err(fail(format!(
          "sample limit exceeds registered type for {id}"
        )));
      }
      let expected = match pool.kind {
        PoolKind::Vision => Some("image_frame@v0.2"),
        PoolKind::Status => None,
        PoolKind::PointCloud => Some("point_cloud@v0.2"),
        PoolKind::Custom => None,
      };
      if expected.is_some_and(|ty| ty != pool.type_id) {
        return Err(fail(format!("kind/type mismatch for {id}")));
      }
      let producer = profile
        .node(&pool.source_node)
        .ok_or_else(|| fail(format!("missing producer {}", pool.source_node)))?;
      let (_, outputs) = profile.effective_ports(producer, registry)?;
      let output = outputs
        .iter()
        .find(|p| p.name == pool.source_port)
        .ok_or_else(|| fail(format!("missing producer output for {id}")))?;
      if producer.node_type == crate::robot_profile::TYPE_ID
        || output.data_type.id() != pool.type_id
        || !matches!(
          output.data_class,
          Some(DataClass::Image | DataClass::Observation | DataClass::Event | DataClass::State)
        )
      {
        return Err(fail(format!("producer type/class mismatch for {id}")));
      }
      if pool.kind == PoolKind::Status
        && !matches!(
          output.data_class,
          Some(DataClass::Observation | DataClass::State)
        )
      {
        return Err(fail(format!(
          "status pool requires observation/state for {id}"
        )));
      }
      let history = &pool.history;
      if (history.max_samples == 0) != (history.max_bytes == 0)
        || (history.max_samples > 0
          && (history.max_age_ms == 0 || history.max_bytes < pool.max_sample_bytes))
        || history.max_samples > 4096
        || history.max_age_ms > 60_000
      {
        return Err(fail(format!("invalid history for {id}")));
      }
      let minimum = pool
        .max_sample_bytes
        .checked_mul(2)
        .and_then(|n| n.checked_add(history.max_bytes))
        .ok_or_else(|| fail("capacity overflow"))?;
      if pool.capacity_bytes < minimum {
        return Err(fail(format!(
          "capacity lacks staging/latest/history for {id}"
        )));
      }
      budget = budget
        .checked_add(pool.capacity_bytes)
        .ok_or_else(|| fail("budget overflow"))?;
    }
  }
  // Apply binds internal resource requirements without introducing graph reader nodes.
  for core in profile.cores.values_mut() {
    let pools = core.pools.clone();
    for node in core
      .layers
      .values_mut()
      .flat_map(|l| l.groups.values_mut())
      .flat_map(|g| g.nodes.values_mut())
    {
      if resource_type(&node.node_type, "frame").is_some()
        && !node.resources.contains_key("frame")
        && !node.inputs.contains_key("frame")
      {
        let candidates: Vec<_> = pools
          .iter()
          .filter(|(_, p)| p.type_id == "image_frame@v0.2")
          .collect();
        match candidates.as_slice() {
          [(id, pool)] => {
            let mut binding = ResourceBinding::latest((*id).clone());
            binding.max_borrowed_bytes = pool.max_sample_bytes;
            binding.max_copy_bytes = copy_reservation(pool.max_sample_bytes)?;
            binding.max_age_ms = binding.max_age_ms.min(pool.max_age_ms);
            node.resources.insert("frame".into(), binding);
          }
          [] => {}
          _ => return Err(fail(format!("ambiguous frame resource on {}", node.path()))),
        }
      }
      if is_snapshot(&node.node_type) {
        let settings =
          serde_json::to_value(&node.settings).map_err(|error| fail(error.to_string()))?;
        let warmup = &settings["warmup"];
        if !warmup.is_null()
          && (!warmup.is_object()
            || warmup.as_object().is_some_and(|fields| {
              fields
                .keys()
                .any(|key| !matches!(key.as_str(), "timeout_ms" | "required_members"))
            })
            || warmup
              .get("timeout_ms")
              .is_some_and(|value| value.as_u64().is_none())
            || warmup
              .get("required_members")
              .is_some_and(|value| !value.is_array())
            || warmup["required_members"].as_array().is_some_and(|ids| {
              ids.iter().any(|id| {
                id.as_str()
                  .is_none_or(|id| !node.resources.contains_key(id))
              })
            }))
        {
          return Err(fail(
            "snapshot warmup requires admitted members and a nonnegative deadline in milliseconds",
          ));
        }
        if let Some(members) = node
          .settings
          .get_mut("warmup")
          .and_then(toml::Value::as_table_mut)
          .and_then(|warmup| warmup.get_mut("required_members"))
          .and_then(toml::Value::as_array_mut)
        {
          let mut admitted = BTreeSet::new();
          members.retain(|member| admitted.insert(member.as_str().unwrap_or_default().to_owned()));
        }
        let min = node
          .settings
          .get("min_members")
          .and_then(toml::Value::as_integer)
          .filter(|value| *value >= 0)
          .map(|value| value as u64)
          .unwrap_or(1);
        if node.resources.is_empty() || min > node.resources.len() as u64 || !node.inputs.is_empty()
        {
          return Err(fail(
            "snapshot requires 1–16 status resources and valid min_members",
          ));
        }
      }
      if is_export(&node.node_type, registry)
        && !is_snapshot(&node.node_type)
        && !node.resources.contains_key("data")
      {
        return Err(fail(format!(
          "export {} requires data binding",
          node.path()
        )));
      }
      for (name, binding) in &node.resources {
        let pool = pools
          .get(&binding.pool)
          .ok_or_else(|| fail(format!("unknown pool {}", binding.pool)))?;
        let expected = bound_resource_type(&node.node_type, name, registry);
        if (if is_snapshot(&node.node_type) {
          pool.kind != PoolKind::Status
            || binding.selection != PoolSelection::Latest
            || binding.access == PoolAccess::Borrow
            || pool.max_sample_bytes > 32768
        } else {
          expected != Some(pool.type_id.as_str())
        }) || node.inputs.contains_key(name)
        {
          return Err(fail(format!(
            "resource type or graph input conflict on {}:{name}",
            node.path()
          )));
        }
        if binding.max_age_ms == 0
          || binding.max_age_ms > pool.max_age_ms
          || binding
            .max_rate_hz
            .is_some_and(|rate| !rate.is_finite() || rate <= 0.0 || rate > 1000.0)
          || binding.lease_ms == 0
          || binding.lease_ms > 60_000
          || binding.timeout_ms > 60_000
          || binding.max_handles == 0
          || binding.max_handles > 64
          || binding.max_copy_handles == 0
          || binding.max_copy_handles > 4096
          || binding.max_tasks == 0
          || binding.max_tasks > 64
          || binding.max_waiters > 64
          || binding.release_grace_ms > 60_000
          || binding.max_copy_bytes < pool.max_sample_bytes
          || binding.max_borrowed_bytes < pool.max_sample_bytes
        {
          return Err(fail(format!(
            "invalid resource bounds on {}:{name}",
            node.path()
          )));
        }
        if binding.selection == PoolSelection::History && !is_export(&node.node_type, registry) {
          return Err(fail(
            "automatic history requires a qualified pool export; scalar node callbacks do not consume history windows",
          ));
        }
        if binding.selection == PoolSelection::History && pool.history.max_samples == 0 {
          return Err(fail("history acquisition requires retained history"));
        }
        budget = budget
          .checked_add(binding.max_copy_bytes)
          .ok_or_else(|| fail("budget overflow"))?;
      }
      if node.resources.len() > 16 {
        return Err(fail("at most 16 resource bindings per node"));
      }
    }
    for (id, pool) in &pools {
      let borrowed = core
        .layers
        .values()
        .flat_map(|l| l.groups.values())
        .flat_map(|g| g.nodes.values())
        .filter(|node| {
          node
            .resources
            .values()
            .any(|r| r.pool == *id && r.access != PoolAccess::Copy)
        })
        .flat_map(|node| node.resources.values())
        .try_fold(0u64, |sum, r| sum.checked_add(r.max_borrowed_bytes))
        .ok_or_else(|| fail("borrow budget overflow"))?;
      let required = pool
        .max_sample_bytes
        .checked_mul(2)
        .and_then(|n| n.checked_add(pool.history.max_bytes))
        .and_then(|n| n.checked_add(borrowed))
        .ok_or_else(|| fail("capacity overflow"))?;
      if pool.capacity_bytes < required {
        return Err(fail(format!(
          "capacity lacks pinned sample reservation for {id}"
        )));
      }
    }
  }
  validate_dependencies(profile)?;
  budget = runtime_budget(profile, registry)?.required_bytes;
  if budget > configured_budget {
    return Err(fail(
      "EOS pool and copy budget exceeds configured pool_budget_bytes",
    ));
  }
  Ok(())
}

fn validate_dependencies(profile: &Profile) -> Result<(), ProfileError> {
  let mut dependencies: BTreeMap<String, Vec<String>> = BTreeMap::new();
  let mut resource_nodes = Vec::new();
  for node in profile.all_nodes() {
    let mut sources: Vec<String> = node
      .inputs
      .values()
      .flat_map(|input| input.values())
      .map(|input| input.node.clone())
      .collect();
    for binding in node.resources.values() {
      let core = profile
        .cores
        .get("eos")
        .ok_or_else(|| fail("resources require EOS"))?;
      let pool = core
        .pools
        .get(&binding.pool)
        .ok_or_else(|| fail("resource pool missing"))?;
      sources.push(pool.source_node.clone());
      resource_nodes.push(node.path().to_string());
    }
    dependencies.insert(node.path().to_string(), sources);
  }
  fn visit(
    path: &str,
    dependencies: &BTreeMap<String, Vec<String>>,
    active: &mut BTreeSet<String>,
    visited: &mut BTreeSet<String>,
  ) -> Result<(), ProfileError> {
    if visited.contains(path) {
      return Ok(());
    }
    if !active.insert(path.into()) {
      return Err(fail(format!("resource dependency cycle at {path}")));
    }
    if let Some(sources) = dependencies.get(path) {
      for source in sources {
        visit(source, dependencies, active, visited)?;
      }
    }
    active.remove(path);
    visited.insert(path.into());
    Ok(())
  }
  let mut visited = BTreeSet::new();
  resource_nodes.extend(
    profile
      .all_nodes()
      .filter(|node| is_ingest(&node.node_type))
      .map(|node| node.path().to_owned()),
  );
  for node in resource_nodes {
    visit(&node, &dependencies, &mut BTreeSet::new(), &mut visited)?;
  }
  Ok(())
}

/// Fixed upper bounds for bookkeeping retained by one consumer host.
#[derive(Clone, Debug, Default)]
pub struct MetadataNodeLimits {
  pub resource_count: u64,
  pub lease_count: u64,
  pub task_count: u64,
  pub waiter_count: u64,
  pub copy_count: u64,
}
/// Shared Apply/Run accounting. Every payload block and handle reserves its metadata ceiling.
pub fn metadata_reserved_bytes(
  pool_blocks: &[u64],
  nodes: &[MetadataNodeLimits],
) -> Result<u64, ProfileError> {
  if pool_blocks.len() > 4096 || nodes.len() > 4096 {
    return Err(fail("runtime pool table exceeds 4096 entries"));
  }
  let mut bytes = 16384u64 + 128 * 1024;
  let mut add = |amount: u64| -> Result<(), ProfileError> {
    bytes = bytes
      .checked_add(amount)
      .ok_or_else(|| fail("metadata budget overflow"))?;
    Ok(())
  };
  let mul = |a: u64, b: u64| {
    a.checked_mul(b)
      .ok_or_else(|| fail("metadata budget overflow"))
  };
  for blocks in pool_blocks {
    add(16384)?;
    add(mul(*blocks, 16384)?)?;
  }
  for node in nodes {
    let grants = mul(node.resource_count, 2048)?;
    add(16384)?;
    add(grants)?;
    add(mul(node.lease_count, 4096)?)?;
    add(mul(
      node.task_count,
      4096u64
        .checked_add(grants)
        .ok_or_else(|| fail("metadata budget overflow"))?,
    )?)?;
    add(mul(node.waiter_count, 4096)?)?;
    add(mul(node.copy_count, 16384)?)?;
    add(mul(node.task_count, 128 * 1024)?)?;
  }
  Ok(bytes)
}
pub fn mock_compatibility_reservation() -> Result<u64, ProfileError> {
  let metadata = metadata_reserved_bytes(
    &[2],
    &[MetadataNodeLimits {
      resource_count: 1,
      lease_count: 1,
      task_count: 1,
      waiter_count: 1,
      copy_count: 1,
    }],
  )?;
  Ok(4 * 1024 * 1024 + copy_reservation(1024 * 1024)? + metadata)
}
#[derive(Clone, Debug, Default)]
pub struct RuntimeBudget {
  pub required_bytes: u64,
  pub mock_reserved_bytes: u64,
  pub native_reserved_bytes: u64,
}
/// Admitted canonical image bounds follow authored pools and observations through
/// pass-through writers and pool exports. Other registered types retain hard limits.
pub fn output_limits(
  profile: &Profile,
  registry: &NodeTypeRegistry,
) -> Result<BTreeMap<(String, String), u64>, ProfileError> {
  let mut limits = BTreeMap::new();
  let mut links = Vec::new();
  for node in profile.all_nodes() {
    for output in profile.effective_ports(node, registry)?.1 {
      let descriptor = registry
        .data_type(output.data_type.id())
        .ok_or_else(|| fail("output type missing"))?;
      let mut bytes = descriptor.max_payload_bytes;
      if output.data_type.id() == "image_frame@v0.2" {
        bytes = node
          .observation
          .as_ref()
          .map_or(bytes, |observation| observation.max_payload_bytes);
      }
      limits.insert((node.path().to_owned(), output.name), bytes);
    }
    if is_ingest(&node.node_type) {
      let source = &node.inputs["data"].values()[0];
      links.push((
        (source.node.clone(), source.output.clone()),
        (node.path().to_owned(), "data".into()),
      ));
    }
    if is_export(&node.node_type, registry) {
      let core = profile
        .cores
        .get("eos")
        .ok_or_else(|| fail("missing EOS core"))?;
      if let Some(pool) = node
        .resources
        .get("data")
        .and_then(|binding| core.pools.get(&binding.pool))
      {
        links.push((
          (pool.source_node.clone(), pool.source_port.clone()),
          (
            node.path().to_owned(),
            if is_image_snapshot(&node.node_type) {
              "frame".into()
            } else {
              "data".into()
            },
          ),
        ));
      }
    }
  }
  // Pass-through outputs inherit the source budget; their descriptor default must
  // not inflate an explicitly smaller producer/pool admission bound.
  for (_, destination) in &links {
    if let Some(bound) = limits.get_mut(destination) {
      *bound = 0;
    }
  }
  if let Some(core) = profile.cores.get("eos") {
    for pool in core
      .pools
      .values()
      .filter(|pool| pool.type_id == "image_frame@v0.2")
    {
      let bound = limits
        .get_mut(&(pool.source_node.clone(), pool.source_port.clone()))
        .ok_or_else(|| fail("pool source output missing"))?;
      *bound = (*bound).max(pool.max_sample_bytes);
    }
  }
  loop {
    let mut changed = false;
    for (left, right) in &links {
      let max = limits
        .get(left)
        .copied()
        .unwrap_or(0)
        .max(limits.get(right).copied().unwrap_or(0));
      for key in [left, right] {
        if let Some(bound) = limits.get_mut(key) {
          if *bound < max {
            *bound = max;
            changed = true;
          }
        }
      }
    }
    if !changed {
      break;
    }
  }
  if limits
    .values()
    .any(|limit| *limit == 0 || *limit > isize::MAX as u64)
  {
    return Err(fail(
      "canonical output bound exceeds platform allocation range",
    ));
  }
  Ok(limits)
}

/// Conservative complete host plan: declared pools, implicit output caches, copies and metadata.
pub fn runtime_budget(
  profile: &Profile,
  registry: &NodeTypeRegistry,
) -> Result<RuntimeBudget, ProfileError> {
  let core = profile.cores.get("eos");
  let output_limits = output_limits(profile, registry)?;
  let mut payload = 0u64;
  let mut blocks = Vec::new();
  let mut max_sample = 1u64;
  let mut max_callback_output = 65536u64;
  let mut outputs = BTreeSet::new();
  if let Some(core) = core {
    for pool in core.pools.values() {
      payload = payload
        .checked_add(pool.capacity_bytes)
        .ok_or_else(|| fail("runtime budget overflow"))?;
      blocks.push(pool.capacity_bytes / pool.max_sample_bytes.max(1));
      max_sample = max_sample.max(pool.max_sample_bytes);
      // The native host also retains an ordinary typed output independently of
      // authored pools, including external mock/status producer mirrors.
      if outputs.insert((pool.source_node.clone(), pool.source_port.clone())) {
        let bytes = output_limits[&(pool.source_node.clone(), pool.source_port.clone())];
        payload = payload
          .checked_add(
            bytes
              .checked_mul(2)
              .ok_or_else(|| fail("runtime budget overflow"))?,
          )
          .ok_or_else(|| fail("runtime budget overflow"))?;
        blocks.push(2);
        max_sample = max_sample.max(bytes);
      }
    }
  }
  // Mock-to-native writer edges mirror the source output even when no pool
  // directly selects that source. Reserve the same canonical two-block cache.
  for node in profile
    .all_nodes()
    .filter(|node| is_ingest(&node.node_type))
  {
    ingest_ports(profile, node, registry)?;
    let source = &node.inputs["data"].values()[0];
    let producer = profile
      .node(&source.node)
      .ok_or_else(|| fail("missing ingest source"))?;
    let output = profile
      .effective_ports(producer, registry)?
      .1
      .into_iter()
      .find(|port| port.name == source.output)
      .ok_or_else(|| fail("missing ingest output"))?;
    if outputs.insert((source.node.clone(), source.output.clone())) {
      let bytes = output_limits[&(source.node.clone(), output.name.clone())];
      payload = payload
        .checked_add(
          bytes
            .checked_mul(2)
            .ok_or_else(|| fail("runtime budget overflow"))?,
        )
        .ok_or_else(|| fail("runtime budget overflow"))?;
      blocks.push(2);
      max_sample = max_sample.max(bytes);
    }
  }
  let mut limits = Vec::new();
  let mut has_native = core.is_some_and(|c| !c.pools.is_empty());
  let mut mock = false;
  let mut owner_rpc = false;
  for node in profile.all_nodes() {
    if node.node_type == crate::robot_profile::TYPE_ID {
      continue;
    }
    mock |= eos_builtin_nodes::runtime::binding(&node.node_type)
      .is_some_and(|binding| binding.mock_workspace);
    if eos_builtin_nodes::inference::definition(&node.node_type).is_some() {
      payload = payload
        .checked_add(inference_worker_reservation())
        .ok_or_else(|| fail("inference worker budget overflow"))?;
    }
    let definition = registry
      .get(&node.node_type)
      .ok_or_else(|| fail("unknown runtime node"))?;
    owner_rpc |= eos_builtin_nodes::inference::definition(&node.node_type).is_some()
      || is_export_definition(definition);
    if definition
      .implementation
      .as_ref()
      .is_some_and(|implementation| implementation.abi.as_deref() == Some("isos_node_v3"))
    {
      payload = payload
        .checked_add(6 * 1024 * 1024)
        .ok_or_else(|| fail("media lane workspace overflow"))?;
    }
    let excluded = eos_builtin_nodes::runtime::binding(&node.node_type).is_some_and(|binding| {
      matches!(
        binding.host,
        eos_builtin_nodes::runtime::Host::Demo | eos_builtin_nodes::runtime::Host::Dispatcher
      )
    }) || definition.lifecycle == crate::Lifecycle::Process;
    if !excluded {
      has_native = true;
      let mut callback_output = 65536u64;
      for output in &profile.effective_ports(node, registry)?.1 {
        callback_output = callback_output
          .checked_add(output_limits[&(node.path().to_owned(), output.name.clone())])
          .ok_or_else(|| fail("native callback output budget overflow"))?;
        if outputs.insert((node.path().to_owned(), output.name.clone())) {
          let bytes = output_limits[&(node.path().to_owned(), output.name.clone())];
          payload = payload
            .checked_add(
              bytes
                .checked_mul(2)
                .ok_or_else(|| fail("runtime budget overflow"))?,
            )
            .ok_or_else(|| fail("runtime budget overflow"))?;
          blocks.push(2);
          max_sample = max_sample.max(bytes);
        }
      }
      max_callback_output = max_callback_output.max(callback_output);
    }
    if !node.resources.is_empty() {
      let mut limit = MetadataNodeLimits::default();
      if is_snapshot(&node.node_type) {
        limit.copy_count = 1;
        payload = payload
          .checked_add(196608)
          .ok_or_else(|| fail("snapshot workspace budget overflow"))?;
      }
      let mut resources = BTreeSet::new();
      limit.task_count = u64::MAX;
      for binding in node.resources.values() {
        resources.insert(&binding.pool);
        limit.lease_count += u64::from(binding.max_handles);
        limit.task_count = limit.task_count.min(u64::from(binding.max_tasks));
        limit.waiter_count += u64::from(binding.max_waiters);
        limit.copy_count += u64::from(binding.max_copy_handles);
        payload = payload
          .checked_add(binding.max_copy_bytes)
          .ok_or_else(|| fail("runtime budget overflow"))?;
      }
      if limit.copy_count > 4096 {
        return Err(fail("combined node copy handle limit exceeds 4096"));
      }
      limit.resource_count = resources.len() as u64;
      limits.push(limit);
    }
  }
  if owner_rpc || has_native {
    payload = payload
      .checked_add(owner_reply_plan(&output_limits)?.1)
      .ok_or_else(|| fail("owner RPC budget overflow"))?;
  }
  let native_reserved_bytes = if has_native {
    limits.push(MetadataNodeLimits {
      resource_count: blocks.len() as u64,
      lease_count: 1,
      task_count: 1,
      waiter_count: 1,
      copy_count: 1,
    });
    payload
      .checked_add(copy_reservation(max_sample.max(max_callback_output))?)
      .and_then(|bytes| bytes.checked_add(metadata_reserved_bytes(&blocks, &limits).ok()?))
      .ok_or_else(|| fail("runtime budget overflow"))?
  } else {
    0
  };
  let mock_reserved_bytes = if mock {
    mock_compatibility_reservation()?
  } else {
    0
  };
  let required_bytes = native_reserved_bytes
    .checked_add(mock_reserved_bytes)
    .and_then(|bytes| bytes.checked_add(crate::robot_profile::reservation(profile)))
    .ok_or_else(|| fail("runtime budget overflow"))?;
  Ok(RuntimeBudget {
    required_bytes,
    mock_reserved_bytes,
    native_reserved_bytes,
  })
}

/// Raw sample plus bounded decoder and callback scratch for the built-in image host.
pub fn copy_reservation(max_sample_bytes: u64) -> Result<u64, ProfileError> {
  max_sample_bytes
    .checked_mul(6)
    .and_then(|bytes| bytes.checked_add(65536))
    .ok_or_else(|| fail("copy reservation overflow"))
}

/// Two bounded media workspaces, four 1 MiB HTTP/correlation buffers, and lane/provider stacks.
pub fn inference_worker_reservation() -> u64 {
  2 * eos_builtin_nodes::inference::MAX_PAYLOAD_BYTES as u64
    + 4 * 1024 * 1024
    + 2 * inference_thread_stack_bytes() as u64
}

pub fn inference_thread_stack_bytes() -> usize {
  2 * 1024 * 1024
}

/// Bound one serialized graph reply and its owned JSON/control workspace.
/// Resolution is not capped here: configured output bounds determine admission.
pub fn owner_reply_plan(
  limits: &BTreeMap<(String, String), u64>,
) -> Result<(u64, u64), ProfileError> {
  let aggregate = limits.values().try_fold(65536u64, |total, bytes| {
    total
      .checked_add(*bytes)
      .and_then(|value| value.checked_add(4096))
      .ok_or_else(|| fail("owner reply bound overflow"))
  })?;
  let reply = aggregate.max(24 * 1024 * 1024);
  let scratch = aggregate
    .checked_mul(8)
    .and_then(|bytes| bytes.checked_add(4 * 1024 * 1024))
    .ok_or_else(|| fail("owner reply workspace overflow"))?
    .max(owner_inference_reservation());
  if scratch > isize::MAX as u64 {
    return Err(fail("owner reply workspace exceeds platform range"));
  }
  Ok((reply, scratch))
}

/// One global owner RPC slot: bounded cascade forwarding buffers, stack and framing allowance.
pub fn owner_inference_reservation() -> u64 {
  100 * 1024 * 1024
}
