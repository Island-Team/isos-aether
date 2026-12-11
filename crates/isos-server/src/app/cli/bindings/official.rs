//! Product inventory for every exact compiled canonical payload descriptor.
use super::{Model, cpp, language_outputs, lock, sha256};
use anyhow::{Context, Result, ensure};
use island_node_sdk::{DataTypeDescriptor, DataTypeOrigin};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};

pub(crate) const OFFICIAL_INDEX_FORMAT: &str = "isos.official-bindings-index.v1";
pub(crate) const OFFICIAL_INDEX_PATH: &str = "types/index.json";

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OfficialIndex {
  pub(crate) format: String,
  pub(crate) types: Vec<OfficialEntry>,
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct OfficialEntry {
  pub(crate) type_id: String,
  pub(crate) directory: String,
  pub(crate) descriptor_sha256: String,
  #[serde(flatten)]
  pub(crate) status: OfficialStatus,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(crate) enum OfficialStatus {
  Generated,
  DescriptorOnly { reason: OfficialReason },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OfficialReason {
  pub(crate) code: String,
  pub(crate) message: String,
}

fn write_type(
  package: &Path,
  id: &str,
  descriptor: &Value,
  text: &str,
  digest: &str,
) -> Result<OfficialStatus> {
  if descriptor
    .as_object()
    .is_some_and(|object| object.len() == 2)
    && descriptor["schema"].is_object()
  {
    fs::write(package.join("descriptor.json"), text)?;
    return Ok(OfficialStatus::DescriptorOnly {
      reason: OfficialReason {
        code: "schema_only".to_owned(),
        message: "Canonical schema lacks a runtime payload descriptor".to_owned(),
      },
    });
  }
  let descriptor: DataTypeDescriptor = serde_json::from_value(descriptor.clone())
    .with_context(|| format!("invalid compiled descriptor for {id}"))?;
  let origin = DataTypeOrigin::Canonical;
  island_node_sdk::validate_data_type_descriptor(&descriptor, origin)?;
  let model = match Model::project(&descriptor, true) {
    Ok(model) => model,
    Err(error) => {
      fs::write(package.join("descriptor.json"), text)?;
      return Ok(OfficialStatus::DescriptorOnly {
        reason: OfficialReason {
          code: "unsupported_projection".to_owned(),
          message: format!("{error:#}"),
        },
      });
    }
  };
  let mut outputs = language_outputs(&model, &descriptor, text, digest, origin)?;
  let header = cpp::source(&model, &descriptor, text, digest, true, origin)?;
  outputs.insert("bindings.hpp", header.into_bytes());
  let inventory = lock("isos.official-bindings.v1", id, digest, &outputs)?;
  outputs.insert("bindings.lock.json", inventory);
  for (name, bytes) in outputs {
    fs::write(package.join(name), bytes)?;
  }
  Ok(OfficialStatus::Generated)
}

fn stage(root: &Path) -> Result<()> {
  let types = root.join("types");
  fs::create_dir(&types)?;
  let mut catalog = BTreeMap::new();
  for mut descriptor in island_node_sdk::contracts::all_data_types() {
    let id = descriptor["id"]
      .as_str()
      .context("canonical datatype has no ID")?;
    ensure!(
      !id.is_empty()
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && id
          .bytes()
          .all(|byte| byte.is_ascii_alphanumeric() || b"_.-@".contains(&byte)),
      "unsafe compiled canonical type ID {id:?}"
    );
    let id = id.to_owned();
    descriptor.sort_all_objects();
    ensure!(
      catalog.insert(id.clone(), descriptor).is_none(),
      "duplicate canonical type ID {id}"
    );
  }
  ensure!(!catalog.is_empty(), "compiled canonical catalog is empty");
  let mut entries = Vec::with_capacity(catalog.len());
  for (id, descriptor) in &catalog {
    let directory = if id == "text_message@v0.1" {
      "text_message"
    } else {
      id
    };
    let package = types.join(directory);
    fs::create_dir(&package).with_context(|| format!("stage canonical type {id}"))?;
    let text = serde_json::to_string(descriptor)?;
    let descriptor_sha256 = sha256(text.as_bytes());
    let status = write_type(&package, id, descriptor, &text, &descriptor_sha256)
      .with_context(|| format!("write canonical type {id}"))?;
    entries.push(OfficialEntry {
      type_id: id.clone(),
      directory: directory.to_owned(),
      descriptor_sha256,
      status,
    });
  }
  ensure!(
    entries
      .iter()
      .any(|entry| entry.type_id == "text_message@v0.1"
        && matches!(entry.status, OfficialStatus::Generated)),
    "text_message@v0.1 bindings must remain available"
  );
  let bytes = serde_json::to_vec_pretty(&OfficialIndex {
    format: OFFICIAL_INDEX_FORMAT.to_owned(),
    types: entries,
  })?;
  fs::write(root.join(OFFICIAL_INDEX_PATH), bytes)?;
  Ok(())
}

pub(crate) fn generate(output: &Path) -> Result<()> {
  let parent = output
    .parent()
    .filter(|path| !path.as_os_str().is_empty())
    .unwrap_or_else(|| Path::new("."));
  let staging = tempfile::tempdir_in(parent)?;
  let types = staging.path().join("types");
  stage(staging.path())?;
  fs::create_dir(output).with_context(|| {
    format!(
      "create fresh official bindings directory {}",
      output.display()
    )
  })?;
  if let Err(error) = fs::rename(types, output.join("types")) {
    let _ = fs::remove_dir(output);
    return Err(error)
      .with_context(|| format!("install official bindings at {}", output.display()));
  }
  Ok(())
}
