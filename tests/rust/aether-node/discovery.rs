//! New layers/groups need only an authored leaf; helper modules are optional.
use std::fs;
#[allow(dead_code)]
#[path = "../../../crates/eos-builtin-nodes/build.rs"]
mod codegen;

#[test]
fn every_builtin_describes_its_purpose() {
  for node in eos_builtin_nodes::declarations::node_types() {
    let description = node["description"].as_str().unwrap_or_default().trim();
    assert!(
      !description.is_empty(),
      "missing description for {}",
      node["id"]
    );
    assert_ne!(node["id"], description, "description repeats the type ID");
  }
}

#[test]
fn discovers_a_single_file_without_helper_or_central_registry_edits() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path().join("node");
  let group = root.join("software/example");
  let output = temp.path().join("output");
  fs::create_dir_all(&group).unwrap();
  fs::create_dir_all(&output).unwrap();
  fs::write(
    group.join("scale.rs"),
    "pub fn compiled() -> Result<CompiledNode> { todo!() }\npub(crate) const NATIVE: Callback = transform;",
  )
  .unwrap();
  fs::write(group.join("scale_math.rs"), "pub fn transform() {} ").unwrap();
  codegen::discover_nodes(&root, &output);
  let registry = fs::read_to_string(output.join("node_registry.rs")).unwrap();
  assert!(registry.contains("scale::compiled().expect"));
  assert!(!registry.contains("scale_math::compiled"));
  assert!(registry.contains("\"software\", \"example\", \"scale\""));
  assert!(fs::read_to_string(output.join("node_modules.rs"))
    .unwrap()
    .contains("pub mod software"));
  assert!(fs::read_to_string(output.join("software_modules.rs"))
    .unwrap()
    .contains("pub mod example"));
  let modules = fs::read_to_string(output.join("software_example_modules.rs")).unwrap();
  assert!(modules.contains("pub mod scale;"));
  assert!(modules.contains("pub mod scale_math;"));
  let snapshot = fs::read(output.join("node_registry.rs")).unwrap();
  codegen::discover_nodes(&root, &output);
  assert_eq!(snapshot, fs::read(output.join("node_registry.rs")).unwrap());
  assert!(fs::read_to_string(output.join("native_nodes.rs"))
    .unwrap()
    .contains("scale::NATIVE"));
  fs::remove_file(group.join("scale.rs")).unwrap();
  codegen::discover_nodes(&root, &output);
  let modules = fs::read_to_string(output.join("software_example_modules.rs")).unwrap();
  assert!(!modules.contains("pub mod scale;"));
  assert!(modules.contains("pub mod scale_math;"));
  for file in ["node_registry.rs", "native_nodes.rs"] {
    assert!(!fs::read_to_string(output.join(file))
      .unwrap()
      .contains("scale::"));
  }
}

#[path = "../node-sdk/node_privacy.rs"]
mod node_privacy;

#[test]
fn node_implementations_are_private() {
  node_privacy::check(eos_builtin_nodes::declarations::node_types());
}
