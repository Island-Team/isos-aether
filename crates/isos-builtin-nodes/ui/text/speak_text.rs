//! Publish the operator's submitted string to Environment.
use isos_node_interface::{CompiledNode, Node, Result, Runtime, SdkError, Setup};
use serde_json::{Value, json};

pub const HOST: crate::Host = crate::Host::SpeakText;
pub const TYPE: &str = "isos.ui.text.speak_text@v0.2";
pub(crate) const UI_EVENT: crate::UiEvent = crate::UiEvent {
  component: "text_speak",
  name: "submit",
  output: "text",
  invoke: |_, payload| {
    let text = payload
      .as_str()
      .ok_or_else(|| SdkError("expected a text string".into()))?;
    if text.trim().is_empty() {
      return Err(SdkError("text cannot be blank".into()));
    }
    Ok(payload)
  },
};
isos_node_interface::settings! { pub struct Config {} }

pub struct SpeakText;
impl Node for SpeakText {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":TYPE,"description":"Send text from Monitor to Environment",
      "core":"isos","layer":"ui","group":"text","kind":"software","lifecycle":"internal",
      "implementation":crate::workbench_implementation(),
      "capabilities":["bridge"],"interaction_roles":["publisher"],
      "extensions":[UI_EVENT.presentation()]})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.output_with::<super::PlainText>("text", super::options(false))?;
    setup.output_description("text", "Plain operator text on submission")
  }
  fn create(_: Config, _: Runtime) -> Result<Self> {
    Ok(Self)
  }
  fn input(&mut self, _: &str, _: Value) -> Result<()> {
    Err(SdkError("speak_text has no graph inputs".into()))
  }
}

pub fn compiled() -> Result<CompiledNode> {
  isos_node_interface::compile::<SpeakText>()
}

pub fn routes() -> Vec<Value> {
  vec![super::route(
    TYPE,
    "text",
    "ei.cognition.context.environment@v0.2",
    "hear_text",
  )]
}
