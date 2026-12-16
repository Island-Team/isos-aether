use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

mod registry;
mod extensions;
pub use extensions::NodeExtension;
mod edge_contract;
pub mod isolated;
pub mod pool;
pub mod scene_data;
pub mod camera_flow;
pub mod camera_control;
pub mod capability;
pub mod robot_profile;
pub const GRAPH_VERSION: &str = "0.2.1";
pub use registry::{
  ValidatedPayload, AdapterFamilyDescriptor, BridgeDeclaration, CatalogAdapterFamily, DataClass,
  DeliveryMode, DataTypeDescriptor, Lifecycle, NodeType, NodeTypeContribution, NodeTypeRegistry,
  Port, PortCardinality, PortDataType, PortTransport, PrimitiveSpec, SafetyAdapterType, Setting,
  SettingSelector, SettingType, SelectorProvider, PackageSource, PRIMITIVE_SPECS,
};
pub use edge_contract::{EosEdgeClass, EosEdgeContract};

/// Exact built-in EOS type IDs readable without a package contribution.
pub fn builtin_reader_node_types() -> Vec<String> {
  NodeTypeRegistry::builtin()
    .all()
    .filter(|definition| definition.id.starts_with("eos.") && definition.id.ends_with("@v0.2"))
    .map(|definition| definition.id.clone())
    .collect()
}

#[derive(Debug, Error)]
#[error("profile: {0}")]
pub struct ProfileError(pub String);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
  #[default]
  Camera,
  Base,
  Manipulator,
  Gripper,
  Torso,
  Gimbal,
  Software,
}

impl std::fmt::Display for NodeKind {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_str(match self {
      Self::Camera => "camera",
      Self::Base => "base",
      Self::Manipulator => "manipulator",
      Self::Gripper => "gripper",
      Self::Torso => "torso",
      Self::Gimbal => "gimbal",
      Self::Software => "software",
    })
  }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
  pub version: String,
  pub robot: RobotProfile,
  pub cores: BTreeMap<String, CoreProfile>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RobotProfile {
  pub id: String,
  pub name: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CoreProfile {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub instance_id: Option<String>,
  #[serde(default = "pool::default_budget")]
  pub pool_budget_bytes: u64,
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub pools: BTreeMap<String, pool::PoolDefinition>,
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub vision_sources: BTreeMap<String, String>,
  pub layers: BTreeMap<String, LayerProfile>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LayerProfile {
  pub groups: BTreeMap<String, NodeGroup>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NodeGroup {
  pub nodes: BTreeMap<String, NodeProfile>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NodeProfile {
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub debug_inputs: Vec<String>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub debug_endpoints: Vec<String>,
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub resources: BTreeMap<String, pool::ResourceBinding>,
  pub id: String,
  pub node_type: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub package: Option<PackageRef>,
  pub label: String,
  #[serde(default)]
  pub description: String,
  #[serde(default)]
  pub frame_id: String,
  #[serde(default)]
  pub joint_names: Option<Vec<String>>,
  #[serde(default)]
  pub adapter: AdapterProfile,
  #[serde(default)]
  pub capabilities: Vec<String>,
  #[serde(default)]
  pub health_timing: HealthTiming,
  pub observation: Option<ObservationProfile>,
  pub movement: Option<MovementProfile>,
  #[serde(default)]
  pub references: Vec<String>,
  #[serde(default)]
  pub settings: BTreeMap<String, toml::Value>,
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub service_bindings: BTreeMap<String, ServiceBinding>,
  #[serde(default)]
  pub inputs: BTreeMap<String, PortSources>,
  #[serde(skip)]
  pub kind: NodeKind,
  #[serde(skip)]
  pub path: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceBinding {
  pub owner: String,
  pub service: String,
  pub version: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub node: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PackageRef {
  pub id: String,
  pub version: String,
}

impl PackageRef {
  pub fn validate(&self) -> Result<(), ProfileError> {
    let valid_id = self
      .id
      .split_once('/')
      .is_some_and(|(owner, name)| valid_segment(owner) && valid_segment(name));
    let valid_version = self.version == "source"
      || self.version.split('.').count() == 3
        && self
          .version
          .split('.')
          .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
    if !valid_id || !valid_version {
      return Err(ProfileError(format!(
        "invalid package reference: {}@{}",
        self.id, self.version
      )));
    }
    Ok(())
  }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PortSource {
  pub node: String,
  pub output: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub priority: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum PortSources {
  Configured(PortInput),
  One(PortSource),
  Many(Vec<PortSource>),
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PortInput {
  pub sources: Box<PortSources>,
}

impl PortSources {
  pub fn is_many(&self) -> bool {
    match self {
      Self::Configured(input) => input.sources.is_many(),
      Self::Many(_) => true,
      Self::One(_) => false,
    }
  }

  pub fn values(&self) -> &[PortSource] {
    match self {
      Self::Configured(input) => input.sources.values(),
      Self::One(source) => std::slice::from_ref(source),
      Self::Many(sources) => sources,
    }
  }

  pub fn one(&self) -> Option<&PortSource> {
    let values = self.values();
    (values.len() == 1).then(|| &values[0])
  }

  fn values_mut(&mut self) -> &mut [PortSource] {
    match self {
      Self::Configured(input) => input.sources.values_mut(),
      Self::One(source) => std::slice::from_mut(source),
      Self::Many(sources) => sources,
    }
  }
}

/// Canonical node address for graph references.
pub fn canonical_node_path(path: &str) -> Option<String> {
  let parts: Vec<_> = path.split('/').collect();
  let fields = match parts.as_slice() {
    [core, layer, group, node] => [*core, *layer, *group, *node],
    ["cores", core, "layers", layer, "groups", group, "nodes", node] => {
      [*core, *layer, *group, *node]
    }
    _ => return None,
  };
  fields
    .iter()
    .all(|part| valid_segment(part))
    .then(|| fields.join("/"))
}

pub fn is_dispatcher_type(node_type: &str) -> bool {
  eos_builtin_nodes::runtime::uses(node_type, eos_builtin_nodes::runtime::Host::Dispatcher)
}

impl NodeProfile {
  /// Normalize legacy robot bindings and one-part instances for the shared admission core.
  pub fn dispatcher_parts(&self) -> Vec<toml::Value> {
    if eos_builtin_nodes::runtime::binding(&self.node_type)
      .is_some_and(|binding| binding.dispatcher_part)
    {
      let mut part: toml::map::Map<String, toml::Value> =
        self.settings.clone().into_iter().collect();
      part.insert("port".into(), toml::Value::String("command".into()));
      vec![toml::Value::Table(part)]
    } else {
      self
        .settings
        .get("parts")
        .and_then(toml::Value::as_array)
        .cloned()
        .unwrap_or_default()
    }
  }
  pub fn path(&self) -> &str {
    &self.path
  }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AdapterProfile {
  #[serde(rename = "type")]
  #[serde(default)]
  pub adapter_type: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub package: Option<PackageRef>,
  #[serde(default)]
  pub settings: BTreeMap<String, toml::Value>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HealthTiming {
  pub poll_interval_ms: u64,
  pub stale_after_ms: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ObservationProfile {
  pub max_rate_hz: f64,
  pub max_payload_bytes: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MovementProfile {
  pub modes: Vec<String>,
  pub limits: MovementLimits,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MovementLimits {
  pub max_linear_m_s: Option<f64>,
  pub max_angular_rad_s: Option<f64>,
  pub max_velocity_lease_ms: Option<u64>,
  pub max_translation_m: Option<f64>,
  pub max_rotation_rad: Option<f64>,
  pub max_joint_position_rad: Option<f64>,
  pub max_joint_speed_rad_s: Option<f64>,
  pub max_end_effector_speed_m_s: Option<f64>,
  pub max_end_effector_translation_m: Option<f64>,
}

impl Profile {
  /// Resolve named dispatcher ports using the selected hardware input contract.
  pub fn effective_ports(
    &self,
    node: &NodeProfile,
    registry: &NodeTypeRegistry,
  ) -> Result<(Vec<Port>, Vec<Port>), ProfileError> {
    if pool::is_ingest(&node.node_type) {
      return pool::ingest_ports(self, node, registry);
    }
    let definition = registry
      .get(&node.node_type)
      .ok_or_else(|| ProfileError(format!("unknown node type: {}", node.node_type)))?;
    if !is_dispatcher_type(&node.node_type) {
      return Ok((definition.inputs.clone(), definition.outputs.clone()));
    }
    let parts = node.dispatcher_parts();
    if parts.is_empty() {
      return Err(ProfileError("dispatcher requires parts".into()));
    }
    let mut ports = definition.outputs.clone();
    let mut inputs = definition.inputs.clone();
    let mut names = BTreeSet::new();
    let mut targets = BTreeSet::new();
    for part in &parts {
      let table = part
        .as_table()
        .ok_or_else(|| ProfileError("invalid dispatcher part".into()))?;
      let field = |key| table.get(key).and_then(toml::Value::as_str).unwrap_or("");
      let (name, target_path, hardware_input) = (
        field("port"),
        field("hardware_node"),
        field("hardware_input"),
      );
      if !valid_segment(name)
        || inputs.iter().any(|port| port.name == name)
        || ports.iter().any(|port| port.name == name)
        || !names.insert(name.to_owned())
        || !targets.insert(target_path.to_owned())
      {
        return Err(ProfileError(format!(
          "dispatcher {} has duplicate or invalid part",
          node.path()
        )));
      }
      let target = self.node(target_path).ok_or_else(|| {
        ProfileError(format!(
          "dispatcher {} has missing part {target_path}",
          node.path()
        ))
      })?;
      if target.kind == NodeKind::Software
        || target.kind == NodeKind::Camera
        || !target.path().starts_with("eos/hardware/")
      {
        return Err(ProfileError(format!(
          "dispatcher {} part is not EOS actuator hardware",
          node.path()
        )));
      }
      let input = registry
        .get(&target.node_type)
        .and_then(|kind| kind.inputs.iter().find(|port| port.name == hardware_input))
        .ok_or_else(|| {
          ProfileError(format!(
            "dispatcher {} part has missing hardware input {hardware_input}",
            node.path()
          ))
        })?;
      if input.data_class != Some(DataClass::Command) {
        return Err(ProfileError(format!(
          "dispatcher {} part input is not a command",
          node.path()
        )));
      }
      let sources = target.inputs.get(hardware_input).ok_or_else(|| {
        ProfileError(format!(
          "dispatcher {} part lacks hardware route",
          node.path()
        ))
      })?;
      if sources.values().len() != 1
        || sources.values()[0].node != node.path()
        || sources.values()[0].output != name
      {
        return Err(ProfileError(format!(
          "dispatcher {} part route does not match named port",
          node.path()
        )));
      }
      let mut port = input.clone();
      port.name = name.to_owned();
      port.required = false;
      let mut ingress = port.clone();
      if node.node_type == "eos.dispatcher.parts.part@v0.2" {
        let mode = node
          .settings
          .get("input_mode")
          .and_then(toml::Value::as_str)
          .unwrap_or("direct");
        let directions = node
          .settings
          .get("directions")
          .and_then(toml::Value::as_table);
        if !matches!(mode, "direct" | "delta") {
          return Err(ProfileError("invalid part input mode".into()));
        }
        if (mode == "delta" || directions.is_some_and(|axes| !axes.is_empty()))
          && (target.node_type != "eos.hardware.mock.arm@v0.2"
            || target.package.is_some()
            || input.data_type.id() != "joint_position_command@v0.2")
        {
          return Err(ProfileError(
            "part conversion requires mock joint-position hardware".into(),
          ));
        }
        if directions.is_some_and(|axes| {
          axes.iter().any(|(axis, value)| {
            !target
              .joint_names
              .as_ref()
              .is_some_and(|names| names.contains(axis))
              || !value
                .as_float()
                .or_else(|| value.as_integer().map(|n| n as f64))
                .is_some_and(|n| n == -1.0 || n == 1.0)
          })
        }) {
          return Err(ProfileError(
            "part directions require declared joints and +1 or -1".into(),
          ));
        }
        if mode == "delta" {
          ingress.data_type = PortDataType::Custom("joint_delta_command@v0.2".into());
          ingress.contract = Some(registry::PortContractRef {
            owner: "isos".into(),
            id: "joint_delta_command@v0.2".into(),
            version: "1.0".into(),
          });
        }
      }
      inputs.push(ingress);
      ports.push(port);
    }
    Ok((inputs, ports))
  }

  pub fn from_json(source: &str) -> Result<Self, ProfileError> {
    Self::from_json_with_registry(source, &NodeTypeRegistry::builtin())
  }

  pub fn from_json_with_registry(
    source: &str,
    registry: &NodeTypeRegistry,
  ) -> Result<Self, ProfileError> {
    let mut profile: Profile =
      serde_json::from_str(source).map_err(|e| ProfileError(e.to_string()))?;
    profile.validate_with_registry(registry)?;
    Ok(profile)
  }

  pub fn from_toml(source: &str) -> Result<Self, ProfileError> {
    Self::from_toml_with_registry(source, &NodeTypeRegistry::builtin())
  }

  pub fn from_toml_with_registry(
    source: &str,
    registry: &NodeTypeRegistry,
  ) -> Result<Self, ProfileError> {
    let mut profile: Profile = toml::from_str(source).map_err(|e| ProfileError(e.to_string()))?;
    profile.validate_with_registry(registry)?;
    Ok(profile)
  }

  /// Hardware nodes owned by EOS and eligible for adapter registration.
  pub fn hardware_nodes(&self) -> impl Iterator<Item = &NodeProfile> {
    self
      .cores
      .get("isos")
      .into_iter()
      .flat_map(|core| core.layers.get("eos_hardware"))
      .flat_map(|layer| layer.groups.values())
      .flat_map(|group| group.nodes.values())
  }

  pub fn all_nodes(&self) -> impl Iterator<Item = &NodeProfile> {
    self
      .cores
      .values()
      .flat_map(|core| core.layers.values())
      .flat_map(|layer| layer.groups.values())
      .flat_map(|group| group.nodes.values())
  }

  /// Admit the EOS command path and independent status-pool reader before launch.
  pub fn validate_demo_chain(&self) -> Result<(), ProfileError> {
    self.validate_demo_status_pool()
  }

  fn validate_demo_status_pool(&self) -> Result<(), ProfileError> {
    let ids = eos_builtin_nodes::skill::demo::STATUS_POOL_CHAIN;
    let all: Vec<_> = self.all_nodes().collect();
    if all.len() != ids.len() {
      return Err(ProfileError(
        "EOS status-pool demo requires exactly five nodes".into(),
      ));
    }
    let stages = ids
      .iter()
      .map(|id| {
        let mut matches = all
          .iter()
          .copied()
          .filter(|node| eos_builtin_nodes::skill::demo::matches_stage(&node.node_type, id));
        let node = matches
          .next()
          .ok_or_else(|| ProfileError(format!("EOS demo requires {id}")))?;
        if matches.next().is_some() {
          return Err(ProfileError(format!("EOS demo repeats {id}")));
        }
        Ok(node)
      })
      .collect::<Result<Vec<_>, _>>()?;
    let [skill, dispatcher, arm, observer, pool] = stages.as_slice() else {
      return Err(ProfileError("EOS demo stage count is invalid".into()));
    };
    let parts = dispatcher.dispatcher_parts();
    let part_port = eos_builtin_nodes::skill::demo::dispatcher_port(&dispatcher.node_type);
    if parts.len() != 1
      || parts[0]["hardware_node"].as_str() != Some(arm.path())
      || parts[0]["hardware_input"].as_str() != Some("command")
      || parts[0]["port"].as_str() != Some(part_port)
    {
      return Err(ProfileError(
        "EOS demo dispatcher must bind arm position command".into(),
      ));
    }
    let expected = [
      ("activation", "ei/system/transfer/", "activation"),
      (part_port, skill.path(), "command"),
      ("command", dispatcher.path(), part_port),
    ];
    for (stage, (input, source, output)) in stages.iter().take(expected.len()).zip(expected) {
      let Some(binding) = stage.inputs.get(input).and_then(PortSources::one) else {
        if !stage.inputs.is_empty() {
          return Err(ProfileError(format!(
            "EOS demo {} has invalid input route",
            stage.path()
          )));
        }
        continue;
      };
      let source_matches = if stage.node_type == ids[0] {
        binding.node.starts_with(source)
          && canonical_node_path(&binding.node).as_deref() == Some(binding.node.as_str())
      } else {
        binding.node == source
      };
      if stage.inputs.len() != 1 || !source_matches || binding.output != output {
        return Err(ProfileError(format!(
          "EOS demo {} has invalid input route",
          stage.path()
        )));
      }
    }
    if !observer.inputs.is_empty() || !pool.inputs.is_empty() {
      return Err(ProfileError(
        "EOS status source and pool must have no graph input".into(),
      ));
    }
    if pool
      .settings
      .get("source_node")
      .and_then(toml::Value::as_str)
      != Some(observer.path())
      || pool
        .settings
        .get("source_port")
        .and_then(toml::Value::as_str)
        != Some("observation")
    {
      return Err(ProfileError(
        "EOS status pool must select mock arm observation".into(),
      ));
    }
    if arm
      .movement
      .as_ref()
      .and_then(|movement| movement.limits.max_joint_position_rad)
      .is_some_and(|limit| limit > 314.0 / 100.0)
    {
      return Err(ProfileError(
        "EOS mock arm max_joint_position_rad exceeds 3.14 rad safety bound".into(),
      ));
    }
    let sample_ms = arm
      .settings
      .get("sample_interval_ms")
      .and_then(toml::Value::as_integer)
      .unwrap_or(10);
    let freshness_ms = arm
      .settings
      .get("freshness_timeout_ms")
      .and_then(toml::Value::as_integer)
      .unwrap_or(50);
    if freshness_ms < sample_ms * 2 {
      return Err(ProfileError(
        "EOS mock arm freshness_timeout_ms must be at least twice sample_interval_ms".into(),
      ));
    }
    Ok(())
  }

  /// The mock worker is permitted to run for observation when the command chain is disconnected.
  pub fn demo_activation_chain_complete(&self) -> bool {
    let kinds = eos_builtin_nodes::skill::demo::activation_chain();
    let Some(stages) = kinds
      .iter()
      .map(|kind| {
        self
          .all_nodes()
          .find(|node| eos_builtin_nodes::skill::demo::matches_stage(&node.node_type, kind))
      })
      .collect::<Option<Vec<_>>>()
    else {
      return false;
    };
    let part_port = eos_builtin_nodes::skill::demo::dispatcher_port(&stages[1].node_type);
    if stages[1]
      .settings
      .get("input_mode")
      .and_then(toml::Value::as_str)
      == Some("delta")
    {
      return false;
    }
    let inputs = ["activation", part_port, "command"];
    let outputs = ["activation", "command", part_port];
    stages.iter().enumerate().all(|(index, stage)| {
      stage
        .inputs
        .get(inputs[index])
        .and_then(PortSources::one)
        .is_some_and(|binding| {
          let source_matches = if index == 0 {
            binding.node.starts_with("ei/system/transfer/")
          } else {
            binding.node == stages[index - 1].path()
          };
          source_matches && binding.output == outputs[index]
        })
    })
  }

  pub fn node(&self, path: &str) -> Option<&NodeProfile> {
    let canonical = canonical_node_path(path)?;
    self.all_nodes().find(|node| node.path == canonical)
  }

  pub fn validate(&mut self) -> Result<(), ProfileError> {
    self.validate_with_registry(&NodeTypeRegistry::builtin())
  }

  pub fn validate_with_registry(
    &mut self,
    registry: &NodeTypeRegistry,
  ) -> Result<(), ProfileError> {
    let mut next = self.clone();
    next.normalize_paths()?;
    next.validate_normalized_with_registry(registry)?;
    *self = next;
    Ok(())
  }

  fn normalize_paths(&mut self) -> Result<(), ProfileError> {
    let mut forms = BTreeSet::new();
    for node in self
      .cores
      .values_mut()
      .flat_map(|core| core.layers.values_mut())
      .flat_map(|layer| layer.groups.values_mut())
      .flat_map(|group| group.nodes.values_mut())
    {
      for path in &mut node.references {
        normalize_reference(path, &mut forms)?;
      }
      for sources in node.inputs.values_mut() {
        for source in sources.values_mut() {
          normalize_reference(&mut source.node, &mut forms)?;
        }
      }
      for key in ["target", "backend"] {
        if let Some(value) = node.settings.get_mut(key) {
          if let Some(path) = value.as_str() {
            let mut path = path.to_owned();
            normalize_reference(&mut path, &mut forms)?;
            *value = toml::Value::String(path);
          }
        }
        if let Some(value) = node.adapter.settings.get_mut(key) {
          if let Some(path) = value.as_str() {
            let mut path = path.to_owned();
            normalize_reference(&mut path, &mut forms)?;
            *value = toml::Value::String(path);
          }
        }
      }
      for key in ["steps", "depends_on"] {
        if let Some(values) = node
          .settings
          .get_mut(key)
          .and_then(toml::Value::as_array_mut)
        {
          for value in values {
            if let Some(path) = value.as_str() {
              let mut path = path.to_owned();
              normalize_reference(&mut path, &mut forms)?;
              *value = toml::Value::String(path);
            }
          }
        }
      }
      if let Some(sources) = node.inputs.remove("command") {
        node.inputs.insert(
          "command".into(),
          PortSources::Many(sources.values().to_vec()),
        );
      }
    }
    if forms.len() > 1 {
      return Err(ProfileError(
        "mixed qualified and compact node paths are ambiguous".into(),
      ));
    }
    Ok(())
  }

  fn validate_normalized_with_registry(
    &mut self,
    registry: &NodeTypeRegistry,
  ) -> Result<(), ProfileError> {
    if self.version != GRAPH_VERSION {
      return Err(ProfileError(format!(
        "profile version must be {GRAPH_VERSION}"
      )));
    }
    if self.cores.len() != 1 || !(self.cores.contains_key("isos") || self.cores.contains_key("eos"))
    {
      return Err(ProfileError(
        "EOS owner projection requires one eos core".into(),
      ));
    }
    if !valid_segment(&self.robot.id) || self.robot.name.trim().is_empty() {
      return Err(ProfileError("robot id and name are required".into()));
    }
    let mut hardware_ids = BTreeSet::new();
    let mut paths = BTreeSet::new();
    for (core_id, core) in &mut self.cores {
      if !valid_segment(core_id) || core.layers.is_empty() {
        return Err(ProfileError(format!("invalid or empty core: {core_id}")));
      }
      for (layer_id, layer) in &mut core.layers {
        if !valid_segment(layer_id) || layer.groups.is_empty() {
          return Err(ProfileError(format!("invalid or empty layer: {layer_id}")));
        }
        for (group_id, group) in &mut layer.groups {
          if !valid_segment(group_id) || group.nodes.is_empty() {
            return Err(ProfileError(format!("invalid or empty group: {group_id}")));
          }
          for (key, node) in &mut group.nodes {
            let definition = registry
              .get(&node.node_type)
              .ok_or_else(|| ProfileError(format!("unknown node type: {}", node.node_type)))?;
            if node.debug_endpoints.len() > 64
              || node.debug_endpoints.iter().collect::<BTreeSet<_>>().len()
                != node.debug_endpoints.len()
              || node.debug_endpoints.iter().any(|name| {
                !definition
                  .endpoints
                  .iter()
                  .any(|endpoint| endpoint.name == *name)
              })
            {
              return Err(ProfileError(format!(
                "node {key} debug_endpoints must name distinct declared endpoints"
              )));
            }
            if node.debug_inputs.len() > 64
              || node.debug_inputs.iter().collect::<BTreeSet<_>>().len() != node.debug_inputs.len()
              || node
                .debug_inputs
                .iter()
                .any(|port| !definition.inputs.iter().any(|input| input.name == *port))
              || (!node.debug_inputs.is_empty()
                && (definition.kind != NodeKind::Software
                  || layer_id == "dispatcher"
                  || definition.safety_adapter_type.is_some()))
            {
              return Err(ProfileError(format!(
                "node {key} debug_inputs must name distinct software inputs outside Dispatcher"
              )));
            }
            if definition
              .implementation
              .as_ref()
              .and_then(|implementation| implementation.abi.as_deref())
              == Some("isos_node_v3")
              && (!node.inputs.is_empty() || node.movement.is_some())
            {
              return Err(ProfileError(format!(
                "v3 node {key} accepts pool resources only and cannot advertise movement"
              )));
            }
            if !node.node_type.ends_with("@v0.2") {
              return Err(ProfileError(format!(
                "node {key} type {} is incompatible with graph version {}",
                node.node_type, self.version
              )));
            }
            if node.package.as_ref() != registry.package_for_type(&node.node_type) {
              return Err(ProfileError(format!(
                "node {key} package does not match registered type {}",
                node.node_type
              )));
            }
            if let Some(package) = &node.package {
              package.validate()?;
            }
            if let Some(package) = &node.adapter.package {
              package.validate()?;
            }
            if node.adapter.settings.contains_key("service_instance") {
              let service = node
                .adapter
                .settings
                .get("service_instance")
                .and_then(toml::Value::as_str)
                .unwrap_or("");
              if !valid_segment(service) || node.adapter.package.is_none() {
                return Err(ProfileError(format!(
                  "node {key} has invalid package service binding"
                )));
              }
              if node.adapter.settings.contains_key("socket_path") {
                return Err(ProfileError(format!(
                  "node {key} cannot author a package service socket"
                )));
              }
            }
            let kind = definition.kind;
            let hardware = kind != NodeKind::Software;
            if hardware {
              if let Some(family) = registry.adapter_family(&node.adapter.adapter_type) {
                let family_package = node.adapter.package.as_ref();
                if !family.device_kinds.contains(&kind)
                  || family_package != registry.package_for_adapter_family(&family.id)
                {
                  return Err(ProfileError(format!(
                    "node {key} adapter family provenance or kind mismatch"
                  )));
                }
              } else if node.adapter.package.is_some() {
                return Err(ProfileError(format!(
                  "node {key} has unregistered adapter family"
                )));
              } else if registry.package_for_type(&definition.id).is_some() {
                return Err(ProfileError(format!(
                  "node {key} requires a registered adapter family"
                )));
              }
            }
            if definition.core != *core_id
              || definition.layer != *layer_id
              || definition.group != *group_id
            {
              return Err(ProfileError(format!(
                "node {key} type {} is placed outside {}/{}/{}",
                node.node_type, definition.core, definition.layer, definition.group
              )));
            }
            if !definition.extensions.is_empty() {
              for setting in &definition.settings {
                if let Some(default) = &setting.default {
                  node
                    .settings
                    .entry(setting.name.clone())
                    .or_insert_with(|| default.clone());
                }
              }
            }
            registry.validate_instance(node, definition)?;
            if node.id != *key || !valid_segment(key) {
              return Err(ProfileError(format!("invalid node id: {key}")));
            }
            let path = format!("{core_id}/{layer_id}/{group_id}/{key}");
            if !paths.insert(path.clone()) {
              return Err(ProfileError(format!("duplicate node path: {path}")));
            }
            if hardware && !hardware_ids.insert(node.id.clone()) {
              return Err(ProfileError(format!("duplicate hardware node id: {key}")));
            }
            if node.label.trim().is_empty()
              || (hardware
                && (node.adapter.adapter_type.trim().is_empty() || node.frame_id.trim().is_empty()))
            {
              return Err(ProfileError(format!(
                "node {key} requires label and hardware adapter/frame fields"
              )));
            }
            if hardware
              && (node.health_timing.poll_interval_ms == 0
                || node.health_timing.stale_after_ms < node.health_timing.poll_interval_ms)
            {
              return Err(ProfileError(format!(
                "node {key} has invalid health timing"
              )));
            }
            let mut capabilities = BTreeSet::new();
            if !node
              .capabilities
              .iter()
              .all(|c| valid_segment(c) && capabilities.insert(c))
            {
              return Err(ProfileError(format!("node {key} has invalid capabilities")));
            }
            node.kind = kind;
            node.path = path;
            if !hardware {
              if node.joint_names.is_some()
                || node.movement.is_some()
                || node.observation.is_some()
                || !node.frame_id.is_empty()
                || !node.adapter.adapter_type.is_empty()
                || !node.adapter.settings.is_empty()
                || node.health_timing.poll_interval_ms != 0
                || node.health_timing.stale_after_ms != 0
              {
                return Err(ProfileError(format!(
                  "software node {key} cannot declare hardware interfaces"
                )));
              }
              continue;
            }
            match (&kind, &node.joint_names) {
              (NodeKind::Manipulator, Some(names)) if !names.is_empty() => {
                let mut unique = BTreeSet::new();
                if !names
                  .iter()
                  .all(|name| valid_segment(name) && unique.insert(name))
                {
                  return Err(ProfileError(format!("node {key} has invalid joint names")));
                }
              }
              (NodeKind::Manipulator, _)
                if node.node_type == "eos.hardware.manipulator.device@v0.2" =>
              {
                return Err(ProfileError(format!("node {key} requires joint_names")));
              }
              (_, Some(_)) => {
                return Err(ProfileError(format!(
                  "node {key} cannot declare joint_names"
                )));
              }
              (_, None) => {}
            }
            if let Some(obs) = &node.observation {
              if !obs.max_rate_hz.is_finite()
                || obs.max_rate_hz <= 0.0
                || obs.max_payload_bytes == 0
              {
                return Err(ProfileError(format!(
                  "node {key} has invalid observation bounds"
                )));
              }
            }
            let dedicated_camera_control = node.node_type == camera_control::CONTROL_TYPE;
            if dedicated_camera_control {
              let service = node
                .adapter
                .settings
                .get("service_instance")
                .and_then(toml::Value::as_str);
              let device = node
                .adapter
                .settings
                .get("device_id")
                .and_then(toml::Value::as_str);
              if kind != NodeKind::Camera
                || node.observation.is_some()
                || node.movement.is_some()
                || !matches!(
                  (service, device),
                  (Some("robocasa"), Some("robocasa/camera/free"))
                    | (Some("native"), Some("cam-0"))
                )
                || node
                  .adapter
                  .package
                  .as_ref()
                  .is_none_or(|pin| pin.id != "island/mujoco-sim")
              {
                return Err(ProfileError(format!(
                  "camera control {key} requires a verified MuJoCo free camera service without observation or movement settings"
                )));
              }
            }
            if node.observation.is_none()
              && !dedicated_camera_control
              && !matches!(kind, NodeKind::Torso | NodeKind::Gimbal)
            {
              return Err(ProfileError(format!(
                "node {key} requires observation settings"
              )));
            }
            if kind != NodeKind::Camera && node.movement.is_none() {
              return Err(ProfileError(format!(
                "actuator {key} requires movement settings"
              )));
            }
            if kind == NodeKind::Camera && node.movement.is_some() {
              return Err(ProfileError(format!(
                "camera {key} cannot advertise movement"
              )));
            }
            let allowed_capabilities: &[&str] = match kind {
              NodeKind::Software => unreachable!(),
              NodeKind::Camera if dedicated_camera_control => &["camera_control"],
              NodeKind::Camera => &["rgb8", "jpeg", "aligned_depth_u16"],
              NodeKind::Base => &[
                "body_velocity",
                "relative_pose",
                "normalized_axes",
                "posture",
                "declared_command",
              ],
              NodeKind::Manipulator => &[
                "joint_positions",
                "end_effector_pose",
                "normalized_cartesian",
                "declared_command",
              ],
              NodeKind::Gripper => &["binary", "declared_command"],
              NodeKind::Torso => &["normalized_axes", "declared_command"],
              NodeKind::Gimbal => &["normalized_axes", "declared_command"],
            };
            if node.capabilities.is_empty()
              || !node
                .capabilities
                .iter()
                .all(|c| allowed_capabilities.contains(&c.as_str()))
              || (kind == NodeKind::Camera
                && !dedicated_camera_control
                && !capabilities.contains(&"rgb8".to_string())
                && !capabilities.contains(&"jpeg".to_string()))
            {
              return Err(ProfileError(format!("node {key} has invalid capabilities")));
            }
            if let Some(movement) = &node.movement {
              let mock_arm = node.node_type == "eos.hardware.mock.arm@v0.2";
              if mock_arm && movement.limits.max_joint_speed_rad_s.is_some() {
                return Err(ProfileError(format!(
                  "node {key} mock arm cannot enforce max_joint_speed_rad_s"
                )));
              }
              let allowed = match kind {
                NodeKind::Software => unreachable!(),
                NodeKind::Base => [
                  "body_velocity",
                  "relative_pose",
                  "normalized_axes",
                  "posture",
                  "declared_command",
                ]
                .as_slice(),
                NodeKind::Manipulator => [
                  "joint_positions",
                  "end_effector_pose",
                  "normalized_cartesian",
                  "declared_command",
                ]
                .as_slice(),
                NodeKind::Gripper => ["binary", "declared_command"].as_slice(),
                NodeKind::Torso => ["normalized_axes", "declared_command"].as_slice(),
                NodeKind::Gimbal => ["normalized_axes", "declared_command"].as_slice(),
                NodeKind::Camera => &[],
              };
              let mut modes = BTreeSet::new();
              if movement.modes.is_empty()
                || !movement
                  .modes
                  .iter()
                  .all(|m| allowed.contains(&m.as_str()) && modes.insert(m))
              {
                return Err(ProfileError(format!(
                  "node {key} has invalid movement modes"
                )));
              }
              for mode in &movement.modes {
                let limits = &movement.limits;
                let bounded = match mode.as_str() {
                  "body_velocity" => {
                    limits.max_linear_m_s.is_some()
                      && limits.max_angular_rad_s.is_some()
                      && limits.max_velocity_lease_ms.is_some_and(|ms| ms > 0)
                  }
                  "relative_pose" => {
                    limits.max_translation_m.is_some() && limits.max_rotation_rad.is_some()
                  }
                  "joint_positions" => {
                    limits.max_joint_position_rad.is_some()
                      && (mock_arm
                        || definition.inputs.iter().any(|port| {
                          port.data_type.id() == "joint_position_command@v0.2"
                            && port.contract.as_ref().is_some_and(|contract| {
                              contract.owner == "isos"
                                && contract.id == port.data_type.id()
                                && contract.version == "1.0"
                            })
                        })
                        || limits.max_joint_speed_rad_s.is_some())
                  }
                  "end_effector_pose" => {
                    limits.max_end_effector_translation_m.is_some()
                      && (limits.max_end_effector_speed_m_s.is_some()
                        || definition.inputs.iter().any(|port| {
                          port.data_type.id() == "end_effector_pose_command@v0.1"
                            && port.contract.as_ref().is_some_and(|contract| {
                              contract.owner == "isos"
                                && contract.id == port.data_type.id()
                                && contract.version == "1.0"
                            })
                        }))
                  }
                  "normalized_axes" | "normalized_cartesian" => limits
                    .max_velocity_lease_ms
                    .is_some_and(|ms| ms > 0 && ms <= 1000),
                  "binary" | "posture" => true,
                  "declared_command" => definition.inputs.iter().any(|port| {
                    port.contract.as_ref().is_some_and(|c| {
                      c.owner == "isos" && c.id == port.data_type.id() && c.version == "1.1"
                    }) && registry
                      .data_type(port.data_type.id())
                      .is_some_and(|d| island_node_sdk::command_metadata(d).is_ok())
                  }),
                  _ => false,
                };
                if !bounded {
                  return Err(ProfileError(format!(
                    "node {key} has missing limits for {mode}"
                  )));
                }
                if !capabilities.contains(mode) {
                  return Err(ProfileError(format!(
                    "node {key} capability missing movement mode {mode}"
                  )));
                }
              }
              if node.capabilities.iter().any(|c| {
                [
                  "body_velocity",
                  "relative_pose",
                  "joint_positions",
                  "end_effector_pose",
                  "normalized_axes",
                  "normalized_cartesian",
                  "posture",
                  "declared_command",
                  "binary",
                ]
                .contains(&c.as_str())
                  && !modes.contains(c)
              }) {
                return Err(ProfileError(format!(
                  "node {key} advertises unsupported movement capability"
                )));
              }
              for value in [
                movement.limits.max_linear_m_s,
                movement.limits.max_angular_rad_s,
                movement.limits.max_translation_m,
                movement.limits.max_rotation_rad,
                movement.limits.max_joint_position_rad,
                movement.limits.max_joint_speed_rad_s,
                movement.limits.max_end_effector_speed_m_s,
                movement.limits.max_end_effector_translation_m,
              ]
              .into_iter()
              .flatten()
              {
                if !value.is_finite() || value <= 0.0 {
                  return Err(ProfileError(format!(
                    "node {key} has invalid movement limit"
                  )));
                }
              }
            }
          }
        }
      }
    }
    let mut dispatched_parts = BTreeSet::new();
    for dispatcher in self
      .all_nodes()
      .filter(|node| is_dispatcher_type(&node.node_type))
    {
      self.effective_ports(dispatcher, registry)?;
      for part in dispatcher.dispatcher_parts() {
        let table = part.as_table().expect("validated part");
        let target = table["hardware_node"].as_str().expect("validated target");
        if !dispatched_parts.insert(target.to_owned()) {
          return Err(ProfileError(format!(
            "hardware part {target} has multiple dispatchers"
          )));
        }
      }
    }
    for node in self.all_nodes() {
      let mut seen = BTreeSet::new();
      for reference in &node.references {
        if reference == node.path() || !seen.insert(reference) || !paths.contains(reference) {
          return Err(ProfileError(format!(
            "node {} has invalid reference: {reference}",
            node.path()
          )));
        }
      }
      let definition = registry.get(&node.node_type).expect("validated node type");
      for (input_name, sources) in &node.inputs {
        if let PortSources::Configured(configured) = sources {
          if matches!(*configured.sources, PortSources::Configured(_)) {
            return Err(ProfileError(format!(
              "node {} input {input_name} has nested input configuration",
              node.path()
            )));
          }
        }
        let (effective_inputs, _) = self.effective_ports(node, registry)?;
        let input = effective_inputs
          .iter()
          .find(|port| &port.name == input_name)
          .ok_or_else(|| {
            ProfileError(format!(
              "node {} has unknown input {input_name}",
              node.path()
            ))
          })?;
        if sources.values().is_empty()
          || (input.cardinality != PortCardinality::Many && sources.values().len() != 1)
        {
          return Err(ProfileError(format!(
            "node {} input {input_name} has invalid cardinality",
            node.path()
          )));
        }
        let mut unique = BTreeSet::new();
        for source in sources.values() {
          if !unique.insert((&source.node, &source.output)) {
            return Err(ProfileError(format!(
              "node {} input {input_name} repeats a source",
              node.path()
            )));
          }
          if self.node(&source.node).is_none()
            && (external_bridge_input(node, definition, input, input_name, &source.node)
              || (input.transport == Some(PortTransport::None)
                && input.delivery_mode == DeliveryMode::Declaration))
          {
            // IsOS admits the complete cross-core edge before handing EOS its
            // owner projection. EOS retains the binding for run-fenced ingress.
            continue;
          }
          let source_node = self.node(&source.node).ok_or_else(|| {
            ProfileError(format!(
              "node {} input {input_name} references missing node {}",
              node.path(),
              source.node
            ))
          })?;
          if registry
            .get(&source_node.node_type)
            .and_then(|definition| definition.implementation.as_ref())
            .is_some_and(|implementation| implementation.abi.as_deref() == Some("isos_node_v3"))
            && !pool::is_ingest(&node.node_type)
          {
            return Err(ProfileError(format!(
              "v3 source {} supports graph delivery only to a host pool writer",
              source_node.path()
            )));
          }
          let (_, effective_outputs) = self.effective_ports(source_node, registry)?;
          let output = effective_outputs
            .iter()
            .find(|port| port.name == source.output)
            .ok_or_else(|| {
              ProfileError(format!(
                "node {} has unknown source output {}",
                node.path(),
                source.output
              ))
            })?;
          if source.node == node.path || input.data_type != output.data_type {
            return Err(ProfileError(format!(
              "node {} input {input_name} has incompatible source",
              node.path()
            )));
          }
        }
      }
    }
    camera_flow::validate_sources(self, registry)?;
    camera_control::bindings(self, registry)?;
    pool::validate(self, registry)?;
    for node in self
      .all_nodes()
      .filter(|node| pool::is_export(&node.node_type, registry))
    {
      for binding in node
        .resources
        .values()
        .filter(|binding| binding.selection == pool::PoolSelection::History)
      {
        let source = self
          .cores
          .values()
          .find_map(|core| core.pools.get(&binding.pool));
        if source.is_some_and(|source| binary_media_ancestry(self, &source.source_node, registry)) {
          return Err(ProfileError(format!(
            "binary media export {} supports latest/newer only; history is not qualified",
            node.path()
          )));
        }
      }
    }
    edge_contract::validate(self, registry)?;
    let mut dependencies: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for node in self.all_nodes().filter(|node| {
      registry
        .get(&node.node_type)
        .is_some_and(|kind| kind.lifecycle == Lifecycle::Process)
    }) {
      let mut seen = BTreeSet::new();
      let mut predecessors = Vec::new();
      if let Some(values) = node
        .settings
        .get("depends_on")
        .and_then(toml::Value::as_array)
      {
        for value in values {
          let path = value.as_str().expect("validated string array");
          let predecessor = self.node(path).ok_or_else(|| {
            ProfileError(format!(
              "node {} depends on missing node {path}",
              node.path()
            ))
          })?;
          if registry
            .get(&predecessor.node_type)
            .is_none_or(|kind| kind.lifecycle != Lifecycle::Process)
            || path == node.path()
            || !seen.insert(path)
          {
            return Err(ProfileError(format!(
              "node {} has invalid process dependency {path}",
              node.path()
            )));
          }
          predecessors.push(path.to_owned());
        }
      }
      dependencies.insert(node.path().to_owned(), predecessors);
    }
    let mut visited = BTreeSet::new();
    let mut active = BTreeSet::new();
    for path in dependencies.keys() {
      visit_dependency(path, &dependencies, &mut active, &mut visited)?;
    }
    // One graph-owned route reaches each actuator; the map makes a second
    // source for the same input impossible before runtime admission.
    let mut binding_targets: BTreeMap<&str, &str> = BTreeMap::new();
    for node in self
      .hardware_nodes()
      .filter(|node| node.kind != NodeKind::Camera)
    {
      let Some(sources) = node.inputs.get("command") else {
        // Package v2 hardware uses the owner's implicit Dispatcher route.
        if node.adapter.package.is_some()
          && matches!(
            node.node_type.as_str(),
            "eos.hardware.base.normalized_axes@v0.2"
              | "eos.hardware.base.motion@v0.2"
              | "eos.hardware.manipulator.normalized_cartesian@v0.2"
              | "eos.hardware.gripper.binary@v0.2"
              | "eos.hardware.torso.normalized_axes@v0.2"
              | "eos.hardware.gimbal.normalized_axes@v0.2"
          )
        {
          continue;
        }
        if node.node_type == "eos.hardware.mock.arm@v0.2" {
          continue;
        }
        return Err(ProfileError(format!(
          "actuator {} requires a command edge",
          node.path()
        )));
      };
      let dispatcher_output = match node.kind {
        NodeKind::Base => "base_command",
        NodeKind::Manipulator => "manipulator_command",
        NodeKind::Gripper | NodeKind::Torso | NodeKind::Gimbal => "command",
        _ => unreachable!(),
      };
      let mut dispatcher_route = false;
      for source in sources.values() {
        let sender = self
          .node(&source.node)
          .expect("validated connection source");
        if matches!(
          sender.node_type.as_str(),
          "isos.eos_dispatcher.control@v0.2"
        ) && source.output == dispatcher_output
        {
          dispatcher_route = true;
        } else if is_primitive_binding(&sender.node_type, node.kind) && source.output == "command" {
          if binding_targets.insert(sender.path(), node.path()).is_some() {
            return Err(ProfileError(format!(
              "primitive binding {} targets multiple devices",
              sender.path()
            )));
          }
          validate_primitive_binding(sender, node)?;
        } else {
          return Err(ProfileError(format!(
            "actuator {} has an unadmitted command source",
            node.path()
          )));
        }
      }
      if dispatcher_route && sources.values().len() != 1 {
        return Err(ProfileError(format!(
          "actuator {} mixes dispatcher and binding command sources",
          node.path()
        )));
      }
    }
    for binding in self
      .all_nodes()
      .filter(|node| is_any_primitive_binding(&node.node_type))
    {
      if !binding_targets.contains_key(binding.path()) {
        return Err(ProfileError(format!(
          "primitive binding {} requires exactly one hardware target",
          binding.path()
        )));
      }
    }
    Ok(())
  }
}

pub(crate) fn external_bridge_input(
  node: &NodeProfile,
  definition: &NodeType,
  input: &Port,
  input_name: &str,
  source_node: &str,
) -> bool {
  if definition.kind == NodeKind::Camera && input_name == "control" {
    return node.node_type == camera_control::CONTROL_TYPE
      && camera_control::canonical(input)
      && camera_control::valid_ui_source(source_node);
  }
  node.path().starts_with("eos/")
    && !source_node.starts_with("eos/")
    && source_node != node.path()
    && input.transport == Some(PortTransport::UnixSocket)
    && definition.bridge.as_ref().is_some_and(|bridge| {
      bridge.adapter == "unix_socket" && bridge.inputs.iter().any(|name| name == input_name)
    })
}

fn visit_dependency(
  path: &str,
  dependencies: &BTreeMap<String, Vec<String>>,
  active: &mut BTreeSet<String>,
  visited: &mut BTreeSet<String>,
) -> Result<(), ProfileError> {
  if visited.contains(path) {
    return Ok(());
  }
  if !active.insert(path.to_owned()) {
    return Err(ProfileError(format!("process dependency cycle at {path}")));
  }
  for predecessor in &dependencies[path] {
    visit_dependency(predecessor, dependencies, active, visited)?;
  }
  active.remove(path);
  visited.insert(path.to_owned());
  Ok(())
}

fn valid_segment(segment: &str) -> bool {
  !segment.is_empty()
    && segment
      .bytes()
      .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn normalize_reference(
  path: &mut String,
  forms: &mut BTreeSet<&'static str>,
) -> Result<(), ProfileError> {
  let form = if path.starts_with("cores/") {
    "qualified"
  } else {
    "compact"
  };
  let canonical =
    canonical_node_path(path).ok_or_else(|| ProfileError(format!("invalid node path: {path}")))?;
  forms.insert(form);
  *path = canonical;
  Ok(())
}

fn is_any_primitive_binding(node_type: &str) -> bool {
  matches!(
    node_type,
    "isos.eos_dispatcher.primitive_base@v0.2" | "isos.eos_dispatcher.primitive_manipulator@v0.2"
  )
}

fn is_primitive_binding(node_type: &str, kind: NodeKind) -> bool {
  matches!(
    (node_type, kind),
    ("isos.eos_dispatcher.primitive_base@v0.2", NodeKind::Base)
      | (
        "isos.eos_dispatcher.primitive_manipulator@v0.2",
        NodeKind::Manipulator
      )
  )
}

fn binary_media_ancestry(profile: &Profile, source: &str, registry: &NodeTypeRegistry) -> bool {
  let mut pending = vec![source.to_owned()];
  let mut seen = BTreeSet::new();
  while let Some(path) = pending.pop() {
    if !seen.insert(path.clone()) {
      continue;
    }
    let Some(node) = profile.node(&path) else {
      continue;
    };
    if registry
      .get(&node.node_type)
      .and_then(|definition| definition.implementation.as_ref())
      .is_some_and(|implementation| implementation.abi.as_deref() == Some("isos_node_v3"))
    {
      return true;
    }
    if pool::is_ingest(&node.node_type) {
      for source in node.inputs.values().flat_map(PortSources::values) {
        pending.push(source.node.clone());
      }
    } else if pool::is_export(&node.node_type, registry) {
      for binding in node.resources.values() {
        if let Some(pool) = profile
          .cores
          .values()
          .find_map(|core| core.pools.get(&binding.pool))
        {
          pending.push(pool.source_node.clone());
        }
      }
    }
  }
  false
}

fn validate_primitive_binding(
  binding: &NodeProfile,
  device: &NodeProfile,
) -> Result<(), ProfileError> {
  let name = binding.settings["primitive_name"]
    .as_str()
    .expect("validated primitive name");
  let version = binding.settings["primitive_version"]
    .as_str()
    .expect("validated primitive version");
  let mode = binding.settings["movement_type"]
    .as_str()
    .expect("validated movement type");
  let supported = matches!(
    (name, version, mode, device.kind),
    ("base.velocity", "1.0.0", "body_velocity", NodeKind::Base)
      | (
        "arm.movej",
        "1.0.0",
        "joint_positions",
        NodeKind::Manipulator
      )
  );
  if !supported
    || !device
      .movement
      .as_ref()
      .is_some_and(|movement| movement.modes.iter().any(|m| m == mode))
  {
    return Err(ProfileError(format!(
      "primitive binding {} is incompatible with {}",
      binding.path(),
      device.path()
    )));
  }
  Ok(())
}
