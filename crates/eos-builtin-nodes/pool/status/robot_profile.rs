//! Read-only views of the profile prepared during Apply.
use eos_lib::{ROBOT_PROFILE_FORMAT, ROBOT_PROFILE_MARKDOWN, ROBOT_PROFILE_NODE};
use serde_json::{json, Value};

pub const TYPE_ID: &str = ROBOT_PROFILE_NODE;
pub const MAX_BYTES: usize = eos_lib::ROBOT_PROFILE_MAX_BYTES;
pub const HOST: crate::runtime::Binding = crate::runtime::Binding::new(crate::runtime::Host::Pool);

pub fn declaration() -> Value {
  json!({
    "id": TYPE_ID, "core": "eos", "layer": "pool", "group": "status",
    "description": "Read the fixed robot identity, observation schemas and callable control reference prepared by Apply.",
    "kind": "software", "lifecycle": "internal", "capabilities": ["pool"],
    "inputs": [], "settings": [],
    "outputs": [
      output("profile_raw", ROBOT_PROFILE_FORMAT, "Structured robot hardware and control profile."),
      output("profile_markdown", ROBOT_PROFILE_MARKDOWN, "Generated programming reference for the selected hardware.")
    ],
    "implementation": {"kind": "built_in"}
  })
}

fn output(name: &str, data_type: &str, description: &str) -> Value {
  json!({"name":name,"data_type":data_type,"description":description,"required":false,
    "transport":"in_process","data_class":"state","delivery_mode":"message","cardinality":"one",
    "contract":{"owner":"eos","id":data_type,"version":"0.1"}})
}
