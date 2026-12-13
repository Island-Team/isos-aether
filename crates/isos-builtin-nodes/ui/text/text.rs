//! Plain text shared by independent Workbench send and receive endpoints.
use isos_node_interface::{Datatype, Payload, PortContract, PortOptions, Result, SdkError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

include!(concat!(env!("OUT_DIR"), "/ui_text_modules.rs"));

const STRING: &str = "string@v0.1";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(transparent)]
struct PlainText(String);

impl Payload for PlainText {
  fn datatype() -> Datatype {
    crate::contracts::datatype(STRING).expect("canonical string payload")
  }
}

pub fn validate_text(text: &str) -> Result<()> {
  if text.trim().is_empty() || text.chars().count() > 16384 {
    return Err(SdkError(
      "text must contain 1–16384 characters and cannot be blank".into(),
    ));
  }
  Ok(())
}

/// Validate retained Monitor records, which include metadata alongside the speech string.
pub fn valid_speech(messages: &Value) -> bool {
  let datatype = crate::contracts::datatype("text_message@v0.1").expect("canonical speech history");
  let Ok(schema) = isos_node_interface::compiled_data_schema(&datatype.schema) else {
    return false;
  };
  messages.as_array().is_some_and(|items| {
    items.iter().all(|item| {
      schema.is_valid(item)
        && serde_json::to_vec(item).is_ok_and(|encoded| encoded.len() <= datatype.max_bytes)
    })
  })
}

fn options(required: bool) -> PortOptions {
  PortOptions {
    transport: "unix_socket".into(),
    data_class: "event".into(),
    required,
    cardinality: "one".into(),
    contract: Some(PortContract {
      owner: "shared".into(),
      id: "string".into(),
      version: "0.1".into(),
    }),
  }
}

fn route(source_type: &str, output: &str, target_type: &str, input: &str) -> Value {
  let port = options(false);
  json!({"source_type":source_type,"output":output,"target_type":target_type,"input":input,
    "transport":port.transport,"delivery_mode":"event","data_type":STRING,"contract":port.contract})
}
