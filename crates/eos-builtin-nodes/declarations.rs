//! Trusted source declarations, collected deterministically at build time.
use std::sync::LazyLock;
include!(concat!(env!("OUT_DIR"), "/node_registry.rs"));
fn checked(
  node: eos_node_interface::CompiledNode,
  layer: &str,
  group: &str,
  name: &str,
) -> eos_node_interface::CompiledNode {
  let metadata = node.metadata();
  assert_eq!(
    node.id().split('@').next(),
    Some(format!("eos.{layer}.{group}.{name}").as_str()),
    "node identity must match its source path"
  );
  assert_eq!(
    metadata["core"], "eos",
    "node core must match its source path"
  );
  assert_eq!(
    metadata["layer"], layer,
    "node layer must match its source path"
  );
  assert_eq!(
    metadata["group"], group,
    "node group must match its source path"
  );
  node
}
static REGISTRY: LazyLock<eos_node_interface::Registry> = LazyLock::new(|| {
  let canonical = crate::contracts::all_data_types()
    .into_iter()
    .filter(|d| {
      d["max_payload_bytes"].as_u64().is_some()
        && d["codec"] == "json_v1"
        && d["media_type"] == "application/json"
        && matches!(d["schema"]["type"].as_str(), Some("object" | "string"))
    })
    .map(|d| {
      eos_node_interface::Datatype::from_shared_descriptor(d).expect("canonical JSON descriptor")
    });
  let mut registry =
    eos_node_interface::Registry::with_canonical(canonical).expect("canonical inventory");
  for node in compiled_nodes() {
    registry
      .insert(node)
      .expect("unique built-in node and datatype definitions");
  }
  registry
});
pub fn registry() -> &'static eos_node_interface::Registry {
  &REGISTRY
}
pub fn node_types() -> Vec<serde_json::Value> {
  registry().metadata()
}
