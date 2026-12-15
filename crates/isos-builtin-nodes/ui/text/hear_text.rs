//! Display plain EI speech on the Workbench Monitor.
use isos_node_interface::{CompiledNode, Node, Result, Runtime, SdkError, Setup};
use serde_json::{Value, json};

pub const HOST: crate::Host = crate::Host::HearText;
pub const TYPE: &str = "isos.ui.text.hear_text@v0.2";
isos_node_interface::settings! { pub struct Config {} }

pub struct HearText;
impl Node for HearText {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":TYPE,"description":"Display plain EI speech in Monitor",
      "core":"isos","layer":"ui","group":"text","kind":"software","lifecycle":"internal",
      "implementation":crate::workbench_implementation(),
      "capabilities":["bridge"],"interaction_roles":["subscriber"]})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.input_with::<super::PlainText>("text", super::options(true))?;
    Ok(())
  }
  fn create(_: Config, _: Runtime) -> Result<Self> {
    Ok(Self)
  }
  fn input(&mut self, port: &str, value: Value) -> Result<()> {
    if port != "text" {
      return Err(SdkError("unknown text input".into()));
    }
    serde_json::from_value::<super::PlainText>(value)?;
    Ok(())
  }
}

pub fn compiled() -> Result<CompiledNode> {
  isos_node_interface::compile::<HearText>()
}

pub fn routes() -> Vec<Value> {
  vec![super::route(
    "ei.cognition.output.speak@v0.2",
    "speak_text",
    TYPE,
    "text",
  )]
}
