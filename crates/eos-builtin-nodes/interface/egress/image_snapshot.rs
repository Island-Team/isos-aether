//! Read-only image pool bridge; capture stays with the hardware producer.
pub const TYPE_ID: &str = "eos.interface.egress.image_snapshot@v0.2";
pub fn declaration() -> serde_json::Value { serde_json::json!({
  "id":TYPE_ID,"core":"eos","layer":"interface","group":"egress",
  "description":"Expose an admitted latest image pool value over the owner bridge without capture.",
  "kind":"software","lifecycle":"internal","capabilities":["pool","export","bridge"],
  "bridge":{"adapter":"unix_socket","inputs":[],"outputs":["frame"]},
  "inputs":[],"settings":[],"outputs":[{"name":"frame","description":"Exact immutable image pool sample.",
    "required":false,"cardinality":"one","data_type":"image_frame@v0.2","transport":"unix_socket",
    "delivery_mode":"event","data_class":"image","contract":{"owner":"eos","id":"image_frame@v0.2","version":"0.2"}}],
  "implementation":{"kind":"built_in"},"safety_adapter_type":null
}) }
pub const HOST: crate::runtime::Binding = crate::runtime::Binding::new(crate::runtime::Host::Pool);
pub fn routes() -> Vec<serde_json::Value> {
  ["ei.bridge.command.robot@v0.2", "ei.cognition.context.robot@v0.2", "ei.cognition.context.robot_event@v0.2"]
    .into_iter()
    .map(|target| serde_json::json!({"source_type":TYPE_ID,"output":"frame","target_type":target,"input":"image","transport":"unix_socket","delivery_mode":"event","data_type":"image_frame@v0.2","contract":{"owner":"eos","id":"image_frame@v0.2","version":"0.2"}}))
    .collect()
}
