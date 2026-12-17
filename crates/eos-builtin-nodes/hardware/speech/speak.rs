//! Publish one text value for each speech input.
use eos_node_interface::{
  CompiledNode, Datatype, Node, Payload, PortContract, PortOptions, Result, Runtime,
  Settings, Setup,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;

pub const TYPE_ID: &str = "eos.hardware.speech.speak@v0.2";
pub const OUTPUT_PORT: &str = "speak_text";
pub const OUTPUT_TYPE: &str = "string@v0.1";
const TEXT_MESSAGE: &str = "text_message@v0.1";
const PUBLISH_TIMEOUT: Duration = Duration::from_millis(100);

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Message {
  message_id: String,
  source_id: String,
  source_time: String,
  sequence: u64,
  text: String,
}

impl Payload for Message {
  fn datatype() -> Datatype {
    crate::contracts::datatype(TEXT_MESSAGE).expect("canonical speech datatype")
  }
}

#[derive(Deserialize, Serialize)]
#[serde(transparent)]
struct Text(String);

impl Payload for Text {
  fn datatype() -> Datatype {
    crate::contracts::datatype(OUTPUT_TYPE).expect("canonical speech datatype")
  }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
  // Accept the obsolete setting in saved graphs.
  #[serde(default, rename = "retained_messages")]
  _retained_messages: Option<usize>,
}

impl Settings for Config {
  fn schema() -> Value {
    json!({"type":"object","additionalProperties":false,
      "properties":{"retained_messages":{"type":"integer","minimum":1,"maximum":32,
        "description":"Obsolete setting accepted for saved graphs."}}})
  }
}

struct Speak {
  runtime: Runtime,
}

fn port(owner: &str, id: &str, version: &str, carrier: &str, required: bool) -> PortOptions {
  PortOptions {
    transport: carrier.into(),
    required,
    contract: Some(PortContract {
      owner: owner.into(),
      id: id.into(),
      version: version.into(),
    }),
    ..Default::default()
  }
}

impl Node for Speak {
  type Settings = Config;

  fn metadata() -> Value {
    json!({
      "id":TYPE_ID,"core":"eos","layer":"hardware","group":"speech",
      "kind":"software","lifecycle":"internal",
      "description":"Expose completed model speech to Workbench through the EOS owner."
    })
  }

  fn declare(setup: &mut Setup) -> Result<()> {
    setup.input_with::<Message>("text", port("shared", "speech-text", "1", "unix_socket", true))?;
    setup.output_with::<Text>(OUTPUT_PORT, port("shared", "string", "0.1", "unix_socket", false))?;
    setup.input_description("text", "Text to speak.")?;
    setup.output_description(OUTPUT_PORT, "One spoken text value.")
  }

  fn create(_: Config, runtime: Runtime) -> Result<Self> {
    Ok(Self { runtime })
  }

  fn input(&mut self, _: &str, value: Value) -> Result<()> {
    let message: Message = serde_json::from_value(value)?;
    if message.text.trim().is_empty() {
      return Ok(());
    }
    self.runtime.output(OUTPUT_PORT)?.publish(&Text(message.text), PUBLISH_TIMEOUT)
  }
}

pub fn compiled() -> Result<CompiledNode> {
  CompiledNode::compile::<Speak>()
}

pub fn routes() -> Vec<Value> {
  vec![
    json!({"source_type":"ei.cognition.model.llama@v0.2","output":"speech","target_type":TYPE_ID,"input":"text"}),
    json!({"source_type":"ei.mission.command.execute@v0.2","output":"speech","target_type":TYPE_ID,"input":"text"}),
    json!({"source_type":TYPE_ID,"output":"speak_text","target_type":"isos.ui.text.hear_text@v0.2","input":"text"}),
  ]
}

#[cfg(test)]
mod tests {
  use super::*;
  use eos_node_interface::Router;
  use std::sync::{Arc, Mutex};

  #[test]
  fn speech_emits_one_value_per_input() {
    let declaration = compiled().unwrap();
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let runtime = Runtime::new(&declaration, Router::new(1), "eos/hardware/speech/speaker")
      .unwrap()
      .with_emitter(Arc::new(move |source, payload| {
        sink.lock().unwrap().push((source.to_owned(), payload.clone()));
        Ok(())
      }));
    let mut node = declaration.instantiate(json!({"retained_messages":1}), runtime).unwrap();
    node.start().unwrap();
    for id in ["one", "one", "two"] {
      node.input("text", json!({
        "message_id":id,"source_id":"ei/cognition/model/llama",
        "source_time":"2026-12-15T00:00:00Z","sequence":0,"text":format!("Reply {id}")
      })).unwrap();
    }
    let events = events.lock().unwrap();
    assert_eq!(events.len(), 3);
    assert_eq!(events[0].1, "Reply one");
    assert_eq!(events[1].1, "Reply one");
    assert_eq!(events[2].1, "Reply two");
    node.stop().unwrap();
  }
}
