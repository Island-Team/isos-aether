//! Read the package authoring entry and resolve linked release declarations.

use super::Source;
use crate::domain::{
  packages::{self, SOURCE_ENTRY},
  registry::release::{NodeContributions, RuntimeService},
};
use anyhow::{Context, Result, ensure};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::{
  fs::{self, File, Metadata},
  io::Read,
  path::{Path, PathBuf},
};

const LEGACY: &str = "isos-package.toml";
pub(super) const MAX_BYTES: usize = 1_048_576;

pub(super) struct Manifest {
  pub path: PathBuf,
  pub metadata: Metadata,
  pub text: String,
  pub spec: Source,
  pub json: bool,
}

pub(super) fn load(root: &Path) -> Result<Manifest> {
  let json = present(&root.join(SOURCE_ENTRY))?;
  let legacy = present(&root.join(LEGACY))?;
  ensure!(
    !(json && legacy),
    "keep only one package source manifest: {SOURCE_ENTRY} or {LEGACY}"
  );
  let name = if json || !legacy {
    SOURCE_ENTRY
  } else {
    LEGACY
  };
  let path = packages::checked_file(root, name, false)
    .with_context(|| format!("locate package source manifest {name}"))?;
  let (text, metadata) = read(&path)?;
  let spec = if json {
    serde_json::from_str(&text).with_context(|| format!("decode {SOURCE_ENTRY}"))?
  } else {
    toml::from_str(&text).with_context(|| format!("decode {LEGACY}"))?
  };
  Ok(Manifest {
    path,
    metadata,
    text,
    spec,
    json,
  })
}

pub(super) fn encode_json(value: &impl Serialize) -> Result<Vec<u8>> {
  let mut body = serde_json::to_vec_pretty(value)?;
  body.push(b'\n');
  Ok(body)
}

fn present(path: &Path) -> Result<bool> {
  match fs::symlink_metadata(path) {
    Ok(_) => Ok(true),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
    Err(error) => Err(error.into()),
  }
}

fn read(path: &Path) -> Result<(String, Metadata)> {
  let file = File::open(path)?;
  let metadata = file.metadata()?;
  ensure!(metadata.is_file(), "expected a regular package source file");
  let mut text = String::new();
  file
    .take((MAX_BYTES + 1) as u64)
    .read_to_string(&mut text)?;
  ensure!(
    text.len() <= MAX_BYTES,
    "package source document exceeds 1 MiB"
  );
  Ok((text, metadata))
}

fn linked_json<T: DeserializeOwned>(root: &Path, relative: &str) -> Result<T> {
  let path = packages::checked_file(root, relative, false)
    .with_context(|| format!("locate package declaration {relative}"))?;
  let (text, _) = read(&path)?;
  serde_json::from_str(&text).with_context(|| format!("decode package declaration {relative}"))
}

pub(super) fn contributions(root: &Path, spec: &Source) -> Result<Option<NodeContributions>> {
  if spec.contributions.is_none() && spec.launch.is_none() {
    return Ok(None);
  }
  let mut authored: NodeContributions = match spec.contributions.as_deref() {
    Some(path) => linked_json(root, path)?,
    None => serde_json::from_value(Value::Object(Map::new()))?,
  };
  ensure!(
    authored.runtime_services.is_empty(),
    "declare runtime services only in the linked launch file"
  );
  if let Some(path) = spec.launch.as_deref() {
    authored.runtime_services = linked_json::<Vec<RuntimeService>>(root, path)?;
  }
  Ok(Some(authored))
}

pub(super) fn merge(mut generated: Value, linked: Option<NodeContributions>) -> Result<Value> {
  if let Some(linked) = linked {
    let Value::Object(linked) = serde_json::to_value(linked)? else {
      unreachable!("node contributions serialize as an object");
    };
    let generated = generated
      .as_object_mut()
      .expect("SDK contributions are an object");
    for (name, values) in linked {
      let Some(existing) = generated.get_mut(&name) else {
        generated.insert(name, values);
        continue;
      };
      let existing = existing
        .as_array_mut()
        .expect("contribution collections are arrays");
      for value in values
        .as_array()
        .expect("contribution collections are arrays")
      {
        if name != "data_types" || !existing.contains(value) {
          existing.push(value.clone());
        }
      }
    }
  }
  Ok(generated)
}
