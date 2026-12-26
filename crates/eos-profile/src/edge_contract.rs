//! EOS-owned graph edge admission. IsOS validates the complete graph.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
  DataClass, DeliveryMode, NodeKind, NodeProfile, NodeTypeRegistry, PortSource, PortTransport,
  Profile, ProfileError,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EosEdgeClass {
  /// Candidate for the R01 in-process evidence route; this does not deliver data yet.
  EosLocal,
  /// Fixed Dispatcher-governed command or state path; never user-scheduled.
  FixedSafety,
  /// Registered descriptive edge with no EOS delivery promise.
  DesignOnly,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EosEdgeContract {
  pub source_node: String,
  pub source_output: String,
  pub target_node: String,
  pub target_input: String,
  pub data_type: String,
  pub transport: PortTransport,
  pub class: EosEdgeClass,
  pub priority: i64,
}

fn pointer(node: &NodeProfile, input: &str, index: Option<usize>) -> String {
  let parts: Vec<_> = node.path().split('/').collect();
  let mut path = format!(
    "/cores/{}/layers/{}/groups/{}/nodes/{}/inputs/{input}",
    parts[0], parts[1], parts[2], parts[3]
  );
  if let Some(index) = index {
    path.push_str(&format!("/{index}"));
  }
  path
}

fn is_fixed_data(data_type: &str) -> bool {
  matches!(
    data_type,
    "base_movement"
      | "manipulator_movement"
      | "control_request"
      | "command_outcome"
      | "skill_outcome"
      | "health"
      | "status"
  )
}

fn class_for(
  source: &NodeProfile,
  _output: &str,
  target: &NodeProfile,
  _input: &str,
  data_type: &str,
  class: Option<DataClass>,
) -> EosEdgeClass {
  if is_fixed_data(data_type) || class == Some(DataClass::Command) {
    return EosEdgeClass::FixedSafety;
  }
  if source.node_type.starts_with("eos.")
    && target.node_type.starts_with("eos.")
    && (eos_builtin_nodes::inference::definition(&source.node_type).is_some()
      || eos_builtin_nodes::inference::definition(&target.node_type).is_some()
      || source.node_type.starts_with("eos.pool."))
  {
    return EosEdgeClass::EosLocal;
  }
  EosEdgeClass::DesignOnly
}

fn validate_qos(source: &PortSource, class: EosEdgeClass, path: &str) -> Result<(), ProfileError> {
  if let Some(priority) = source.priority {
    if !(-20..=19).contains(&priority) {
      return Err(ProfileError(format!(
        "{path}/priority: priority must be -20..19"
      )));
    }
    if class != EosEdgeClass::EosLocal {
      return Err(ProfileError(format!(
        "{path}/priority: user priority is forbidden on a fixed or unrouted edge"
      )));
    }
  }
  Ok(())
}

fn visit(
  node: &str,
  successors: &BTreeMap<String, Vec<String>>,
  active: &mut BTreeSet<String>,
  done: &mut BTreeSet<String>,
) -> Result<(), ProfileError> {
  if done.contains(node) {
    return Ok(());
  }
  if !active.insert(node.to_owned()) {
    return Err(ProfileError(format!("EOS edge cycle reaches {node}")));
  }
  for next in successors.get(node).into_iter().flatten() {
    visit(next, successors, active, done)?;
  }
  active.remove(node);
  done.insert(node.to_owned());
  Ok(())
}

pub(crate) fn validate(
  profile: &Profile,
  registry: &NodeTypeRegistry,
) -> Result<Vec<EosEdgeContract>, ProfileError> {
  let mut edges = Vec::new();
  let mut successors: BTreeMap<String, Vec<String>> = BTreeMap::new();
  for target in profile
    .all_nodes()
    .filter(|node| node.path().starts_with("isos/eos_") || node.path().starts_with("eos/"))
  {
    let target_type = registry
      .get(&target.node_type)
      .ok_or_else(|| ProfileError(format!("node {} has unregistered EOS type", target.path())))?;
    for (input_name, sources) in &target.inputs {
      let (effective_inputs, _) = profile.effective_ports(target, registry)?;
      let input = effective_inputs
        .iter()
        .find(|port| port.name == *input_name)
        .ok_or_else(|| {
          ProfileError(format!(
            "node {} has unknown input {input_name}",
            target.path()
          ))
        })?;
      for (index, source) in sources.values().iter().enumerate() {
        let path = pointer(target, input_name, sources.is_many().then_some(index));
        if crate::is_dispatcher_type(&target.node_type)
          && input.transport == Some(PortTransport::UnixSocket)
          && matches!(input_name.as_str(), "request" | "step")
          && (!source.node.starts_with("ei/mission/command/")
            || source.output
              != if input_name == "step" {
                "step"
              } else {
                "command"
              })
        {
          return Err(ProfileError(format!(
            "{path}: direct Dispatcher input requires the matching EI Mission command or step output"
          )));
        }
        if profile.node(&source.node).is_none()
          && input.data_class == Some(DataClass::Command)
          && input.delivery_mode != DeliveryMode::Declaration
          && target_type.core == "eos"
          && matches!(target_type.layer.as_str(), "hardware" | "dispatcher")
        {
          return Err(ProfileError(format!(
            "{path}: hardware and Dispatcher commands require a local EOS source"
          )));
        }
        if profile.node(&source.node).is_none()
          && (crate::external_bridge_input(target, target_type, input, input_name, &source.node)
            || (input.transport == Some(PortTransport::None)
              && input.delivery_mode == DeliveryMode::Declaration))
        {
          validate_qos(source, EosEdgeClass::FixedSafety, &path)?;
          continue;
        }
        let producer = profile
          .node(&source.node)
          .ok_or_else(|| ProfileError(format!("{path}: missing source node {}", source.node)))?;
        let producer_type = registry.get(&producer.node_type).ok_or_else(|| {
          ProfileError(format!(
            "{path}: unregistered source type {}",
            producer.node_type
          ))
        })?;
        let (_, effective_outputs) = profile.effective_ports(producer, registry)?;
        let output = effective_outputs
          .iter()
          .find(|port| port.name == source.output)
          .ok_or_else(|| {
            ProfileError(format!("{path}: unknown source output {}", source.output))
          })?;
        let input_transport = input.transport.unwrap_or(PortTransport::InProcess);
        let output_transport = output.transport.unwrap_or(PortTransport::InProcess);
        if input_transport != output_transport {
          return Err(ProfileError(format!(
            "{path}: source and input transport differ"
          )));
        }
        if input.delivery_mode != output.delivery_mode {
          return Err(ProfileError(format!(
            "{path}: source and input delivery mode differ"
          )));
        }
        if input.data_class.is_some()
          && output.data_class.is_some()
          && input.data_class != output.data_class
        {
          return Err(ProfileError(format!(
            "{path}: source and input data class differ"
          )));
        }
        if input_transport == PortTransport::None
          && input.delivery_mode == DeliveryMode::Declaration
        {
          validate_qos(source, EosEdgeClass::DesignOnly, &path)?;
          continue;
        }
        if input.data_class == Some(DataClass::Command) && target_type.core == "eos" {
          if target_type.layer == "hardware"
            && (!crate::is_dispatcher_type(&producer.node_type)
              || !producer.dispatcher_parts().iter().any(|part| {
                part.get("port").and_then(toml::Value::as_str) == Some(source.output.as_str())
                  && part.get("hardware_node").and_then(toml::Value::as_str) == Some(target.path())
                  && part.get("hardware_input").and_then(toml::Value::as_str)
                    == Some(input_name.as_str())
              }))
          {
            return Err(ProfileError(format!(
              "{path}: hardware commands require their bound EOS Dispatcher part"
            )));
          }
          if target_type.layer == "dispatcher"
            && (producer_type.core != "eos" || producer_type.layer != "skill")
          {
            return Err(ProfileError(format!(
              "{path}: Dispatcher commands require an EOS skill source"
            )));
          }
        }
        if !(producer.path().starts_with("isos/eos_") || producer.path().starts_with("eos/")) {
          return Err(ProfileError(format!(
            "{path}: source outside EOS lacks a declared bridge"
          )));
        }
        if input_transport != PortTransport::InProcess {
          return Err(ProfileError(format!(
            "{path}: EOS-local transport is unavailable"
          )));
        }
        let mut class = class_for(
          producer,
          &source.output,
          target,
          input_name,
          input.data_type.id(),
          input.data_class.or(output.data_class),
        );
        if producer_type.kind == NodeKind::Software
          && target_type.kind == NodeKind::Software
          && producer_type
            .capabilities
            .iter()
            .any(|capability| capability == "eos_sdk_sync_v1")
          && target_type
            .capabilities
            .iter()
            .any(|capability| capability == "eos_sdk_sync_v1")
          && input.data_class != Some(DataClass::Command)
          && !is_fixed_data(input.data_type.id())
        {
          class = EosEdgeClass::EosLocal;
        }

        let deferred = class == EosEdgeClass::EosLocal
          && producer_type.kind == NodeKind::Software
          && target_type.kind == NodeKind::Software
          && target_type
            .implementation
            .as_ref()
            .is_some_and(|implementation| implementation.kind == "built_in")
          && target_type
            .capabilities
            .iter()
            .any(|capability| capability == "eos_sdk_sync_v1")
          && target_type
            .capabilities
            .iter()
            .any(|capability| capability == "eos_sdk_poll_v1")
          && target_type
            .capabilities
            .contains(&island_node_sdk::deferred_input_capability(input_name))
          && input.delivery_mode == DeliveryMode::Event
          && matches!(
            input.data_class,
            Some(DataClass::Event | DataClass::State | DataClass::Observation)
          )
          && input.data_class == output.data_class
          && !matches!(
            input.data_type.id(),
            "robot_command@v0.2" | "robot_step@v0.1"
          )
          && producer_type.layer != "dispatcher"
          && target_type.layer != "dispatcher"
          && producer_type.safety_adapter_type.is_none()
          && target_type.safety_adapter_type.is_none();
        if !deferred {
          successors
            .entry(source.node.clone())
            .or_default()
            .push(target.path().to_owned());
        }
        validate_qos(source, class, &path)?;
        edges.push(EosEdgeContract {
          source_node: source.node.clone(),
          source_output: source.output.clone(),
          target_node: target.path().to_owned(),
          target_input: input_name.clone(),
          data_type: input.data_type.id().to_owned(),
          transport: input_transport,
          class,
          priority: source.priority.unwrap_or(0),
        });
      }
    }
  }
  let mut done = BTreeSet::new();
  for node in successors.keys() {
    visit(node, &successors, &mut BTreeSet::new(), &mut done)?;
  }
  Ok(edges)
}

impl Profile {
  /// Return the validated EOS edge contract for R01 route construction.
  pub fn eos_edge_contract(
    &self,
    registry: &NodeTypeRegistry,
  ) -> Result<Vec<EosEdgeContract>, ProfileError> {
    let mut checked = self.clone();
    checked.validate_with_registry(registry)?;
    validate(&checked, registry)
  }
}
