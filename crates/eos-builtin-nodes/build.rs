use std::{env, fs, path::PathBuf};

fn main() {
  let output = PathBuf::from(env::var_os("OUT_DIR").expect("build output"));
  discover_nodes(
    &PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("crate root")),
    &output,
  );
}

/// Only checked-in, compiled node modules are discoverable; package stores are
/// verified separately by IsOS. Discovery never loads code or opens devices.
pub(crate) fn discover_nodes(root: &std::path::Path, output: &std::path::Path) {
  let mut layers = fs::read_dir(root)
    .expect("node root")
    .map(|entry| entry.unwrap().path())
    .filter(|path| path.is_dir() && path.file_name().unwrap() != "tests")
    .collect::<Vec<_>>();
  layers.sort();
  let mut registry =
    String::from("pub fn compiled_nodes() -> Vec<eos_node_interface::CompiledNode> { vec![\n");
  let mut root_modules = String::new();
  let mut bindings = String::from("fn bindings() -> Vec<(String, Binding)> { vec![\n");
  let mut routes =
    String::from("pub fn routes() -> Vec<serde_json::Value> { let mut routes = Vec::new();\n");
  let mut inference = String::from("fn definition_entries() -> Vec<&'static Definition> { vec![\n");
  let mut direct =
    String::from("pub(crate) fn definitions() -> Vec<&'static DirectDefinition> { vec![\n");
  let mut native = String::from("fn native_callback(_id: &str) -> Option<Callback> {\n");
  for layer in layers {
    let layer_name = layer.file_name().unwrap().to_str().unwrap();
    let layer_root = layer.join(format!("{layer_name}.rs"));
    let layer_module = if layer_root.is_file() {
      layer_root
    } else {
      output.join(format!("{layer_name}_modules.rs"))
    };
    root_modules.push_str(&format!(
      "#[path = {:?}] pub mod {layer_name};\n",
      layer_module
    ));
    let mut groups = fs::read_dir(&layer)
      .unwrap()
      .map(|entry| entry.unwrap().path())
      .filter(|path| path.is_dir())
      .collect::<Vec<_>>();
    groups.sort();
    let mut layer_modules = String::new();
    for group in groups {
      let group_name = group.file_name().unwrap().to_str().unwrap();
      let group_root = group.join(format!("{group_name}.rs"));
      let group_module = if group_root.is_file() {
        group_root.clone()
      } else {
        output.join(format!("{layer_name}_{group_name}_modules.rs"))
      };
      layer_modules.push_str(&format!(
        "#[path = {:?}] pub mod {group_name};\n",
        group_module
      ));
      let mut nodes = fs::read_dir(&group)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
          path.extension().is_some_and(|extension| extension == "rs") && *path != group_root
        })
        .collect::<Vec<_>>();
      nodes.sort();
      let mut group_modules = String::new();
      for node in nodes {
        let node_name = node.file_stem().unwrap().to_str().unwrap();
        println!("cargo:rerun-if-changed={}", node.display());
        group_modules.push_str(&format!("#[path = {:?}] pub mod {node_name};\n", node));
        let source = fs::read_to_string(&node).unwrap();
        if source.contains("pub(crate) const NATIVE:") {
          let module = format!("crate::{layer_name}::{group_name}::{node_name}");
          native.push_str(&format!(
            "if {module}::TYPE == _id {{ return Some({module}::NATIVE); }}\n"
          ));
        }
        if source.contains("pub const HOST:") {
          bindings.push_str(&format!("(crate::{layer_name}::{group_name}::{node_name}::declaration()[\"id\"].as_str().expect(\"node identity\").to_owned(), crate::{layer_name}::{group_name}::{node_name}::HOST),\n"));
        }
        if source.contains("pub fn routes()") {
          routes.push_str(&format!(
            "routes.extend(crate::{layer_name}::{group_name}::{node_name}::routes());\n"
          ));
        }
        if layer_name == "inference" && source.contains("pub const DEFINITION:") {
          inference.push_str(&format!(
            "&crate::{layer_name}::{group_name}::{node_name}::DEFINITION,\n"
          ));
        }
        if source.contains("pub(crate) const DIRECT:") {
          direct.push_str(&format!(
            "&crate::{layer_name}::{group_name}::{node_name}::DIRECT,\n"
          ));
        }
        if source.contains("pub fn compiled()") {
          registry.push_str(&format!("checked(crate::{layer_name}::{group_name}::{node_name}::compiled().expect(\"valid compiled node\"), \"{layer_name}\", \"{group_name}\", \"{node_name}\"),\n"));
        } else if source.contains("pub fn declaration()") {
          registry.push_str(&format!("checked(eos_node_interface::CompiledNode::declaration(crate::{layer_name}::{group_name}::{node_name}::declaration()).expect(\"valid node declaration\"), \"{layer_name}\", \"{group_name}\", \"{node_name}\"),\n"));
        }
      }
      fs::write(
        output.join(format!("{layer_name}_{group_name}_modules.rs")),
        group_modules,
      )
      .unwrap();
    }
    fs::write(
      output.join(format!("{layer_name}_modules.rs")),
      layer_modules,
    )
    .unwrap();
  }
  registry.push_str("] }\n");
  routes.push_str("routes }\n");
  registry.push_str(&routes);
  bindings.push_str("] }\n");
  direct.push_str("] }\n");
  inference.push_str("] }\n");
  fs::write(output.join("inference_nodes.rs"), inference).unwrap();
  fs::write(output.join("node_modules.rs"), root_modules).unwrap();
  fs::write(output.join("node_bindings.rs"), bindings).unwrap();
  fs::write(output.join("direct_nodes.rs"), direct).unwrap();
  native.push_str("None }\n");
  fs::write(output.join("native_nodes.rs"), native).unwrap();
  fs::write(output.join("node_registry.rs"), registry).unwrap();
  println!("cargo:rerun-if-changed={}", root.display());
}
