//! Stage source form, setup, and checker declarations as one verified package configuration.

use super::checker;
use crate::domain::{
  packages::{self, package_config},
  registry::release::PackageConfigFiles,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
  fs,
  io::{Read, Write},
  os::unix::fs::{OpenOptionsExt, PermissionsExt},
  path::Path,
};

const DESCRIPTOR: &str = "configuration/descriptor.json";
const TEMPLATE: &str = "configuration/template.toml";
const SETUP: &str = "configuration/setup";
const CHECKER: &str = "configuration/checker";
const RUNTIME: &str = "configuration/runtime";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Configuration {
  #[serde(default = "default_descriptor")]
  pub descriptor: String,
  #[serde(default = "default_template")]
  pub template: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub checker: Option<checker::Source>,
}

pub(super) const SOURCE_DESCRIPTOR: &str = "config/descriptor.json";
pub(super) const SOURCE_TEMPLATE: &str = "config/package.toml";

fn default_descriptor() -> String {
  SOURCE_DESCRIPTOR.into()
}

fn default_template() -> String {
  SOURCE_TEMPLATE.into()
}

pub(super) struct Staged {
  root: tempfile::TempDir,
  paths: Vec<String>,
  pub manifest: PackageConfigFiles,
}

impl Staged {
  pub(super) fn append(&self, archive: &mut tar::Builder<impl Write>) -> Result<()> {
    for path in &self.paths {
      archive.append_path_with_name(self.root.path().join(path), path)?;
    }
    Ok(())
  }
}

pub(super) fn stage(
  source: &Path,
  staging: &Path,
  config: &Configuration,
  id: &str,
) -> Result<Staged> {
  let root = tempfile::tempdir_in(staging)?;
  fs::create_dir(root.path().join("configuration"))?;
  let mut descriptor: package_config::Descriptor =
    serde_json::from_slice(&read_source(source, &config.descriptor, false)?)
      .context("decode package form descriptor")?;
  ensure!(
    descriptor.schema_version == "0.1.0" && descriptor.check.is_none(),
    "package build expects a schema 0.1.0 form descriptor; declare a checker in the package source manifest"
  );
  let template = materialize_defaults(
    &String::from_utf8(read_source(source, &config.template, false)?)?,
    &descriptor,
  )?;
  let mut paths = vec![DESCRIPTOR.into(), TEMPLATE.into()];
  if let Some(setup) = &mut descriptor.setup {
    let destination = root.path().join(SETUP);
    fs::write(&destination, read_source(source, &setup.entrypoint, true)?)?;
    fs::set_permissions(destination, fs::Permissions::from_mode(0o755))?;
    setup.entrypoint = SETUP.into();
    paths.push(SETUP.into());
  }
  if let Some(checker) = &config.checker {
    checker::stage_program(source, checker, &root.path().join(CHECKER))?;
    paths.push(CHECKER.into());
    let python = checker
      .runtime
      .as_deref()
      .map(|runtime| {
        package_config::PythonRuntime::stage_source(source, runtime, root.path(), RUNTIME)
          .with_context(|| format!("stage Python checker runtime {runtime}; prepare it with isos pkg prepare-checker-runtime"))
      })
      .transpose()?;
    if let Some(runtime) = &python {
      paths.extend(
        runtime
          .files
          .iter()
          .map(|file| format!("{RUNTIME}/{}", file.path)),
      );
    }
    descriptor.schema_version = match (python.is_some(), checker.inputs.is_empty()) {
      (true, _) => "0.4.0",
      (false, true) => "0.2.0",
      (false, false) => "0.3.0",
    }
    .into();
    descriptor.check = Some(package_config::Checker::seal(
      root.path(),
      CHECKER.into(),
      checker.inputs.clone(),
      python,
    )?);
  }

  let descriptor = serde_json::to_vec_pretty(&descriptor)?;
  fs::write(root.path().join(DESCRIPTOR), &descriptor)?;
  fs::write(root.path().join(TEMPLATE), &template)?;
  let manifest = PackageConfigFiles {
    descriptor: DESCRIPTOR.into(),
    descriptor_sha256: hex::encode(Sha256::digest(descriptor)),
    template: TEMPLATE.into(),
    template_sha256: hex::encode(Sha256::digest(template)),
  };
  package_config::validate_authored_files(root.path(), &manifest, id)?;
  Ok(Staged {
    root,
    paths,
    manifest,
  })
}

fn materialize_defaults(source: &str, descriptor: &package_config::Descriptor) -> Result<String> {
  let mut template: toml_edit::DocumentMut = source.parse()?;
  for section in &descriptor.sections {
    let root: &mut dyn toml_edit::TableLike = template.as_table_mut();
    let Some(table) = section.id.split('.').try_fold(root, |parent, name| {
      parent.get_mut(name)?.as_table_like_mut()
    }) else {
      continue;
    };
    for field in &section.fields {
      let Some(default) = &field.default else {
        continue;
      };
      if table.contains_key(&field.name) {
        continue;
      }
      let value = match default {
        serde_json::Value::String(value) => toml_edit::value(value.as_str()),
        serde_json::Value::Bool(value) => toml_edit::value(*value),
        _ => toml_edit::value(default.as_i64().context("invalid package form default")?),
      };
      table.insert(&field.name, value);
    }
  }
  Ok(template.to_string())
}

fn read_source(source: &Path, relative: &str, executable: bool) -> Result<Vec<u8>> {
  let path = packages::checked_file(source, relative, executable)?;
  let file = fs::OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
    .open(path)?;
  let metadata = file.metadata()?;
  let limit = package_config::MAX_CONFIG_FILE_BYTES;
  ensure!(
    metadata.is_file()
      && metadata.len() <= limit
      && (!executable || metadata.permissions().mode() & 0o111 != 0),
    "invalid package configuration source {relative}"
  );
  let mut bytes = Vec::new();
  file.take(limit + 1).read_to_end(&mut bytes)?;
  ensure!(
    bytes.len() as u64 <= limit,
    "package configuration source is too large"
  );
  Ok(bytes)
}
