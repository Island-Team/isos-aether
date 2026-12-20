//! Published profiles for the selected IsOS home. Build writes the index last.

use crate::app::config::{Paths, atomic_write};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  collections::BTreeMap,
  fs,
  io::Read,
  os::unix::fs::OpenOptionsExt,
  path::{Path, PathBuf},
};

const VERSION: &str = "isos.node-library@v1";
const MAX_INDEX_BYTES: u64 = 16 * 1024 * 1024;
const MAX_PROFILE_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Index {
  schema_version: String,
  product_version: String,
  contracts: String,
  types: Vec<Value>,
  data_types: Vec<Value>,
  adapter_families: Value,
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  graph_packages: BTreeMap<String, Value>,
}

fn directory(paths: &Paths) -> PathBuf {
  paths.data.join("state/node-library")
}

fn digest(bytes: &[u8]) -> String {
  hex::encode(Sha256::digest(bytes))
}

pub(crate) fn valid_key(key: &str) -> bool {
  key.len() == 64
    && key
      .bytes()
      .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
  let file = fs::OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
    .open(path)?;
  ensure!(
    file.metadata()?.is_file(),
    "node library entry is not a file"
  );
  let mut bytes = Vec::new();
  file.take(limit + 1).read_to_end(&mut bytes)?;
  ensure!(
    bytes.len() as u64 <= limit,
    "node library entry exceeds its size limit"
  );
  Ok(bytes)
}

fn read_index(root: &Path) -> Result<(Index, String)> {
  let bytes = read(&root.join("index.json"), MAX_INDEX_BYTES)
    .context("node library unavailable; run isos build")?;
  let index: Index = serde_json::from_slice(&bytes)?;
  ensure!(
    index.schema_version == VERSION && index.product_version == env!("CARGO_PKG_VERSION"),
    "node library format or product version changed; run isos build"
  );
  Ok((index, digest(&bytes)))
}

fn read_blob(root: &Path, group: &str, key: &str, max_bytes: u64) -> Result<Value> {
  ensure!(valid_key(key), "invalid node library key");
  let bytes = read(&root.join(group).join(format!("{key}.json")), max_bytes)?;
  ensure!(
    digest(&bytes) == key,
    "node library content changed; run isos build"
  );
  Ok(serde_json::from_slice(&bytes)?)
}

fn write_blob(root: &Path, group: &str, value: &Value, max_bytes: u64) -> Result<String> {
  let bytes = serde_json::to_vec(value)?;
  ensure!(
    bytes.len() as u64 <= max_bytes,
    "node library entry exceeds its size limit"
  );
  let key = digest(&bytes);
  atomic_write(&root.join(group).join(format!("{key}.json")), &bytes)?;
  Ok(key)
}

fn project(value: &Value, fields: &[&str]) -> Value {
  Value::Object(
    fields
      .iter()
      .filter_map(|field| {
        value
          .get(*field)
          .map(|item| ((*field).to_owned(), item.clone()))
      })
      .collect(),
  )
}

fn brief(profile: &Value, key: String) -> Value {
  let mut summary = project(
    profile,
    &[
      "id",
      "package",
      "package_uuid",
      "core",
      "layer",
      "group",
      "kind",
      "lifecycle",
      "capabilities",
      "label",
      "availability",
      "deprecated",
    ],
  );
  summary["key"] = json!(key);
  if profile["core"] == "isos"
    && profile["package"].is_null()
    && (profile["layer"] == "ui"
      || profile["implementation"]["interface"] == isos_builtin_nodes::CANVAS_PROJECTION_INTERFACE)
  {
    summary["implementation"] = project(
      &profile["implementation"],
      &["kind", "interface", "version"],
    );
    let components = profile["extensions"]
      .as_array()
      .into_iter()
      .flatten()
      .filter(|extension| extension["id"] == "isos.ui.component")
      .cloned()
      .collect();
    summary["extensions"] = Value::Array(components);
  }

  if let Some(endpoints) = profile["endpoints"].as_array() {
    summary["endpoints"] = Value::Array(
      endpoints
        .iter()
        .map(|endpoint| project(endpoint, &["name", "role", "input", "output", "feedback"]))
        .collect(),
    );
  }
  for direction in ["inputs", "outputs"] {
    summary[direction] = Value::Array(
      profile[direction]
        .as_array()
        .into_iter()
        .flatten()
        .map(|port| {
          project(
            port,
            &[
              "name",
              "data_type",
              "transport",
              "delivery_mode",
              "data_class",
              "port_type",
              "port_types",
              "cardinality",
              "required",
              "contract",
            ],
          )
        })
        .collect(),
    );
  }
  summary
}

pub(crate) fn build(paths: &Paths) -> Result<String> {
  let _lock = crate::domain::profiles::StoreLock::take(paths)?;
  let inputs = crate::domain::packages::node_library_inputs(paths)?;
  let catalog = crate::runtime::process::catalog::collect_library(paths, inputs.sidecars)?;
  publish(paths, catalog, inputs.graph_packages)
}

#[cfg(test)]
pub(crate) fn publish_test_catalog(paths: &Paths, catalog: Value) -> Result<String> {
  publish(paths, catalog, BTreeMap::new())
}

fn publish(
  paths: &Paths,
  mut catalog: Value,
  graph_packages: BTreeMap<String, Value>,
) -> Result<String> {
  let root = directory(paths);
  let entries = catalog
    .as_object_mut()
    .context("expected a node library object")?
    .remove("types")
    .context("node library lacks profiles")?;
  let mut types = Vec::new();
  for mut profile in entries
    .as_array()
    .context("expected a node profile array")?
    .iter()
    .cloned()
  {
    super::node_schema::strip_legacy_port_rates(&mut profile);
    island_node_sdk::project_port_types(&mut profile);
    let key = write_blob(&root, "profiles", &profile, MAX_PROFILE_BYTES)?;
    types.push(brief(&profile, key));
  }
  types.sort_by_cached_key(|entry| {
    (
      entry["id"].as_str().unwrap_or_default().to_owned(),
      entry["package"].to_string(),
      entry["package_uuid"].to_string(),
    )
  });
  let contracts = write_blob(&root, "contracts", &catalog, MAX_INDEX_BYTES)?;
  let index = Index {
    schema_version: VERSION.to_owned(),
    product_version: env!("CARGO_PKG_VERSION").to_owned(),
    contracts,
    types,
    graph_packages,
    data_types: catalog["data_types"]
      .as_array()
      .into_iter()
      .flatten()
      .map(|item| {
        project(
          item,
          &[
            "id",
            "package",
            "codec",
            "media_type",
            "purpose",
            "max_payload_bytes",
          ],
        )
      })
      .collect(),
    adapter_families: catalog["adapter_families"]
      .as_array()
      .cloned()
      .map(Value::Array)
      .unwrap_or_else(|| json!([])),
  };
  let bytes = serde_json::to_vec(&index)?;
  ensure!(
    bytes.len() as u64 <= MAX_INDEX_BYTES,
    "node library index exceeds its size limit"
  );
  atomic_write(&root.join("index.json"), &bytes)?;
  Ok(digest(&bytes))
}

pub(crate) fn generation(paths: &Paths) -> Result<String> {
  Ok(read_index(&directory(paths))?.1)
}

pub(crate) fn list(paths: &Paths) -> Result<Value> {
  let (index, generation) = read_index(&directory(paths))?;
  Ok(json!({
    "generation": generation,
    "types": index.types,
    "data_types": index.data_types,
    "adapter_families": index.adapter_families,
    "graph_packages": index.graph_packages,
  }))
}

pub(crate) fn detail(paths: &Paths, key: &str) -> Result<Option<Value>> {
  let root = directory(paths);
  let (index, _) = read_index(&root)?;
  if !index.types.iter().any(|item| item["key"] == key) {
    return Ok(None);
  }
  Ok(Some(read_blob(&root, "profiles", key, MAX_PROFILE_BYTES)?))
}

/// Project the published definitions onto this graph's exact verified packages.
pub(crate) fn selected<'a>(
  paths: &Paths,
  packages: impl IntoIterator<Item = &'a crate::domain::packages::VerifiedPackage>,
) -> Result<Value> {
  let root = directory(paths);
  let (index, _) = read_index(&root)?;
  let mut catalog = read_blob(&root, "contracts", &index.contracts, MAX_INDEX_BYTES)?;
  let mut overlays = Vec::new();
  for package in packages {
    let Some(sidecar) = &package.receipt.sidecar_sha256 else {
      continue;
    };
    let selected = json!({"id": package.release.id, "version": package.release.version});
    let overlay = catalog["library_packages"]
      .as_array()
      .into_iter()
      .flatten()
      .find(|entry| {
        entry["package"] == selected
          && entry["package_uuid"].as_str() == package.store_uuid()
          && entry["sidecar_sha256"] == sidecar.as_str()
      })
      .with_context(|| {
        format!(
          "node library does not contain {}@{} from the verified store; run isos build",
          package.release.id, package.release.version
        )
      })?;
    overlays.push(overlay.clone());
  }
  let selects = |entry: &Value| {
    entry["package"].is_null()
      || overlays.iter().any(|overlay| {
        overlay["package"] == entry["package"] && overlay["package_uuid"] == entry["package_uuid"]
      })
  };
  catalog["types"] = Value::Array(
    index
      .types
      .iter()
      .filter(|entry| selects(entry))
      .map(|entry| {
        let key = entry["key"]
          .as_str()
          .context("profile key missing from index")?;
        read_blob(&root, "profiles", key, MAX_PROFILE_BYTES)
      })
      .collect::<Result<Vec<_>>>()?,
  );
  if let Some(families) = catalog["adapter_families"].as_array_mut() {
    families.retain(selects);
  }
  if let Some(data) = catalog["data_types"].as_array_mut() {
    data.retain(|entry| {
      entry["package"].is_null()
        || overlays.iter().any(|overlay| {
          overlay["data_types"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|id| id == &entry["id"])
        })
    });
  }
  let aggregate = |mut base: Vec<Value>, key: &str| {
    for item in overlays
      .iter()
      .flat_map(|entry| entry[key].as_array().into_iter().flatten())
    {
      if !base.contains(item) {
        base.push(item.clone());
      }
    }
    Value::Array(base)
  };
  let entries = |key: &str| catalog[key].as_array().cloned().unwrap_or_default();
  let eos = aggregate(entries("library_base_routes"), "eos_routes");
  let ei = aggregate(entries("ei_port_routes"), "ei_routes");
  let mut base_bridges = entries("library_base_bridges");
  base_bridges.extend(entries("ei_bridge_adapters"));
  let bridges = aggregate(base_bridges, "bridges");
  catalog["port_routes"] = eos;
  catalog["ei_port_routes"] = ei;
  catalog["bridge_adapters"] = bridges;
  catalog
    .as_object_mut()
    .unwrap()
    .remove("ei_bridge_adapters");
  crate::runtime::process::catalog::finalize_owner_routes(&mut catalog)?;
  let catalog = catalog.as_object_mut().unwrap();
  for key in [
    "library_packages",
    "library_base_routes",
    "library_base_bridges",
    "ei_port_routes",
  ] {
    catalog.remove(key);
  }
  Ok(Value::Object(std::mem::take(catalog)))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn reads_brief_and_exact_detail_from_the_current_generation() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(temp.path()).unwrap();
    let catalog = json!({"types":[{
      "id":"eos.example.test.profile@v0.2",
      "package":{"id":"vendor/robot","version":"1.0.0"},
      "settings":[{"name":"sample_rate","default":20}],
      "inputs":[{"name":"sample","data_type":"integer@v0.1","required":true}]
    }],"data_types":[{"id":"integer@v0.1","schema":{"type":"integer"}}]});
    let revision = "a".repeat(64);
    let graph_packages = BTreeMap::from([(
      revision.clone(),
      json!([{"id":"vendor/robot","version":"1.0.0","receipt_sha256":"b".repeat(64)}]),
    )]);
    let generation = publish(&paths, catalog.clone(), graph_packages.clone()).unwrap();
    let brief = list(&paths).unwrap();
    assert_eq!(
      brief["graph_packages"][&revision],
      graph_packages[&revision]
    );
    let node = &brief["types"][0];
    let key = node["key"].as_str().unwrap();
    assert_eq!(brief["generation"], generation);
    assert!(node.get("settings").is_none());
    assert_eq!(node["inputs"][0]["data_type"], "integer@v0.1");
    assert_eq!(
      detail(&paths, key).unwrap().unwrap()["settings"],
      catalog["types"][0]["settings"]
    );
    assert_eq!(brief["data_types"][0]["id"], catalog["data_types"][0]["id"]);
    assert!(brief["data_types"][0].get("schema").is_none());
    assert_eq!(
      publish(&paths, catalog.clone(), graph_packages).unwrap(),
      generation
    );
    publish(&paths, json!({"types":[]}), BTreeMap::new()).unwrap();
    assert!(detail(&paths, key).unwrap().is_none());
  }
  #[test]
  fn uuid_selection_cannot_inherit_a_named_profile() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(temp.path()).unwrap();
    let pin = json!({"id":"vendor/robot","version":"1.0.0"});
    let uuid = "e87f0c79-7c3b-517e-9a1c-9ea94cc48ffb";
    let digest = "a".repeat(64);
    let catalog = json!({
      "types":[
        {"id":"eos.example.test.profile@v0.2","package":pin,"description":"Named"},
        {"id":"eos.example.test.profile@v0.2","package":pin,"package_uuid":uuid,"description":"UUID"},
      ],
      "library_packages":[
        {"package":pin,"sidecar_sha256":digest},
        {"package":pin,"package_uuid":uuid,"sidecar_sha256":digest},
      ],
    });
    publish(&paths, catalog, BTreeMap::new()).unwrap();
    let mut verified = crate::domain::packages::VerifiedPackage {
      root: temp.path().to_owned(),
      store: temp.path().to_owned(),
      sidecar: None,
      release: serde_json::from_value(json!({
        "contract":"isos.package@v1",
        "schema_version":"0.2.2",
        "id":pin["id"],
        "version":pin["version"],
        "kind":"backend",
        "source_commit":"b".repeat(40),
        "assets":[],
      }))
      .unwrap(),
      receipt: serde_json::from_value(json!({
        "schema_version":3,
        "id":pin["id"],
        "version":pin["version"],
        "package_uuid":uuid,
        "sidecar_sha256":digest,
      }))
      .unwrap(),
    };
    assert_eq!(list(&paths).unwrap()["types"].as_array().unwrap().len(), 2);
    let snapshot = selected(&paths, [&verified]).unwrap();
    assert_eq!(snapshot["types"].as_array().unwrap().len(), 1);
    assert_eq!(snapshot["types"][0]["description"], "UUID");
    verified.receipt.package_uuid = Some("e87f0c79-7c3b-517e-9a1c-9ea94cc48ffc".to_owned());
    assert!(
      selected(&paths, [&verified])
        .unwrap_err()
        .to_string()
        .contains("verified store")
    );
  }
}
