//! Explicit run-fenced free-camera intent source; graph admission owns authority.
use isos_node_sdk::{CompiledNode, Datatype, Node, Payload, PortContract, PortOptions, Result, Runtime, Setup};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const HOST: crate::Host = crate::Host::CameraControl;
pub const TYPE: &str = "isos.ui.control.camera@v0.2";
isos_node_sdk::settings! { pub struct Config {} }
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Control(pub Value);
impl Payload for Control {
  fn datatype() -> Datatype {
    crate::contracts::datatype("camera_control@v0.1").expect("valid canonical camera control")
  }
}
pub struct Camera;
impl Node for Camera {
  type Settings = Config;
  fn metadata() -> Value {
    json!({"id":TYPE,"description":"Publishes admitted free-camera session and pose intent", "core":"isos","layer":"ui","group":"control","kind":"software","lifecycle":"internal","implementation":{"kind":"external","interface":"isos.ui.node.v1","version":"1","lifecycle_adapter":"isos-workbench"},"capabilities":["bridge"],"interaction_roles":["publisher"]})
  }
  fn declare(setup: &mut Setup) -> Result<()> {
    setup.output_with::<Control>("control", PortOptions { transport:"unix_socket".into(), data_class:"event".into(),required:false,cardinality:"one".into(),contract:Some(PortContract{owner:"isos".into(),id:"camera_control@v0.1".into(),version:"0.1".into()}) })?;
    setup.output_description("control", "Acquire, update or release the graph-bound virtual free camera")
  }
  fn create(_:Config,_:Runtime)->Result<Self>{Ok(Self)}
  fn input(&mut self,_:&str,_:Value)->Result<()>{Ok(())}
}
pub fn compiled()->Result<CompiledNode>{isos_node_sdk::compile::<Camera>()}
pub fn routes()->Vec<Value>{vec![json!({"source_type":TYPE,"output":"control","target_type":"eos.interface.ingress.camera_control@v0.2","input":"control","transport":"unix_socket","delivery_mode":"event","data_type":"camera_control@v0.1","contract":{"owner":"isos","id":"camera_control@v0.1","version":"0.1"}})]}
