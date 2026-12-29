//! Check the source boundary of every declaration returned by owner discovery.
use std::{
  collections::BTreeSet,
  fs,
  path::{Path, PathBuf},
};

use serde_json::Value;
use syn::{Item, Visibility};

pub fn check(declarations: Vec<Value>) {
  let root = Path::new(env!("CARGO_MANIFEST_DIR"));
  assert!(!declarations.is_empty());
  for node in declarations {
    let id = node["id"].as_str().unwrap().split_once('@').unwrap().0;
    let module: PathBuf = id.split('.').skip(1).collect();
    let file = root.join(module).with_extension("rs");
    let source = fs::read_to_string(&file).unwrap_or_else(|error| panic!("{id}: {error}"));
    let items = syn::parse_file(&source).unwrap().items;
    check_runtime_types(&file, &items);
    for item in items {
      let Item::Mod(module) = item else { continue };
      // An inline namespace may forward selected public API items.
      let facade = module.content.as_ref().is_some_and(|(_, items)| {
        items.iter().all(
          |item| matches!(item, Item::Use(export) if matches!(export.vis, Visibility::Public(_))),
        )
      });
      assert!(
        matches!(module.vis, Visibility::Inherited) || facade,
        "{} exposes implementation module {}",
        file.display(),
        module.ident
      );
    }
  }
}

// Public payloads and configuration can be part of the API. The implementing
// Node itself is constructed through its compiled SDK factory.
fn check_runtime_types(file: &Path, items: &[Item]) {
  let exported = items
    .iter()
    .filter_map(|item| match item {
      Item::Struct(s) if !matches!(s.vis, Visibility::Inherited) => Some(&s.ident),
      Item::Enum(e) if !matches!(e.vis, Visibility::Inherited) => Some(&e.ident),
      _ => None,
    })
    .collect::<BTreeSet<_>>();
  for item in items {
    let Item::Impl(implementation) = item else {
      continue;
    };
    let Some((_, interface, _)) = &implementation.trait_ else {
      continue;
    };
    let syn::Type::Path(runtime) = &*implementation.self_ty else {
      continue;
    };
    if interface
      .segments
      .last()
      .is_some_and(|part| part.ident == "Node")
    {
      assert!(
        !runtime
          .path
          .get_ident()
          .is_some_and(|name| exported.contains(name)),
        "{} exposes its concrete SDK runtime type",
        file.display()
      );
    }
  }
}

#[test]
fn local_node_dependencies_use_the_owner_api() {
  let metadata = std::process::Command::new(env!("CARGO"))
    .args([
      "metadata",
      "--format-version=1",
      "--no-deps",
      "--locked",
      "--offline",
    ])
    .current_dir(env!("CARGO_MANIFEST_DIR"))
    .output()
    .unwrap();
  assert!(
    metadata.status.success(),
    "{}",
    String::from_utf8_lossy(&metadata.stderr)
  );
  let workspace: Value = serde_json::from_slice(&metadata.stdout).unwrap();
  let name = env!("CARGO_PKG_NAME");
  let package = workspace["packages"]
    .as_array()
    .unwrap()
    .iter()
    .find(|package| package["name"] == name)
    .unwrap();
  let owner_sdk = name.replace("-builtin-nodes", "-node-interface");
  for dep in package["dependencies"].as_array().unwrap() {
    if dep["kind"].is_null() && dep.get("path").is_some() {
      let api = dep["name"].as_str().unwrap();
      assert!(
        api == owner_sdk
          || api == "island-foundation"
          || (name == "eos-builtin-nodes" && api == "eos-lib"),
        "{name} directly links {api}"
      );
    }
  }
}
