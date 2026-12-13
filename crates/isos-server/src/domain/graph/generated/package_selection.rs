//! Capture verified package inputs for a deployment and cache configuration checks.
use super::{
  Diagnostic, check_parent_dirs, digest, failure, inspect_regular, mismatch, missing,
  publish_file_replace, valid_hash,
};
use crate::{app::config::Paths, domain::packages};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
  collections::{BTreeMap, BTreeSet},
  fs,
  io::Read,
  os::unix::fs::{MetadataExt, OpenOptionsExt},
  path::{Path, PathBuf},
};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct PackageEntry {
  id: String,
  version: String,
  receipt_sha256: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  package_uuid: Option<String>,
}

pub(crate) fn valid_package_inventory(value: &Value) -> bool {
  let Ok(entries) = serde_json::from_value::<Vec<PackageEntry>>(value.clone()) else {
    return false;
  };
  let mut ids = BTreeSet::new();
  let mut uuids = BTreeSet::new();
  entries.len() <= packages::MAX_DEPENDENCY_CLOSURE
    && entries.iter().all(|entry| {
      packages::validate_identity(&entry.id, &entry.version).is_ok()
        && valid_hash(&entry.receipt_sha256)
        && ids.insert(entry.id.as_str())
        && entry.package_uuid.as_deref().is_none_or(|uuid| {
          packages::lineage::validate_uuid(uuid).is_ok()
            && semver::Version::parse(&entry.version).is_ok()
            && uuids.insert(uuid)
        })
    })
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct PackageConfigEntry {
  id: String,
  version: String,
  instances: Vec<String>,
  sha256: String,
  #[serde(default)]
  external_inputs: Vec<packages::package_config::ExternalInput>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  checker_sha256: Option<String>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  checker_inputs: Vec<packages::package_config::CheckInputStamp>,
}
impl PackageConfigEntry {
  pub(super) fn has_checker(&self) -> bool {
    self.checker_sha256.is_some()
  }
}

pub(super) fn inventory(
  paths: &Paths,
  deployment: &str,
  graph: &Value,
) -> Result<(Vec<PackageEntry>, Vec<PackageConfigEntry>), Diagnostic> {
  let packages = packages::verify_graph_packages(paths, graph).map_err(|_| missing("package"))?;
  Ok((
    package_inventory(&packages)?,
    package_config_inventory(paths, deployment, graph, &packages)?,
  ))
}

pub(crate) fn package_inventory(
  handles: &[packages::VerifiedPackage],
) -> Result<Vec<PackageEntry>, Diagnostic> {
  let mut result = Vec::new();
  for package in handles {
    let receipt = inspect_regular(&package.store.join("receipt.json"), "package")?;
    result.push(PackageEntry {
      id: package.release.id.clone(),
      version: package.release.version.clone(),
      receipt_sha256: digest(&receipt),
      package_uuid: package.store_uuid().map(str::to_owned),
    });
  }
  result.sort_by(|a, b| (&a.id, &a.version).cmp(&(&b.id, &b.version)));
  Ok(result)
}

type PackageSelections = BTreeMap<(String, String), BTreeSet<String>>;

fn package_service_selections(graph: &Value) -> Result<PackageSelections, Diagnostic> {
  let mut selections: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
  let layers = std::iter::once(graph.pointer("/cores/eos/layers"))
    .chain(
      graph["eos_instances"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(_, instance)| instance.get("layers")),
    )
    .flatten()
    .filter_map(Value::as_object);
  for layers in layers {
    for layer in layers.values() {
      if let Some(groups) = layer.get("groups").and_then(Value::as_object) {
        for group in groups.values() {
          if let Some(nodes) = group.get("nodes").and_then(Value::as_object) {
            for node in nodes.values() {
              let Some(instance) = node
                .pointer("/adapter/settings/service_instance")
                .and_then(Value::as_str)
              else {
                continue;
              };
              let id = node
                .pointer("/adapter/package/id")
                .and_then(Value::as_str)
                .ok_or_else(|| missing("package"))?;
              let version = node
                .pointer("/adapter/package/version")
                .and_then(Value::as_str)
                .ok_or_else(|| missing("package"))?;
              selections
                .entry((id.to_owned(), version.to_owned()))
                .or_default()
                .insert(instance.to_owned());
            }
          }
        }
      }
    }
  }
  Ok(selections)
}

fn config_input_error(id: &str, path: &str, message: &'static str) -> Diagnostic {
  let mut diagnostic = failure("generated_missing_input", "package_config", message);
  diagnostic.path = format!(
    "/packages/{}{path}",
    id.replace('~', "~0").replace('/', "~1")
  );
  diagnostic
}

fn config_reference_path(reference: &str, service: &str) -> Option<String> {
  if let Some(field) = reference.strip_prefix("config.host.") {
    Some(format!("/host/{field}"))
  } else {
    reference
      .strip_prefix("config.service.")
      .map(|field| format!("/services/{service}/{field}"))
  }
}

fn package_config_inventory(
  paths: &Paths,
  deployment: &str,
  graph: &Value,
  packages: &[packages::VerifiedPackage],
) -> Result<Vec<PackageConfigEntry>, Diagnostic> {
  let mut selections = package_service_selections(graph)?;
  for package in packages {
    let pin = (package.release.id.clone(), package.release.version.clone());
    if !selections.contains_key(&pin)
      && packages::package_config::checker_declared(package)
        .map_err(|_| missing("package_config"))?
    {
      selections.insert(pin, BTreeSet::new());
    }
  }
  let mut entries = Vec::new();
  for ((id, version), instances) in selections {
    let instances: Vec<String> = instances.into_iter().collect();
    let package = packages
      .iter()
      .find(|package| package.release.id == id && package.release.version == version)
      .ok_or_else(|| missing("package"))?;
    let saved = packages::package_config::selected_verified(paths, deployment, package, &instances)
      .map_err(|error| {
        let field = error
          .downcast_ref::<packages::package_config::DraftIssue>()
          .map_or("", |issue| issue.path.as_str());
        config_input_error(
          &id,
          field,
          "Check the selected package configuration and set its required fields before applying",
        )
      })?;
    entries.push(check_config_inventory(package, &saved, instances)?);
  }
  Ok(entries)
}

fn check_config_inventory(
  package: &packages::VerifiedPackage,
  saved: &packages::package_config::Saved,
  instances: Vec<String>,
) -> Result<PackageConfigEntry, Diagnostic> {
  let inputs = match &saved.descriptor.check {
    Some(check) => check
      .fingerprint_inputs(&saved.values, &instances)
      .map_err(|_| {
        let mut diagnostic = failure(
          "package_check_input_invalid",
          "package_check",
          "Check the package configuration and its declared local files before applying",
        );
        diagnostic.path = format!("/packages/{}", saved.id.replace('/', "~1"));
        diagnostic
      })?,
    None => Vec::new(),
  };
  build_package_config_entry(package, saved, instances, inputs)
}

fn build_package_config_entry(
  package: &packages::VerifiedPackage,
  saved: &packages::package_config::Saved,
  instances: Vec<String>,
  checker_inputs: Vec<packages::package_config::CheckInputStamp>,
) -> Result<PackageConfigEntry, Diagnostic> {
  let services = package
    .release
    .node_contributions
    .as_ref()
    .map_or(&[][..], |contributions| {
      contributions.runtime_services.as_slice()
    });
  let mut external_inputs = Vec::new();
  for instance in &instances {
    let service_path = format!("/services/{instance}");
    let error = |path: &str, message| config_input_error(&saved.id, path, message);
    let service = services
      .iter()
      .find(|service| &service.config_service_type == instance)
      .ok_or_else(|| {
        error(
          &service_path,
          "The package does not declare this runtime service",
        )
      })?;
    external_inputs.extend(
      packages::package_config::external_inputs(service, saved, instance).map_err(|_| {
        let path = service
          .requirements
          .iter()
          .find(|requirement| {
            packages::package_config::check_external_input(requirement, saved, instance).is_err()
          })
          .and_then(|requirement| {
            requirement
              .path
              .strip_prefix("${")
              .and_then(|token| token.strip_suffix('}'))
          })
          .and_then(|token| config_reference_path(token, instance))
          .unwrap_or_else(|| service_path.clone());
        error(
          &path,
          "The required local input is missing, inaccessible, or has the wrong type",
        )
      })?,
    );
    for resource in &service.resources {
      let resource_path = format!("{service_path}/{}", resource.setting);
      let selected = saved
        .values
        .get("services")
        .and_then(|services| services.get(instance))
        .and_then(|section| section.get(&resource.setting))
        .and_then(toml::Value::as_str)
        .ok_or_else(|| error(&resource_path, "Select a resource for this service field"))?;
      crate::domain::launch::service_resource_path(
        &package.root,
        &package.release,
        resource,
        selected,
      )
      .map_err(|_| {
        error(
          &resource_path,
          "The selected resource is unavailable in the verified package",
        )
      })?;
    }
    for variable in &service.environment {
      let mut rest = variable.value.as_str();
      while let Some(start) = rest.find("${") {
        let following = &rest[start + 2..];
        let end = following.find('}').ok_or_else(|| {
          error(
            &service_path,
            "The service environment has an invalid configuration reference",
          )
        })?;
        let token = &following[..end];
        let configured = if let Some(field) = token.strip_prefix("config.host.") {
          saved.values.get("host").and_then(|host| host.get(field))
        } else if let Some(field) = token.strip_prefix("config.service.") {
          saved
            .values
            .get("services")
            .and_then(|services| services.get(instance))
            .and_then(|section| section.get(field))
        } else if matches!(token, "generation_id" | "selected_nodes.settings_json") {
          None
        } else {
          return Err(error(
            &service_path,
            "The service environment has an unsupported configuration reference",
          ));
        };
        if !matches!(token, "generation_id" | "selected_nodes.settings_json")
          && !configured.is_some_and(|value| match value {
            toml::Value::String(text) => !text.is_empty(),
            toml::Value::Integer(_) | toml::Value::Boolean(_) => true,
            _ => false,
          })
        {
          let path = config_reference_path(token, instance).unwrap_or_else(|| service_path.clone());
          return Err(error(
            &path,
            "Set the value required by the service environment before applying",
          ));
        }
        rest = &following[end + 1..];
      }
    }
  }
  Ok(PackageConfigEntry {
    id: saved.id.clone(),
    version: saved.version.clone(),
    instances,
    sha256: saved.revision.clone(),
    external_inputs,
    checker_sha256: saved
      .descriptor
      .check
      .as_ref()
      .map(|check| check.sha256.clone()),
    checker_inputs,
  })
}

struct PackageCheckReceipt {
  path: PathBuf,
  fingerprint: String,
  legacy_path: PathBuf,
  legacy_named_path: Option<PathBuf>,
  legacy_fingerprint: String,
}

const CHECK_RECEIPT_VERSION: u8 = 2;
const MAX_CHECK_RECEIPT: u64 = island_node_sdk::package_check::MAX_REPLY as u64 + 256;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PositiveCheckReceipt {
  schema_version: u8,
  fingerprint: String,
  reply: packages::package_config::CheckReply,
}

fn checker_configuration(values: &toml::Value) -> Result<Value, Diagnostic> {
  packages::check_reuse::canonical_values(values).map_err(|_| mismatch())
}

fn read_check_receipt(path: &Path, limit: u64) -> Option<Vec<u8>> {
  check_parent_dirs(path, "package_check").ok()?;
  let file = fs::OpenOptions::new()
    .read(true)
    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
    .open(path)
    .ok()?;
  let metadata = file.metadata().ok()?;
  if !metadata.is_file()
    || metadata.nlink() != 1
    || metadata.uid() != unsafe { libc::geteuid() }
    || metadata.len() > limit
  {
    return None;
  }
  let mut bytes = Vec::new();
  file.take(limit + 1).read_to_end(&mut bytes).ok()?;
  (bytes.len() as u64 <= limit).then_some(bytes)
}

impl PackageCheckReceipt {
  fn for_selection(
    generated: &Path,
    entry: &PackageConfigEntry,
    packages: &[PackageEntry],
    config: &Value,
  ) -> Result<Self, Diagnostic> {
    let pin = digest(format!("{}@{}", entry.id, entry.version).as_bytes());
    let directory = generated.join("package-checks");
    let original_path = directory.join(&pin);
    // Each UUID has its own receipt so preparing a replacement preserves the
    // named deployment's successful Check.
    let uuid = packages
      .iter()
      .find(|package| package.id == entry.id && package.version == entry.version)
      .and_then(|package| package.package_uuid.as_deref());
    let (legacy_path, legacy_named_path) = match uuid {
      Some(uuid) => (directory.join(format!("{pin}-{uuid}")), Some(original_path)),
      None => (original_path, None),
    };
    let legacy_fingerprint = digest(
      &serde_json::to_vec(&("isos.package-check@v1/selection", entry, packages))
        .map_err(|_| mismatch())?,
    );
    let mut semantic_entry = entry.clone();
    semantic_entry.sha256 = digest(&serde_json::to_vec(config).map_err(|_| mismatch())?);
    let fingerprint = digest(
      &serde_json::to_vec(&(
        "isos.package-check-receipt/selection",
        CHECK_RECEIPT_VERSION,
        semantic_entry,
        packages,
      ))
      .map_err(|_| mismatch())?,
    );
    Ok(Self {
      path: legacy_path.with_extension("v2.json"),
      fingerprint,
      legacy_path,
      legacy_named_path,
      legacy_fingerprint,
    })
  }

  fn positive_reply(&self, config: &Value) -> Option<packages::package_config::CheckReply> {
    let bytes = read_check_receipt(&self.path, MAX_CHECK_RECEIPT)?;
    let receipt: PositiveCheckReceipt = serde_json::from_slice(&bytes).ok()?;
    if receipt.schema_version != CHECK_RECEIPT_VERSION
      || receipt.fingerprint != self.fingerprint
      || receipt.reply.status != packages::package_config::CheckStatus::Ok
    {
      return None;
    }
    island_node_sdk::package_check::decode_reply(&serde_json::to_vec(&receipt.reply).ok()?, config)
      .ok()
  }

  fn matches(&self, config: &Value) -> bool {
    let matches = |path: &Path| {
      read_check_receipt(path, self.legacy_fingerprint.len() as u64)
        .is_some_and(|bytes| bytes == self.legacy_fingerprint.as_bytes())
    };
    self.positive_reply(config).is_some()
      || matches(&self.legacy_path)
      || self.legacy_named_path.as_deref().is_some_and(matches)
  }

  fn store(&self, reply: &packages::package_config::CheckReply) -> Result<(), Diagnostic> {
    let receipt = serde_json::json!({
      "schema_version": CHECK_RECEIPT_VERSION,
      "fingerprint": self.fingerprint,
      "reply": reply,
    });
    let bytes = serde_json::to_vec(&receipt).map_err(|_| mismatch())?;
    if bytes.len() as u64 > MAX_CHECK_RECEIPT {
      return Err(mismatch());
    }
    publish_file_replace(&self.path, &bytes)
  }
}

pub(super) fn require_checks(
  paths: &Paths,
  deployment: &str,
  graph: &Value,
  packages: &[PackageEntry],
  configs: &[PackageConfigEntry],
) -> Result<(), Diagnostic> {
  use packages::package_config::{checker_inputs, execute_check, selected_verified};

  let mut selected_checks = configs
    .iter()
    .filter(|entry| entry.has_checker())
    .peekable();
  if selected_checks.peek().is_none() {
    return Ok(());
  }
  let handles = packages::verify_graph_packages(paths, graph).map_err(|_| missing("package"))?;
  let verified = &handles;
  if package_inventory(verified)? != packages {
    return Err(mismatch());
  }
  let generated = paths.generated(deployment);
  for entry in selected_checks {
    let (package, _) = selected_package(verified, graph, &entry.id, &entry.version)
      .map_err(|_| missing("package"))?;
    let saved = selected_verified(paths, deployment, package, &entry.instances)
      .map_err(|_| missing("package_config"))?;
    let check = saved.descriptor.check.as_ref().ok_or_else(mismatch)?;
    if saved.revision != entry.sha256 || Some(&check.sha256) != entry.checker_sha256.as_ref() {
      return Err(mismatch());
    }
    let config = checker_configuration(&saved.values)?;
    let receipt = PackageCheckReceipt::for_selection(&generated, entry, packages, &config)?;
    require_check_with(&receipt, entry, &config, || {
      let inputs = checker_inputs(Some(check), &saved.values, Some(&entry.instances))?;
      anyhow::ensure!(
        inputs.stamps() == entry.checker_inputs,
        "package checker inputs changed during Apply"
      );
      let reply = execute_check(
        check,
        package,
        Some(&entry.instances),
        &saved.values,
        &inputs,
      )?;
      if reply.status == packages::package_config::CheckStatus::Ok {
        let current = check_config_inventory(package, &saved, entry.instances.clone())?;
        anyhow::ensure!(
          current == *entry && package_inventory(verified)? == packages,
          "package selection inputs changed during Apply"
        );
      }
      Ok(reply)
    })?;
  }
  Ok(())
}

/// Read the saved config for a package selected by the given graph.
pub(crate) fn selected_config_source(
  paths: &Paths,
  deployment: &str,
  graph: &Value,
  id: &str,
  version: &str,
) -> Result<String> {
  let verified = packages::verify_graph_packages(paths, graph)?;
  let (package, _) = selected_package(&verified, graph, id, version)?;
  Ok(packages::package_config::show_verified(paths, deployment, package)?.toml)
}

fn require_check_with(
  receipt: &PackageCheckReceipt,
  entry: &PackageConfigEntry,
  config: &Value,
  check: impl FnOnce() -> Result<packages::package_config::CheckReply>,
) -> Result<(), Diagnostic> {
  if receipt.matches(config) {
    return Ok(());
  }
  let mut diagnostic = match check() {
    Ok(reply) if reply.status == packages::package_config::CheckStatus::Ok => {
      return receipt.store(&reply);
    }
    Ok(_) => failure(
      "package_check_rejected",
      "package_check",
      "Correct the package configuration and Apply again",
    ),
    Err(error) => {
      let (code, message) = packages::package_config::check_failure(&error);
      failure(code, "package_check", message)
    }
  };
  diagnostic.path = format!("/packages/{}", entry.id.replace('/', "~1"));
  Err(diagnostic)
}

fn selected_package<'a>(
  packages: &'a [packages::VerifiedPackage],
  graph: &Value,
  id: &str,
  version: &str,
) -> Result<(&'a packages::VerifiedPackage, Vec<String>)> {
  let package = packages
    .iter()
    .find(|package| {
      package.release.version == version
        && (package.release.id == id || package.store_uuid() == Some(id))
    })
    .context("exact package version is outside the graph selection")?;
  let instances = package_service_selections(graph)?
    .remove(&(package.release.id.clone(), version.to_owned()))
    .unwrap_or_default()
    .into_iter()
    .collect();
  Ok((package, instances))
}

#[derive(Serialize)]
pub(crate) struct PackageSelectionStatus {
  pub(crate) state: &'static str,
  pub(crate) config_revision: String,
}

/// Resolve saved inputs and inspect the selection receipt without executing a checker.
pub(crate) fn package_selection_status(
  paths: &Paths,
  deployment: &str,
  graph: &Value,
  id: &str,
  version: &str,
) -> Result<PackageSelectionStatus> {
  let verified = packages::verify_graph_packages(paths, graph)?;
  let (package, instances) = selected_package(&verified, graph, id, version)?;
  let saved = packages::package_config::show_verified(paths, deployment, package)?;
  let state = if saved.descriptor.check.is_none() {
    "not_declared"
  } else if packages::package_config::validate(&saved.descriptor, &saved.toml, &instances).is_err()
  {
    "unchecked"
  } else if let Ok(entry) = check_config_inventory(package, &saved, instances) {
    let packages = package_inventory(&verified)?;
    let config = checker_configuration(&saved.values)?;
    let receipt =
      PackageCheckReceipt::for_selection(&paths.generated(deployment), &entry, &packages, &config)?;
    if receipt.matches(&config) {
      "checked"
    } else {
      "unchecked"
    }
  } else {
    "unchecked"
  };
  Ok(PackageSelectionStatus {
    state,
    config_revision: saved.revision,
  })
}

/// Check a configuration draft against a manager-verified saved graph selection.
pub(crate) fn check_package_selection(
  paths: &Paths,
  deployment: &str,
  graph: &Value,
  id: &str,
  version: &str,
  source: &str,
  arrival: &packages::check_reuse::Arrival,
) -> Value {
  use packages::package_config::{draft_check_response, execute_check};

  let packages = match packages::verify_graph_packages(paths, graph) {
    Ok(packages) => packages,
    Err(error) => return draft_check_response(Err(error)),
  };
  let selection = match selected_package(&packages, graph, id, version) {
    Ok(selection) => selection,
    Err(error) => return draft_check_response(Err(error)),
  };
  let package = selection.0;
  let response = draft_check_response(check_verified_selection(
    paths,
    deployment,
    &packages,
    selection,
    source,
    Some(arrival),
    execute_check,
  ));
  packages::check_history::record(paths, deployment, package, "selection", &response);
  response
}

#[cfg(test)]
pub(super) fn check_package_selection_with(
  paths: &Paths,
  deployment: &str,
  graph: &Value,
  id: &str,
  version: &str,
  source: &str,
  run: impl FnOnce(
    &packages::package_config::Checker,
    &packages::VerifiedPackage,
    Option<&[String]>,
    &toml::Value,
    &packages::package_config::CheckInputs,
  ) -> Result<packages::package_config::CheckReply>,
) -> Result<packages::package_config::DraftCheck> {
  let packages = packages::verify_graph_packages(paths, graph)?;
  let selection = selected_package(&packages, graph, id, version)?;
  check_verified_selection(paths, deployment, &packages, selection, source, None, run)
}

fn check_verified_selection(
  paths: &Paths,
  deployment: &str,
  packages: &[packages::VerifiedPackage],
  (package, instances): (&packages::VerifiedPackage, Vec<String>),
  source: &str,
  arrival: Option<&packages::check_reuse::Arrival>,
  run: impl FnOnce(
    &packages::package_config::Checker,
    &packages::VerifiedPackage,
    Option<&[String]>,
    &toml::Value,
    &packages::package_config::CheckInputs,
  ) -> Result<packages::package_config::CheckReply>,
) -> Result<packages::package_config::DraftCheck> {
  use packages::package_config::{self, DraftCheck};

  let draft = match package_config::selection_draft(deployment, package, source, &instances) {
    Ok(draft) => draft,
    Err(error) => return Ok(DraftCheck::Invalid(error)),
  };
  let inputs = match package_config::checker_inputs(
    draft.descriptor.check.as_ref(),
    &draft.values,
    Some(&instances),
  ) {
    Ok(inputs) => inputs,
    Err(error) => return Ok(DraftCheck::Invalid(error)),
  };
  let entry = match build_package_config_entry(package, &draft, instances, inputs.stamps()) {
    Ok(entry) => entry,
    Err(error) => return Ok(DraftCheck::Invalid(error.into())),
  };
  let Some(checker) = &draft.descriptor.check else {
    return Ok(DraftCheck::NotDeclared);
  };
  let inventory = package_inventory(packages)?;
  let config = checker_configuration(&draft.values)?;
  let receipt =
    PackageCheckReceipt::for_selection(&paths.generated(deployment), &entry, &inventory, &config)?;
  if let Some(reply) = receipt.positive_reply(&config) {
    return Ok(DraftCheck::Completed(reply));
  }
  let execute = || {
    let reply = run(
      checker,
      package,
      Some(&entry.instances),
      &draft.values,
      &inputs,
    )?;
    if reply.status == package_config::CheckStatus::Ok {
      // External files can change outside the manager and store locks.
      let current = check_config_inventory(package, &draft, entry.instances.clone())?;
      anyhow::ensure!(
        current == entry && package_inventory(packages)? == inventory,
        "package selection inputs changed during Check"
      );
    }
    Ok(reply)
  };
  let reply = match arrival {
    Some(arrival) => {
      packages::check_reuse::run(paths, deployment, &receipt.fingerprint, arrival, execute)?
    }
    None => execute()?,
  };
  if reply.status == package_config::CheckStatus::Ok {
    receipt.store(&reply)?;
  }
  Ok(DraftCheck::Completed(reply))
}

pub(super) fn verify_legacy_selection(paths: &Paths, graph: &Value) -> Result<(), Diagnostic> {
  let packages = packages::verify_graph_packages(paths, graph).map_err(|_| missing("package"))?;
  for package in &packages {
    if packages::package_config::checker_declared(package).map_err(|_| missing("package_config"))? {
      return Err(mismatch());
    }
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn selected_check_reuses_matching_success_and_rejects_changed_snapshot() {
    let temp = tempfile::tempdir().unwrap();
    let mut entry: PackageConfigEntry = serde_json::from_value(json!({
      "id":"vendor/camera","version":"0.2.3","instances":["camera"],
      "sha256":"original","checker_sha256":"checker"
    }))
    .unwrap();
    let invocations = std::cell::Cell::new(0);
    let accept = || {
      invocations.set(invocations.get() + 1);
      Ok(packages::package_config::CheckReply {
        status: packages::package_config::CheckStatus::Ok,
        message: "selected config accepted".into(),
        path: None,
      })
    };
    let config = json!({"value":1});
    let receipt = PackageCheckReceipt::for_selection(temp.path(), &entry, &[], &config).unwrap();
    require_check_with(&receipt, &entry, &config, accept).unwrap();
    entry.sha256 = "comments-only".into();
    let receipt = PackageCheckReceipt::for_selection(temp.path(), &entry, &[], &config).unwrap();
    require_check_with(&receipt, &entry, &config, accept).unwrap();
    assert_eq!(
      receipt.positive_reply(&config).unwrap().message,
      "selected config accepted"
    );
    assert_eq!(invocations.get(), 1);
    let config = json!({"value":2});
    let receipt = PackageCheckReceipt::for_selection(temp.path(), &entry, &[], &config).unwrap();
    for _ in 0..2 {
      let error = require_check_with(&receipt, &entry, &config, || {
        invocations.set(invocations.get() + 1);
        Ok(packages::package_config::CheckReply {
          status: packages::package_config::CheckStatus::Error,
          message: "edited config rejected".into(),
          path: None,
        })
      })
      .unwrap_err();
      assert_eq!(error.code, "package_check_rejected");
    }
    assert_eq!(invocations.get(), 3);
    require_check_with(&receipt, &entry, &config, accept).unwrap();
    assert_eq!(invocations.get(), 4);
  }

  #[test]
  fn migrating_a_config_keeps_check_bound_to_the_original_selection() {
    let temp = tempfile::tempdir().unwrap();
    let config = PackageConfigEntry {
      id: "vendor/camera".into(),
      version: "1.0.0".into(),
      instances: vec!["camera".into()],
      sha256: "same-config-bytes".into(),
      external_inputs: vec![],
      checker_sha256: Some("same-checker".into()),
      checker_inputs: vec![],
    };
    let mut package = PackageEntry {
      id: config.id.clone(),
      version: config.version.clone(),
      receipt_sha256: "named-store-receipt".into(),
      package_uuid: None,
    };
    let values = json!({"value": 1});
    let ok = packages::package_config::CheckReply {
      status: packages::package_config::CheckStatus::Ok,
      message: "selected config accepted".into(),
      path: None,
    };
    let original =
      PackageCheckReceipt::for_selection(temp.path(), &config, &[package.clone()], &values)
        .unwrap();
    original.store(&ok).unwrap();
    package.receipt_sha256 = "uuid-store-receipt".into();
    package.package_uuid = Some("16ecf74b-ff53-4eb3-a849-1f49b2ead970".into());
    let migrated =
      PackageCheckReceipt::for_selection(temp.path(), &config, &[package.clone()], &values)
        .unwrap();
    assert!(original.matches(&values));
    assert!(!migrated.matches(&values));
    migrated.store(&ok).unwrap();
    assert!(migrated.matches(&values));
    assert!(original.matches(&values));

    // A previously published UUID receipt in the named path is still usable
    // only for its exact fingerprint.
    fs::remove_file(&migrated.path).unwrap();
    fs::remove_file(&original.path).unwrap();
    fs::write(&original.legacy_path, &migrated.legacy_fingerprint).unwrap();
    assert!(migrated.matches(&values));
    assert!(migrated.positive_reply(&values).is_none());
    assert!(!original.matches(&values));
    let mut reformatted = config;
    reformatted.sha256 = "reformatted".into();
    let new_legacy_key =
      PackageCheckReceipt::for_selection(temp.path(), &reformatted, &[package], &values).unwrap();
    assert!(!new_legacy_key.matches(&values));
  }

  #[test]
  fn instance_services_cannot_bypass_package_configuration_inventory() {
    let temp = tempfile::tempdir().unwrap();
    let graph = json!({"version":"0.3.1","cores":{},"eos_instances":{"primary":{
      "robot_id":"robot","layers":{"hardware":{"groups":{"camera":{"nodes":{"front":{
        "node_type":"eos.hardware.camera.device@v0.2",
        "adapter":{"package":{"id":"vendor/camera","version":"source"},
          "settings":{"service_instance":"camera"}}
      }}}}}}
    }}});
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let error = package_config_inventory(&paths, "default", &graph, &[]).unwrap_err();
    assert_eq!(error.code, "generated_missing_input");
    assert_eq!(error.stage, "package");
  }
}
