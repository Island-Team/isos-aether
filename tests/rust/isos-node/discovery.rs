#[path = "../../../crates/isos-builtin-nodes/discovery.rs"]
mod discovery;

use std::fs;

#[test]
fn new_layers_groups_and_nodes_need_no_registry_edit() {
  let root = tempfile::tempdir().unwrap();
  let output = tempfile::tempdir().unwrap();
  for name in ["zeta/signals/source", "alpha/samples/scale"] {
    let file = root.path().join(format!("{name}.rs"));
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, "pub fn compiled() {}\n").unwrap();
  }
  discovery::generate(root.path(), output.path()).unwrap();
  let first = fs::read_to_string(output.path().join("node_registry.rs")).unwrap();
  assert!(first.contains("crate::alpha::samples::scale::compiled()?"));
  assert!(first.contains("crate::zeta::signals::source::compiled()?"));
  assert!(first.find("alpha").unwrap() < first.find("zeta").unwrap());
  discovery::generate(root.path(), output.path()).unwrap();
  assert_eq!(
    first,
    fs::read_to_string(output.path().join("node_registry.rs")).unwrap()
  );
}

#[test]
fn helpers_are_modules_and_do_not_become_registry_entries() {
  let root = tempfile::tempdir().unwrap();
  let output = tempfile::tempdir().unwrap();
  let group = root.path().join("ui/example");
  fs::create_dir_all(&group).unwrap();
  fs::write(group.join("sample.rs"), "pub fn compiled() {}\n").unwrap();
  fs::write(group.join("sample_math.rs"), "pub fn transform() {}\n").unwrap();
  discovery::generate(root.path(), output.path()).unwrap();
  let modules = fs::read_to_string(output.path().join("ui_example_modules.rs")).unwrap();
  assert!(modules.contains("pub mod sample_math;"));
  let registry = fs::read_to_string(output.path().join("node_registry.rs")).unwrap();
  assert!(!registry.contains("sample_math::compiled"));
}

#[test]
fn invalid_module_paths_fail_before_rust_source_generation() {
  let root = tempfile::tempdir().unwrap();
  let output = tempfile::tempdir().unwrap();
  fs::create_dir_all(root.path().join("bad-layer/group")).unwrap();
  assert!(discovery::generate(root.path(), output.path()).is_err());
}

#[test]
fn layer_and_group_helpers_are_module_roots_and_compile_with_generated_children() {
  let root = tempfile::tempdir().unwrap();
  let output = tempfile::tempdir().unwrap();
  let layer = root.path().join("sample");
  let group = layer.join("signals");
  fs::create_dir_all(&group).unwrap();
  fs::write(
    layer.join("sample.rs"),
    r#"
    pub const LAYER_VALUE: u32 = 20;
    pub fn compiled() -> u32 { LAYER_VALUE }
    include!(concat!(env!("OUT_DIR"), "/sample_modules.rs"));
  "#,
  )
  .unwrap();
  fs::write(
    group.join("signals.rs"),
    r#"
    pub fn group_value() -> u32 { 22 }
    pub fn compiled() -> u32 { group_value() }
    include!(concat!(env!("OUT_DIR"), "/sample_signals_modules.rs"));
  "#,
  )
  .unwrap();
  fs::write(
    group.join("source.rs"),
    r#"
    pub fn compiled() -> u32 { super::group_value() + crate::sample::LAYER_VALUE }
  "#,
  )
  .unwrap();
  discovery::generate(root.path(), output.path()).unwrap();
  let registry = fs::read_to_string(output.path().join("node_registry.rs")).unwrap();
  assert!(registry.contains("crate::sample::signals::source::compiled()?"));
  assert!(!registry.contains("crate::sample::signals::signals::compiled"));
  assert!(!registry.contains("crate::sample::compiled"));
  let group_modules = fs::read_to_string(output.path().join("sample_signals_modules.rs")).unwrap();
  assert!(!group_modules.contains("pub mod signals;"));
  let fixture = root.path().join("fixture.rs");
  fs::write(
    &fixture,
    r#"
    include!(concat!(env!("OUT_DIR"), "/node_modules.rs"));
    fn main() {
      assert_eq!(sample::compiled(), 20);
      assert_eq!(sample::signals::compiled(), 22);
      assert_eq!(sample::signals::source::compiled(), 42);
    }
  "#,
  )
  .unwrap();
  let executable = output.path().join("fixture");
  let compiled =
    std::process::Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
      .arg("--edition=2021")
      .arg(&fixture)
      .arg("-o")
      .arg(&executable)
      .env("OUT_DIR", output.path())
      .output()
      .unwrap();
  assert!(
    compiled.status.success(),
    "{}",
    String::from_utf8_lossy(&compiled.stderr)
  );
  assert!(std::process::Command::new(executable)
    .status()
    .unwrap()
    .success());
}

#[path = "../node-sdk/node_privacy.rs"]
mod node_privacy;

#[test]
fn node_implementations_are_private() {
  node_privacy::check(isos_builtin_nodes::declarations().unwrap());
}
