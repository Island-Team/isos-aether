use std::{
  collections::{BTreeMap, BTreeSet},
  sync::LazyLock,
};

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};

use crate::{valid_segment, NodeKind, NodeProfile, PackageRef, ProfileError};

static TYPE_IDL: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
  let source: serde_json::Value = serde_json::from_str(include_str!(
    "../../../contract/foundation/schemas/graph/node-type.v3.schema.json"
  ))
  .expect("embedded node type IDL is JSON");
  jsonschema::validator_for(&source).expect("embedded node type IDL is valid")
});

pub use island_node_sdk::DataTypeDescriptor;

/// Keep the registry-checked value and its wire representation together.
/// Camera codec checks and pool admission remain the caller's responsibility.
pub struct ValidatedPayload<'a> {
  value: &'a serde_json::Value,
  bytes: Vec<u8>,
}

impl<'a> ValidatedPayload<'a> {
  pub fn into_parts(self) -> (&'a serde_json::Value, Vec<u8>) {
    (self.value, self.bytes)
  }
}

use island_node_sdk::DataTypeOrigin;
#[cfg(test)]
use island_node_sdk::compiled_data_schema;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Lifecycle {
  Internal,
  Process,
  Adapter,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PortDataType {
  CameraFrame,
  BaseObservation,
  ManipulatorObservation,
  BaseMovement,
  ManipulatorMovement,
  ControlRequest,
  CommandOutcome,
  SkillOutcome,
  Health,
  Status,
  ObservationRef,
  ContextSnapshot,
  PlanProposal,
  VisionFrame,
  Custom(String),
}

impl PortDataType {
  pub fn id(&self) -> &str {
    match self {
      Self::CameraFrame => "camera_frame",
      Self::BaseObservation => "base_observation",
      Self::ManipulatorObservation => "manipulator_observation",
      Self::BaseMovement => "base_movement",
      Self::ManipulatorMovement => "manipulator_movement",
      Self::ControlRequest => "control_request",
      Self::CommandOutcome => "command_outcome",
      Self::SkillOutcome => "skill_outcome",
      Self::Health => "health",
      Self::Status => "status",
      Self::ObservationRef => "observation_ref",
      Self::ContextSnapshot => "context_snapshot",
      Self::PlanProposal => "plan_proposal",
      Self::VisionFrame => "vision_frame",
      Self::Custom(id) => id,
    }
  }
}

impl Serialize for PortDataType {
  fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(self.id())
  }
}

impl<'de> Deserialize<'de> for PortDataType {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    let id = String::deserialize(deserializer)?;
    Ok(match id.as_str() {
      "camera_frame" => Self::CameraFrame,
      "base_observation" => Self::BaseObservation,
      "manipulator_observation" => Self::ManipulatorObservation,
      "base_movement" => Self::BaseMovement,
      "manipulator_movement" => Self::ManipulatorMovement,
      "control_request" => Self::ControlRequest,
      "command_outcome" => Self::CommandOutcome,
      "skill_outcome" => Self::SkillOutcome,
      "health" => Self::Health,
      "status" => Self::Status,
      "observation_ref" => Self::ObservationRef,
      "context_snapshot" => Self::ContextSnapshot,
      "plan_proposal" => Self::PlanProposal,
      "vision_frame" => Self::VisionFrame,
      _ => Self::Custom(id),
    })
  }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PortTransport {
  None,
  InProcess,
  UnixSocket,
  Http,
  Websocket,
  Ros2,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryMode {
  Declaration,
  #[default]
  Message,
  Event,
  Stream,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DataClass {
  Image,
  Observation,
  Command,
  Event,
  State,
  Opaque,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PortCardinality {
  #[default]
  One,
  Many,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Port {
  pub name: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub port_type: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub port_types: Option<Vec<String>>,
  pub data_type: PortDataType,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub contract: Option<PortContractRef>,
  pub required: bool,
  #[serde(default)]
  pub cardinality: PortCardinality,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub description: Option<String>,
  // Accepted when reading previously verified package declarations.
  #[serde(default, rename = "frequency_hz", skip_serializing)]
  _legacy_frequency: serde::de::IgnoredAny,
  #[serde(default, rename = "max_rate_hz", skip_serializing)]
  _legacy_max_rate: serde::de::IgnoredAny,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub transport: Option<PortTransport>,
  #[serde(default)]
  pub delivery_mode: DeliveryMode,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub data_class: Option<DataClass>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PortContractRef {
  pub owner: String,
  pub id: String,
  pub version: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingType {
  String,
  PositiveInteger,
  PositiveNumber,
  NonnegativeInteger,
  StringArray,
  StringTable,
  ObjectArray,
  Object,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Setting {
  pub name: String,
  pub data_type: SettingType,
  pub required: bool,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub default: Option<toml::Value>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub description: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub unit: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub min: Option<serde_json::Number>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub max: Option<serde_json::Number>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub choices: Vec<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub selector: Option<SettingSelector>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub items_schema: Option<serde_json::Value>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub min_items: Option<usize>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub max_items: Option<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectorProvider {
  Package,
  Registry,
  Graph,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum PackageSource {
  #[serde(rename = "node.package")]
  NodePackage,
  #[serde(rename = "node.adapter.package")]
  NodeAdapterPackage,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SettingSelector {
  pub provider: SelectorProvider,
  pub resource: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub package_from: Option<PackageSource>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NodeType {
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub interaction_roles: Vec<String>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub endpoints: Vec<island_node_sdk::EndpointDescriptor>,
  pub id: String,
  /// Operator-facing type description.
  pub description: String,
  pub core: String,
  pub layer: String,
  pub group: String,
  pub kind: NodeKind,
  pub lifecycle: Lifecycle,
  pub capabilities: Vec<String>,
  pub settings: Vec<Setting>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub extensions: Vec<crate::NodeExtension>,
  pub inputs: Vec<Port>,
  pub outputs: Vec<Port>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub implementation: Option<ImplementationDescriptor>,
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub service_inputs: BTreeMap<String, ServiceDescriptor>,
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub service_outputs: BTreeMap<String, ServiceDescriptor>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub bridge: Option<BridgeDeclaration>,
  /// Required for package actuator types.
  #[serde(default)]
  pub safety_adapter_type: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ImplementationDescriptor {
  pub kind: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub abi: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub library: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub interface: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub version: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub lifecycle_adapter: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NativeLibrary {
  pub path: String,
  pub sha256: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AdapterLibrary {
  pub family: String,
  pub library: String,
  pub sha256: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceDescriptor {
  pub owner: String,
  pub service: String,
  pub version: String,
  pub protocol: String,
  pub carrier: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub socket_protocol: Option<String>,
  #[serde(default)]
  pub required: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BridgeDeclaration {
  pub adapter: String,
  pub inputs: Vec<String>,
  pub outputs: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SafetyAdapterType {
  pub id: String,
  pub kind: NodeKind,
  pub movement_modes: Vec<String>,
  pub supports_stop: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AdapterFamilyDescriptor {
  pub id: String,
  pub device_kinds: Vec<NodeKind>,
  pub transport: PortTransport,
  pub description: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub settings_schema: Option<serde_json::Value>,
  #[serde(default)]
  pub supported_primitives: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CatalogAdapterFamily {
  #[serde(flatten)]
  pub descriptor: AdapterFamilyDescriptor,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub package: Option<PackageRef>,
  pub compiled: bool,
  /// Package families require a verified shared library at EOS launch.
  pub loadable: bool,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub reason: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PrimitiveSpec {
  pub name: &'static str,
  pub version: &'static str,
  pub device_class: &'static str,
  pub movement_type: &'static str,
  pub description: &'static str,
}

pub const PRIMITIVE_SPECS: &[PrimitiveSpec] = &[
  PrimitiveSpec {
    name: "base.velocity",
    version: "1.0.0",
    device_class: "base",
    movement_type: "body_velocity",
    description: "Body-frame base velocity",
  },
  PrimitiveSpec {
    name: "arm.movej",
    version: "1.0.0",
    device_class: "manipulator",
    movement_type: "joint_positions",
    description: "Full joint-position target",
  },
];

#[derive(Clone, Debug, Default)]
pub struct NodeTypeRegistry {
  types: BTreeMap<String, NodeType>,
  safety_adapters: BTreeMap<String, SafetyAdapterType>,
  packages: BTreeMap<String, PackageRef>,
  data_types: island_node_sdk::DataTypeRegistry,
  data_packages: BTreeMap<String, PackageRef>,
  codecs: BTreeSet<String>,
  adapter_families: BTreeMap<String, AdapterFamilyDescriptor>,
  family_packages: BTreeMap<String, PackageRef>,
  native_libraries: BTreeMap<String, std::path::PathBuf>,
  native_digests: BTreeMap<String, String>,
  family_libraries: BTreeMap<String, std::path::PathBuf>,
  family_digests: BTreeMap<String, String>,
  port_routes: Vec<serde_json::Value>,
  bridge_adapters: Vec<serde_json::Value>,
}

/// Verified package contribution passed by IsOS, separate from graph instances.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NodeTypeContribution {
  pub package: PackageRef,
  #[serde(default)]
  pub libraries: Vec<NativeLibrary>,
  #[serde(default)]
  pub adapters: Vec<AdapterLibrary>,
  #[serde(default)]
  pub port_routes: Vec<serde_json::Value>,
  #[serde(default)]
  pub bridge_adapters: Vec<serde_json::Value>,
  #[serde(default)]
  pub node_types: Vec<NodeType>,
  #[serde(default)]
  pub safety_adapters: Vec<SafetyAdapterType>,
  #[serde(default)]
  pub data_types: Vec<DataTypeDescriptor>,
  #[serde(default)]
  pub adapter_families: Vec<AdapterFamilyDescriptor>,
}

fn safe_library_path(path: &str) -> bool {
  let path = std::path::Path::new(path);
  path.extension().is_some_and(|ext| ext == "so")
    && !path.is_absolute()
    && path
      .components()
      .all(|component| matches!(component, std::path::Component::Normal(_)))
}

fn valid_digest(digest: &str) -> bool {
  digest.len() == 64
    && digest
      .bytes()
      .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn verify_native_libraries(
  path: &std::path::Path,
  contribution: &NodeTypeContribution,
) -> Result<(), ProfileError> {
  let root = contribution_root(path)?;
  for library in &contribution.libraries {
    if !safe_library_path(&library.path) || !valid_digest(&library.sha256) {
      return Err(ProfileError(format!(
        "invalid native library declaration: {}",
        library.path
      )));
    }
    let candidate = root.join(&library.path);
    let resolved = candidate
      .canonicalize()
      .map_err(|error| ProfileError(format!("{}: {error}", candidate.display())))?;
    if !resolved.starts_with(&root) || !resolved.is_file() {
      return Err(ProfileError(format!(
        "native library escapes verified package: {}",
        library.path
      )));
    }
    let bytes = std::fs::read(&resolved)
      .map_err(|error| ProfileError(format!("{}: {error}", resolved.display())))?;
    if bytes.len() > 64 * 1024 * 1024 {
      return Err(ProfileError(format!(
        "native library exceeds 64 MiB: {}",
        library.path
      )));
    }
    let digest = format!("{:x}", Sha256::digest(&bytes));
    if digest != library.sha256 {
      return Err(ProfileError(format!(
        "native library digest mismatch: {}",
        library.path
      )));
    }
  }
  Ok(())
}

fn contribution_root(path: &std::path::Path) -> Result<std::path::PathBuf, ProfileError> {
  let parent = path
    .parent()
    .ok_or_else(|| ProfileError("node contribution has no package directory".into()))?;
  let receipt = parent.join("receipt.json");
  let linked = std::fs::read(&receipt)
    .ok()
    .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
    .and_then(|value| value["local_link"].as_str().map(std::path::PathBuf::from));
  let root = linked.unwrap_or_else(|| parent.to_path_buf());
  root
    .canonicalize()
    .map_err(|error| ProfileError(format!("{}: {error}", root.display())))
}

impl NodeTypeRegistry {
  pub fn with_contribution_files(paths: &[std::path::PathBuf]) -> Result<Self, ProfileError> {
    Self::with_datatype_providers(paths, &[])
  }

  pub fn with_datatype_providers(
    paths: &[std::path::PathBuf],
    providers: &[std::path::PathBuf],
  ) -> Result<Self, ProfileError> {
    let mut registry = Self::builtin();
    let mut contributions = Vec::new();
    for path in paths.iter().chain(providers) {
      let bytes =
        std::fs::read(path).map_err(|e| ProfileError(format!("{}: {e}", path.display())))?;
      if bytes.len() > 1024 * 1024 {
        return Err(ProfileError(format!(
          "{}: node type contribution exceeds 1 MiB",
          path.display()
        )));
      }
      let mut contribution: NodeTypeContribution = serde_json::from_slice(&bytes)
        .map_err(|e| ProfileError(format!("{}: {e}", path.display())))?;
      contribution.package.validate()?;
      for descriptor in std::mem::take(&mut contribution.data_types) {
        let id = descriptor.id.clone();
        registry.register_data_type(descriptor)?;
        registry
          .data_packages
          .entry(id)
          .or_insert_with(|| contribution.package.clone());
      }
      contributions.push((path, contribution));
    }
    for (path, contribution) in contributions.into_iter().take(paths.len()) {
      verify_native_libraries(path, &contribution)?;
      let adapter_libraries: Vec<(String, String, String)> = contribution
        .adapters
        .iter()
        .map(|adapter| {
          let declared = contribution
            .libraries
            .iter()
            .find(|library| library.path == adapter.library);
          if !contribution
            .adapter_families
            .iter()
            .any(|family| family.id == adapter.family)
            || declared.is_none_or(|library| library.sha256 != adapter.sha256)
          {
            return Err(ProfileError(format!(
              "adapter {} lacks a matching verified family and library",
              adapter.family
            )));
          }
          Ok((
            adapter.family.clone(),
            adapter.library.clone(),
            adapter.sha256.clone(),
          ))
        })
        .collect::<Result<_, _>>()?;
      let native_types: Vec<(String, String, String)> = contribution
        .node_types
        .iter()
        .filter_map(|node| {
          let implementation = node.implementation.as_ref()?;
          if implementation.kind != "native_plugin" {
            return None;
          }
          let library = implementation.library.clone()?;
          let digest = contribution
            .libraries
            .iter()
            .find(|item| item.path == library)?
            .sha256
            .clone();
          Some((node.id.clone(), library, digest))
        })
        .collect();
      registry.register_contribution(contribution)?;
      for (id, library, digest) in native_types {
        registry.native_libraries.insert(
          id.clone(),
          contribution_root(path)?
            .join(library)
            .canonicalize()
            .map_err(|error| ProfileError(error.to_string()))?,
        );
        registry.native_digests.insert(id, digest);
      }
      for (family, library, digest) in adapter_libraries {
        let resolved = contribution_root(path)?
          .join(library)
          .canonicalize()
          .map_err(|error| ProfileError(error.to_string()))?;
        if registry
          .family_libraries
          .insert(family.clone(), resolved)
          .is_some()
        {
          return Err(ProfileError(format!(
            "duplicate adapter library for {family}"
          )));
        }
        registry.family_digests.insert(family, digest);
      }
    }
    Ok(registry)
  }
  pub fn builtin() -> Self {
    let mut registry = Self::default();
    registry.codecs.insert("json_v1".into());
    for descriptor in eos_builtin_nodes::contracts::data_types("registry") {
      registry
        .register_builtin_data_type(
          serde_json::from_value(descriptor).expect("canonical data descriptor"),
        )
        .expect("valid canonical built-in data type");
    }
    for descriptor in eos_builtin_nodes::pool::data_types() {
      registry
        .register_builtin_data_type(
          serde_json::from_value(descriptor).expect("pool data descriptor"),
        )
        .expect("valid pool data type");
    }
    for descriptor in eos_builtin_nodes::inference::data_types() {
      registry
        .register_builtin_data_type(
          serde_json::from_value(descriptor).expect("inference data descriptor"),
        )
        .expect("valid inference data type");
    }
    registry
      .register_safety_adapter(SafetyAdapterType {
        id: "mock_arm".into(),
        kind: NodeKind::Manipulator,
        movement_modes: vec!["joint_positions".into()],
        supports_stop: true,
      })
      .expect("valid built-in safety adapter");
    for (id, kind, mode) in [
      ("base_velocity", NodeKind::Base, "body_velocity"),
      (
        "manipulator_joint_position",
        NodeKind::Manipulator,
        "joint_positions",
      ),
      ("base_normalized_axes", NodeKind::Base, "normalized_axes"),
      (
        "manipulator_normalized_cartesian",
        NodeKind::Manipulator,
        "normalized_cartesian",
      ),
      ("gripper_binary", NodeKind::Gripper, "binary"),
      ("torso_normalized_axes", NodeKind::Torso, "normalized_axes"),
      (
        "gimbal_normalized_axes",
        NodeKind::Gimbal,
        "normalized_axes",
      ),
    ] {
      registry
        .register_safety_adapter(SafetyAdapterType {
          id: id.into(),
          kind,
          movement_modes: vec![mode.into()],
          supports_stop: true,
        })
        .expect("valid general safety declaration");
    }
    registry
      .register_safety_adapter(SafetyAdapterType {
        id: "manipulator_joint_and_pose".into(),
        kind: NodeKind::Manipulator,
        movement_modes: vec!["joint_positions".into(), "end_effector_pose".into()],
        supports_stop: true,
      })
      .expect("valid joint and pose safety declaration");
    registry
      .register_safety_adapter(SafetyAdapterType {
        id: "base_axes_and_posture".into(),
        kind: NodeKind::Base,
        movement_modes: vec!["normalized_axes".into(), "posture".into()],
        supports_stop: true,
      })
      .expect("valid base axes and posture safety declaration");
    registry.adapter_families.insert(
      "mock-arm".into(),
      AdapterFamilyDescriptor {
        id: "mock-arm".into(),
        device_kinds: vec![NodeKind::Manipulator],
        transport: PortTransport::InProcess,
        description: "Built-in six-joint mock arm".into(),
        settings_schema: None,
        supported_primitives: vec![],
      },
    );
    // Inline SDK payloads are compiled alongside their node. Shared identities
    // retain their canonical descriptor and cannot be replaced by local types.
    for node in eos_builtin_nodes::declarations::registry().inventory() {
      for descriptor in node["data_types"].as_array().expect("compiled datatypes") {
        let id = descriptor["id"].as_str().expect("datatype identity");
        if let Some(existing) = registry.data_types.get(id) {
          assert_eq!(
            serde_json::to_value(existing).expect("canonical descriptor"),
            *descriptor,
            "compiled datatype conflicts with canonical contract"
          );
        } else {
          registry
            .register_builtin_data_type(
              serde_json::from_value(descriptor.clone()).expect("compiled descriptor"),
            )
            .expect("valid compiled datatype");
        }
      }
    }
    for descriptor in eos_builtin_nodes::declarations::registry().metadata() {
      registry
        .register_builtin(
          serde_json::from_value(descriptor).expect("compiled built-in declaration"),
        )
        .expect("valid built-in node type");
    }
    registry
  }

  pub fn get(&self, id: &str) -> Option<&NodeType> {
    self.types.get(id)
  }

  pub fn all(&self) -> impl Iterator<Item = &NodeType> {
    self.types.values()
  }

  pub fn port_routes(&self) -> &[serde_json::Value] {
    &self.port_routes
  }
  pub fn bridge_adapters(&self) -> &[serde_json::Value] {
    &self.bridge_adapters
  }

  pub fn catalog_port_routes(&self) -> Vec<serde_json::Value> {
    let mut routes = self.port_routes.clone();
    // The synchronous SDK software host implements compatible event delivery;
    // authors do not maintain a separate node-pair table. This is deliberately
    // distinct from a FIFO graph capability or any Dispatcher command route.
    let sdk = |node: &&NodeType| {
      node.core == "eos"
        && node.kind == NodeKind::Software
        && node.lifecycle == Lifecycle::Internal
        && node
          .capabilities
          .iter()
          .any(|capability| capability == "eos_sdk_sync_v1")
        && node.implementation.as_ref().is_some_and(|implementation| {
          (implementation.kind == "native_plugin"
            && implementation.abi.as_deref() == Some("isos_node_v1"))
            || (implementation.kind == "built_in"
              && eos_builtin_nodes::declarations::registry()
                .get(&node.id)
                .is_some_and(|definition| definition.executable()))
        })
    };
    for source in self.all().filter(sdk) {
      for output in source.outputs.iter().filter(|port| {
        port.transport == Some(PortTransport::InProcess)
          && port.delivery_mode == DeliveryMode::Event
          && port.data_class != Some(DataClass::Command)
      }) {
        for target in self.all().filter(sdk) {
          for input in target.inputs.iter().filter(|input| {
            input.transport == output.transport
              && input.delivery_mode == output.delivery_mode
              && input.data_type == output.data_type
              && input.contract == output.contract
              && input.contract.is_some()
              && input.data_class == output.data_class
          }) {
            routes.push(
              serde_json::json!({"source_type":source.id,"output":output.name,
              "target_type":target.id,"input":input.name,"transport":output.transport,
              "delivery_mode":output.delivery_mode,"data_type":output.data_type,
              "contract":output.contract}),
            );
          }
        }
      }
    }
    for camera in self.all().filter(|node| {
      node.core == "eos"
        && node.kind == NodeKind::Camera
        && node.outputs.iter().any(|port| {
          port.name == "frame"
            && port.data_type.id() == "image_frame@v0.2"
            && port.transport == Some(PortTransport::InProcess)
            && port.delivery_mode == DeliveryMode::Event
            && port.data_class == Some(DataClass::Image)
        })
    }) {
      for definition in
        eos_builtin_nodes::inference::definitions().filter(|definition| definition.frame)
      {
        routes.push(serde_json::json!({"source_type":camera.id,"output":"frame",
          "target_type":definition.type_id,"input":"frame",
          "transport":"in_process","delivery_mode":"event","data_type":"image_frame@v0.2",
          "contract":{"owner":"eos","id":"image_frame@v0.2","version":"0.2"}}));
      }
    }
    for source in self
      .all()
      .filter(|node| crate::pool::is_export_definition(node))
    {
      let output = &source.outputs[0];
      for target in self.all().filter(|node| node.core == "eos") {
        for input in target.inputs.iter().filter(|input| {
          input.data_type == output.data_type
            && input.transport == Some(PortTransport::InProcess)
            && input.data_class == output.data_class
            && input.delivery_mode == output.delivery_mode
        }) {
          routes.push(serde_json::json!({"source_type":source.id,"output":output.name,"target_type":target.id,"input":input.name,"transport":"in_process","delivery_mode":"event","data_type":output.data_type.id(),"contract":output.contract}));
        }
      }
    }
    for mut route in eos_builtin_nodes::declarations::routes() {
      let target_type = route["target_type"].as_str().unwrap_or("");
      let input = route["input"].as_str().unwrap_or("");
      let source_type = route["source_type"].as_str().unwrap_or("");
      let output = route["output"].as_str().unwrap_or("");
      let port = self
        .get(target_type)
        .and_then(|node| node.inputs.iter().find(|port| port.name == input))
        .or_else(|| {
          self
            .get(source_type)
            .and_then(|node| node.outputs.iter().find(|port| port.name == output))
        });
      if let Some(port) = port {
        route["transport"] = serde_json::json!(port.transport);
        route["delivery_mode"] = serde_json::json!(port.delivery_mode);
        route["data_type"] = serde_json::json!(port.data_type);
        route["contract"] = serde_json::json!(port.contract);
        routes.push(route);
      }
    }
    routes
  }

  pub fn catalog_bridge_adapters(&self) -> Vec<serde_json::Value> {
    let mut adapters = self.bridge_adapters.clone();
    for node in self.all().filter(|node| {
      node.core == "eos"
        && node
          .capabilities
          .iter()
          .any(|capability| capability == "bridge")
    }) {
      if let Some(bridge) = node
        .bridge
        .as_ref()
        .filter(|bridge| bridge.adapter == "unix_socket")
      {
        adapters
          .push(serde_json::json!({"core":node.core,"adapter":bridge.adapter,"node_type":node.id}));
      }
    }
    adapters.sort_by_cached_key(serde_json::Value::to_string);
    adapters.dedup();
    adapters
  }

  pub fn definitions(&self) -> impl Iterator<Item = &NodeType> {
    self.all()
  }

  pub fn package_for_type(&self, id: &str) -> Option<&PackageRef> {
    self.packages.get(id)
  }

  pub fn native_library_for_type(&self, id: &str) -> Option<&std::path::Path> {
    self
      .native_libraries
      .get(id)
      .map(std::path::PathBuf::as_path)
  }

  pub fn verified_native_library_for_type(
    &self,
    id: &str,
  ) -> Result<&std::path::Path, ProfileError> {
    let library = self
      .native_library_for_type(id)
      .ok_or_else(|| ProfileError(format!("native library unavailable for {id}")))?;
    let expected = self
      .native_digests
      .get(id)
      .ok_or_else(|| ProfileError(format!("native digest unavailable for {id}")))?;
    let bytes = std::fs::read(library)
      .map_err(|error| ProfileError(format!("{}: {error}", library.display())))?;
    if bytes.len() > 64 * 1024 * 1024 || format!("{:x}", Sha256::digest(&bytes)) != *expected {
      return Err(ProfileError(format!(
        "native library changed after catalog: {}",
        library.display()
      )));
    }
    Ok(library)
  }

  pub fn verified_adapter_library_for_family(
    &self,
    family: &str,
  ) -> Result<&std::path::Path, ProfileError> {
    let library = self
      .family_libraries
      .get(family)
      .ok_or_else(|| ProfileError(format!("adapter library unavailable for {family}")))?;
    let expected = self
      .family_digests
      .get(family)
      .ok_or_else(|| ProfileError(format!("adapter digest unavailable for {family}")))?;
    let bytes = std::fs::read(library)
      .map_err(|error| ProfileError(format!("{}: {error}", library.display())))?;
    if bytes.len() > 64 * 1024 * 1024 || format!("{:x}", Sha256::digest(&bytes)) != *expected {
      return Err(ProfileError(format!(
        "adapter library changed after catalog: {}",
        library.display()
      )));
    }
    Ok(library)
  }

  pub fn data_type(&self, id: &str) -> Option<&DataTypeDescriptor> {
    self.data_types.get(id)
  }

  pub fn validate_data_payload(
    &self,
    id: &str,
    payload: &serde_json::Value,
  ) -> Result<(), ProfileError> {
    let limit = self
      .data_type(id)
      .ok_or_else(|| ProfileError(format!("unknown data type: {id}")))?
      .max_payload_bytes;
    self.validate_data_payload_with_limit(id, payload, limit)
  }

  /// An admitted image stream may exceed the catalog recommendation; its finite
  /// configured limit remains authoritative and every schema check still applies.
  pub fn validate_data_payload_with_limit(
    &self,
    id: &str,
    payload: &serde_json::Value,
    admitted_limit: u64,
  ) -> Result<(), ProfileError> {
    self
      .validate_and_encode_data_payload(id, payload, admitted_limit)
      .map(drop)
  }

  /// Retain the measured bytes only after all registry checks pass.
  pub fn validate_and_encode_data_payload<'a>(
    &self,
    id: &str,
    payload: &'a serde_json::Value,
    admitted_limit: u64,
  ) -> Result<ValidatedPayload<'a>, ProfileError> {
    let descriptor = self
      .data_type(id)
      .ok_or_else(|| ProfileError(format!("unknown data type: {id}")))?;
    if admitted_limit == 0
      || admitted_limit > isize::MAX as u64
      || (id != "image_frame@v0.2" && admitted_limit > descriptor.max_payload_bytes)
    {
      return Err(ProfileError(format!(
        "invalid admitted payload bound for {id}"
      )));
    }
    let bytes =
      island_node_sdk::validate_and_encode_data_payload(descriptor, payload, admitted_limit)
        .map_err(|error| ProfileError(error.to_string()))?;
    if id == "pose_state@v0.2" {
      let orientation = payload["orientation_xyzw"]
        .as_array()
        .ok_or_else(|| ProfileError("pose quaternion missing".into()))?;
      let norm = orientation
        .iter()
        .filter_map(serde_json::Value::as_f64)
        .map(|value| value * value)
        .sum::<f64>();
      if !norm.is_finite() || (norm - 1.0).abs() > 1e-3 {
        return Err(ProfileError("pose quaternion must have unit norm".into()));
      }
    }
    if id == "gripper_state@v0.2" {
      let mut names = BTreeSet::new();
      if payload["channels"].as_array().is_none_or(|channels| {
        channels.iter().any(|channel| {
          channel["name"]
            .as_str()
            .is_none_or(|name| !names.insert(name))
        })
      }) {
        return Err(ProfileError(
          "gripper channels must have unique names".into(),
        ));
      }
    }
    Ok(ValidatedPayload {
      value: payload,
      bytes,
    })
  }

  pub fn data_types(&self) -> impl Iterator<Item = &DataTypeDescriptor> {
    self.data_types.iter()
  }

  pub fn package_for_data_type(&self, id: &str) -> Option<&PackageRef> {
    self.data_packages.get(id)
  }

  pub fn adapter_family(&self, id: &str) -> Option<&AdapterFamilyDescriptor> {
    self.adapter_families.get(id)
  }

  pub fn package_for_adapter_family(&self, id: &str) -> Option<&PackageRef> {
    self.family_packages.get(id)
  }

  pub fn catalog_adapter_families(&self) -> Vec<CatalogAdapterFamily> {
    self
      .adapter_families
      .values()
      .map(|descriptor| {
        let package = self.family_packages.get(&descriptor.id).cloned();
        let compiled = matches!(
          (
            descriptor.id.as_str(),
            package
              .as_ref()
              .map(|p| (p.id.as_str(), p.version.as_str()))
          ),
          ("mock-cxx", None) | ("mock-arm", None)
        );
        let loadable = !compiled && self.family_libraries.contains_key(&descriptor.id);
        CatalogAdapterFamily {
          descriptor: descriptor.clone(),
          package,
          compiled,
          loadable,
          reason: if loadable {
            Some("requires verified adapter library".into())
          } else if !compiled {
            Some("no EOS adapter implementation".into())
          } else {
            None
          },
        }
      })
      .collect()
  }

  pub fn register_codec(&mut self, id: &str) -> Result<(), ProfileError> {
    if !valid_segment(id) {
      return Err(ProfileError(format!("invalid codec ID: {id}")));
    }
    self.codecs.insert(id.into());
    Ok(())
  }

  pub fn register_contribution(
    &mut self,
    contribution: NodeTypeContribution,
  ) -> Result<(), ProfileError> {
    contribution.package.validate()?;
    for route in &contribution.port_routes {
      if !route.is_object()
        || route["source_type"].as_str().is_none_or(str::is_empty)
        || route["target_type"].as_str().is_none_or(str::is_empty)
        || !["in_process", "unix_socket"].contains(&route["transport"].as_str().unwrap_or(""))
      {
        return Err(ProfileError("invalid contributed EOS port route".into()));
      }
    }
    for bridge in &contribution.bridge_adapters {
      if bridge["core"] != "eos" {
        continue;
      }
      if bridge["adapter"].as_str().is_none_or(str::is_empty)
        || bridge["node_type"].as_str().is_none_or(str::is_empty)
      {
        return Err(ProfileError(
          "invalid contributed EOS bridge adapter".into(),
        ));
      }
    }
    let mut library_paths = BTreeSet::new();
    for library in &contribution.libraries {
      if !safe_library_path(&library.path)
        || !valid_digest(&library.sha256)
        || !library_paths.insert(library.path.as_str())
      {
        return Err(ProfileError(format!(
          "invalid or duplicate native library: {}",
          library.path
        )));
      }
    }
    let mut next = self.clone();
    next.port_routes.extend(
      contribution
        .port_routes
        .iter()
        .filter(|route| {
          route["source_type"]
            .as_str()
            .is_some_and(|id| id.starts_with("eos."))
            || route["target_type"]
              .as_str()
              .is_some_and(|id| id.starts_with("eos."))
        })
        .cloned(),
    );
    next.bridge_adapters.extend(
      contribution
        .bridge_adapters
        .iter()
        .filter(|bridge| bridge["core"] == "eos")
        .cloned(),
    );
    for descriptor in contribution.data_types {
      let id = descriptor.id.clone();
      next.register_data_type(descriptor)?;
      next.data_packages.insert(id, contribution.package.clone());
    }
    for family in contribution.adapter_families {
      let mut kinds = BTreeSet::new();
      let mut primitives = BTreeSet::new();
      if !valid_segment(&family.id)
        || family.device_kinds.is_empty()
        || family.device_kinds.iter().any(|kind| {
          !matches!(
            kind,
            NodeKind::Camera
              | NodeKind::Base
              | NodeKind::Manipulator
              | NodeKind::Gripper
              | NodeKind::Torso
              | NodeKind::Gimbal
          ) || !kinds.insert(*kind)
        })
        || family.description.trim().is_empty()
        || family
          .settings_schema
          .as_ref()
          .is_some_and(|schema| !schema.is_object())
        || family.supported_primitives.iter().any(|primitive| {
          !primitives.insert(primitive)
            || !PRIMITIVE_SPECS
              .iter()
              .any(|spec| format!("{}@{}", spec.name, spec.version) == *primitive)
        })
        || next.adapter_families.contains_key(&family.id)
      {
        return Err(ProfileError(format!(
          "invalid or duplicate adapter family: {}",
          family.id
        )));
      }
      next
        .family_packages
        .insert(family.id.clone(), contribution.package.clone());
      next.adapter_families.insert(family.id.clone(), family);
    }
    for adapter in contribution.safety_adapters {
      next.register_safety_adapter(adapter)?;
    }
    for definition in contribution.node_types {
      if definition.core != "eos" {
        continue;
      }
      if !definition.id.starts_with("eos.") || !definition.id.ends_with("@v0.2") {
        return Err(ProfileError(format!(
          "EOS package node type must use the current graph contract: {}",
          definition.id
        )));
      }
      {
        match definition.implementation.as_ref() {
          Some(implementation)
            if implementation.kind == "host_pool"
              && crate::pool::is_export_definition(&definition) => {}
          Some(implementation) if implementation.kind == "native_plugin" => {
            if implementation.abi.as_deref() == Some("isos_node_v3")
              && (!matches!(definition.kind, NodeKind::Camera | NodeKind::Software)
                || definition.safety_adapter_type.is_some()
                || definition
                  .inputs
                  .iter()
                  .chain(&definition.outputs)
                  .any(|port| {
                    port.data_type.id() != "image_frame@v0.2"
                      || port
                        .data_class
                        .is_some_and(|class| class != DataClass::Image)
                  }))
            {
              return Err(ProfileError(format!(
                "v3 supports only observation/software image ports: {}",
                definition.id
              )));
            }
            let library = implementation.library.as_deref().unwrap_or("");
            if !matches!(
              implementation.abi.as_deref(),
              Some("isos_node_v1" | "isos_node_v2" | "isos_node_v3")
            ) || !library_paths.contains(library)
              || implementation.interface.is_some()
              || implementation.version.is_some()
              || implementation.lifecycle_adapter.is_some()
            {
              return Err(ProfileError(format!(
                "invalid native implementation for {}",
                definition.id
              )));
            }
          }
          Some(implementation) if implementation.kind == "managed_process" => {
            if implementation
              .interface
              .as_deref()
              .is_none_or(str::is_empty)
              || implementation.version.as_deref() != Some("1")
              || implementation
                .lifecycle_adapter
                .as_deref()
                .is_none_or(str::is_empty)
              || implementation.library.is_some()
              || implementation.abi.is_some()
            {
              return Err(ProfileError(format!(
                "invalid external implementation for {}",
                definition.id
              )));
            }
          }
          _ => {
            return Err(ProfileError(format!(
              "package node type {} requires a supported implementation",
              definition.id
            )));
          }
        }
      }
      let id = definition.id.clone();
      next.register(definition)?;
      next.packages.insert(id, contribution.package.clone());
    }
    for route in &next.port_routes {
      for (type_key, port_key, output) in [
        ("source_type", "output", true),
        ("target_type", "input", false),
      ] {
        let Some(type_id) = route[type_key].as_str() else {
          return Err(ProfileError("route type missing".into()));
        };
        if !type_id.starts_with("eos.") {
          continue;
        }
        let Some(node) = next.get(type_id) else {
          return Err(ProfileError(format!(
            "EOS route references unknown type {type_id}"
          )));
        };
        let ports = if output { &node.outputs } else { &node.inputs };
        let Some(port) = ports
          .iter()
          .find(|port| Some(port.name.as_str()) == route[port_key].as_str())
        else {
          return Err(ProfileError(format!(
            "EOS route references missing port on {type_id}"
          )));
        };
        if serde_json::to_value(port.transport).ok().as_ref() != Some(&route["transport"])
          || serde_json::to_value(port.delivery_mode).ok().as_ref() != Some(&route["delivery_mode"])
          || port.data_type.id() != route["data_type"].as_str().unwrap_or("")
          || serde_json::to_value(&port.contract).ok().as_ref() != Some(&route["contract"])
        {
          return Err(ProfileError(format!(
            "EOS route disagrees with {type_id} port {}",
            port.name
          )));
        }
      }
    }
    *self = next;
    Ok(())
  }

  pub fn register(&mut self, definition: NodeType) -> Result<(), ProfileError> {
    for port in definition.inputs.iter().chain(&definition.outputs) {
      if (port.delivery_mode == DeliveryMode::Declaration)
        != (port.transport == Some(PortTransport::None))
      {
        return Err(ProfileError(format!(
          "node type {} port {} has inconsistent static transport",
          definition.id, port.name
        )));
      }
      if port.delivery_mode == DeliveryMode::Declaration {
        if port.contract.is_some() {
          return Err(ProfileError(format!(
            "node type {} static port {} has a live contract",
            definition.id, port.name
          )));
        }
      } else if !port.contract.as_ref().is_some_and(|contract| {
        !contract.owner.trim().is_empty()
          && !contract.id.trim().is_empty()
          && !contract.version.trim().is_empty()
      }) {
        return Err(ProfileError(format!(
          "node type {} live port {} requires a protocol contract",
          definition.id, port.name
        )));
      }
      let descriptor = self.data_types.get(port.data_type.id()).ok_or_else(|| {
        ProfileError(format!(
          "node type {} uses unknown data type {}",
          definition.id,
          port.data_type.id()
        ))
      })?;
      if port
        .contract
        .as_ref()
        .is_some_and(|c| c.owner == "isos" && c.version == "1.1")
      {
        if matches!(definition.kind, NodeKind::Software | NodeKind::Camera)
          || !definition
            .inputs
            .iter()
            .any(|input| std::ptr::eq(input, port))
          || port.data_class != Some(DataClass::Command)
          || !definition
            .capabilities
            .iter()
            .any(|mode| mode == "declared_command")
          || !port
            .contract
            .as_ref()
            .is_some_and(|c| c.id == port.data_type.id())
        {
          return Err(ProfileError(
            "protobuf command requires exact typed actuator binding".into(),
          ));
        }
        island_node_sdk::command_metadata(descriptor).map_err(|e| ProfileError(e.to_string()))?;
      }
      if !self.codecs.contains(&descriptor.codec) {
        return Err(ProfileError(format!(
          "node type {} requires uncompiled codec {}",
          definition.id, descriptor.codec
        )));
      }
    }
    if matches!(
      definition.kind,
      NodeKind::Base
        | NodeKind::Manipulator
        | NodeKind::Gripper
        | NodeKind::Torso
        | NodeKind::Gimbal
    ) {
      let safety = definition
        .safety_adapter_type
        .as_deref()
        .and_then(|id| self.safety_adapters.get(id))
        .ok_or_else(|| {
          ProfileError(format!(
            "custom actuator type {} requires a registered safety adapter",
            definition.id
          ))
        })?;
      if safety.kind != definition.kind
        || !safety.supports_stop
        || !definition
          .capabilities
          .iter()
          .all(|mode| safety.movement_modes.contains(mode))
      {
        return Err(ProfileError(format!(
          "custom actuator type {} has incompatible safety adapter",
          definition.id
        )));
      }
    }
    self.register_builtin(definition)
  }

  pub fn register_data_type(&mut self, descriptor: DataTypeDescriptor) -> Result<(), ProfileError> {
    self
      .data_types
      .insert(descriptor, DataTypeOrigin::Contributed)
      .map_err(|error| ProfileError(error.to_string()))
  }

  fn register_builtin_data_type(
    &mut self,
    descriptor: DataTypeDescriptor,
  ) -> Result<(), ProfileError> {
    self
      .data_types
      .insert(descriptor, DataTypeOrigin::Canonical)
      .map_err(|error| ProfileError(error.to_string()))
  }

  pub fn register_safety_adapter(
    &mut self,
    definition: SafetyAdapterType,
  ) -> Result<(), ProfileError> {
    if !valid_segment(&definition.id)
      || !matches!(
        definition.kind,
        NodeKind::Base
          | NodeKind::Manipulator
          | NodeKind::Gripper
          | NodeKind::Torso
          | NodeKind::Gimbal
      )
      || !definition.supports_stop
      || definition.movement_modes.is_empty()
      || !definition
        .movement_modes
        .iter()
        .all(|mode| valid_segment(mode))
    {
      return Err(ProfileError(format!(
        "invalid safety adapter type: {}",
        definition.id
      )));
    }
    if self.safety_adapters.contains_key(&definition.id) {
      return Err(ProfileError(format!(
        "duplicate safety adapter type: {}",
        definition.id
      )));
    }
    self
      .safety_adapters
      .insert(definition.id.clone(), definition);
    Ok(())
  }

  fn register_builtin(&mut self, definition: NodeType) -> Result<(), ProfileError> {
    let value = serde_json::to_value(&definition)
      .map_err(|error| ProfileError(format!("node type serialization failed: {error}")))?;
    if let Err(error) = TYPE_IDL.validate(&value) {
      return Err(ProfileError(format!(
        "node type {} violates shared IDL: {error}",
        definition.id
      )));
    }
    if !matches!(definition.core.as_str(), "isos" | "eos")
      || !definition.id.starts_with(&format!("{}.", definition.core))
      || !definition.id.ends_with("@v0.2")
    {
      return Err(ProfileError(format!(
        "node type must use the current graph contract: {}",
        definition.id
      )));
    }
    if definition.description.trim().is_empty() {
      return Err(ProfileError(format!(
        "node type {} requires a nonblank description",
        definition.id
      )));
    }
    island_node_sdk::validate_endpoints(&value).map_err(|error| ProfileError(error.to_string()))?;
    let expected_prefix = if definition.core == "isos" {
      format!("{}.{}.", definition.core, definition.layer)
    } else {
      format!(
        "{}.{}.{}.",
        definition.core, definition.layer, definition.group
      )
    };
    let type_name = definition
      .id
      .strip_prefix(&expected_prefix)
      .and_then(|name| name.split_once('@'));
    if !type_name.is_some_and(|(name, version)| valid_segment(name) && valid_type_version(version))
      || ![&definition.core, &definition.layer, &definition.group]
        .iter()
        .all(|s| valid_segment(s))
      || definition
        .inputs
        .iter()
        .chain(&definition.outputs)
        .any(|p| {
          !valid_segment(&p.name)
            || p.description.as_ref().is_some_and(|d| d.trim().is_empty())
            || !self.data_types.get(p.data_type.id()).is_some()
            || p.description.is_none()
            || p.transport.is_none()
            || p.data_class.is_none()
        })
      || definition.settings.iter().any(|s| !valid_segment(&s.name))
      || definition.capabilities.iter().any(|c| !valid_segment(c))
      || definition.bridge.as_ref().is_some_and(|bridge| {
        !valid_segment(&bridge.adapter)
          || !definition
            .capabilities
            .iter()
            .any(|capability| capability == "bridge")
          || bridge
            .inputs
            .iter()
            .any(|name| !definition.inputs.iter().any(|port| &port.name == name))
          || bridge
            .outputs
            .iter()
            .any(|name| !definition.outputs.iter().any(|port| &port.name == name))
      })
      || (definition.kind != NodeKind::Software
        && !matches!(
          (
            definition.core.as_str(),
            definition.layer.as_str(),
            definition.lifecycle
          ),
          ("isos", "eos_hardware", Lifecycle::Adapter) | ("eos", "hardware", Lifecycle::Adapter)
        ))
      || (definition.core == "isos"
        && definition.layer == "eos_hardware"
        && definition.kind == NodeKind::Software)
      || (definition.kind == NodeKind::Software && definition.lifecycle == Lifecycle::Adapter)
    {
      return Err(ProfileError(format!(
        "invalid node type definition: {}",
        definition.id
      )));
    }
    let mut names = BTreeSet::new();
    if !definition.inputs.iter().all(|p| names.insert(&p.name)) {
      return Err(ProfileError(format!(
        "duplicate input on {}",
        definition.id
      )));
    }
    names.clear();
    if !definition.outputs.iter().all(|p| names.insert(&p.name)) {
      return Err(ProfileError(format!(
        "duplicate output on {}",
        definition.id
      )));
    }
    names.clear();
    if !definition.settings.iter().all(|s| names.insert(&s.name)) {
      return Err(ProfileError(format!(
        "duplicate setting on {}",
        definition.id
      )));
    }
    for setting in &definition.settings {
      if !valid_setting_descriptor(setting) {
        return Err(ProfileError(format!(
          "invalid setting {} on {}",
          setting.name, definition.id
        )));
      }
    }
    crate::extensions::validate(&definition)?;
    if self.types.contains_key(&definition.id) {
      return Err(ProfileError("duplicate node type registration".into()));
    }
    self.types.insert(definition.id.clone(), definition);
    Ok(())
  }

  pub(crate) fn validate_instance(
    &self,
    node: &NodeProfile,
    definition: &NodeType,
  ) -> Result<(), ProfileError> {
    for key in node.settings.keys() {
      if !definition.settings.iter().any(|s| &s.name == key) {
        return Err(ProfileError(format!(
          "node {} has unknown setting {key}",
          node.id
        )));
      }
    }
    for setting in &definition.settings {
      match node.settings.get(&setting.name) {
        None if setting.required => {
          return Err(ProfileError(format!(
            "node {} requires setting {}",
            node.id, setting.name
          )));
        }
        None => continue,
        Some(value)
          if matches!(setting.name.as_str(), "depends_on" | "args")
            && value.as_array().is_some_and(Vec::is_empty) => {}
        Some(value)
          if valid_setting(value, setting.data_type) && valid_setting_value(value, setting) => {}
        Some(_) => {
          return Err(ProfileError(format!(
            "node {} setting {} has invalid type or value",
            node.id, setting.name
          )));
        }
      }
    }
    for setting in &definition.settings {
      if let Some(value) = node
        .settings
        .get(&setting.name)
        .or(setting.default.as_ref())
      {
        crate::extensions::validate_value(definition, &setting.name, value)?;
      }
    }
    if !node
      .capabilities
      .iter()
      .all(|c| definition.capabilities.contains(c))
    {
      return Err(ProfileError(format!(
        "node {} advertises capability outside its type",
        node.id
      )));
    }
    Ok(())
  }
}

fn valid_type_version(version: &str) -> bool {
  let Some((major, minor)) = version.strip_prefix('v').and_then(|v| v.split_once('.')) else {
    return false;
  };
  !major.is_empty()
    && !minor.is_empty()
    && major.bytes().all(|b| b.is_ascii_digit())
    && minor.bytes().all(|b| b.is_ascii_digit())
}

fn positive_number(value: &toml::Value) -> Option<f64> {
  value
    .as_float()
    .or_else(|| value.as_integer().map(|value| value as f64))
    .filter(|value| value.is_finite() && *value > 0.0)
}

fn valid_setting(value: &toml::Value, kind: SettingType) -> bool {
  match kind {
    SettingType::String => value.as_str().is_some_and(|s| !s.trim().is_empty()),
    SettingType::PositiveInteger => value.as_integer().is_some_and(|n| n > 0),
    SettingType::PositiveNumber => positive_number(value).is_some(),
    SettingType::NonnegativeInteger => value.as_integer().is_some_and(|n| n >= 0),
    SettingType::StringArray => value.as_array().is_some_and(|values| {
      !values.is_empty()
        && values
          .iter()
          .all(|v| v.as_str().is_some_and(|s| !s.trim().is_empty()))
    }),
    SettingType::StringTable => value.as_table().is_some_and(|table| {
      table
        .iter()
        .all(|(k, v)| valid_segment(k) && v.as_str().is_some())
    }),
    SettingType::Object => value.as_table().is_some(),
    SettingType::ObjectArray => value
      .as_array()
      .is_some_and(|values| values.iter().all(|value| value.as_table().is_some())),
  }
}

fn valid_item_schema(schema: &serde_json::Value, depth: usize) -> bool {
  let Some(object) = schema.as_object() else {
    return false;
  };
  let kind = schema.get("type").and_then(serde_json::Value::as_str);
  if depth > 3 || !matches!(kind, Some("object" | "string")) {
    return false;
  }
  let allowed = [
    "type",
    "properties",
    "required",
    "additionalProperties",
    "minLength",
    "maxLength",
    "pattern",
  ];
  if object.keys().any(|key| !allowed.contains(&key.as_str())) {
    return false;
  }
  match kind {
    Some("object") => {
      if object.contains_key("minLength")
        || object.contains_key("maxLength")
        || object.contains_key("pattern")
      {
        return false;
      }
      let Some(properties) = object
        .get("properties")
        .and_then(serde_json::Value::as_object)
      else {
        return false;
      };
      if properties.len() > 64
        || properties
          .iter()
          .any(|(name, child)| name.is_empty() || !valid_item_schema(child, depth + 1))
      {
        return false;
      }
      if object
        .get("additionalProperties")
        .is_some_and(|value| !value.is_boolean())
      {
        return false;
      }
      let Some(required) = object.get("required") else {
        return true;
      };
      let Some(required) = required.as_array() else {
        return false;
      };
      let mut seen = BTreeSet::new();
      required.iter().all(|value| {
        value
          .as_str()
          .is_some_and(|name| properties.contains_key(name) && seen.insert(name))
      })
    }
    Some("string") => {
      if object.contains_key("properties")
        || object.contains_key("required")
        || object.contains_key("additionalProperties")
      {
        return false;
      }
      let min = object
        .get("minLength")
        .map(serde_json::Value::as_u64)
        .unwrap_or(Some(0));
      let max = object
        .get("maxLength")
        .map(serde_json::Value::as_u64)
        .unwrap_or(Some(4096));
      let Some((min, max)) = min.zip(max) else {
        return false;
      };
      if min > max || max > 4096 {
        return false;
      }
      object.get("pattern").is_none_or(|value| {
        value
          .as_str()
          .is_some_and(|pattern| pattern.len() <= 256 && regex::Regex::new(pattern).is_ok())
      })
    }
    _ => false,
  }
}

fn item_matches_schema(value: &serde_json::Value, schema: &serde_json::Value) -> bool {
  match schema["type"].as_str() {
    Some("object") => {
      let Some(object) = value.as_object() else {
        return false;
      };
      let properties = schema["properties"].as_object().expect("validated schema");
      if schema["required"].as_array().is_some_and(|required| {
        required
          .iter()
          .any(|key| key.as_str().is_none_or(|name| !object.contains_key(name)))
      }) {
        return false;
      }
      object.iter().all(|(name, child)| {
        properties.get(name).map_or(
          schema["additionalProperties"].as_bool() != Some(false),
          |child_schema| item_matches_schema(child, child_schema),
        )
      })
    }
    Some("string") => value.as_str().is_some_and(|text| {
      let length = text.chars().count() as u64;
      length >= schema["minLength"].as_u64().unwrap_or(0)
        && length <= schema["maxLength"].as_u64().unwrap_or(4096)
        && schema["pattern"].as_str().is_none_or(|pattern| {
          regex::Regex::new(pattern).is_ok_and(|pattern| pattern.is_match(text))
        })
    }),
    _ => false,
  }
}

fn valid_setting_descriptor(setting: &Setting) -> bool {
  if setting.default.as_ref().is_some_and(|value| {
    !valid_setting(value, setting.data_type) || !valid_setting_value(value, setting)
  }) {
    return false;
  }
  if setting
    .description
    .as_ref()
    .is_some_and(|value| value.trim().is_empty())
    || setting.description.is_none()
    || setting
      .unit
      .as_ref()
      .is_some_and(|value| value.trim().is_empty())
  {
    return false;
  }
  let numeric = matches!(
    setting.data_type,
    SettingType::PositiveInteger | SettingType::NonnegativeInteger | SettingType::PositiveNumber
  );
  if (setting.min.is_some() || setting.max.is_some()) && !numeric {
    return false;
  }
  let object_array = setting.data_type == SettingType::ObjectArray;
  if object_array {
    if setting.items_schema.as_ref().is_none_or(|schema| {
      serde_json::to_vec(schema).map_or(true, |bytes| bytes.len() > 8192)
        || schema["type"].as_str() != Some("object")
        || !valid_item_schema(schema, 0)
    }) || setting
      .min_items
      .zip(setting.max_items)
      .is_some_and(|(min, max)| min > max)
      || setting.max_items.is_none_or(|max| max > 256)
    {
      return false;
    }
  } else if setting.items_schema.is_some()
    || setting.min_items.is_some()
    || setting.max_items.is_some()
  {
    return false;
  }
  if setting.data_type == SettingType::PositiveNumber {
    if setting
      .min
      .iter()
      .chain(setting.max.iter())
      .any(|value| value.as_f64().is_none_or(|number| !number.is_finite()))
      || setting
        .min
        .as_ref()
        .zip(setting.max.as_ref())
        .is_some_and(|(min, max)| {
          min
            .as_f64()
            .zip(max.as_f64())
            .is_none_or(|(min, max)| min > max)
        })
    {
      return false;
    }
  } else if setting
    .min
    .iter()
    .chain(setting.max.iter())
    .any(|value| value.as_i64().is_none_or(|number| number < 0))
    || setting
      .min
      .as_ref()
      .zip(setting.max.as_ref())
      .is_some_and(|(min, max)| {
        min
          .as_i64()
          .zip(max.as_i64())
          .is_none_or(|(min, max)| min > max)
      })
  {
    return false;
  }
  let mut choices = BTreeSet::new();
  if !setting.choices.is_empty()
    && (!matches!(setting.data_type, SettingType::String)
      || setting.selector.is_some()
      || setting
        .choices
        .iter()
        .any(|value| value.trim().is_empty() || !choices.insert(value)))
  {
    return false;
  }
  setting.selector.as_ref().is_none_or(|selector| {
    matches!(setting.data_type, SettingType::String)
      && matches!(
        (
          selector.provider,
          selector.resource.as_str(),
          selector.package_from
        ),
        (SelectorProvider::Package, "scene" | "device", Some(_))
          | (SelectorProvider::Registry, "adapter_family", None)
          | (SelectorProvider::Graph, "node", None)
      )
  })
}

fn valid_setting_value(value: &toml::Value, setting: &Setting) -> bool {
  if setting.data_type == SettingType::ObjectArray {
    let Some(items) = value.as_array() else {
      return false;
    };
    return setting.min_items.is_none_or(|min| items.len() >= min)
      && setting.max_items.is_none_or(|max| items.len() <= max)
      && items.iter().all(|item| {
        serde_json::to_value(item).is_ok_and(|json| {
          setting
            .items_schema
            .as_ref()
            .is_some_and(|schema| item_matches_schema(&json, schema))
        })
      });
  }
  if setting.data_type == SettingType::PositiveNumber {
    let Some(number) = positive_number(value) else {
      return false;
    };
    if setting
      .min
      .as_ref()
      .is_some_and(|min| min.as_f64().is_none_or(|min| number < min))
      || setting
        .max
        .as_ref()
        .is_some_and(|max| max.as_f64().is_none_or(|max| number > max))
    {
      return false;
    }
  } else if let Some(integer) = value.as_integer() {
    if setting
      .min
      .as_ref()
      .is_some_and(|min| min.as_i64().is_none_or(|min| integer < min))
      || setting
        .max
        .as_ref()
        .is_some_and(|max| max.as_i64().is_none_or(|max| integer > max))
    {
      return false;
    }
  }
  setting.choices.is_empty()
    || value
      .as_str()
      .is_some_and(|selected| setting.choices.iter().any(|choice| choice == selected))
}

#[cfg(test)]
fn setting(name: &str, data_type: SettingType, required: bool) -> Setting {
  Setting {
    name: name.into(),
    data_type,
    required,
    default: None,
    description: None,
    unit: None,
    min: None,
    max: None,
    choices: Vec::new(),
    selector: None,
    items_schema: None,
    min_items: None,
    max_items: None,
  }
}

#[cfg(test)]
mod object_array_tests {
  use super::*;

  #[test]
  fn nested_items_are_checked_without_coercion_or_extra_fields() {
    let mut setting = setting("skill_executables", SettingType::ObjectArray, false);
    setting.description = Some("Exact package libraries".into());
    setting.items_schema = Some(serde_json::json!({
      "type":"object","additionalProperties":false,
      "required":["package","library"],
      "properties":{
        "package":{"type":"object","additionalProperties":false,
          "required":["id","version"],
          "properties":{"id":{"type":"string","minLength":1},
            "version":{"type":"string","minLength":1}}},
        "library":{"type":"string","minLength":1,"maxLength":256}
      }
    }));
    setting.min_items = Some(0);
    setting.max_items = Some(16);
    assert!(valid_setting_descriptor(&setting));
    let good = toml::Value::try_from(serde_json::json!([{
      "package":{"id":"island/example","version":"0.1.0"},"library":"lib/a.so"
    }]))
    .unwrap();
    assert!(valid_setting(&good, setting.data_type));
    assert!(valid_setting_value(&good, &setting));
    for invalid in [
      serde_json::json!([{"package":{"id":"island/example","version":"0.1.0"}}]),
      serde_json::json!([{"package":{"id":"island/example","version":"0.1.0"},"library":8}]),
      serde_json::json!([{"package":{"id":"island/example","version":"0.1.0","extra":"x"},"library":"lib/a.so"}]),
      serde_json::json!([{"package":{"id":"","version":"0.1.0"},"library":"lib/a.so"}]),
    ] {
      let value = toml::Value::try_from(invalid).unwrap();
      assert!(!valid_setting_value(&value, &setting));
    }
    let seventeen = toml::Value::Array(vec![good.as_array().unwrap()[0].clone(); 17]);
    assert!(!valid_setting_value(&seventeen, &setting));
    setting.items_schema = Some(serde_json::json!({"type":"string"}));
    assert!(!valid_setting_descriptor(&setting));
  }
}

#[cfg(test)]
mod data_schema_cache_tests {
  use std::sync::Arc;
  use super::*;
  use serde_json::json;

  #[test]
  fn reuses_only_the_exact_data_schema() {
    let numbers = json!({"type":"integer"});
    let strings = json!({"type":"string"});
    let first = compiled_data_schema(&numbers).unwrap();
    let again = compiled_data_schema(&numbers).unwrap();
    let other = compiled_data_schema(&strings).unwrap();
    assert!(Arc::ptr_eq(&first, &again));
    assert!(!Arc::ptr_eq(&first, &other));
    assert!(first.is_valid(&json!(7)));
    assert!(!first.is_valid(&json!("7")));
    assert!(other.is_valid(&json!("7")));
  }
}

#[cfg(test)]
mod sync_routes_tests {
  use super::*;
  fn software(registry: &NodeTypeRegistry, name: &str) -> NodeType {
    let mut node = registry
      .get("eos.skill.demo.joint_position@v0.2")
      .unwrap()
      .clone();
    node.id = format!("eos.software.example.{name}@v0.2");
    node.layer = "software".into();
    node.group = "example".into();
    node.capabilities = vec!["eos_sdk_sync_v1".into()];
    node.bridge = None;
    node.outputs = registry
      .get("eos.pool.vision.export@v0.2")
      .expect("built-in Vision pool export")
      .outputs
      .clone();
    node.inputs = node.outputs.clone();
    node.inputs[0].port_type = Some("sub".into());
    node.inputs[0].name = "reading".into();
    node.outputs[0].name = "value".into();
    node.implementation = Some(ImplementationDescriptor {
      kind: "native_plugin".into(),
      abi: Some("isos_node_v1".into()),
      library: Some("lib/example.so".into()),
      interface: None,
      version: None,
      lifecycle_adapter: None,
    });
    node
  }
  #[test]
  fn declared_deferred_input_breaks_only_asynchronous_event_dependency() {
    use serde_json::json;
    let graph = json!({"version":"0.2.1","robot":{"id":"r","name":"R"},"cores":{"eos":{"layers":{"software":{"groups":{"example":{"nodes":{
      "a":{"id":"a","node_type":"eos.software.example.a@v0.2","label":"A","inputs":{"reading":{"node":"eos/software/example/b","output":"value"}}},
      "b":{"id":"b","node_type":"eos.software.example.b@v0.2","label":"B","inputs":{"reading":{"node":"eos/software/example/a","output":"value"}}}
    }}}}}}}});
    for (deferred, poll, built_in, class, allowed) in [
      (true, true, true, DataClass::Event, true),
      (false, true, true, DataClass::Event, false),
      (true, false, true, DataClass::Event, false),
      (true, true, false, DataClass::Event, false),
      (true, true, true, DataClass::Command, false),
    ] {
      let mut registry = NodeTypeRegistry::builtin();
      let mut a = software(&registry, "a");
      let mut b = software(&registry, "b");
      if poll {
        b.capabilities.push("eos_sdk_poll_v1".into());
      }
      if deferred {
        b.capabilities
          .push(island_node_sdk::deferred_input_capability("reading"));
      }
      for node in [&mut a, &mut b] {
        node.settings.clear();
        node.kind = NodeKind::Software;
        node.lifecycle = Lifecycle::Internal;
        for port in node.inputs.iter_mut().chain(node.outputs.iter_mut()) {
          port.transport = Some(PortTransport::InProcess);
          port.delivery_mode = DeliveryMode::Event;
          port.data_class = Some(class);
        }
      }
      if built_in {
        let implementation = b.implementation.as_mut().unwrap();
        implementation.kind = "built_in".into();
        implementation.abi = None;
        implementation.library = None;
      }
      registry.register_builtin(a).unwrap();
      registry.register_builtin(b).unwrap();
      let result = crate::Profile::from_json_with_registry(&graph.to_string(), &registry);
      if allowed {
        assert_eq!(
          result.unwrap().eos_edge_contract(&registry).unwrap().len(),
          2
        );
      } else {
        assert!(result.unwrap_err().to_string().contains("EOS edge cycle"));
      }
    }
  }
  #[test]
  fn compatible_sdk_software_ports_need_no_handwritten_pair_route() {
    let mut registry = NodeTypeRegistry::builtin();
    let a = software(&registry, "a");
    let b = software(&registry, "b");
    registry.register_builtin(a).unwrap();
    registry.register_builtin(b).unwrap();
    assert!(registry.catalog_port_routes().iter().any(|route| {
      route["source_type"] == "eos.software.example.a@v0.2"
        && route["target_type"] == "eos.software.example.b@v0.2"
        && route["output"] == "value"
        && route["input"] == "reading"
    }));
  }
  #[test]
  fn sdk_software_route_requires_exact_contract_and_never_admits_commands() {
    let mut registry = NodeTypeRegistry::builtin();
    let a = software(&registry, "a");
    let mut b = software(&registry, "b");
    b.inputs[0].contract.as_mut().unwrap().id = "different".into();
    let mut command = software(&registry, "command");
    command.inputs[0].data_class = Some(DataClass::Command);
    command.outputs[0].data_class = Some(DataClass::Command);
    registry.register_builtin(a).unwrap();
    registry.register_builtin(b).unwrap();
    registry.register_builtin(command).unwrap();
    let routes = registry.catalog_port_routes();
    assert!(!routes.iter().any(
      |route| route["source_type"] == "eos.software.example.a@v0.2"
        && route["target_type"] == "eos.software.example.b@v0.2"
    ));
    assert!(!routes
      .iter()
      .any(|route| route["source_type"] == "eos.software.example.command@v0.2"));
  }
}

#[cfg(test)]
mod positive_number_tests {
  use super::*;
  use serde_json::json;

  fn capture_setting() -> Setting {
    serde_json::from_value(
      json!({"name":"capture_frequency_hz","data_type":"positive_number",
      "default":30.0,"description":"EOS camera capture cadence; rendering may run slower",
      "required":false,"unit":"Hz","min":1.0,"max":60.0}),
    )
    .unwrap()
  }

  #[test]
  fn camera_descriptor_registers_and_preserves_numeric_wire_representation() {
    let setting = capture_setting();
    let definition: NodeType = serde_json::from_value(json!({
      "id":"eos.hardware.camera.device@v0.2","description":"MuJoCo camera device adapter",
      "core":"eos","layer":"hardware","group":"camera","kind":"camera","lifecycle":"adapter",
      "capabilities":["jpeg","rgb8"],"inputs":[],"outputs":[{
        "name":"frame","data_type":"image_frame@v0.2","required":false,
        "description":"MuJoCo frame image","frequency_hz":0.0,"max_rate_hz":-1.0,"transport":"in_process",
        "delivery_mode":"event","data_class":"image",
        "contract":{"owner":"eos","id":"image_frame@v0.2","version":"0.2"}}],
      "settings":[setting],"implementation":{"kind":"native_plugin","abi":"isos_node_v2","library":"lib/libmujoco-eos-node.so"}
    })).unwrap();
    let mut registry = NodeTypeRegistry::builtin();
    registry.register(definition.clone()).unwrap();
    let port = serde_json::to_value(&definition.outputs[0]).unwrap();
    assert!(port.get("frequency_hz").is_none());
    assert!(port.get("max_rate_hz").is_none());
    let encoded = serde_json::to_value(&definition.settings[0]).unwrap();
    assert!(encoded["min"].is_f64());
    assert!(encoded["max"].is_f64());
    assert_eq!(encoded["default"], json!(30.0));
    let node: NodeProfile = serde_json::from_value(json!({"id":"device","node_type":definition.id,
      "label":"Camera","observation":null,"movement":null,"settings":{"capture_frequency_hz":29.97}})).unwrap();
    registry.validate_instance(&node, &definition).unwrap();
  }

  #[test]
  fn positive_values_and_defaults_obey_finite_numeric_bounds() {
    let setting = capture_setting();
    assert!(valid_setting_descriptor(&setting));
    for value in [
      toml::Value::Integer(30),
      toml::Value::Float(30.0),
      toml::Value::Float(29.97),
    ] {
      assert!(valid_setting(&value, setting.data_type) && valid_setting_value(&value, &setting));
    }
    for value in [
      toml::Value::Integer(0),
      toml::Value::Integer(-1),
      toml::Value::Float(0.5),
      toml::Value::Float(61.0),
      toml::Value::Float(f64::NAN),
      toml::Value::Float(f64::INFINITY),
      toml::Value::Float(f64::NEG_INFINITY),
      toml::Value::Boolean(true),
      toml::Value::String("30".into()),
    ] {
      assert!(!valid_setting(&value, setting.data_type) || !valid_setting_value(&value, &setting));
      let mut bad_default = setting.clone();
      bad_default.default = Some(value);
      assert!(!valid_setting_descriptor(&bad_default));
    }
    let mut inverted = setting.clone();
    inverted.min = Some(serde_json::Number::from_f64(60.0).unwrap());
    inverted.max = Some(serde_json::Number::from_f64(1.0).unwrap());
    assert!(!valid_setting_descriptor(&inverted));
    let mut negative_bound = setting;
    negative_bound.min = Some((-1).into());
    assert!(valid_setting_descriptor(&negative_bound));
    assert!(!valid_setting(
      &toml::Value::Integer(0),
      negative_bound.data_type
    ));
  }

  #[test]
  fn integer_bounds_remain_exact_and_reject_floating_declarations() {
    let mut integer = setting("sample_count", SettingType::PositiveInteger, false);
    integer.description = Some("Exact sample count".into());
    integer.min = Some(9_007_199_254_740_993_i64.into());
    integer.max = Some(9_007_199_254_740_993_i64.into());
    assert!(valid_setting_descriptor(&integer));
    assert!(valid_setting_value(
      &toml::Value::Integer(9_007_199_254_740_993),
      &integer
    ));
    assert!(!valid_setting_value(
      &toml::Value::Integer(9_007_199_254_740_992),
      &integer
    ));
    assert!(!valid_setting_value(
      &toml::Value::Integer(9_007_199_254_740_994),
      &integer
    ));
    assert!(serde_json::to_value(&integer).unwrap()["min"].is_i64());
    integer.min = Some(serde_json::Number::from_f64(1.0).unwrap());
    assert!(!valid_setting_descriptor(&integer));
  }
}
