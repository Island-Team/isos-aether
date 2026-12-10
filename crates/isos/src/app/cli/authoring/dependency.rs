//! Edit only package dependency declarations in the author's source manifest.
use super::{
  PackageDependency, UUID_DEPENDENCY_SCHEMA, lineage, source_manifest, validate_dependencies,
};
use crate::domain::packages::catalog_index::InstallIndex;
use anyhow::{Context, Result, ensure};
use std::{fs::File, io::Write, path::Path};
use toml_edit::{ArrayOfTables, DocumentMut, ImDocument, InlineTable, Item, Table, Value};

pub(crate) fn add_dependency(
  source: &Path,
  dependency: &PackageDependency,
  index: &InstallIndex,
) -> Result<()> {
  let source = source.canonicalize().context("locate package source")?;
  let directory = File::open(&source)?;
  ensure!(
    directory.metadata()?.is_dir(),
    "package source must be a directory"
  );
  directory.lock()?;
  let source_manifest::Manifest {
    path,
    metadata,
    text,
    mut spec,
    json,
  } = source_manifest::load(&source)?;
  let manifest = path.file_name().unwrap_or_default().to_string_lossy();
  super::packages::validate_identity(&spec.package.id, &spec.package.version)?;
  lineage::validate_uuid(&spec.package.uuid)?;
  let uuid = dependency
    .uuid
    .as_deref()
    .context("verified dependency has no UUID")?;
  let matches_alias = |name: &str| {
    index
      .dependency_name(name, &dependency.version, uuid)
      .is_ok_and(|name| name == dependency.id)
  };
  let existing = spec.dependencies.iter().position(|entry| {
    entry.id == dependency.id || entry.uuid == dependency.uuid || matches_alias(&entry.id)
  });
  let normalize = if let Some(position) = existing {
    let current = &mut spec.dependencies[position];
    ensure!(
      current.version == dependency.version && current.uuid == dependency.uuid,
      "dependency {} already has a different pin; edit {manifest} to change it",
      current.id
    );
    if current.id == dependency.id {
      false
    } else {
      ensure!(
        matches_alias(&current.id),
        "dependency {} is not a signed alias of {} at {}",
        current.id,
        dependency.id,
        dependency.version
      );
      current.id.clone_from(&dependency.id);
      true
    }
  } else {
    spec.dependencies.push(dependency.clone());
    false
  };
  ensure!(
    spec.dependencies.iter().all(|entry| entry.uuid.is_some()),
    "set UUIDs on existing dependency pins in {manifest} before adding a UUID dependency"
  );
  validate_dependencies(
    &spec.package.id,
    Some(&spec.package.uuid),
    UUID_DEPENDENCY_SCHEMA,
    &spec.dependencies,
  )?;
  if existing.is_some() && !normalize {
    return Ok(());
  }
  let bytes = if json {
    let mut document: serde_json::Value = serde_json::from_str(&text)?;
    document["dependencies"] = serde_json::to_value(&spec.dependencies)?;
    source_manifest::encode_json(&document)?
  } else {
    match existing {
      Some(position) => normalize_id(text, position, &dependency.id)?,
      None => append_dependency(&text, dependency, uuid)?,
    }
    .into_bytes()
  };
  ensure!(
    bytes.len() <= source_manifest::MAX_BYTES,
    "package source manifest exceeds 1 MiB"
  );
  let mut staged = tempfile::NamedTempFile::new_in(&source)?;
  staged.as_file().set_permissions(metadata.permissions())?;
  staged.write_all(&bytes)?;
  staged.as_file().sync_all()?;
  staged.persist(&path)?;
  directory.sync_all()?;
  Ok(())
}

fn normalize_id(mut text: String, position: usize, id: &str) -> Result<String> {
  let document = ImDocument::parse(text.as_str())?;
  let span = document
    .get("dependencies")
    .and_then(|entries| entries.get(position))
    .and_then(|entry| entry.get("id"))
    .and_then(Item::span)
    .context("dependency ID has no editable TOML value")?;
  let token = &text[span.clone()];
  // Edit only the string body so the original delimiters and surrounding
  // text survive even when the document uses inline or multiline tables.
  let delimiter = ["'''", "\"\"\"", "'", "\""]
    .into_iter()
    .find(|delimiter| token.starts_with(delimiter))
    .context("dependency ID is not a TOML string")?;
  let body = &token[delimiter.len()..token.len() - delimiter.len()];
  let newline = if delimiter.len() == 3 && body.starts_with("\r\n") {
    2
  } else {
    usize::from(delimiter.len() == 3 && body.starts_with('\n'))
  };
  text.replace_range(
    span.start + delimiter.len() + newline..span.end - delimiter.len(),
    id,
  );
  Ok(text)
}

fn append_dependency(text: &str, dependency: &PackageDependency, uuid: &str) -> Result<String> {
  let mut document: DocumentMut = text.parse()?;
  let fields = [
    ("id", dependency.id.as_str()),
    ("version", dependency.version.as_str()),
    ("uuid", uuid),
  ];
  match document
    .entry("dependencies")
    .or_insert(Item::ArrayOfTables(ArrayOfTables::new()))
  {
    Item::ArrayOfTables(entries) => {
      let mut table = Table::new();
      for (key, value) in fields {
        table[key] = toml_edit::value(value);
      }
      entries.push(table);
    }
    Item::Value(Value::Array(entries)) => {
      let mut table = InlineTable::new();
      for (key, value) in fields {
        table.insert(key, value.into());
      }
      entries.push(table);
    }
    _ => anyhow::bail!("dependencies must be a TOML array"),
  }
  Ok(document.to_string())
}
