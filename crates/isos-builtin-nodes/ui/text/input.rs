//! Operator intent publisher; attribution and ordering are assigned by IsOS.
use isos_node_interface::{CompiledNode, Datatype, Node, Payload, PortContract, PortOptions, Result, Runtime, SdkError, Setup};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const HOST: crate::Host = crate::Host::Text;
pub const TYPE: &str = "isos.ui.text.input@v0.2";
pub const TEXT_TYPE: &str = "text_message@v0.1";
pub(crate) const UI_EVENT: crate::UiEvent = crate::UiEvent {
  component: "text_input",
  name: "submit",
  output: "text",
  invoke: |_, payload| Ok(serde_json::to_value(Input::submit(serde_json::from_value(payload)?)?)?),
};
isos_node_interface::settings! { pub struct Config {} }

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TextMessage {
  pub message_id: String,
  pub source_id: String,
  pub source_time: String,
  pub sequence: u64,
  pub text: String,
}
impl Payload for TextMessage {
  fn datatype() -> Datatype {
    crate::contracts::datatype(TEXT_TYPE)
      .expect("valid canonical text payload")
  }
}

pub fn validate_text(text: &str) -> Result<()> {
  if text.trim().is_empty() || text.chars().count() > 16384 {
    return Err(SdkError("text must contain 1–16384 characters and cannot be blank".into()));
  }
  Ok(())
}

pub struct Input;
impl Input {
  /// Handle one browser submission after IsOS allocates its source attribution.
  fn submit(payload: TextMessage) -> Result<TextMessage> {
    validate_text(&payload.text)?;
    Ok(payload)
  }

}
impl Node for Input {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":TYPE,"description":"Publish attributed operator text to robot context",
      "core":"isos","layer":"ui","group":"text","kind":"software","lifecycle":"internal",
      "implementation":crate::workbench_implementation(),
      "capabilities":["bridge"],"interaction_roles":["publisher"],
      "extensions":[UI_EVENT.presentation()]})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.output_with::<TextMessage>("text", PortOptions {
      transport:"unix_socket".into(),data_class:"event".into(),required:false,cardinality:"one".into(),
      contract:Some(PortContract {owner:"shared".into(),id:"text_message".into(),version:"0.1".into()}),
    })?;
    setup.output_description("text", "A retained operator goal; editing the form emits nothing")
  }
  fn create(_: Config, _: Runtime) -> Result<Self> { Ok(Self) }
  fn input(&mut self, _: &str, _: Value) -> Result<()> { Err(SdkError("text input has no graph inputs".into())) }
}
pub fn compiled() -> Result<CompiledNode> { isos_node_interface::compile::<Input>() }

pub fn routes() -> Vec<Value> {
  ["ei.bridge.command.robot@v0.2", "ei.cognition.context.robot@v0.2", "ei.cognition.context.robot_event@v0.2"].into_iter().map(|target| json!({"source_type":TYPE,"output":"text","target_type":target,"input":"goal",
    "transport":"unix_socket","delivery_mode":"event","data_type":TEXT_TYPE,
    "contract":{"owner":"shared","id":"text_message","version":"0.1"}})).collect()
}
