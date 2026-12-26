//! Shared activation payload used by the node and the run-fenced owner route.
use isos_node_interface::{Datatype, Payload};
use serde::{Deserialize, Serialize};

include!(concat!(env!("OUT_DIR"), "/ui_button_modules.rs"));

pub const ACTIVATION_TYPE: &str = "button_activation@v0.2";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Activation {
  pub event_id: String,
  pub kind: String,
}

impl Payload for Activation {
  fn datatype() -> Datatype {
    crate::contracts::datatype(ACTIVATION_TYPE).expect("valid canonical activation payload")
  }
}
