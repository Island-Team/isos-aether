//! Run-fenced one-click activation; transport and authority stay in the owner.
use isos_node_interface::{
  CompiledNode, Datatype, Node, Payload, PortContract, PortOptions, Result, Runtime, SdkError,
  Setup,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const HOST: crate::Host = crate::Host::Button;
pub const TYPE: &str = "isos.ui.button.trigger@v0.2";
pub const ACTIVATION_TYPE: &str = "button_activation@v0.2";

pub(crate) const UI_EVENT: crate::UiEvent = crate::UiEvent {
  component: "button",
  name: "activate",
  output: "activation",
  invoke: |_, payload| Ok(serde_json::to_value(Trigger::activate(&serde_json::from_value(payload)?)?)?),
};

isos_node_interface::settings! { pub struct Config {} }

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Activation {
  pub event_id: String,
  pub kind: String,
}

impl Payload for Activation {
  fn datatype() -> Datatype {
    crate::contracts::datatype(
      ACTIVATION_TYPE,
    )
    .expect("valid canonical activation payload")
  }
}

/// Build one semantic activation. A run fence is checked by the composing owner.
pub fn activation(event_id: &str) -> Result<Activation> {
  if event_id.is_empty()
    || event_id.len() > 64
    || !event_id
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(&byte))
  {
    return Err(SdkError("invalid activation event identity".into()));
  }
  Ok(Activation {
    event_id: event_id.into(),
    kind: "activate".into(),
  })
}

pub struct Trigger;
impl Trigger {
  /// Handle a browser activation from the run-fenced IsOS owner.
  pub fn activate(event: &Activation) -> Result<Activation> {
    if event.kind != "activate" {
      return Err(SdkError("invalid activation kind".into()));
    }
    activation(&event.event_id)
  }
}
impl Node for Trigger {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":TYPE,"description":"Run-fenced, general-purpose one-click activation",
      "core":"isos","layer":"ui","group":"button","kind":"software",
      "lifecycle":"internal","implementation":crate::workbench_implementation(),
      "capabilities":["bridge"],"interaction_roles":["publisher"],
      "extensions":[UI_EVENT.presentation()]})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.output_with::<Activation>(
      "activation",
      PortOptions {
        transport: "unix_socket".into(),
        data_class: "event".into(),
        required: false,
        cardinality: "one".into(),
        contract: Some(PortContract {
          owner: "isos".into(),
          id: "button-activation".into(),
          version: "1".into(),
        }),
      },
    )?;
    setup.output_description(
      "activation",
      "One activation event, without movement arguments",
    )
  }
  fn create(_: Config, _: Runtime) -> Result<Self> {
    Ok(Self)
  }
  fn input(&mut self, _: &str, _: Value) -> Result<()> {
    Err(SdkError("button has no graph inputs".into()))
  }
}

pub fn compiled() -> Result<CompiledNode> {
  isos_node_interface::compile::<Trigger>()
}
