//! Optional frame display and free-camera controls. Owner supervision retains fencing.
#[path = "camera/bindings.rs"]
pub mod bindings;

use isos_node_interface::{
  CompiledNode, Datatype, DeliveryMode, Node, Payload, PortContract, PortOptions, Result, Runtime,
  Settings, Setup,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const HOST: crate::Host = crate::Host::Camera;
pub const TYPE: &str = "isos.ui.monitor.camera@v0.2";

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Encoding {
  #[default]
  Any,
  Jpeg,
  Rgb8,
}

impl Encoding {
  pub fn accepts(self, encoding: &str) -> bool {
    matches!(
      (self, encoding),
      (Self::Any | Self::Jpeg, "jpeg") | (Self::Any | Self::Rgb8, "rgb8")
    )
  }
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
  #[serde(default)]
  pub encoding: Encoding,
}

impl Settings for Config {
  fn schema() -> Value {
    json!({"type":"object","additionalProperties":false,"properties":{
      "encoding":{"type":"string","enum":["any","jpeg","rgb8"],"default":"any",
        "description":"Accepted frame encoding. Specific selections reject a different encoding."}
    }})
  }
}

/// The exact public schema validates this transport envelope before callbacks.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Frame(pub Value);
impl Payload for Frame {
  fn datatype() -> Datatype {
    crate::contracts::datatype("image_frame@v0.2").expect("valid canonical frame payload")
  }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(transparent)]
struct Control(Value);

impl Payload for Control {
  fn datatype() -> Datatype {
    crate::contracts::datatype("camera_control@v0.1").expect("valid canonical camera control")
  }
}

pub struct Camera;
impl Node for Camera {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":TYPE,"description":"Displays EOS Vision and sends optional free-camera control",
      "core":"isos","layer":"ui","group":"monitor","kind":"software",
      "lifecycle":"internal","implementation":crate::workbench_implementation(),
      "capabilities":["bridge"],"interaction_roles":["subscriber","publisher"]})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.input_with::<Frame>(
      "frame",
      PortOptions {
        transport: "unix_socket".into(),
        data_class: "image".into(),
        required: false,
        cardinality: "one".into(),
        contract: Some(PortContract {
          owner: "eos".into(),
          id: "camera-flow-to-isos".into(),
          version: "1".into(),
        }),
      },
    )?;
    setup.input_delivery("frame", DeliveryMode::Stream)?;
    setup.input_description("frame", "Frame from the declared EOS Vision flow")?;
    setup.output_with::<Control>(
      "control",
      PortOptions {
        transport: "unix_socket".into(),
        data_class: "event".into(),
        required: false,
        cardinality: "one".into(),
        contract: Some(PortContract {
          owner: "isos".into(),
          id: "camera_control@v0.1".into(),
          version: "0.1".into(),
        }),
      },
    )?;
    setup.output_description(
      "control",
      "Acquire, move or release the selected free camera",
    )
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
