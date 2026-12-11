//! Edit only package dependency declarations in the author's source manifest.
use super::{
  PackageDependency, UUID_DEPENDENCY_SCHEMA, lineage, source_manifest, validate_dependencies,
};
use crate::domain::packages::catalog_index::InstallIndex;
use anyhow::{Context, Result, ensure};
use std::{fs::File, io::Write, path::Path};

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
  let mut document: serde_json::Value = serde_json::from_str(&text)?;
  document["dependencies"] = serde_json::to_value(&spec.dependencies)?;
  let bytes = source_manifest::encode_json(&document)?;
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
