//! Verified package-owned form metadata and deployment-local TOML values.

use super::{package_check, package_path, verify};
pub use package_check::{
  Checker, InputDeclaration, PythonRuntime, Reply as CheckReply, Status as CheckStatus,
};
pub(crate) use package_check::{
  CheckInputStamp, CheckInputs, MAX_ENTRYPOINT as CHECKER_ENTRYPOINT_LIMIT,
};
use crate::app::config::{self, Paths};
use crate::domain::registry::release::{PackageConfigFiles, RuntimeService};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
  collections::BTreeSet,
  fs,
  io::Read,
  os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
  path::{Path, PathBuf},
};

pub(crate) const MAX_CONFIG_FILE_BYTES: u64 = 1_048_576;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
  pub en: String,
  pub cn: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
  pub value: String,
  pub label: Text,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
  pub name: String,
  #[serde(rename = "type")]
  pub field_type: String,
  pub required: bool,
  pub label: Text,
  pub description: Text,
  #[serde(default)]
  pub note: Option<Text>,
  #[serde(default)]
  pub default: Option<serde_json::Value>,
  #[serde(default)]
  pub min: Option<f64>,
  #[serde(default)]
  pub max: Option<f64>,
  #[serde(default)]
  pub options: Vec<Choice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
  pub id: String,
  pub label: Text,
  pub description: Text,
  pub fields: Vec<Field>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Descriptor {
  pub contract: String,
  pub schema_version: String,
  #[serde(default)]
  pub setup: Option<Setup>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub check: Option<Checker>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub init_worker: Option<Checker>,
  pub sections: Vec<Section>,
}

impl Descriptor {
  /// Select the initialization worker first. Its failure never runs a second checker.
  pub(crate) fn initialization_check(&self) -> Option<&Checker> {
    self.init_worker.as_ref().or(self.check.as_ref())
  }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
  pub service: String,
  pub entrypoint: String,
  pub prompt: Text,
  pub outputs: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Saved {
  pub id: String,
  pub version: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub package_uuid: Option<String>,
  pub deployment: String,
  pub revision: String,
  pub toml: String,
  pub descriptor: Descriptor,
  pub values: toml::Value,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ExternalInput {
  pub path: String,
  pub sha256: String,
}

/// Resolve a selected service's declared local prerequisites and fingerprint files.
pub fn external_inputs(
  service: &crate::domain::registry::release::RuntimeService,
  saved: &Saved,
  instance: &str,
) -> Result<Vec<ExternalInput>> {
  let mut inputs = Vec::new();
  for requirement in &service.requirements {
    inputs.push(
      external_input(requirement, saved, instance)
        .with_context(|| format!("{instance}: {} ({})", requirement.path, requirement.kind))?,
    );
  }
  inputs.sort_by(|a, b| a.path.cmp(&b.path));
  Ok(inputs)
}

fn external_input(
  requirement: &crate::domain::registry::release::ServiceRequirement,
  saved: &Saved,
  instance: &str,
) -> Result<ExternalInput> {
  let (canonical, metadata) = external_input_path(requirement, saved, instance)?;
  let sha256 = if metadata.is_file() {
    digest(&fs::read(&canonical)?)
  } else {
    digest(canonical.as_os_str().as_encoded_bytes())
  };
  Ok(ExternalInput {
    path: canonical.to_string_lossy().into_owned(),
    sha256,
  })
}
pub(crate) fn check_external_input(
  requirement: &crate::domain::registry::release::ServiceRequirement,
  saved: &Saved,
  instance: &str,
) -> Result<()> {
  external_input_path(requirement, saved, instance).map(drop)
}

fn external_input_path(
  requirement: &crate::domain::registry::release::ServiceRequirement,
  saved: &Saved,
  instance: &str,
) -> Result<(PathBuf, fs::Metadata)> {
  let (table, rest) = if let Some(rest) = requirement.path.strip_prefix("${config.host.") {
    (saved.values.get("host"), rest)
  } else if let Some(rest) = requirement.path.strip_prefix("${config.service.") {
    (
      saved
        .values
        .get("services")
        .and_then(|services| services.get(instance)),
      rest,
    )
  } else {
    anyhow::bail!("invalid service requirement template")
  };
  let (field, suffix) = rest
    .split_once('}')
    .context("unclosed service requirement template")?;
  ensure!(
    !field.is_empty() && !suffix.contains("${"),
    "invalid service requirement template"
  );
  let base = table
    .and_then(|value| value.get(field))
    .and_then(toml::Value::as_str)
    .filter(|value| !value.is_empty())
    .context("required local path is missing")?;
  let combined = format!("{base}{suffix}");
  ensure!(
    Path::new(&combined).is_absolute(),
    "service requirement path is not absolute"
  );
  let canonical = Path::new(&combined)
    .canonicalize()
    .context("service requirement path is missing")?;
  let metadata = fs::metadata(&canonical)?;
  ensure!(
    if requirement.kind == "file" {
      metadata.is_file()
    } else {
      metadata.is_dir()
    },
    "service requirement has wrong path kind"
  );
  ensure!(
    !metadata.is_file() || metadata.len() <= 1_073_741_824,
    "service requirement file is too large"
  );
  Ok((canonical, metadata))
}

fn digest(bytes: &[u8]) -> String {
  hex::encode(Sha256::digest(bytes))
}

fn valid_slug(value: &str) -> bool {
  !value.is_empty()
    && value
      .bytes()
      .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn safe_deployment(value: &str) -> Result<()> {
  ensure!(valid_slug(value), "invalid deployment name");
  Ok(())
}

fn storage_path(
  paths: &Paths,
  deployment: &str,
  package: &super::VerifiedPackage,
) -> Result<PathBuf> {
  safe_deployment(deployment)?;
  let root = paths.data.join("state/package-config").join(deployment);
  if package.receipt.is_uuid_store() {
    let uuid = package
      .store_uuid()
      .context("UUID package receipt lacks lineage")?;
    super::lineage::validate_uuid(uuid)?;
    return Ok(
      root
        .join(".identity-v1")
        .join(uuid)
        .join(&package.release.version)
        .join("package.toml"),
    );
  }
  let package = package_path(paths, &package.release.id, &package.release.version)?;
  let name = package.file_name().context("invalid package version")?;
  let package_name = package
    .parent()
    .and_then(Path::file_name)
    .context("invalid package name")?;
  let namespace = package
    .parent()
    .and_then(Path::parent)
    .and_then(Path::file_name)
    .context("invalid namespace")?;
  Ok(
    root
      .join(namespace)
      .join(package_name)
      .join(name)
      .join("package.toml"),
  )
}

fn checked_package_file(root: &Path, relative: &str, expected: &str, max: u64) -> Result<Vec<u8>> {
  let path = root.join(relative);
  let canonical_root = root.canonicalize()?;
  let canonical = path.canonicalize()?;
  ensure!(
    canonical.starts_with(&canonical_root) && canonical.is_file(),
    "unsafe package config file"
  );
  let metadata = fs::symlink_metadata(&path)?;
  ensure!(
    metadata.file_type().is_file() && metadata.len() <= max,
    "invalid package config file"
  );
  let bytes = fs::read(canonical)?;
  ensure!(
    digest(&bytes).eq_ignore_ascii_case(expected),
    "package config digest mismatch"
  );
  Ok(bytes)
}

pub(super) fn validate_package_files(
  root: &Path,
  release: &crate::domain::registry::release::Release,
) -> Result<()> {
  if let Some(files) = &release.package_config {
    let services = release
      .node_contributions
      .as_ref()
      .map_or(&[][..], |contributions| {
        contributions.runtime_services.as_slice()
      });
    validate_files(root, files, services)?;
  }
  Ok(())
}

pub(crate) fn validate_authored_files(
  root: &Path,
  files: &PackageConfigFiles,
  id: &str,
) -> Result<()> {
  check_identity(&validate_files(root, files, &[])?, id)
}

fn validate_files(
  root: &Path,
  files: &PackageConfigFiles,
  services: &[RuntimeService],
) -> Result<toml::Value> {
  let descriptor = read_descriptor(root, files)?;
  let template = checked_package_file(
    root,
    &files.template,
    &files.template_sha256,
    MAX_CONFIG_FILE_BYTES,
  )?;
  for service in services {
    ensure!(
      descriptor
        .sections
        .iter()
        .any(|section| section.id == format!("services.{}", service.config_service_type)),
      "runtime service config section missing"
    );
  }
  validate_descriptor(&descriptor)?;
  for check in descriptor.init_worker.iter().chain(&descriptor.check) {
    check.verify_assets(root)?;
  }
  if let Some(setup) = &descriptor.setup {
    let path = root.join(&setup.entrypoint);
    let metadata = fs::symlink_metadata(&path)?;
    ensure!(
      metadata.file_type().is_file()
        && metadata.len() <= MAX_CONFIG_FILE_BYTES
        && metadata.permissions().mode() & 0o111 != 0,
      "invalid package setup helper"
    );
    ensure!(
      path.canonicalize()?.starts_with(root.canonicalize()?),
      "unsafe package setup helper"
    );
  }
  validate_template(&descriptor, std::str::from_utf8(&template)?)
}

fn validate_descriptor(descriptor: &Descriptor) -> Result<()> {
  ensure!(
    descriptor.contract == "isos.package-config@v1"
      && if descriptor.schema_version == "0.5.0" {
        descriptor.init_worker.is_some()
      } else {
        descriptor.init_worker.is_none()
          && matches!(
            (
              descriptor.schema_version.as_str(),
              descriptor
                .check
                .as_ref()
                .map(|check| (check.python.is_some(), check.inputs.is_empty()))
            ),
            ("0.1.0", None)
              | ("0.2.0", Some((false, true)))
              | ("0.3.0", Some((false, false)))
              | ("0.4.0", Some((true, _)))
          )
      },
    "unsupported package config descriptor"
  );
  let mut sections = BTreeSet::new();
  if let Some(setup) = &descriptor.setup {
    ensure!(valid_slug(&setup.service), "invalid package setup service");
    ensure!(
      !setup.entrypoint.starts_with('/')
        && !setup
          .entrypoint
          .split('/')
          .any(|part| part.is_empty() || part == "." || part == ".."),
      "invalid package setup entrypoint"
    );
    ensure!(
      !setup.prompt.en.trim().is_empty() && !setup.prompt.cn.trim().is_empty(),
      "missing package setup prompt"
    );
    let mut outputs = BTreeSet::new();
    ensure!(
      !setup.outputs.is_empty()
        && setup
          .outputs
          .iter()
          .all(|field| valid_slug(field) && outputs.insert(field)),
      "invalid or duplicate package setup outputs"
    );
  }
  for section in &descriptor.sections {
    ensure!(
      section.id == "package"
        || section.id == "host"
        || section.id.strip_prefix("services.").is_some_and(valid_slug),
      "invalid package config section"
    );
    ensure!(
      sections.insert(&section.id),
      "duplicate package config section"
    );
    ensure!(
      !section.label.en.is_empty() && !section.label.cn.is_empty(),
      "missing section label"
    );
    let mut fields = BTreeSet::new();
    for field in &section.fields {
      ensure!(
        valid_slug(&field.name) && fields.insert(&field.name),
        "invalid or duplicate config field"
      );
      ensure!(
        matches!(
          field.field_type.as_str(),
          "string" | "integer" | "boolean" | "directory" | "file" | "enum"
        ),
        "unsupported config field type"
      );
      ensure!(
        !field.label.en.is_empty() && !field.label.cn.is_empty(),
        "missing config field label"
      );
      ensure!(
        !field.description.en.is_empty() && !field.description.cn.is_empty(),
        "missing config field description"
      );
      ensure!(
        field.min.zip(field.max).is_none_or(|(min, max)| min <= max),
        "invalid config field range"
      );
      ensure!(
        field.min.is_none_or(f64::is_finite) && field.max.is_none_or(f64::is_finite),
        "config field bounds must be finite"
      );
      if field.field_type == "enum" {
        ensure!(
          !field.options.is_empty() && field.min.is_none() && field.max.is_none(),
          "enum field needs options and cannot have numeric bounds"
        );
        let mut options = BTreeSet::new();
        for option in &field.options {
          ensure!(
            !option.value.is_empty()
              && option.value.len() <= 256
              && !option.value.chars().any(char::is_control)
              && options.insert(&option.value)
              && !option.label.en.trim().is_empty()
              && !option.label.cn.trim().is_empty(),
            "invalid or duplicate config option"
          );
        }
      } else {
        ensure!(field.options.is_empty(), "options require enum field type");
      }
      if let Some(default) = &field.default {
        let valid = match field.field_type.as_str() {
          "string" | "directory" | "file" => default.is_string(),
          "integer" => default.as_i64().is_some_and(|number| {
            field.min.is_none_or(|min| (number as f64) >= min)
              && field.max.is_none_or(|max| (number as f64) <= max)
          }),
          "boolean" => default.is_boolean(),
          "enum" => default
            .as_str()
            .is_some_and(|value| field.options.iter().any(|option| option.value == value)),
          _ => false,
        };
        ensure!(valid, "invalid config field default");
      }
    }
  }
  if let Some(setup) = &descriptor.setup {
    ensure!(
      sections.contains(&format!("services.{}", setup.service)),
      "package setup service is not declared"
    );
    let host = descriptor
      .sections
      .iter()
      .find(|section| section.id == "host")
      .context("package setup needs host fields")?;
    for output in &setup.outputs {
      ensure!(
        host.fields.iter().any(|field| field.name == *output
          && matches!(field.field_type.as_str(), "directory" | "file")),
        "package setup output must name a host path field"
      );
    }
  }
  for check in descriptor.init_worker.iter().chain(&descriptor.check) {
    check.validate_runtime()?;
    ensure!(
      check.inputs.len() <= package_check::MAX_INPUTS,
      "too many package checker inputs"
    );
    let mut ids = BTreeSet::new();
    let mut fields = BTreeSet::new();
    for input in &check.inputs {
      ensure!(
        package_check::valid_input_id(&input.id) && ids.insert(&input.id),
        "invalid or duplicate package checker input ID"
      );
      ensure!(
        fields.insert((&input.section, &input.field))
          && (input.section == "host" || input.section.starts_with("services."))
          && descriptor.sections.iter().any(|section| {
            section.id == input.section
              && section.fields.iter().any(|field| {
                field.name == input.field
                  && field.field_type == "file"
                  && field
                    .default
                    .as_ref()
                    .is_none_or(|value| value.as_str() == Some(""))
              })
          }),
        "package checker input must name a distinct host or service file field without a default path"
      );
    }
  }
  Ok(())
}

fn validate_template(descriptor: &Descriptor, template: &str) -> Result<toml::Value> {
  let values = validate_values(descriptor, template, &[])?;
  for check in descriptor.init_worker.iter().chain(&descriptor.check) {
    for input in &check.inputs {
      ensure!(
        table_at(&values, &input.section)
          .and_then(|table| table.get(&input.field))
          .is_none_or(|value| value.as_str() == Some("")),
        "package config template cannot select a local checker input"
      );
    }
  }
  Ok(values)
}

pub(crate) fn checker_declared(package: &super::VerifiedPackage) -> Result<bool> {
  let Some(files) = &package.release.package_config else {
    return Ok(false);
  };
  Ok(
    read_descriptor(&package.root, files)?
      .initialization_check()
      .is_some(),
  )
}

fn read_descriptor(
  root: &Path,
  files: &crate::domain::registry::release::PackageConfigFiles,
) -> Result<Descriptor> {
  let bytes = checked_package_file(
    root,
    &files.descriptor,
    &files.descriptor_sha256,
    MAX_CONFIG_FILE_BYTES,
  )?;
  Ok(serde_json::from_slice(&bytes)?)
}

fn descriptor_and_template(verified: &super::VerifiedPackage) -> Result<(Descriptor, String)> {
  let files = verified
    .release
    .package_config
    .as_ref()
    .context("package has no config descriptor")?;
  let descriptor = read_descriptor(&verified.root, files)?;
  validate_descriptor(&descriptor)?;
  let template = String::from_utf8(checked_package_file(
    &verified.root,
    &files.template,
    &files.template_sha256,
    MAX_CONFIG_FILE_BYTES,
  )?)?;
  validate_template(&descriptor, &template)?;
  Ok((descriptor, template))
}

fn table_at<'a>(value: &'a toml::Value, section: &str) -> Option<&'a toml::value::Table> {
  let mut current = value;
  for part in section.split('.') {
    current = current.get(part)?;
  }
  current.as_table()
}

#[derive(Debug)]
pub(crate) struct DraftIssue {
  pub path: String,
  message: String,
}

impl std::fmt::Display for DraftIssue {
  fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    formatter.write_str(&self.message)
  }
}

impl std::error::Error for DraftIssue {}

fn at<T>(result: Result<T>, path: impl FnOnce() -> String) -> Result<T> {
  result.map_err(|error| {
    DraftIssue {
      path: path(),
      message: error.to_string(),
    }
    .into()
  })
}

pub(crate) fn validate_draft(descriptor: &Descriptor, source: &str, id: &str) -> Result<()> {
  draft_values(descriptor, source, id).map(drop)
}

fn draft_values(descriptor: &Descriptor, source: &str, id: &str) -> Result<toml::Value> {
  let values = validate_values(descriptor, source, &[])?;
  at(check_identity(&values, id), || "/package/id".into())?;
  Ok(values)
}

/// `selected` contains service instance IDs required by the applied graph.
pub fn validate(descriptor: &Descriptor, source: &str, selected: &[String]) -> Result<()> {
  validate_values(descriptor, source, selected).map(drop)
}

fn validate_values(
  descriptor: &Descriptor,
  source: &str,
  selected: &[String],
) -> Result<toml::Value> {
  ensure!(source.len() <= 1_048_576, "package config exceeds 1 MiB");
  let document: toml::Value = toml::from_str(source).context("invalid package config TOML")?;
  let root = document
    .as_table()
    .context("package config must be a TOML table")?;
  for (key, value) in root {
    ensure!(
      matches!(key.as_str(), "package" | "host" | "services"),
      "unknown package config section {key}"
    );
    let table = at(
      value
        .as_table()
        .with_context(|| format!("{key} must be a table")),
      || format!("/{key}"),
    )?;
    if key == "services" {
      for (instance, settings) in table {
        ensure!(
          descriptor
            .sections
            .iter()
            .any(|section| section.id == format!("services.{instance}")),
          "undeclared service instance {instance}"
        );
        at(
          settings
            .as_table()
            .context("service settings must be a table"),
          || format!("/services/{instance}"),
        )?;
      }
    } else {
      ensure!(
        descriptor.sections.iter().any(|section| section.id == *key),
        "undeclared package config section {key}"
      );
    }
  }
  let selected: BTreeSet<_> = selected.iter().map(String::as_str).collect();
  for instance in &selected {
    ensure!(
      descriptor
        .sections
        .iter()
        .any(|section| section.id == format!("services.{instance}")),
      "selected service instance {instance} is undeclared"
    );
  }
  for section in &descriptor.sections {
    let table = table_at(&document, &section.id);
    let active = if section.id.starts_with("services.") {
      selected.contains(section.id.trim_start_matches("services."))
    } else {
      !selected.is_empty()
    };
    if active && section.id.starts_with("services.") {
      ensure!(
        table.is_some(),
        "selected service {} has no config",
        section.id
      );
    }
    if let Some(table) = table {
      for key in table.keys() {
        ensure!(
          section.fields.iter().any(|field| field.name == *key),
          "unknown config field {}.{key}",
          section.id
        );
      }
      for field in &section.fields {
        at(
          validate_field(field, table.get(&field.name), &section.id, active),
          || format!("/{}/{}", section.id.replace('.', "/"), field.name),
        )?;
      }
    }
  }
  Ok(document)
}

fn validate_field(
  field: &Field,
  value: Option<&toml::Value>,
  section: &str,
  active: bool,
) -> Result<()> {
  if active && field.required {
    ensure!(
      value.is_some_and(|value| value.as_str().is_none_or(|text| !text.is_empty())),
      "required config field {}.{} missing",
      section,
      field.name
    );
  }
  if let Some(value) = value {
    match field.field_type.as_str() {
      "string" => ensure!(value.is_str(), "{}.{} must be text", section, field.name),
      "enum" => ensure!(
        value
          .as_str()
          .is_some_and(|text| field.options.iter().any(|option| option.value == text)),
        "{}.{} must be a declared option",
        section,
        field.name
      ),
      "directory" | "file" => {
        let path = value.as_str().context("path config field must be text")?;
        if !path.is_empty() {
          ensure!(
            Path::new(path).is_absolute(),
            "{}.{} must be absolute",
            section,
            field.name
          );
          if active {
            let actual = Path::new(path)
              .canonicalize()
              .context("configured path missing")?;
            ensure!(
              if field.field_type == "directory" {
                actual.is_dir()
              } else {
                actual.is_file()
              },
              "configured path has wrong kind"
            );
          }
        }
      }
      "integer" => {
        let number = value
          .as_integer()
          .context("integer config field expected")? as f64;
        ensure!(
          field.min.is_none_or(|min| number >= min) && field.max.is_none_or(|max| number <= max),
          "config integer out of bounds"
        );
      }
      "boolean" => ensure!(
        value.is_bool(),
        "{}.{} must be boolean",
        section,
        field.name
      ),
      _ => unreachable!(),
    }
  }
  Ok(())
}

fn read_config_file(path: &Path, template: String) -> Result<String> {
  Ok(read_saved_config(path)?.unwrap_or(template))
}

fn read_saved_config(path: &Path) -> Result<Option<String>> {
  Ok(match fs::symlink_metadata(path) {
    Ok(metadata) => {
      ensure!(
        metadata.file_type().is_file()
          && metadata.nlink() == 1
          && metadata.uid() == unsafe { libc::geteuid() }
          && metadata.permissions().mode() & 0o7777 == 0o600
          && metadata.len() <= 1_048_576,
        "unsafe package config file"
      );
      let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)?;
      let opened = file.metadata()?;
      ensure!(
        opened.ino() == metadata.ino() && opened.dev() == metadata.dev(),
        "package config changed while opening"
      );
      let mut bytes = Vec::new();
      file.take(1_048_577).read_to_end(&mut bytes)?;
      ensure!(bytes.len() <= 1_048_576, "package config is too large");
      Some(String::from_utf8(bytes)?)
    }
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
    Err(error) => return Err(error.into()),
  })
}

fn check_identity(values: &toml::Value, id: &str) -> Result<()> {
  ensure!(
    values
      .get("package")
      .and_then(|package| package.get("id"))
      .and_then(toml::Value::as_str)
      == Some(id),
    "package config identity differs from exact package pin"
  );
  Ok(())
}

pub fn show(paths: &Paths, deployment: &str, id: &str, version: &str) -> Result<Saved> {
  show_verified(paths, deployment, &config_package(paths, id, version)?)
}

pub(crate) fn config_package(
  paths: &Paths,
  id: &str,
  version: &str,
) -> Result<super::VerifiedPackage> {
  if super::lineage::validate_uuid(id).is_ok() {
    return super::identity_store::verify(paths, id, version);
  }
  verify(paths, id, version)
}

pub(crate) fn show_verified(
  paths: &Paths,
  deployment: &str,
  package: &super::VerifiedPackage,
) -> Result<Saved> {
  let id = &package.release.id;
  let version = &package.release.version;
  let (descriptor, template) = descriptor_and_template(package)?;
  let path = storage_path(paths, deployment, package)?;
  let toml = read_config_file(&path, template)?;
  let values: toml::Value = toml::from_str(&toml)?;
  check_identity(&values, id)?;
  Ok(Saved {
    id: id.into(),
    version: version.into(),
    package_uuid: package.store_uuid().map(str::to_owned),
    deployment: deployment.into(),
    revision: digest(toml.as_bytes()),
    toml,
    descriptor,
    values,
  })
}

pub(crate) fn draft_diagnostic(error: &anyhow::Error) -> serde_json::Value {
  let mut diagnostic =
    serde_json::json!({"code":"package_config_invalid","message":error.to_string()});
  if let Some(issue) = error.downcast_ref::<DraftIssue>() {
    diagnostic["path"] = serde_json::json!(issue.path);
  }
  diagnostic
}

pub(crate) enum DraftCheck {
  Invalid(anyhow::Error),
  NotDeclared,
  Completed(CheckReply),
}

const CHECK_FAILED: (&str, &str) = (
  "package_check_failed",
  "Package configuration could not be checked",
);

pub(crate) fn check_failure(error: &anyhow::Error) -> (&'static str, &'static str) {
  error
    .downcast_ref::<package_check::Failure>()
    .map_or(CHECK_FAILED, |failure| (failure.code(), failure.message()))
}

pub(super) fn check_failure_message(code: &str) -> Option<&'static str> {
  if code == CHECK_FAILED.0 {
    return Some(CHECK_FAILED.1);
  }
  package_check::Failure::from_code(code).map(|failure| failure.message())
}

pub(crate) fn draft_check_response(result: Result<DraftCheck>) -> serde_json::Value {
  use serde_json::json;
  match result {
    Ok(DraftCheck::Completed(reply)) => {
      let valid = reply.status == CheckStatus::Ok;
      let diagnostics = if valid {
        Vec::new()
      } else {
        vec![json!({"code":"package_check_rejected","message":reply.message,"path":reply.path})]
      };
      json!({"valid":valid,"diagnostics":diagnostics,"package_check":{
        "state":if valid { "passed" } else { "rejected" },"message":reply.message,"path":reply.path
      }})
    }
    Ok(DraftCheck::NotDeclared) => {
      json!({"valid":true,"diagnostics":[],"package_check":{"state":"skipped","reason":"not_declared"}})
    }
    Ok(DraftCheck::Invalid(error)) => {
      json!({"valid":false,"diagnostics":[draft_diagnostic(&error)],"package_check":{"state":"skipped","reason":"static_invalid"}})
    }
    Err(error) => {
      let (code, message) = check_failure(&error);
      json!({"valid":false,"diagnostics":[{"code":code,"message":message}],"package_check":{
        "state":"failed","reason":code,"message":message
      }})
    }
  }
}

/// Validate a draft and run its verified optional package checker.
pub(crate) fn check_draft(
  paths: &Paths,
  deployment: &str,
  id: &str,
  version: &str,
  draft: &str,
  arrival: &super::check_reuse::Arrival,
) -> serde_json::Value {
  let _store = match crate::domain::profiles::StoreLock::take(paths) {
    Ok(store) => store,
    Err(error) => return draft_check_response(Err(error)),
  };
  let package = match config_package(paths, id, version) {
    Ok(package) => package,
    Err(error) => return draft_check_response(Err(error)),
  };
  let response = draft_check_response(check_verified_draft(
    paths, deployment, &package, draft, arrival,
  ));
  super::check_history::record(paths, deployment, &package, "draft", &response);
  response
}

fn check_verified_draft(
  paths: &Paths,
  deployment: &str,
  package: &super::VerifiedPackage,
  draft: &str,
  arrival: &super::check_reuse::Arrival,
) -> Result<DraftCheck> {
  let saved = show_verified(paths, deployment, package)?;
  let config = match draft_values(&saved.descriptor, draft, &saved.id) {
    Ok(config) => config,
    Err(error) => return Ok(DraftCheck::Invalid(error)),
  };
  let Some(check) = saved.descriptor.initialization_check() else {
    return Ok(DraftCheck::NotDeclared);
  };
  let inputs = match checker_inputs(Some(check), &config, None) {
    Ok(inputs) => inputs,
    Err(error) => return Ok(DraftCheck::Invalid(error)),
  };
  let fingerprint = digest(&serde_json::to_vec(&(
    "isos.package-check-overlap@v1/draft",
    &package.release.id,
    &package.release.version,
    package.store_uuid(),
    package.receipt_digest()?,
    super::check_reuse::canonical_values(&config)?,
    inputs.stamps(),
  ))?);
  super::check_reuse::run(paths, deployment, &fingerprint, arrival, || {
    execute_check(check, package, None, &config, &inputs)
  })
  .map(DraftCheck::Completed)
}

pub(crate) fn selection_draft(
  deployment: &str,
  package: &super::VerifiedPackage,
  source: &str,
  instances: &[String],
) -> Result<Saved> {
  let (descriptor, _) = descriptor_and_template(package)?;
  let id = &package.release.id;
  let values = validate_values(&descriptor, source, instances)?;
  at(check_identity(&values, id), || "/package/id".into())?;
  Ok(Saved {
    id: id.clone(),
    version: package.release.version.clone(),
    package_uuid: package.store_uuid().map(str::to_owned),
    deployment: deployment.to_owned(),
    revision: digest(source.as_bytes()),
    toml: source.to_owned(),
    descriptor,
    values,
  })
}

pub(crate) fn checker_inputs(
  checker: Option<&Checker>,
  config: &toml::Value,
  selected: Option<&[String]>,
) -> Result<CheckInputs> {
  let Some(checker) = checker else {
    return Ok(CheckInputs::default());
  };
  checker.snapshot_inputs(config, selected).map_err(|error| {
    if let Some(input) = error.downcast_ref::<package_check::CheckInputError>() {
      DraftIssue {
        path: format!("/{}/{}", input.section.replace('.', "/"), input.field),
        message: input.to_string(),
      }
      .into()
    } else {
      error
    }
  })
}

pub(crate) fn execute_check(
  check: &Checker,
  package: &super::VerifiedPackage,
  selected: Option<&[String]>,
  config: &toml::Value,
  inputs: &CheckInputs,
) -> Result<CheckReply> {
  let config = serde_json::to_value(config)?;
  let request = package_check::request(
    &package.release.id,
    &package.release.version,
    package.receipt.package_uuid.as_deref(),
    selected,
    &config,
    (check.python.is_some() || !check.inputs.is_empty()).then_some(inputs),
  )?;
  let mut reply = package_check::execute_package(check, &package.root, &request, &config, inputs)?;
  reply.message = super::check_history::sanitize_reply(&reply.message, &config);
  Ok(reply)
}

pub fn setup_needed(saved: &Saved) -> bool {
  let Some(setup) = &saved.descriptor.setup else {
    return false;
  };
  setup.outputs.iter().any(|name| {
    let kind = saved
      .descriptor
      .sections
      .iter()
      .find(|section| section.id == "host")
      .and_then(|section| section.fields.iter().find(|field| field.name == *name))
      .map(|field| field.field_type.as_str());
    saved
      .values
      .get("host")
      .and_then(|host| host.get(name))
      .and_then(toml::Value::as_str)
      .is_none_or(|value| {
        value.is_empty()
          || match kind {
            Some("directory") => !Path::new(value).is_dir(),
            Some("file") => !Path::new(value).is_file(),
            _ => true,
          }
      })
  })
}

/// Run a verified, operator-approved package setup helper and return a config draft.
pub fn run_setup(paths: &Paths, saved: &Saved) -> Result<String> {
  let setup = saved
    .descriptor
    .setup
    .as_ref()
    .context("package has no setup helper")?;
  let address = saved.package_uuid.as_deref().unwrap_or(&saved.id);
  let package = config_package(paths, address, &saved.version)?.root;
  let entrypoint = package
    .join(&setup.entrypoint)
    .canonicalize()
    .context("package setup helper is missing")?;
  ensure!(
    entrypoint.starts_with(package.canonicalize()?),
    "package setup path escapes package"
  );
  ensure!(entrypoint.is_file(), "package setup helper is not a file");
  ensure!(
    fs::metadata(&entrypoint)?.permissions().mode() & 0o111 != 0,
    "package setup helper is not executable"
  );
  let base = paths.data.join("package-setup");
  let base = if saved.package_uuid.is_some() {
    base.join(".identity-v1")
  } else {
    base
  };
  let destination = base.join(address).join(&saved.version);
  fs::create_dir_all(&destination)?;
  let output = tempfile::NamedTempFile::new()?;
  let status = std::process::Command::new(&entrypoint)
    .arg(&destination)
    .arg(output.path())
    .status()
    .context("could not launch package setup helper")?;
  ensure!(status.success(), "package setup helper failed");
  let bytes = fs::read(output.path())?;
  ensure!(bytes.len() <= 4096, "package setup output is too large");
  let values: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&bytes)?;
  ensure!(
    values.len() == setup.outputs.len(),
    "package setup output fields differ"
  );
  let mut draft: toml::Value = toml::from_str(&saved.toml)?;
  let host = draft
    .get_mut("host")
    .and_then(toml::Value::as_table_mut)
    .context("package config has no host section")?;
  for name in &setup.outputs {
    let value = values
      .get(name)
      .and_then(serde_json::Value::as_str)
      .context("package setup output is missing a path")?;
    let path = Path::new(value);
    ensure!(
      path.is_absolute() && path.exists(),
      "package setup output path is unavailable"
    );
    let kind = saved
      .descriptor
      .sections
      .iter()
      .find(|section| section.id == "host")
      .and_then(|section| section.fields.iter().find(|field| field.name == *name))
      .map(|field| field.field_type.as_str())
      .context("package setup output field is undeclared")?;
    ensure!(
      (kind == "directory" && path.is_dir()) || (kind == "file" && path.is_file()),
      "package setup output has wrong path kind"
    );
    host.insert(name.clone(), toml::Value::String(value.to_owned()));
  }
  let source = toml::to_string_pretty(&draft)?;
  validate(&saved.descriptor, &source, &[])?;
  Ok(source)
}

/// Read and validate only the service instances selected by one graph revision.
/// The returned revision is the exact TOML SHA-256 for Apply/Run fencing.
pub(crate) fn selected_verified(
  paths: &Paths,
  deployment: &str,
  package: &super::VerifiedPackage,
  instances: &[String],
) -> Result<Saved> {
  let saved = show_verified(paths, deployment, package)?;
  validate(&saved.descriptor, &saved.toml, instances)?;
  Ok(saved)
}

pub fn save(
  paths: &Paths,
  deployment: &str,
  id: &str,
  version: &str,
  expected_revision: &str,
  source: &str,
) -> Result<Saved> {
  save_with(
    paths,
    deployment,
    id,
    version,
    expected_revision,
    source,
    |_, _| Ok(()),
  )
}

pub(crate) fn initialize(
  paths: &Paths,
  saved: &Saved,
  service: Option<&str>,
  source: &str,
) -> Result<Saved> {
  let address = saved.package_uuid.as_deref().unwrap_or(&saved.id);
  save_with(
    paths,
    &saved.deployment,
    address,
    &saved.version,
    &saved.revision,
    source,
    |package, draft| {
      let services: Vec<_> = package
        .release
        .node_contributions
        .iter()
        .flat_map(|nodes| &nodes.runtime_services)
        .filter(|item| service.is_none_or(|selected| selected == item.config_service_type))
        .collect();
      ensure!(
        service.is_none() || !services.is_empty(),
        "package service is not declared"
      );
      let instances: Vec<_> = services
        .iter()
        .map(|item| item.config_service_type.clone())
        .collect();
      validate(&draft.descriptor, source, &instances)?;
      for item in services {
        for requirement in &item.requirements {
          check_external_input(requirement, draft, &item.config_service_type)
            .with_context(|| format!("{}: {}", item.config_service_type, requirement.path))?;
        }
      }
      Ok(())
    },
  )
}

fn save_with(
  paths: &Paths,
  deployment: &str,
  id: &str,
  version: &str,
  expected_revision: &str,
  source: &str,
  check: impl FnOnce(&super::VerifiedPackage, &Saved) -> Result<()>,
) -> Result<Saved> {
  let _manager = crate::runtime::lock::Lock::take(paths)?;
  let _store = crate::domain::profiles::StoreLock::take(paths)?;
  let package = config_package(paths, id, version)?;
  let mut current = show_verified(paths, deployment, &package)?;
  ensure!(
    expected_revision == current.revision,
    "package config revision mismatch"
  );
  current.values = draft_values(&current.descriptor, source, &current.id)?;
  check(&package, &current)?;
  if current.toml == source {
    return Ok(current);
  }
  let path = storage_path(paths, deployment, &package)?;
  config::atomic_write(&path, source.as_bytes())?;
  show_verified(paths, deployment, &package)
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn package_setup_declares_only_host_paths_and_safe_entrypoints() {
    let mut descriptor: Descriptor = serde_json::from_value(serde_json::json!({
      "contract":"isos.package-config@v1", "schema_version":"0.1.0",
      "setup":{"service":"robocasa","entrypoint":"bin/setup","prompt":{"en":"Download?","cn":"下载？"},
        "outputs":["assets"]},
      "sections":[
        {"id":"host","label":{"en":"Host","cn":"本机"},"description":{"en":"Host","cn":"本机"},
          "fields":[{"name":"assets","type":"directory","required":false,"label":{"en":"Assets","cn":"资源"},
            "description":{"en":"Assets","cn":"资源"}}]},
        {"id":"services.robocasa","label":{"en":"RoboCasa","cn":"RoboCasa"},
          "description":{"en":"RoboCasa","cn":"RoboCasa"},"fields":[]}
      ]
    })).unwrap();
    validate_descriptor(&descriptor).unwrap();
    descriptor.setup.as_mut().unwrap().entrypoint = "../setup".into();
    assert!(validate_descriptor(&descriptor).is_err());
    descriptor.setup.as_mut().unwrap().entrypoint = "bin/setup".into();
    descriptor.setup.as_mut().unwrap().outputs = vec!["undeclared".into()];
    assert!(validate_descriptor(&descriptor).is_err());
    descriptor.setup.as_mut().unwrap().outputs = vec!["assets".into(), "assets".into()];
    assert!(validate_descriptor(&descriptor).is_err());
  }
  #[test]
  fn config_read_rejects_symlink_and_uses_template_only_when_absent() {
    let temp = tempfile::tempdir().unwrap();
    let config = temp.path().join("package.toml");
    let target = temp.path().join("target.toml");
    assert_eq!(
      read_config_file(&config, "[package]\n".into()).unwrap(),
      "[package]\n"
    );
    fs::write(&target, b"[package]\nid='safe'\n").unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
    std::os::unix::fs::symlink(&target, &config).unwrap();
    assert!(read_config_file(&config, "fallback".into()).is_err());
    fs::remove_file(&config).unwrap();
    fs::rename(&target, &config).unwrap();
    assert!(
      read_config_file(&config, "fallback".into())
        .unwrap()
        .contains("safe")
    );
  }
  #[test]
  fn initialization_worker_is_selected_before_the_check_command() {
    let descriptor: Descriptor = serde_json::from_value(serde_json::json!({
      "contract": "isos.package-config@v1",
      "schema_version": "0.5.0",
      "sections": [],
      "init_worker": {"entrypoint":"bin/init", "sha256":"a".repeat(64)},
      "check": {"entrypoint":"bin/check", "sha256":"b".repeat(64)}
    }))
    .unwrap();
    assert_eq!(
      descriptor.initialization_check().unwrap().entrypoint,
      "bin/init"
    );
    let mut command_only = descriptor;
    command_only.init_worker = None;
    command_only.schema_version = "0.2.0".into();
    assert_eq!(
      command_only.initialization_check().unwrap().entrypoint,
      "bin/check"
    );
  }

  #[test]
  fn external_file_requirement_fingerprint_changes_with_bytes() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("driver");
    fs::create_dir_all(root.join("lib")).unwrap();
    let library = root.join("lib/libdriver.so");
    fs::write(&library, b"first").unwrap();
    let service: crate::domain::registry::release::RuntimeService = serde_json::from_value(serde_json::json!({
      "id":"native","entrypoint":"bin/sim","config_service_type":"native","node_types":["eos.hardware.camera.device@v0.2"],
      "requirements":[{"path":"${config.host.driver_root}/lib/libdriver.so","kind":"file"}]
    })).unwrap();
    let values: toml::Value = toml::from_str(&format!(
      "[host]\ndriver_root = '{}'\n[services.native]\nscene = 'pick-place'\n",
      root.display()
    ))
    .unwrap();
    let saved = Saved {
      id: "vendor/sim".into(),
      version: "0.2.1".into(),
      package_uuid: None,
      deployment: "default".into(),
      revision: String::new(),
      toml: String::new(),
      descriptor: Descriptor {
        contract: "isos.package-config@v1".into(),
        schema_version: "0.1.0".into(),
        setup: None,
        check: None,
        init_worker: None,
        sections: Vec::new(),
      },
      values,
    };
    let first = external_inputs(&service, &saved, "native").unwrap();
    assert_eq!(first[0].path, library.display().to_string());
    fs::write(&library, b"second").unwrap();
    let second = external_inputs(&service, &saved, "native").unwrap();
    assert_ne!(first[0].sha256, second[0].sha256);
  }
  #[test]
  fn selected_service_requires_path_and_preserves_optional_service() {
    let descriptor = Descriptor {
      contract: "isos.package-config@v1".into(),
      schema_version: "0.1.0".into(),
      setup: None,
      check: None,
      init_worker: None,
      sections: vec![Section {
        id: "services.native".into(),
        label: Text {
          en: "Native".into(),
          cn: "本地".into(),
        },
        description: Text {
          en: "Native".into(),
          cn: "本地".into(),
        },
        fields: vec![Field {
          name: "root".into(),
          field_type: "directory".into(),
          required: true,
          label: Text {
            en: "Root".into(),
            cn: "目录".into(),
          },
          description: Text {
            en: "Root".into(),
            cn: "目录".into(),
          },
          note: None,
          default: None,
          min: None,
          max: None,
          options: Vec::new(),
        }],
      }],
    };
    assert!(validate(&descriptor, "[services.native]\nroot = ''\n", &[]).is_ok());
    assert!(
      validate(
        &descriptor,
        "[services.native]\nroot = ''\n",
        &["native".into()]
      )
      .is_err()
    );
  }
  #[test]
  fn enum_options_reject_unknown_values_and_bad_descriptors() {
    let mut descriptor: Descriptor = serde_json::from_value(serde_json::json!({
      "contract":"isos.package-config@v1", "schema_version":"0.1.0", "sections":[{
        "id":"services.native", "label":{"en":"Native","cn":"本地"},
        "description":{"en":"Native","cn":"本地"}, "fields":[{
          "name":"scene", "type":"enum", "required":true,
          "label":{"en":"Scene","cn":"场景"},
          "description":{"en":"Selected scene","cn":"所选场景"},
          "default":"pick-place", "options":[
            {"value":"pick-place","label":{"en":"Pick place","cn":"抓取放置"}},
            {"value":"navigation","label":{"en":"Navigation","cn":"导航"}}
          ]
        }]
      }]
    }))
    .unwrap();
    assert!(validate_descriptor(&descriptor).is_ok());
    assert!(
      validate(
        &descriptor,
        "[services.native]\nscene = 'navigation'\n",
        &["native".into()]
      )
      .is_ok()
    );
    assert!(
      validate(
        &descriptor,
        "[services.native]\nscene = 'unknown'\n",
        &["native".into()]
      )
      .is_err()
    );
    assert!(
      validate(
        &descriptor,
        "[services.native]\nscene = 1\n",
        &["native".into()]
      )
      .is_err()
    );
    let duplicate = descriptor.sections[0].fields[0].options[0].clone();
    descriptor.sections[0].fields[0].options.push(duplicate);
    assert!(validate_descriptor(&descriptor).is_err());
    descriptor.sections[0].fields[0].options.pop();
    descriptor.sections[0].fields[0].default = Some(serde_json::json!("unknown"));
    assert!(validate_descriptor(&descriptor).is_err());
  }
}
