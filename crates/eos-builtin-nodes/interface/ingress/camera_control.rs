//! Owner-hosted SDK carrier for graph-bound virtual camera control.
use eos_node_interface::{
  CompiledNode, Datatype, Node, Payload, PortContract, PortOptions, Result, Runtime, Setup,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;
pub const TYPE_ID: &str = "eos.interface.ingress.camera_control@v0.2";
eos_node_interface::settings! { pub struct Config {} }
#[derive(Deserialize, Serialize)]
#[serde(transparent)]
struct Control(Value);
impl Payload for Control {
  fn datatype() -> Datatype {
    Datatype::from_shared_descriptor(
      crate::contracts::data_type("camera_control@v0.1").expect("canonical camera control"),
    )
    .expect("valid camera control descriptor")
  }
}
struct Ingress {
  runtime: Runtime,
}
impl Node for Ingress {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":TYPE_ID,"core":"eos","layer":"interface","group":"ingress","kind":"software","lifecycle":"internal",
    "description":"Admit graph-bound virtual camera controls to the selected camera service.","capabilities":["bridge"],
    "bridge":{"adapter":"unix_socket","inputs":["control"],"outputs":[]},"safety_adapter_type":null})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    let options = |transport: &str| PortOptions {
      transport: transport.into(),
      data_class: "event".into(),
      required: true,
      cardinality: "one".into(),
      contract: Some(PortContract {
        owner: "isos".into(),
        id: "camera_control@v0.1".into(),
        version: "0.1".into(),
      }),
    };
    setup.input_with::<Control>("control", options("unix_socket"))?;
    setup.output_with::<Control>("control", options("in_process"))
  }
  fn create(_: Config, runtime: Runtime) -> Result<Self> {
    Ok(Self { runtime })
  }
  fn input(&mut self, _: &str, value: Value) -> Result<()> {
    let payload = relay(&value).map_err(eos_node_interface::SdkError)?;
    self
      .runtime
      .output("control")?
      .publish_value(payload, Duration::ZERO)
  }
}
pub fn compiled() -> Result<CompiledNode> {
  CompiledNode::compile::<Ingress>()
}
pub fn declaration() -> Value {
  compiled()
    .expect("camera control ingress")
    .metadata()
    .clone()
}
pub fn routes() -> Vec<Value> {
  vec![
    json!({"source_type":"isos.ui.control.camera@v0.2","output":"control","target_type":TYPE_ID,"input":"control","transport":"unix_socket","delivery_mode":"event","data_type":"camera_control@v0.1","contract":{"owner":"isos","id":"camera_control@v0.1","version":"0.1"}}),
  ]
}
pub const HOST: crate::runtime::Binding =
  crate::runtime::Binding::new(crate::runtime::Host::Bridge);

/// Execute the owner-hosted carrier without adding device or actuator selectors.
pub fn relay(payload: &serde_json::Value) -> std::result::Result<serde_json::Value, String> {
  static VALIDATOR: std::sync::LazyLock<jsonschema::Validator> = std::sync::LazyLock::new(|| {
    let descriptor =
      crate::contracts::data_type("camera_control@v0.1").expect("shared camera control payload");
    jsonschema::validator_for(&descriptor["schema"]).expect("valid camera control schema")
  });
  VALIDATOR
    .validate(payload)
    .map_err(|error| error.to_string())?;
  Ok(payload.clone())
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::sync::{Arc, Mutex};
  #[test]
  fn sdk_carrier_publishes_typed_control_and_closes_on_stop() {
    let definition = compiled().unwrap();
    assert!(definition.executable());
    assert_eq!(definition.dispatcher_receipt(), None);
    let publications = Arc::new(Mutex::new(Vec::new()));
    let recorded = publications.clone();
    let runtime = Runtime::new(
      &definition,
      eos_node_interface::Router::new(1),
      "eos/interface/ingress/camera_0",
    )
    .unwrap()
    .with_emitter(Arc::new(move |_, value| {
      recorded.lock().unwrap().push(value.clone());
      Ok(())
    }));
    let mut host = definition.instantiate(json!({}), runtime).unwrap();
    host.start().unwrap();
    let request = json!({"operation":"acquire","session_id":"tab","sequence":0});
    host.input("control", request.clone()).unwrap();
    assert_eq!(
      publications.lock().unwrap().as_slice(),
      std::slice::from_ref(&request)
    );
    assert!(
      host
        .input(
          "control",
          json!({"operation":"actuate","session_id":"tab","sequence":1})
        )
        .is_err()
    );
    host.stop().unwrap();
    assert!(host.input("control", request).is_err());
    assert_eq!(publications.lock().unwrap().len(), 1);
  }
}
