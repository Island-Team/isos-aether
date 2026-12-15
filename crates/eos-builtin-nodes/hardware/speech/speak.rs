//! Forward completed model speech and retain a bounded run-local transcript.
use eos_node_interface::{
  CompiledNode, Datatype, Node, Payload, PortContract, PortOptions, Result, Runtime, SdkError,
  Settings, Setup,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::VecDeque, time::Duration};

pub const TYPE_ID: &str = "eos.hardware.speech.speak@v0.2";
pub const HISTORY_TYPE: &str = "eos.speech_history@v0.1";
pub const HISTORY_PORT: &str = "history";
const TEXT_MESSAGE: &str = "text_message@v0.1";
const STRING: &str = "string@v0.1";
const HISTORY_BYTES: usize = 128 * 1024;
const HISTORY_RECORDS: usize = 32;
const DEFAULT_HISTORY_RECORDS: usize = 16;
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
    crate::contracts::datatype(STRING).expect("canonical speech datatype")
  }
}

#[derive(Deserialize, Serialize)]
struct History {
  messages: VecDeque<Message>,
}

impl Payload for History {
  fn datatype() -> Datatype {
    let schema = Message::datatype().schema;
    Datatype::local(
      HISTORY_TYPE,
      json!({
        "type":"object","required":["messages"],"additionalProperties":false,
        "properties":{"messages":{"type":"array","maxItems":HISTORY_RECORDS,"items":schema}}
      }),
      HISTORY_BYTES,
    )
  }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
  retained_messages: usize,
}

impl Settings for Config {
  fn schema() -> Value {
    json!({
      "type":"object","additionalProperties":false,
      "properties":{"retained_messages":{
        "type":"integer","default":DEFAULT_HISTORY_RECORDS,"minimum":1,"maximum":HISTORY_RECORDS,
        "description":"Maximum completed replies retained for the active run."
      }}
    })
  }
}

struct Speak {
  settings: Config,
  runtime: Runtime,
  history: History,
  sequence: u64,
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
    setup.output_with::<Text>("speak_text", port("shared", "string", "0.1", "unix_socket", false))?;
    setup.output_with::<History>(
      HISTORY_PORT,
      port("eos", "speech-history", "1", "in_process", false),
    )?;
    setup.input_description("text", "Completed speech extracted by the model node.")?;
    setup.output_description("speak_text", "Completed operator-facing reply text.")?;
    setup.output_description(HISTORY_PORT, "Owner-retained transcript for the active run.")
  }

  fn create(settings: Config, runtime: Runtime) -> Result<Self> {
    Ok(Self {
      settings,
      runtime,
      history: History { messages: VecDeque::new() },
      sequence: 0,
    })
  }

  fn input(&mut self, _: &str, value: Value) -> Result<()> {
    let mut message: Message = serde_json::from_value(value)?;
    if message.text.trim().is_empty()
      || self.history.messages.iter().any(|entry| entry.message_id == message.message_id)
    {
      return Ok(());
    }
    self.sequence = self.sequence.checked_add(1).ok_or_else(|| SdkError("speech sequence exhausted".into()))?;
    message.sequence = self.sequence;
    let text = Text(message.text.clone());
    self.history.messages.push_back(message);
    while self.history.messages.len() > self.settings.retained_messages
      || serde_json::to_vec(&self.history)?.len() > HISTORY_BYTES
    {
      self.history.messages.pop_front();
    }
    self.runtime.output(HISTORY_PORT)?.publish(&self.history, PUBLISH_TIMEOUT)?;
    self.runtime.output("speak_text")?.publish(&text, PUBLISH_TIMEOUT)
  }

  fn stop(&mut self) -> Result<()> {
    self.history.messages.clear();
    Ok(())
  }
}

pub fn compiled() -> Result<CompiledNode> {
  CompiledNode::compile::<Speak>()
}

pub fn routes() -> Vec<Value> {
  vec![
    json!({"source_type":"ei.cognition.model.llama@v0.2","output":"speech","target_type":TYPE_ID,"input":"text"}),
    json!({"source_type":"ei.mission.decision.mission@v0.2","output":"speech","target_type":TYPE_ID,"input":"text"}),
    json!({"source_type":TYPE_ID,"output":"speak_text","target_type":"isos.ui.text.hear_text@v0.2","input":"text"}),
  ]
}

#[cfg(test)]
mod tests {
  use super::*;
  use eos_node_interface::Router;
  use std::sync::{Arc, Mutex};

  #[test]
  fn speech_preserves_text_and_bounds_the_transcript() {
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
    assert_eq!(events.len(), 4);
    assert_eq!(events[0].1["messages"][0]["sequence"], 1);
    assert_eq!(events[2].1["messages"].as_array().unwrap().len(), 1);
    assert_eq!(events[2].1["messages"][0]["message_id"], "two");
    assert_eq!(events[2].1["messages"][0]["sequence"], 2);
    assert_eq!(events[3].1, "Reply two");
    node.stop().unwrap();
  }
}
