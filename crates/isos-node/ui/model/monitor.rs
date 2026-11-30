//! Two-channel EI inference monitor, projected by the IsOS workbench.
use isos_node_sdk::{CompiledNode, Datatype, Node, Payload, PortContract, PortOptions, Result, Runtime, Setup};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
pub const HOST: crate::Host = crate::Host::Model;
pub const TYPE: &str = "isos.ui.model.monitor@v0.2";
isos_node_sdk::settings! { pub struct Config {} }
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Snapshot(pub Value);
impl Payload for Snapshot {
 fn datatype() -> Datatype { crate::contracts::datatype("model_result@v0.2").expect("canonical model result") }
}
pub struct Monitor;
impl Node for Monitor {
 type Settings = Config;
 fn metadata() -> Value { json!({"id":TYPE,"description":"Displays EI inference result and request metrics", "core":"isos","layer":"ui","group":"model","kind":"software","lifecycle":"internal","implementation":{"kind":"external","interface":"isos.ui.node.v1","version":"1","lifecycle_adapter":"isos-workbench"},"capabilities":["bridge"],"interaction_roles":["subscriber"]}) }
 fn declare(setup: &mut Setup) -> Result<()> {
  for name in ["result", "info"] {
   setup.input_with::<Snapshot>(name, PortOptions { transport:"unix_socket".into(), data_class:"event".into(), required:true, cardinality:"one".into(), contract:Some(PortContract { owner:"ei".into(),id:format!("model-{name}-to-isos"),version:"1".into() }) })?;
  }
  Ok(())
 }
 fn create(_: Config, _: Runtime) -> Result<Self> { Ok(Self) }
 fn input(&mut self, _: &str, _: Value) -> Result<()> { Ok(()) }
}
pub fn compiled() -> Result<CompiledNode> { isos_node_sdk::compile::<Monitor>() }
pub fn routes() -> Vec<Value> { ["result", "info"].into_iter().map(|name| json!({"source_type":"ei.bridge.output.model_monitor@v0.2","output":name,"target_type":TYPE,"input":name,"transport":"unix_socket","delivery_mode":"event","data_type":"model_result@v0.2","contract":{"owner":"ei","id":format!("model-{name}-to-isos"),"version":"1"}})).collect() }
