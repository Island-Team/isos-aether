//! Read the package authoring entry and resolve linked release declarations.

use super::{PackageDependency, Source};
use crate::domain::{
  packages::{self, JSON_SOURCE_ENTRY, TOML_SOURCE_ENTRY},
  registry::release::{NodeContributions, RuntimeService},
};
use anyhow::{Context, Result, ensure};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use toml_edit::{ArrayOfTables, DocumentMut, Item};
use std::{
  fs::{File, Metadata},
  io::Read,
  path::{Path, PathBuf},
};

pub(super) const MAX_BYTES: usize = 1_048_576;
const TOML_FORMAT_VERSION: i64 = 1;

pub(super) struct Manifest {
  pub path: PathBuf,
  pub metadata: Metadata,
  pub text: String,
  pub spec: Source,
}

pub(super) fn load(root: &Path) -> Result<Manifest> {
  let (name, path) = packages::source_entry(root)?.with_context(|| {
    format!("locate package source manifest {TOML_SOURCE_ENTRY} or {JSON_SOURCE_ENTRY}")
  })?;
  let (text, metadata) = read(&path)?;
  let spec = if name == TOML_SOURCE_ENTRY {
    decode_toml(&text)
  } else {
    let spec: Source = serde_json::from_str(&text)?;
    ensure!(
      spec.protobuf.is_none(),
      "Protobuf sources require the TOML package source"
    );
    Ok(spec)
  }
  .with_context(|| format!("decode {name}"))?;
  Ok(Manifest {
    path,
    metadata,
    text,
    spec,
  })
}

fn decode_toml(text: &str) -> Result<Source> {
  let mut document: toml::Table = toml::from_str(text)?;
  let version = document
    .remove("format_version")
    .and_then(|value| value.as_integer());
  ensure!(
    version == Some(TOML_FORMAT_VERSION),
    "package source requires format_version = {TOML_FORMAT_VERSION}"
  );
  Ok(toml::Value::Table(document).try_into()?)
}

pub(super) fn encode_toml(spec: &Source) -> Result<String> {
  let mut table = toml_edit::ser::to_document(spec)?.into_table();
  table.insert("format_version", toml_edit::value(TOML_FORMAT_VERSION));
  Ok(DocumentMut::from(table).to_string())
}

pub(super) fn encode_json(value: &impl Serialize) -> Result<Vec<u8>> {
  let mut body = serde_json::to_vec_pretty(value)?;
  body.push(b'\n');
  Ok(body)
}

pub(super) fn edit_dependencies(
  path: &Path,
  text: &str,
  dependencies: &[PackageDependency],
  normalized: Option<usize>,
) -> Result<Vec<u8>> {
  if path
    .file_name()
    .is_some_and(|name| name == JSON_SOURCE_ENTRY)
  {
    let mut document: Value = serde_json::from_str(text)?;
    document["dependencies"] = serde_json::to_value(dependencies)?;
    return encode_json(&document);
  }

  let mut document: DocumentMut = text.parse()?;
  if let Some(index) = normalized {
    let entry = document
      .get_mut("dependencies")
      .context("missing TOML dependencies")?;
    let id = match entry {
      Item::ArrayOfTables(tables) => tables
        .get_mut(index)
        .and_then(|table| table.get_mut("id").and_then(Item::as_value_mut)),
      Item::Value(value) => value
        .as_array_mut()
        .and_then(|array| array.get_mut(index))
        .and_then(toml_edit::Value::as_inline_table_mut)
        .and_then(|table| table.get_mut("id")),
      _ => None,
    }
    .context("invalid TOML dependency entry")?;
    let mut replacement = toml_edit::Value::from(dependencies[index].id.as_str());
    replacement.decor_mut().clone_from(id.decor());
    *id = replacement;
  } else {
    let dependency = dependencies.last().context("missing new dependency")?;
    let table = toml_edit::ser::to_document(dependency)?.into_table();
    let item = document
      .entry("dependencies")
      .or_insert(Item::ArrayOfTables(ArrayOfTables::new()));
    if let Some(tables) = item.as_array_of_tables_mut() {
      tables.push(table);
    } else {
      item
        .as_array_mut()
        .context("invalid TOML dependency array")?
        .push(table.into_inline_table());
    }
  }
  Ok(document.to_string().into_bytes())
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
