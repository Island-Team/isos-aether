//! Deterministic build-time discovery of trusted built-in source modules.

use std::{
  fs, io,
  path::{Path, PathBuf},
};

fn entries(root: &Path, directories: bool) -> io::Result<Vec<PathBuf>> {
  let mut result = fs::read_dir(root)?
    .map(|entry| entry.map(|entry| entry.path()))
    .collect::<io::Result<Vec<_>>>()?;
  result.retain(|path| {
    if directories {
      path.is_dir()
    } else {
      path.extension().is_some_and(|value| value == "rs")
    }
  });
  result.sort();
  Ok(result)
}

fn identifier(path: &Path) -> io::Result<&str> {
  let name = path
    .file_stem()
    .and_then(|name| name.to_str())
    .unwrap_or_default();
  if name.is_empty()
    || !name.bytes().enumerate().all(|(index, byte)| {
      byte.is_ascii_lowercase() || byte == b'_' || (index > 0 && byte.is_ascii_digit())
    })
  {
    return Err(io::Error::new(
      io::ErrorKind::InvalidData,
      format!("invalid node module name: {}", path.display()),
    ));
  }
  Ok(name)
}

pub fn generate(root: &Path, output: &Path) -> io::Result<()> {
  let mut modules = String::new();
  let mut registry = String::from("pub fn compiled_nodes() -> isos_node_interface::Result<Vec<isos_node_interface::CompiledNode>> { Ok(vec![\n");
  let mut hosts = String::from("pub fn hosts() -> Vec<(&'static str, Host)> { vec![\n");
  let mut ui = String::from("fn ui_bindings() -> Vec<UiBinding> { vec![\n");
  let mut routes =
    String::from("pub fn routes() -> Vec<serde_json::Value> { let mut routes = Vec::new();\n");
  for layer in entries(root, true)? {
    if matches!(
      layer.file_name().and_then(|name| name.to_str()),
      Some("src" | "tests" | "examples")
    ) {
      continue;
    }
    let layer_name = identifier(&layer)?;
    let layer_root = layer.join(format!("{layer_name}.rs"));
    let layer_output = output.join(format!("{layer_name}_modules.rs"));
    let layer_module = if layer_root.is_file() {
      &layer_root
    } else {
      &layer_output
    };
    let mut layer_modules = String::new();
    for group in entries(&layer, true)? {
      let group_name = identifier(&group)?;
      let group_root = group.join(format!("{group_name}.rs"));
      let group_output = output.join(format!("{layer_name}_{group_name}_modules.rs"));
      let group_module = if group_root.is_file() {
        &group_root
      } else {
        &group_output
      };
      let mut group_modules = String::new();
      for node in entries(&group, false)? {
        // Group reuse is the module root, never a graph-node declaration.
        if node == group_root {
          continue;
        }
        let node_name = identifier(&node)?;
        let source = fs::read_to_string(&node)?;
        group_modules.push_str(&format!("#[path = {node:?}] pub mod {node_name};\n"));
        if source.contains("pub const HOST:") {
          hosts.push_str(&format!("(crate::{layer_name}::{group_name}::{node_name}::TYPE, crate::{layer_name}::{group_name}::{node_name}::HOST),\n"));
        }
        if source.contains("pub(crate) const UI_EVENT:") {
          let module = format!("crate::{layer_name}::{group_name}::{node_name}");
          ui.push_str(&format!(
            "({module}::TYPE, {module}::compiled, {module}::UI_EVENT),\n"
          ));
        }
        if source.contains("pub fn routes()") {
          routes.push_str(&format!(
            "routes.extend(crate::{layer_name}::{group_name}::{node_name}::routes());\n"
          ));
        }
        if source.contains("pub fn compiled()") {
          registry.push_str(&format!("checked(crate::{layer_name}::{group_name}::{node_name}::compiled()?, \"{layer_name}\", \"{group_name}\", \"{node_name}\")?,\n"));
        }
      }
      fs::write(&group_output, group_modules)?;
      layer_modules.push_str(&format!(
        "#[path = {group_module:?}] pub mod {group_name};\n"
      ));
    }
    fs::write(&layer_output, layer_modules)?;
    modules.push_str(&format!(
      "#[path = {layer_module:?}] pub mod {layer_name};\n"
    ));
  }
  registry.push_str("]) }\n");
  hosts.push_str("] }\n");
  routes.push_str("routes }\n");
  registry.push_str(&hosts);
  registry.push_str(&routes);
  ui.push_str("] }\n");
  registry.push_str(&ui);
  fs::write(output.join("node_modules.rs"), modules)?;
  fs::write(output.join("node_registry.rs"), registry)
}
