use serde_json::Value;

#[derive(Clone, Copy)]
pub(crate) enum Skill {
  JointPosition,
}

impl Skill {
  pub(crate) fn from_type(node_type: &str) -> Option<Self> {
    match node_type {
      "eos.skill.demo.joint_position@v0.2" => Some(Self::JointPosition),
      _ => None,
    }
  }

  pub(crate) fn output(self, envelope: &Value) -> Value {
    match self {
      Self::JointPosition => joint_position::output(envelope),
    }
  }
}

include!(concat!(env!("OUT_DIR"), "/skill_demo_modules.rs"));

/// Qualified demo topology; Core validates its graph instances and admission.
pub const STATUS_POOL_CHAIN: [&str; 6] = [
  "eos.interface.ingress.trigger@v0.2",
  "eos.skill.demo.joint_position@v0.2",
  "eos.dispatcher.parts.control_event@v0.2",
  "eos.hardware.mock.arm@v0.2",
  "eos.hardware.mock.arm_observer@v0.2",
  "eos.hardware.status.pool@v0.2",
];

pub fn activation_chain() -> &'static [&'static str] {
  &STATUS_POOL_CHAIN[..4]
}

pub fn matches_stage(node_type: &str, expected: &str) -> bool {
  node_type == expected
    || (expected == STATUS_POOL_CHAIN[2]
      && crate::runtime::uses(node_type, crate::runtime::Host::Dispatcher))
}

pub fn dispatcher_port(node_type: &str) -> &'static str {
  if crate::runtime::binding(node_type).is_some_and(|binding| binding.dispatcher_part) {
    "command"
  } else {
    "arm"
  }
}
