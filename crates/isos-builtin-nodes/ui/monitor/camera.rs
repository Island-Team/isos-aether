//! Read-only frame consumer. Owner supervision retains subscription fencing.
#[path = "camera/bindings.rs"]
pub mod bindings;

use isos_node_interface::{
  CompiledNode, Datatype, DeliveryMode, Node, Payload, PortContract, PortOptions, Result, Runtime,
  Setup,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const HOST: crate::Host = crate::Host::Camera;
pub const TYPE: &str = "isos.ui.monitor.camera@v0.2";

isos_node_interface::settings! { pub struct Config {} }

/// The exact public schema validates this transport envelope before callbacks.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Frame(pub Value);
impl Payload for Frame {
  fn datatype() -> Datatype {
    crate::contracts::datatype(
      "image_frame@v0.2")
    .expect("valid canonical frame payload")
  }
}

pub struct Camera;
impl Node for Camera {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":TYPE,"description":"Displays a run-fenced EOS Vision flow",
      "core":"isos","layer":"ui","group":"monitor","kind":"software",
      "lifecycle":"internal","implementation":crate::workbench_implementation(),
      "capabilities":["bridge"],"interaction_roles":["subscriber"]})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.input_with::<Frame>(
      "frame",
      PortOptions {
        transport: "unix_socket".into(),
        data_class: "image".into(),
        required: true,
        cardinality: "one".into(),
        contract: Some(PortContract {
          owner: "eos".into(),
          id: "camera-flow-to-isos".into(),
          version: "1".into(),
        }),
      },
    )?;
    setup.input_delivery("frame", DeliveryMode::Stream)?;
    setup.input_description("frame", "Frame from the declared EOS Vision flow")
  }
  fn create(_: Config, _: Runtime) -> Result<Self> {
    Ok(Self)
  }
  fn input(&mut self, _: &str, _: Value) -> Result<()> {
    Ok(())
  }
}

pub fn compiled() -> Result<CompiledNode> {
  isos_node_interface::compile::<Camera>()
}

pub fn routes() -> Vec<Value> {
  vec![
    json!({"source_type":"eos.interface.egress.standard_vision_flow@v0.2","output":"frame",
    "target_type":TYPE,"input":"frame","transport":"unix_socket","delivery_mode":"stream",
    "data_type":"image_frame@v0.2","contract":{"owner":"eos","id":"camera-flow-to-isos","version":"1"}}),
  ]
}
