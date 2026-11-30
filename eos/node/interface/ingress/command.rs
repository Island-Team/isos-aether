//! SDK command ingress; all actuation remains subject to owner Dispatcher admission.
use eos_node_sdk::{
  CompiledNode, Datatype, Node, Payload, PortContract, PortOptions, Result, Runtime, SdkError,
  Settings, Setup,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;
pub const TYPE_ID: &str = "eos.interface.ingress.command@v0.2";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
  dispatcher: String,
  #[serde(default = "default_bound")]
  max_command_bytes: usize,
}
fn default_bound() -> usize {
  32768
}
impl Settings for Config {
  fn schema() -> Value {
    json!({"type":"object","additionalProperties":false,"properties":{"dispatcher":{"type":"string","description":"Expected owner-local Dispatcher target; the graph edge carries commands to its request input."},"max_command_bytes":{"type":"integer","default":32768,"minimum":256,"maximum":32768,"description":"Maximum serialized command intent bytes."}},"required":["dispatcher"]})
  }
}
fn datatype(id: &str) -> Datatype {
  Datatype::from_shared_descriptor(
    crate::contracts::all_data_types()
      .into_iter()
      .find(|v| v["id"] == id)
      .expect("canonical command payload"),
  )
  .expect("shared descriptor")
}
#[derive(Serialize, Deserialize)]
struct Command(Value);
impl Payload for Command {
  fn datatype() -> Datatype {
    datatype("robot_command@v0.1")
  }
}
struct Ingress {
  settings: Config,
  runtime: Runtime,
}
impl Node for Ingress {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":TYPE_ID,"core":"eos","layer":"interface","group":"ingress","kind":"software","lifecycle":"internal","description":"Validate received command envelopes and publish them to the connected Dispatcher request input."})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    let options = |id: &str| PortOptions {
      transport: "unix_socket".into(),
      contract: Some(PortContract {
        owner: "eos".into(),
        id: id.into(),
        version: "0.1".into(),
      }),
      ..PortOptions::default()
    };
    setup.input_with::<Command>("command", options("robot_command@v0.1"))?;
    let mut output = options("robot_command@v0.1");
    output.transport = "in_process".into();
    setup.output_with::<Command>("command", output)
  }
  fn create(settings: Config, runtime: Runtime) -> Result<Self> {
    if !settings.dispatcher.starts_with("eos/dispatcher/parts/") {
      return Err(SdkError("dispatcher_path_invalid".into()));
    }
    Ok(Self { settings, runtime })
  }
  fn input(&mut self, _: &str, value: Value) -> Result<()> {
    if value["dispatcher"] != self.settings.dispatcher {
      return Err(SdkError("dispatcher_grant_mismatch".into()));
    }
    if serde_json::to_vec(&value)?.len() > self.settings.max_command_bytes {
      return Err(SdkError("command_byte_limit".into()));
    }
    self
      .runtime
      .output("command")?
      .publish_value(value, Duration::ZERO)
  }
}
pub fn compiled() -> Result<CompiledNode> {
  CompiledNode::compile::<Ingress>()
}
pub fn declaration() -> Value {
  compiled().expect("command ingress").metadata().clone()
}
pub fn routes() -> Vec<Value> {
  vec![
    json!({"source_type":"ei.bridge.command.dispatch@v0.2","output":"command","target_type":TYPE_ID,"input":"command","transport":"unix_socket","delivery_mode":"event","data_type":"robot_command@v0.1","contract":{"owner":"eos","id":"robot_command@v0.1","version":"0.1"}}),
    json!({"source_type":TYPE_ID,"output":"command","target_type":"eos.dispatcher.parts.control@v0.2","input":"request","transport":"in_process","delivery_mode":"event","data_type":"robot_command@v0.1","contract":{"owner":"eos","id":"robot_command@v0.1","version":"0.1"}}),
  ]
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::sync::{Arc, Mutex};
  fn request() -> Value {
    json!({"op":"command","command_id":"move-1","dispatcher":"eos/dispatcher/parts/control","part_port":"torso","node":"eos/hardware/robot/torso","port":"command","payload":{"axes":[0.1],"lease_ms":50}})
  }
  #[test]
  fn ingress_publishes_graph_command_without_dispatcher_capability() {
    let definition = compiled().unwrap();
    assert_eq!(definition.dispatcher_receipt(), None);
    let publications = Arc::new(Mutex::new(Vec::new()));
    let observed = publications.clone();
    let runtime = Runtime::new(
      &definition,
      eos_node_sdk::Router::new(1),
      "eos/interface/ingress/command",
    )
    .unwrap()
    .with_emitter(Arc::new(move |source, value| {
      observed
        .lock()
        .unwrap()
        .push((source.to_owned(), value.clone()));
      Ok(())
    }));
    let mut host = definition
      .instantiate(
        json!({"dispatcher":"eos/dispatcher/parts/control"}),
        runtime,
      )
      .unwrap();
    host.start().unwrap();
    host.input("command", request()).unwrap();
    assert_eq!(publications.lock().unwrap().len(), 1);
    assert!(publications.lock().unwrap()[0].0.ends_with("/command"));
    let mut stop =
      json!({"op":"stop","command_id":"stop-1","dispatcher":"eos/dispatcher/parts/control"});
    host.input("command", stop.clone()).unwrap();
    assert_eq!(publications.lock().unwrap()[1].1["op"], "stop");
    stop["dispatcher"] = json!("eos/dispatcher/parts/other");
    assert!(host.input("command", stop).is_err());
    let mut bad = request();
    bad["extra"] = json!(true);
    assert!(host.input("command", bad).is_err());
    assert_eq!(publications.lock().unwrap().len(), 2);
    host.stop().unwrap();
    assert!(host.input("command", request()).is_err());
  }
}
