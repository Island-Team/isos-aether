#[path = "contract_data.rs"]
mod contract_data;
use std::{collections::BTreeMap, env, fs, path::PathBuf};

fn main() {
  let root =
    PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("crate root")).join("../../contract");
  let manifest_path = root.join(contract_data::MANIFEST);
  println!("cargo:rerun-if-changed={}", manifest_path.display());
  let manifest: serde_json::Value =
    serde_json::from_slice(&fs::read(&manifest_path).expect("canonical payload catalog"))
      .expect("payload catalog JSON");
  let mut documents = BTreeMap::new();
  for relative in contract_data::source_paths(&manifest).expect("payload source paths") {
    let path = root.join(&relative);
    println!("cargo:rerun-if-changed={}", path.display());
    documents.insert(
      relative,
      serde_json::from_slice(&fs::read(path).expect("canonical payload schema"))
        .expect("payload schema JSON"),
    );
  }
  let resolved =
    contract_data::resolve(&manifest, &documents).expect("valid canonical node payload contracts");
  let output = PathBuf::from(env::var_os("OUT_DIR").expect("build output"));
  // Keep withdrawn identities reserved even after their schemas leave the SDK.
  let catalog_path = root.join("catalog.json");
  println!("cargo:rerun-if-changed={}", catalog_path.display());
  let catalog: serde_json::Value =
    serde_json::from_slice(&fs::read(catalog_path).expect("contract catalog"))
      .expect("catalog JSON");
  let retired: Vec<String> = catalog["retired_schema_ids"]
    .as_array()
    .expect("retired schema identities")
    .iter()
    .filter_map(|value| {
      value
        .as_str()?
        .strip_prefix("egia.contracts.node.")?
        .rsplit_once(".v")
    })
    .map(|(name, version)| format!("{name}@v{version}"))
    .collect();
  fs::write(
    output.join("retired_payload_ids.rs"),
    format!("&{retired:?}"),
  )
  .expect("write retired payload identities");
  fs::write(
    output.join("node_payloads.json"),
    serde_json::to_vec(&resolved).expect("resolved payload JSON"),
  )
  .expect("write embedded payload contracts");
}
