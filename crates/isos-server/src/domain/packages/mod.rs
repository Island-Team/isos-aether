//! Verified local package storage, installation, and removal.

pub mod catalog;
pub mod catalog_index;
pub(crate) mod check_history;
pub(crate) mod check_reuse;
pub mod graphs;
pub(crate) mod historical_adoption;
pub(crate) mod identity_store;
mod origin_transfer;
pub(crate) mod lineage;
mod pin;
pub mod sync;
pub mod plan;
mod replay;
pub(crate) mod removal;
mod publication;
pub(crate) mod qualification;
pub mod updates;
mod package_check;
pub mod package_config;
pub use pin::{collect_pins, PackagePin};
pub use removal::remove;
pub(crate) use removal::{
  StoreSlot, ensure_local_slot_unreferenced, ensure_local_unreferenced, inventory_store_uuid,
};
use crate::{
  app::config::{self, Paths},
  runtime::lock::Lock,
  domain::registry::release::{self, Release},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
  collections::{BTreeMap, BTreeSet},
  fs,
  io::{Read, Write},
  os::unix::fs::{MetadataExt, PermissionsExt},
  os::unix::process::CommandExt,
  path::{Component, Path, PathBuf},
  process::{Command, Stdio},
  sync::atomic::{AtomicBool, Ordering},
  thread,
  time::{Duration, Instant},
};

pub(crate) const MAX_DEPENDENCY_CLOSURE: usize = 256;
pub(crate) const EI_WORKER_PROBE_PATH: &str = "qualification/ei-worker.json";
pub(crate) const EOS_SOFTWARE_PROBE_PATH: &str = "qualification/eos-software.json";
pub(crate) const EOS_POOL_ROUTE_PROBE_PATH: &str = "qualification/eos-pool-route.json";
pub(crate) const SOFTWARE_PROBE_MAX_BYTES: u64 = 65_536;
pub const CATALOG: &str = "https://www.os-island.com";

/// Facts shown to the operator before fetching an archive. The approval digest
/// binds the exact catalog identity and selected asset, not merely its name.
#[derive(Debug, Clone, Serialize)]
pub struct DownloadPreview {
  pub id: String,
  pub version: String,
  pub publisher: String,
  pub source_url: Option<String>,
  pub url: String,
  pub size_bytes: u64,
  pub sha256: String,
  pub trust: &'static str,
  pub approval: String,
}

pub fn download_preview(release: &Release) -> Result<DownloadPreview> {
  release.validate()?;
  let asset = release.select_asset(&release::Platform::current())?;
  let approval = digest(&canonical_json(&serde_json::json!({
    "id": release.id,
    "version": release.version,
    "source_commit": release.source_commit,
    "source_url": release.source_url,
    "url": asset.url,
    "size_bytes": asset.size_bytes,
    "sha256": asset.sha256,
  }))?);
  Ok(DownloadPreview {
    id: release.id.clone(),
    version: release.version.clone(),
    publisher: release.id.split('/').next().unwrap_or("").to_owned(),
    source_url: release.source_url.clone(),
    url: asset.url.clone(),
    size_bytes: asset.size_bytes,
    sha256: asset.sha256.clone(),
    trust: "approved_catalog",
    approval,
  })
}

pub fn install_approved(paths: &Paths, release: &Release, approval: &str) -> Result<PathBuf> {
  let preview = download_preview(release)?;
  if approval != preview.approval {
    return Err(failure(
      &release.id,
      &release.version,
      "package_download_unapproved",
      "approval",
    ));
  }
  install_archive(paths, release, ArchiveSource::Official, false)
}

pub fn install_local(paths: &Paths, release: &Release, source: &Path) -> Result<PathBuf> {
  install_archive(paths, release, ArchiveSource::Local(source), false)
}

pub fn install_local_with_reinstall(
  paths: &Paths,
  release: &Release,
  source: &Path,
  reinstall: bool,
) -> Result<PathBuf> {
  install_archive(paths, release, ArchiveSource::Local(source), reinstall)
}
pub fn install_approved_with_reinstall(
  paths: &Paths,
  release: &Release,
  approval: &str,
  reinstall: bool,
) -> Result<PathBuf> {
  ensure!(
    download_preview(release)?.approval == approval,
    "package download approval does not match asset"
  );
  install_archive(paths, release, ArchiveSource::Official, reinstall)
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Receipt {
  pub schema_version: u32,
  pub id: String,
  pub version: String,
  pub source_commit: Option<String>,
  pub asset_sha256: Option<String>,
  pub local_link: Option<PathBuf>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub source_checkout: Option<PathBuf>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub source_kind: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub release_sha256: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub payload_sha256: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub sidecar_sha256: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub package_uuid: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub historical_attestation_sha256: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub center: Option<catalog_index::InstallOrigin>,
  /// Authenticated dependency redirects recorded when this archive was installed.
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub dependency_aliases: BTreeMap<String, String>,
}

impl Receipt {
  pub(crate) fn is_uuid_store(&self) -> bool {
    matches!(
      self.schema_version,
      identity_store::RECEIPT_SCHEMA | identity_store::HISTORICAL_RECEIPT_SCHEMA
    )
  }

  pub(crate) fn dependency_name<'a>(&'a self, declared: &'a str) -> &'a str {
    self
      .dependency_aliases
      .get(declared)
      .map_or(declared, String::as_str)
  }

  fn validate_dependency_aliases(&self, release: &Release) -> Result<()> {
    if self.dependency_aliases.is_empty() {
      return Ok(());
    }
    ensure!(
      self.schema_version == identity_store::RECEIPT_SCHEMA && self.center.is_some(),
      "dependency aliases require a signed UUID archive receipt"
    );
    Self::validate_alias_map(release, &self.dependency_aliases)
  }

  fn validate_alias_map(release: &Release, aliases: &BTreeMap<String, String>) -> Result<()> {
    for (declared, resolved) in aliases {
      let dependency = release
        .dependencies
        .iter()
        .find(|dependency| dependency.id == *declared && dependency.uuid.is_some())
        .context("receipt redirects an undeclared UUID dependency")?;
      ensure!(
        declared != resolved && resolved != &release.id,
        "invalid dependency alias destination"
      );
      catalog_index::validate_exact_pin(resolved, &dependency.version)?;
    }
    Ok(())
  }
}

/// A bounded package error suitable for the public API and event stream.
#[derive(Debug)]
pub struct PackageFailure {
  pub code: &'static str,
  pub stage: &'static str,
  pub id: String,
  pub version: String,
  pub path: String,
}

impl std::fmt::Display for PackageFailure {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self.code {
      "incompatible_python_version" => write!(f, "Python version does not match {}@{}", self.id, self.version),
      "incompatible_system_profile" => write!(f, "System profile does not match {}@{}", self.id, self.version),
      _ => write!(f, "Reinstall or relink {}@{}", self.id, self.version),
    }
  }
}
impl std::error::Error for PackageFailure {}

impl PackageFailure {
  pub fn diagnostic(&self) -> serde_json::Value {
    serde_json::json!({"code":self.code,"path":self.path,"message":self.to_string(),
            "id":self.id,"version":self.version,"stage":self.stage})
  }
  pub fn at(mut self, path: impl Into<String>) -> Self {
    self.path = path.into();
    self
  }
}

fn failure(id: &str, version: &str, code: &'static str, stage: &'static str) -> anyhow::Error {
  PackageFailure {
    code,
    stage,
    id: id.into(),
    version: version.into(),
    path: String::new(),
  }
  .into()
}

fn platform_failure(id: &str, version: &str, error: anyhow::Error) -> anyhow::Error {
  let code = match error.to_string().as_str() {
    "incompatible_python_version" => "incompatible_python_version",
    "incompatible_system_profile" => "incompatible_system_profile",
    _ => "package_platform_mismatch",
  };
  failure(id, version, code, "asset")
}

fn descriptor_failure(id: &str, version: &str, error: &anyhow::Error) -> anyhow::Error {
  let text = error
    .chain()
    .map(ToString::to_string)
    .collect::<Vec<_>>()
    .join(" ");
  let code = if text.contains("symlink") || text.contains("unsafe") {
    "package_unsafe_path"
  } else if text.contains("No such file") || text.contains("not found") {
    "package_missing_file"
  } else {
    "package_invalid_descriptor"
  };
  failure(id, version, code, "descriptor")
}

/// A handle returned only after the exact receipt and payload pass verification.
#[derive(Debug)]
pub struct VerifiedPackage {
  pub root: PathBuf,
  pub store: PathBuf,
  /// Verified declarations with the selected graph identity. For source slots,
  /// version is `source`; release.json retains the build's numeric version.
  /// This projection is for runtime selection, never catalog publication.
  pub release: Release,
  pub receipt: Receipt,
  pub sidecar: Option<PathBuf>,
}

impl VerifiedPackage {
  pub(crate) fn receipt_digest(&self) -> Result<String> {
    let path = checked_file(&self.store, "receipt.json", false)?;
    Ok(digest(&read_bounded(&path, 65_536)?))
  }

  pub(crate) fn store_uuid(&self) -> Option<&str> {
    if self.receipt.is_uuid_store() {
      return self.receipt.package_uuid.as_deref();
    }
    None
  }

  pub(crate) fn adapter_library(&self, family: &str) -> Result<(PathBuf, String)> {
    let adapter = self
      .release
      .adapters
      .iter()
      .find(|adapter| adapter.family == family)
      .with_context(|| {
        format!(
          "package {}@{} has no {family} adapter library",
          self.release.id, self.release.version
        )
      })?;
    verify_adapter_file(&self.root, &adapter.library, &adapter.sha256)
  }
}

/// A package that publishes camera node-set profiles bounds camera source IDs.
/// Packages without such profiles retain their own device discovery contract.
pub fn camera_source_declared(
  package: &VerifiedPackage,
  node_type: &str,
  service: &str,
  device: &str,
) -> bool {
  let templates: Vec<_> = package
    .release
    .node_contributions
    .as_ref()
    .into_iter()
    .flat_map(|contributions| &contributions.node_sets)
    .flat_map(|set| &set.nodes)
    .filter(|template| {
      template.profile["node_type"] == node_type
        && template.profile["adapter"]["settings"]["service_instance"].is_string()
        && template.profile["adapter"]["settings"]["device_id"].is_string()
    })
    .collect();
  templates.is_empty()
    || templates.iter().any(|template| {
      template.profile["adapter"]["settings"]["service_instance"] == service
        && template.profile["adapter"]["settings"]["device_id"] == device
    })
}

pub fn has_camera_sources(package: &VerifiedPackage, node_type: &str) -> bool {
  package
    .release
    .node_contributions
    .as_ref()
    .is_some_and(|contributions| {
      contributions
        .node_sets
        .iter()
        .flat_map(|set| &set.nodes)
        .any(|template| {
          template.profile["node_type"] == node_type
            && template.profile["adapter"]["settings"]["service_instance"].is_string()
            && template.profile["adapter"]["settings"]["device_id"].is_string()
        })
    })
}

pub fn package_path(paths: &Paths, id: &str, version: &str) -> Result<PathBuf> {
  let (namespace, name) = validate_identity(id, version)?;
  Ok(
    crate::domain::profiles::store(paths)?
      .join(namespace)
      .join(name)
      .join(version),
  )
}

pub(crate) fn validate_identity<'a>(id: &'a str, version: &str) -> Result<(&'a str, &'a str)> {
  let (namespace, name) = id
    .split_once('/')
    .ok_or_else(|| anyhow::anyhow!("package ID must be namespace/name"))?;
  let slug = |s: &str| {
    !s.is_empty()
      && s
        .bytes()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
  };
  ensure!(slug(namespace) && slug(name), "invalid package ID");
  ensure!(
    version == "source"
      || (version.bytes().next().is_some_and(|b| b.is_ascii_digit())
        && version
          .bytes()
          .all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-' || c == b'+')),
    "invalid version"
  );
  Ok((namespace, name))
}

pub(crate) fn release_manifest_sha256(release: &Release) -> Result<String> {
  Ok(digest(&canonical_json(release)?))
}

fn canonical_json<T: Serialize>(value: &T) -> Result<Vec<u8>> {
  Ok(serde_json::to_vec(value)?)
}

pub(crate) fn read_bounded(path: &Path, max: u64) -> Result<Vec<u8>> {
  let file = fs::File::open(path)?;
  ensure!(
    file.metadata()?.len() <= max,
    "package metadata is too large"
  );
  let mut bytes = Vec::new();
  file.take(max + 1).read_to_end(&mut bytes)?;
  ensure!(bytes.len() as u64 <= max, "package metadata is too large");
  Ok(bytes)
}

fn sidecar_bytes(release: &Release) -> Result<Option<Vec<u8>>> {
  let bytes = release
    .node_contributions
    .as_ref()
    .map(|contributions| {
      canonical_json(&serde_json::json!({
          "package":{"id":release.id,"version":release.version},
          "node_types":contributions.node_types,
          "libraries":contributions.libraries,
          "port_routes":contributions.port_routes,
          "bridge_adapters":contributions.bridge_adapters,
          "safety_adapters":contributions.safety_adapters,
          "adapter_families":contributions.adapter_families,
          "adapters":release.adapters,
          "data_types":contributions.data_types,
      }))
    })
    .transpose()?;
  ensure!(
    bytes.as_ref().is_none_or(|bytes| bytes.len() <= 4_194_304),
    "package sidecar is too large"
  );
  Ok(bytes)
}

fn digest(bytes: &[u8]) -> String {
  hex::encode(Sha256::digest(bytes))
}

pub(crate) fn release_sha256(release: &Release) -> Result<String> {
  Ok(digest(&canonical_json(release)?))
}

/// Hash every payload file and directory with a stable length-delimited format.
fn payload_digest(root: &Path, installed: bool) -> Result<String> {
  payload_digest_with_metadata(root, installed, false)
}

fn payload_digest_with_metadata(root: &Path, installed: bool, historical: bool) -> Result<String> {
  const MAX_ENTRIES: usize = 16_384;
  const MAX_BYTES: u64 = 4_000_000_000;
  let mut entries = BTreeMap::new();
  let mut pending = vec![root.to_path_buf()];
  let mut total = 0_u64;
  while let Some(dir) = pending.pop() {
    for entry in fs::read_dir(&dir)? {
      let entry = entry?;
      let path = entry.path();
      let relative = path.strip_prefix(root)?;
      let name = relative.to_str().context("package path is not UTF-8")?;
      if installed
        && !name.contains('/')
        && (matches!(name, "receipt.json" | "release.json" | "node-types.json")
          || (historical && name == HISTORICAL_ATTESTATION))
      {
        continue;
      }
      ensure!(name.len() <= 4096, "package path is too long");
      let metadata = fs::symlink_metadata(&path)?;
      let kind = metadata.file_type();
      ensure!(!kind.is_symlink(), "package contains a symlink");
      ensure!(
        kind.is_dir() || kind.is_file(),
        "package contains a special file"
      );
      ensure!(
        entries
          .insert(name.to_owned(), (path.clone(), metadata))
          .is_none(),
        "duplicate package path"
      );
      ensure!(entries.len() <= MAX_ENTRIES, "package has too many entries");
      if kind.is_dir() {
        pending.push(path);
      }
    }
  }
  let mut tree = Sha256::new();
  tree.update(b"isos-package-tree-v1\0");
  for (name, (path, before)) in entries {
    let name = name.as_bytes();
    tree.update(u32::try_from(name.len())?.to_le_bytes());
    tree.update(name);
    let file = before.is_file();
    tree.update([if file { b'F' } else { b'D' }]);
    tree.update([if file && before.permissions().mode() & 0o111 != 0 {
      b'1'
    } else {
      b'0'
    }]);
    tree.update((if file { before.len() } else { 0 }).to_le_bytes());
    let mut content = Sha256::new();
    if file {
      total = total
        .checked_add(before.len())
        .context("package size overflow")?;
      ensure!(total <= MAX_BYTES, "package exceeds 4 GB");
      let mut input = fs::File::open(&path)?;
      let opened = input.metadata()?;
      ensure!(
        opened.dev() == before.dev()
          && opened.ino() == before.ino()
          && opened.len() == before.len(),
        "package changed while hashing"
      );
      let mut buffer = [0_u8; 1024 * 1024];
      loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
          break;
        }
        content.update(&buffer[..count]);
      }
      let after = fs::symlink_metadata(&path)?;
      ensure!(
        after.dev() == before.dev()
          && after.ino() == before.ino()
          && after.len() == before.len()
          && after.mtime_nsec() == before.mtime_nsec()
          && after.mtime() == before.mtime(),
        "package changed while hashing"
      );
      tree.update(content.finalize());
    } else {
      tree.update([0_u8; 32]);
    }
  }
  Ok(hex::encode(tree.finalize()))
}

pub(crate) fn checked_file(root: &Path, relative: &str, executable: bool) -> Result<PathBuf> {
  ensure!(
    !relative.is_empty()
      && !relative.starts_with('/')
      && relative
        .split('/')
        .all(|piece| !matches!(piece, "" | "." | "..")),
    "unsafe relative path"
  );
  let mut path = root.to_path_buf();
  let pieces: Vec<_> = relative.split('/').collect();
  for (index, piece) in pieces.iter().enumerate() {
    path.push(piece);
    let metadata = fs::symlink_metadata(&path)?;
    ensure!(
      !metadata.file_type().is_symlink(),
      "package reference is a symlink"
    );
    ensure!(
      if index + 1 == pieces.len() {
        metadata.is_file()
      } else {
        metadata.is_dir()
      },
      "package reference type mismatch"
    );
  }
  if executable {
    ensure!(
      fs::metadata(&path)?.permissions().mode() & 0o111 != 0,
      "entrypoint is not executable"
    );
  }
  Ok(path)
}

fn checked_root(root: &Path) -> Result<PathBuf> {
  ensure!(root.is_absolute(), "package root must be absolute");
  let mut checked = PathBuf::from("/");
  for component in root.components() {
    if let Component::Normal(part) = component {
      checked.push(part);
      ensure!(
        !fs::symlink_metadata(&checked)?.file_type().is_symlink(),
        "package root contains a symlink"
      );
    }
  }
  ensure!(checked.is_dir(), "package root is not a directory");
  Ok(checked)
}

fn checked_manifest_path(path: &Path) -> Result<PathBuf> {
  let absolute = if path.is_absolute() {
    path.to_path_buf()
  } else {
    std::env::current_dir()?.join(path)
  };
  let parent = absolute
    .parent()
    .context("package manifest has no parent")?;
  let parent = checked_root(parent)?;
  let name = absolute
    .file_name()
    .context("package manifest has no file name")?;
  let file = parent.join(name);
  ensure!(
    !fs::symlink_metadata(&file)?.file_type().is_symlink(),
    "package manifest is a symlink"
  );
  ensure!(
    fs::symlink_metadata(&file)?.file_type().is_file(),
    "package manifest is not a regular file"
  );
  Ok(file)
}

fn validate_payload(root: &Path, release: &Release) -> Result<Option<String>> {
  package_config::validate_package_files(root, release)?;
  graphs::validate_payload(root, release)?;
  crate::domain::registry::generated_catalog::verify_payload(root, release)?;
  if let Some(contributions) = &release.node_contributions {
    for service in &contributions.runtime_services {
      crate::domain::launch::validate_service_payload(root, release, service)?;
    }
    for process in &contributions.processes {
      crate::domain::launch::validate_payload(root, release, process)?;
    }
  }
  verify_declared_adapter_libraries(root, release)?;
  if let Some(activation) = &release.activation {
    for file in &activation.files {
      checked_file(root, &file.source, false)?;
    }
  }
  lineage::load(root, release)
}

/// Revalidate the exact archive selected by the manager's package context.
pub fn verify(paths: &Paths, id: &str, version: &str) -> Result<VerifiedPackage> {
  if let Some(projection) = &paths.qualification_projection {
    return projection.verify(paths, id, version);
  }
  verify_named(paths, id, version)
}

/// Revalidate the named slot without applying any qualification projection.
pub(super) fn verify_named(paths: &Paths, id: &str, version: &str) -> Result<VerifiedPackage> {
  verify_at(package_path(paths, id, version)?, Some(id), version, None)
}

fn verify_at(
  store: PathBuf,
  expected_id: Option<&str>,
  version: &str,
  uuid: Option<&str>,
) -> Result<VerifiedPackage> {
  let id = expected_id
    .or(uuid)
    .context("package slot identity missing")?;
  let store = checked_root(&store).map_err(|error| {
    failure(
      id,
      version,
      if error.to_string().contains("symlink") {
        "package_unsafe_path"
      } else {
        "package_missing_file"
      },
      "manifest",
    )
  })?;
  let receipt_path = checked_file(&store, "receipt.json", false)
    .map_err(|_| failure(id, version, "package_unsafe_path", "manifest"))?;
  let bytes = read_bounded(&receipt_path, 65_536)
    .map_err(|_| failure(id, version, "package_invalid_manifest", "manifest"))?;
  let mut receipt: Receipt = serde_json::from_slice(&bytes)
    .map_err(|_| failure(id, version, "package_invalid_manifest", "manifest"))?;
  let historical = receipt.schema_version == identity_store::HISTORICAL_RECEIPT_SCHEMA;
  let schema_matches = match uuid {
    Some(_) => receipt.is_uuid_store(),
    None => receipt.schema_version == 2,
  };
  if !schema_matches
    || historical != receipt.historical_attestation_sha256.is_some()
    || expected_id.is_some_and(|id| receipt.id != id)
    || receipt.version != version
    || uuid.is_some_and(|uuid| {
      receipt.package_uuid.as_deref() != Some(uuid)
        || receipt.source_kind.as_deref() != Some("approved_catalog")
        || receipt.center.is_none()
        || receipt.local_link.is_some()
    })
    || !matches!(
      receipt.source_kind.as_deref(),
      Some("approved_catalog" | "local_candidate" | "local_link" | "local_source")
    )
  {
    return Err(failure(id, version, "package_invalid_manifest", "manifest"));
  }
  let release_id = receipt.id.clone();
  let id = release_id.as_str();
  validate_identity(id, version)?;
  let release_path = checked_file(&store, "release.json", false)
    .map_err(|_| failure(id, version, "package_unsafe_path", "manifest"))?;
  let release_bytes = read_bounded(&release_path, 4_194_304)
    .map_err(|_| failure(id, version, "package_changed", "manifest"))?;
  if receipt.release_sha256.as_deref() != Some(digest(&release_bytes).as_str()) {
    return Err(failure(id, version, "package_changed", "manifest"));
  }
  let mut release: Release = serde_json::from_slice(&release_bytes)
    .map_err(|_| failure(id, version, "unsupported_package_contract", "manifest"))?;
  release.validate().map_err(|error| {
    failure(
      id,
      version,
      if error.to_string().contains("unsupported") {
        "unsupported_package_contract"
      } else {
        "package_invalid_manifest"
      },
      "manifest",
    )
  })?;
  if let Some(uuid) = uuid
    && !historical
    && lineage::declared_uuid(&release)? != Some(uuid)
  {
    return Err(failure(id, version, "package_changed", "descriptor"));
  }
  if release.id != id
    || (release.version != version
      && !(version == "source" && receipt.source_kind.as_deref() == Some("local_source")))
    || receipt.source_commit.as_deref() != Some(release.source_commit.as_str())
    || canonical_json(&release)? != release_bytes
  {
    return Err(failure(id, version, "package_changed", "manifest"));
  }
  receipt.validate_dependency_aliases(&release)?;
  if let Some(expected) = &receipt.historical_attestation_sha256 {
    let evidence = checked_file(&store, HISTORICAL_ATTESTATION, false)
      .and_then(|path| read_bounded(&path, catalog_index::historical::MAX_EVIDENCE_BYTES))
      .map_err(|_| failure(id, version, "package_changed", HISTORICAL_ATTESTATION))?;
    if digest(&evidence) != *expected {
      return Err(failure(
        id,
        version,
        "package_changed",
        HISTORICAL_ATTESTATION,
      ));
    }
    catalog_index::historical::verify_stored(
      &evidence,
      &release,
      receipt
        .center
        .as_ref()
        .context("historical receipt has no Center")?,
      uuid.context("historical receipt has no UUID")?,
    )
    .map_err(|error| {
      failure(id, version, "package_changed", HISTORICAL_ATTESTATION).context(error)
    })?;
  }
  let asset = release
    .select_asset(&release::Platform::current())
    .map_err(|error| platform_failure(id, version, error))?;
  if (receipt.source_kind.as_deref() == Some("local_source")) != receipt.source_checkout.is_some()
    || (receipt.center.is_some() && receipt.source_kind.as_deref() != Some("approved_catalog"))
  {
    return Err(failure(id, version, "package_invalid_manifest", "manifest"));
  }
  if receipt.local_link.is_some() {
    if receipt.source_kind.as_deref() != Some("local_link") || receipt.asset_sha256.is_some() {
      return Err(failure(id, version, "package_invalid_manifest", "manifest"));
    }
  } else if receipt.asset_sha256.as_deref()
    != Some(
      asset
        .sha256
        .strip_prefix("sha256:")
        .unwrap_or(&asset.sha256)
        .to_ascii_lowercase()
        .as_str(),
    )
    || receipt.source_kind.as_deref() == Some("local_link")
  {
    return Err(failure(id, version, "package_changed", "asset"));
  }
  let root = match &receipt.local_link {
    Some(path) => path.clone(),
    None => store.clone(),
  };
  let root = checked_root(&root).map_err(|error| {
    if error.to_string().contains("symlink") {
      failure(id, version, "package_unsafe_path", "payload")
    } else {
      failure(id, version, "package_missing_file", "payload")
    }
  })?;
  let payload = payload_digest_with_metadata(&root, receipt.local_link.is_none(), historical)
    .map_err(|error| {
      if error.to_string().contains("changed while hashing") {
        failure(id, version, "package_changed", "payload")
      } else {
        failure(id, version, "package_unsafe_path", "payload")
      }
    })?;
  if receipt.payload_sha256.as_deref() != Some(payload.as_str()) {
    return Err(failure(id, version, "package_changed", "payload"));
  }
  let package_uuid =
    validate_payload(&root, &release).map_err(|error| descriptor_failure(id, version, &error))?;
  if historical {
    if package_uuid.is_some() && receipt.package_uuid != package_uuid {
      return Err(failure(id, version, "package_changed", "descriptor"));
    }
  } else {
    if receipt.package_uuid.is_some() && receipt.package_uuid != package_uuid {
      return Err(failure(id, version, "package_changed", "descriptor"));
    }
    // An older reader may have installed this archive without copying its claim.
    receipt.package_uuid = package_uuid;
  }
  // The persisted manifest retains the build version; graph-facing identity uses
  // the explicitly selected source slot only after full manifest validation.
  if version == "source" {
    release.version = version.into();
  }
  let projection = sidecar_bytes(&release)?;
  let sidecar = store.join("node-types.json");
  match projection {
    Some(expected) => {
      let sidecar = checked_file(&store, "node-types.json", false).map_err(|error| {
        failure(
          id,
          version,
          if error.to_string().contains("symlink") {
            "package_unsafe_path"
          } else {
            "package_invalid_sidecar"
          },
          "sidecar",
        )
      })?;
      let actual = read_bounded(&sidecar, 4_194_304)
        .map_err(|_| failure(id, version, "package_invalid_sidecar", "sidecar"))?;
      if actual != expected || receipt.sidecar_sha256.as_deref() != Some(digest(&actual).as_str()) {
        return Err(failure(id, version, "package_invalid_sidecar", "sidecar"));
      }
    }
    None if fs::symlink_metadata(&sidecar).is_ok() || receipt.sidecar_sha256.is_some() => {
      return Err(failure(id, version, "package_invalid_sidecar", "sidecar"));
    }
    None => (),
  }
  Ok(VerifiedPackage {
    root,
    store,
    release,
    receipt,
    sidecar: sidecar.exists().then_some(sidecar),
  })
}

/// Check every adapter payload against its release metadata before accepting a package.
pub fn verify_declared_adapter_libraries(root: &Path, release: &Release) -> Result<()> {
  let root = root
    .canonicalize()
    .with_context(|| format!("package root {} is missing", root.display()))?;
  ensure!(root.is_dir(), "adapter package root must be a directory");
  for adapter in &release.adapters {
    verify_adapter_file(&root, &adapter.library, &adapter.sha256).with_context(|| {
      format!(
        "adapter {} in {}@{}",
        adapter.family, release.id, release.version
      )
    })?;
  }
  if let Some(contributions) = &release.node_contributions {
    for library in &contributions.libraries {
      verify_adapter_file(&root, &library.path, &library.sha256).with_context(|| {
        format!(
          "node library {} in {}@{}",
          library.path, release.id, release.version
        )
      })?;
    }
  }
  Ok(())
}

fn verify_adapter_file(
  root: &Path,
  library: &str,
  expected_sha256: &str,
) -> Result<(PathBuf, String)> {
  let path = checked_file(root, library, false)?;
  let metadata = fs::metadata(&path)?;
  ensure!(
    metadata.len() <= 64 * 1024 * 1024,
    "adapter library exceeds 64 MiB"
  );
  let mut file = fs::File::open(&path)?;
  let mut hasher = Sha256::new();
  let mut buffer = [0_u8; 1024 * 1024];
  loop {
    let size = file.read(&mut buffer)?;
    if size == 0 {
      break;
    }
    hasher.update(&buffer[..size]);
  }
  let actual = hex::encode(hasher.finalize());
  ensure!(
    actual.eq_ignore_ascii_case(expected_sha256),
    "adapter library SHA-256 mismatch"
  );
  Ok((path, actual))
}

pub fn verified_adapter_library(
  paths: &Paths,
  id: &str,
  version: &str,
  family: &str,
) -> Result<(PathBuf, String)> {
  verify(paths, id, version)?.adapter_library(family)
}

fn download_archive(url: &str, output: &Path) -> Result<()> {
  ensure!(url.starts_with("https://"), "package URLs require HTTPS");
  let mut cmd = Command::new("curl");
  cmd
    .arg("--fail")
    .arg("--silent")
    .arg("--show-error")
    .arg("--location")
    .arg("--proto")
    .arg("=https")
    .arg("--proto-redir")
    .arg("=https")
    .arg("--max-time")
    .arg("60")
    .arg("--max-redirs")
    .arg("5")
    .arg("--output")
    .arg(output);
  let result = cmd
    .arg(url)
    .output()
    .with_context(|| "curl is required to fetch releases")?;
  ensure!(
    result.status.success(),
    "package download failed for {url}: {}",
    String::from_utf8_lossy(&result.stderr).trim()
  );
  Ok(())
}

pub fn catalog_release(id: &str, version: &str) -> Result<Release> {
  catalog::find_release(id, version)?.context("package release not found in catalog")
}

pub fn read_manifest(path: &Path) -> Result<Release> {
  let bytes = read_bounded(path, 4_194_304)?;
  let value: serde_json::Value = serde_json::from_slice(&bytes)?;
  release::manifest_support(value["contract"].as_str(), value["schema_version"].as_str())?;
  let release: Release = serde_json::from_value(value)?;
  release.validate()?;
  Ok(release)
}

#[cfg(test)]
mod contract_tests {
  use super::*;

  #[test]
  fn old_numeric_schema_and_legacy_bundle_fail_before_publication() {
    let temp = tempfile::tempdir().unwrap();
    let manifest = temp.path().join("release.json");
    fs::write(
      &manifest,
      br#"{"schema_version":4,"id":"vendor/old","version":"1.0.0"}"#,
    )
    .unwrap();
    assert!(
      read_manifest(&manifest)
        .unwrap_err()
        .to_string()
        .contains("unsupported_package_contract")
    );
    let source = temp.path().join("source");
    fs::create_dir(&source).unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let error = link_with_manifest(&paths, "vendor/old", "1.0.0", &source, None).unwrap_err();
    assert_eq!(
      error.downcast_ref::<PackageFailure>().unwrap().code,
      "unsupported_package_contract"
    );
    let error =
      link_with_manifest(&paths, "vendor/old", "1.0.0", &source, Some(&manifest)).unwrap_err();
    assert_eq!(
      error.downcast_ref::<PackageFailure>().unwrap().code,
      "unsupported_package_contract"
    );
    assert!(
      !package_path(&paths, "vendor/old", "1.0.0")
        .unwrap()
        .exists()
    );
  }
}

pub fn inspect_link_candidate(source: &Path, manifest: &Path) -> Result<Release> {
  let release = checked_manifest_path(manifest)
    .and_then(|path| read_manifest(&path))
    .map_err(|error| {
      failure(
        "unknown/package",
        "unknown",
        if error.to_string().contains("symlink") {
          "package_unsafe_path"
        } else {
          "package_invalid_manifest"
        },
        "manifest",
      )
    })?;
  release
    .select_asset(&release::Platform::current())
    .map_err(|error| platform_failure(&release.id, &release.version, error))?;
  let source = if source.is_absolute() {
    source.to_path_buf()
  } else {
    std::env::current_dir()?.join(source)
  };
  let root = checked_root(&source).map_err(|error| {
    failure(
      &release.id,
      &release.version,
      if error.to_string().contains("symlink") {
        "package_unsafe_path"
      } else {
        "package_missing_file"
      },
      "payload",
    )
  })?;
  if !root.is_dir() {
    return Err(failure(
      &release.id,
      &release.version,
      "package_missing_file",
      "payload",
    ));
  }
  validate_payload(&root, &release)
    .map_err(|error| descriptor_failure(&release.id, &release.version, &error))?;
  payload_digest(&root, false).map_err(|_| {
    failure(
      &release.id,
      &release.version,
      "package_unsafe_path",
      "payload",
    )
  })?;
  Ok(release)
}

pub(crate) fn validate_authored_archive(release: &Release, archive: &Path) -> Result<()> {
  release.validate()?;
  let asset = release.select_platform_asset(&release::Platform::current())?;
  release::verify_file(asset, archive)?;
  let staged = tempfile::tempdir()?;
  unpack_archive_bounded(archive, staged.path(), asset.unpacked_size_bytes)?;
  validate_payload(staged.path(), release)?;
  Ok(())
}

fn unpack_archive(archive: &Path, destination: &Path) -> Result<()> {
  unpack_archive_bounded(archive, destination, None)
}

fn unpack_archive_bounded(archive: &Path, destination: &Path, bound: Option<u64>) -> Result<()> {
  let file = fs::File::open(archive)?;
  let reader: Box<dyn Read> = if archive.to_string_lossy().ends_with(".gz") {
    Box::new(flate2::read::GzDecoder::new(file))
  } else {
    Box::new(file)
  };
  unpack_tar(reader, destination, bound, false)
}

fn unpack_tar(reader: impl Read, destination: &Path, bound: Option<u64>, raw: bool) -> Result<()> {
  let mut tar = tar::Archive::new(reader);
  let mut total = 0_u64;
  let mut seen = BTreeSet::new();
  for entry in tar.entries()?.raw(raw) {
    let mut entry = entry?;
    let path = entry.path()?.into_owned();
    ensure!(
      !path.as_os_str().is_empty() && path.components().all(|c| matches!(c, Component::Normal(_))),
      "archive contains an unsafe path: {}",
      path.display()
    );
    ensure!(
      entry.header().entry_type().is_file() || entry.header().entry_type().is_dir(),
      "archive contains a link or unsupported entry: {}",
      path.display()
    );
    ensure!(
      seen.insert(path.clone()),
      "archive contains a duplicate path"
    );
    ensure!(seen.len() <= 16_384, "archive contains too many entries");
    ensure!(
      !matches!(
        path.to_str(),
        Some("receipt.json" | "release.json" | "node-types.json")
      ),
      "archive contains a reserved metadata name"
    );
    total = total
      .checked_add(entry.size())
      .ok_or_else(|| anyhow::anyhow!("archive is too large"))?;
    ensure!(total <= 4_000_000_000, "archive expands beyond 4 GB limit");
    ensure!(
      bound.is_none_or(|bound| total <= bound),
      "archive exceeds declared unpacked size"
    );
    let target = destination.join(&path);
    if entry.header().entry_type().is_dir() {
      fs::create_dir_all(&target)?;
    } else {
      fs::create_dir_all(target.parent().unwrap())?;
      let mut out = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)?;
      std::io::copy(&mut entry, &mut out)?;
      out.flush()?;
      let executable = entry.header().mode()? & 0o111 != 0;
      use std::os::unix::fs::PermissionsExt;
      fs::set_permissions(
        &target,
        fs::Permissions::from_mode(if executable { 0o700 } else { 0o600 }),
      )?;
    }
  }
  Ok(())
}

const HISTORICAL_ATTESTATION: &str = "historical-attestation.json";

enum ArchiveSource<'a> {
  Official,
  Local(&'a Path),
  Signed(&'a catalog_index::InstallOrigin, Option<&'a Path>),
  Historical(
    &'a catalog_index::historical::HistoricalProof,
    Option<&'a Path>,
    Option<&'a str>,
  ),
  SignedIdentity(
    &'a catalog_index::InstallOrigin,
    Option<&'a Path>,
    Option<&'a str>,
    &'a BTreeMap<String, String>,
  ),
}

pub(crate) fn install_historical_archive(
  paths: &Paths,
  proof: &catalog_index::historical::HistoricalProof,
  archive: Option<&Path>,
  expected_named_receipt: Option<&str>,
) -> Result<PathBuf> {
  install_archive(
    paths,
    proof.release(),
    ArchiveSource::Historical(proof, archive, expected_named_receipt),
    false,
  )
}

fn verify_center_match(installed: &VerifiedPackage, release: &Release) -> Result<()> {
  let expected = digest(&canonical_json(release)?);
  if installed.receipt.release_sha256.as_deref() != Some(expected.as_str())
    || !matches!(
      installed.receipt.source_kind.as_deref(),
      Some("approved_catalog" | "local_candidate")
    )
  {
    return Err(failure(&release.id, &release.version, "package_version_exists", "manifest")).with_context(|| format!(
      "{}@{} conflicts with the installed package; the store cannot hold two releases for one exact pin",
      release.id, release.version
    ));
  }
  Ok(())
}

fn install_archive(
  paths: &Paths,
  release: &Release,
  source: ArchiveSource<'_>,
  reinstall: bool,
) -> Result<PathBuf> {
  release.validate().map_err(|error| {
    failure(
      &release.id,
      &release.version,
      if error.to_string().contains("unsupported") {
        "unsupported_package_contract"
      } else {
        "package_invalid_manifest"
      },
      "manifest",
    )
  })?;
  let historical = match source {
    ArchiveSource::Historical(proof, _, expected) => Some((proof, expected)),
    _ => None,
  };
  let (archive_path, source_kind, center, identity_uuid, expected_payload, aliases) = match source {
    ArchiveSource::Official => (None, "approved_catalog", None, None, None, None),
    ArchiveSource::Local(path) => (Some(path), "local_candidate", None, None, None, None),
    ArchiveSource::Signed(origin, archive) => {
      (archive, "approved_catalog", Some(origin), None, None, None)
    }
    ArchiveSource::Historical(proof, archive, _) => (
      archive,
      "approved_catalog",
      Some(proof.origin()),
      Some(proof.uuid()),
      None,
      None,
    ),
    ArchiveSource::SignedIdentity(origin, archive, payload, aliases) => (
      archive,
      "approved_catalog",
      Some(origin),
      Some(
        lineage::declared_uuid(release)?
          .context("UUID store requires an advertised package UUID")?,
      ),
      payload,
      Some(aliases),
    ),
  };
  ensure!(
    identity_uuid.is_none() || !reinstall,
    "UUID store releases cannot be replaced"
  );
  let _lock = Lock::take(paths)?;
  let _store_lock = crate::domain::profiles::StoreLock::take(paths)?;
  if let Some((proof, expected)) = historical {
    identity_store::authorize_historical_candidate(paths, proof)?;
    ensure!(
      historical_adoption::named_receipt(paths, proof)?.as_deref() == expected,
      "named archive receipt changed after historical adoption approval"
    );
    if let Some(existing) =
      historical_adoption::installed_for_index(paths, proof.origin(), proof.release())?
    {
      ensure!(
        existing.store_uuid() == Some(proof.uuid()),
        "the Center's exact historical release already has a different verified UUID slot"
      );
      ensure!(
        catalog_index::historical::stored_review_sha256(&existing)? == proof.review_sha256()?,
        "historical review differs from the installed UUID archive"
      );
    }
  }
  let asset = release
    .select_asset(&release::Platform::current())
    .map_err(|error| platform_failure(&release.id, &release.version, error))?;
  let destination = identity_uuid
    .zip(center)
    .map(|(uuid, origin)| {
      identity_store::destination(
        paths,
        uuid,
        &release.version,
        origin,
        &digest(&canonical_json(release)?),
      )
    })
    .transpose()?;
  let target = match &destination {
    Some(destination) => destination.target.clone(),
    None => package_path(paths, &release.id, &release.version)?,
  };
  if target.exists() {
    let receipt: Receipt =
      serde_json::from_slice(&read_bounded(&target.join("receipt.json"), 65_536)?)?;
    ensure!(
      receipt.release_sha256.as_deref() == Some(digest(&canonical_json(release)?).as_str()),
      "published package identity changed; choose a new version"
    );
    if !reinstall {
      let verified = match identity_uuid {
        Some(uuid) => identity_store::verify(paths, uuid, &release.version)?,
        None => verify(paths, &release.id, &release.version)?,
      };
      if center.is_some() {
        verify_center_match(&verified, release)?;
      }
      ensure!(
        aliases.is_none_or(|aliases| &verified.receipt.dependency_aliases == aliases),
        "installed dependency aliases differ from the approved plan"
      );
      ensure!(
        expected_payload
          .is_none_or(|expected| verified.receipt.payload_sha256.as_deref() == Some(expected)),
        "installed payload differs from the saved graph binding"
      );
      return Ok(target);
    }
    crate::domain::profiles::ensure_unreferenced(paths, &release.id, &release.version)?;
    ensure_local_unreferenced(paths, &release.id, &release.version)?;
  }
  let staging_parent = destination.as_ref().map_or_else(
    || target.parent().unwrap(),
    |destination| destination.staging_parent.as_path(),
  );
  fs::create_dir_all(staging_parent)?;
  let staging_guard = tempfile::Builder::new()
    .prefix(".package-stage-")
    .tempdir_in(staging_parent)?;
  let staging = staging_guard.path();
  let result = (|| -> Result<()> {
    let archive = staging.join("asset.tar.gz");
    if let Some(local) = archive_path {
      fs::copy(local, &archive)?;
    } else {
      download_archive(&asset.url, &archive)?;
    }
    release::verify_file(asset, &archive).map_err(|_| {
      failure(
        &release.id,
        &release.version,
        "package_digest_mismatch",
        "asset",
      )
    })?;
    let payload = staging.join("payload");
    fs::create_dir(&payload)?;
    unpack_archive_bounded(&archive, &payload, asset.unpacked_size_bytes).map_err(|_| {
      failure(
        &release.id,
        &release.version,
        "package_unsafe_path",
        "extract",
      )
    })?;
    fs::remove_file(&archive)?;
    let package_uuid = validate_payload(&payload, release)
      .map_err(|error| descriptor_failure(&release.id, &release.version, &error))?;
    let package_uuid = if let Some((proof, _)) = historical {
      ensure!(
        !payload.join(HISTORICAL_ATTESTATION).exists(),
        "archive supplies reserved historical attestation metadata"
      );
      if let Some(embedded) = package_uuid.as_deref() {
        lineage::require_dependency_uuid(
          &release.id,
          &release.version,
          Some(proof.uuid()),
          Some(embedded),
        )?;
      }
      Some(proof.uuid().to_owned())
    } else {
      lineage::require_dependency_uuid(
        &release.id,
        &release.version,
        identity_uuid,
        package_uuid.as_deref(),
      )?;
      package_uuid
    };
    let tree = payload_digest(&payload, false).map_err(|_| {
      failure(
        &release.id,
        &release.version,
        "package_unsafe_path",
        "payload",
      )
    })?;
    ensure!(
      expected_payload.is_none_or(|expected| tree == expected),
      "staged payload differs from the saved graph binding"
    );
    let release_bytes = canonical_json(release)?;
    let sidecar = sidecar_bytes(release)?;
    let evidence = historical
      .map(|(proof, _)| proof.evidence_bytes())
      .transpose()?;
    let receipt = Receipt {
      schema_version: match (historical.is_some(), identity_uuid.is_some()) {
        (true, _) => identity_store::HISTORICAL_RECEIPT_SCHEMA,
        (false, true) => identity_store::RECEIPT_SCHEMA,
        (false, false) => 2,
      },
      id: release.id.clone(),
      version: release.version.clone(),
      source_commit: Some(release.source_commit.clone()),
      asset_sha256: Some(
        asset
          .sha256
          .strip_prefix("sha256:")
          .unwrap_or(&asset.sha256)
          .to_ascii_lowercase(),
      ),
      local_link: None,
      source_checkout: None,
      source_kind: Some(source_kind.into()),
      center: center.cloned(),
      release_sha256: Some(digest(&release_bytes)),
      payload_sha256: Some(tree),
      sidecar_sha256: sidecar.as_ref().map(|bytes| digest(bytes)),
      historical_attestation_sha256: evidence.as_ref().map(|bytes| digest(bytes)),
      package_uuid,
      dependency_aliases: aliases.cloned().unwrap_or_default(),
    };
    receipt.validate_dependency_aliases(release)?;
    let receipt_bytes = canonical_json(&receipt)?;
    ensure!(
      receipt_bytes.len() <= 65_536,
      "package receipt exceeds its verification limit"
    );
    config::atomic_write(&payload.join("receipt.json"), &receipt_bytes)?;
    config::atomic_write(&payload.join("release.json"), &release_bytes)?;
    if let Some(sidecar) = sidecar {
      config::atomic_write(&payload.join("node-types.json"), &sidecar)?;
    }
    if let Some(evidence) = evidence {
      config::atomic_write(&payload.join(HISTORICAL_ATTESTATION), &evidence)?;
    }
    for name in [
      "receipt.json",
      "release.json",
      "node-types.json",
      HISTORICAL_ATTESTATION,
    ] {
      let path = payload.join(name);
      if path.exists() {
        fs::File::open(path)?.sync_all()?;
      }
    }
    fs::File::open(&payload)?.sync_all()?;
    if let Some(destination) = destination {
      return destination.publish(staging, &payload);
    }
    if target.exists() {
      let backup = staging.join("previous");
      fs::rename(&target, &backup)?;
      if let Err(error) = fs::rename(&payload, &target) {
        fs::rename(&backup, &target).context("restore package after failed repair publication")?;
        return Err(error.into());
      }
    } else {
      fs::rename(&payload, &target)?;
    }
    fs::File::open(target.parent().unwrap())?.sync_all()?;
    Ok(())
  })();
  result?;
  Ok(target)
}

fn run_source_build(
  command: &mut Command,
  cancel: Option<&AtomicBool>,
) -> Result<std::process::ExitStatus> {
  let Some(cancel) = cancel else {
    return command
      .status()
      .context("failed to execute package source build");
  };
  command.process_group(0);
  let mut child = command
    .spawn()
    .context("failed to execute package source build")?;
  loop {
    if cancel.load(Ordering::SeqCst) {
      let group = child.id() as i32;
      unsafe {
        libc::killpg(group, libc::SIGTERM);
      }
      let deadline = Instant::now() + Duration::from_millis(500);
      while Instant::now() < deadline {
        if child.try_wait()?.is_some() {
          break;
        }
        thread::sleep(Duration::from_millis(20));
      }
      unsafe {
        libc::killpg(group, libc::SIGKILL);
      }
      let _ = child.wait();
      anyhow::bail!("source build cancelled");
    }
    if let Some(status) = child.try_wait()? {
      return Ok(status);
    }
    thread::sleep(Duration::from_millis(20));
  }
}

/// Build a local checkout into a candidate archive, then use the ordinary verifier and publisher.
pub fn install_source(
  paths: &Paths,
  source: &Path,
  expected_id: Option<&str>,
  expected_version: Option<&str>,
  rebind_from: Option<&Path>,
) -> Result<(Release, PathBuf)> {
  install_source_candidate(
    paths,
    source,
    expected_id,
    expected_version,
    sync::Authorization::Explicit { rebind_from },
    false,
    |_| Ok(()),
  )
}

pub fn install_source_offline(
  paths: &Paths,
  source: &Path,
  expected_id: Option<&str>,
  expected_version: Option<&str>,
  rebind_from: Option<&Path>,
) -> Result<(Release, PathBuf)> {
  install_source_candidate(
    paths,
    source,
    expected_id,
    expected_version,
    sync::Authorization::Explicit { rebind_from },
    true,
    |_| Ok(()),
  )
}

fn install_registered_source(
  paths: &Paths,
  source: &Path,
  id: &str,
  version: &str,
  approve: impl FnOnce(&Release) -> Result<()>,
) -> Result<(Release, PathBuf)> {
  sync::ensure_registered_source(paths, id, source)?;
  install_source_candidate(
    paths,
    source,
    Some(id),
    Some(version),
    sync::Authorization::Registered,
    false,
    approve,
  )
}

pub(crate) const TOML_SOURCE_ENTRY: &str = "isos-package.toml";

pub(crate) fn source_entry(source: &Path) -> Result<Option<PathBuf>> {
  match fs::symlink_metadata(source.join(TOML_SOURCE_ENTRY)) {
    Ok(_) => Ok(Some(checked_file(source, TOML_SOURCE_ENTRY, false)?)),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
    Err(error) => Err(error.into()),
  }
}

fn source_build_command(source: &Path) -> Result<Command> {
  if source_entry(source)?.is_some() {
    let mut command = Command::new(std::env::current_exe()?);
    command.args(["pkg", "build"]);
    return Ok(command);
  }

  let script = checked_file(source, "build.sh", true).with_context(|| {
    format!("locate package source entry {TOML_SOURCE_ENTRY} or executable custom build.sh")
  })?;
  let mut command = Command::new(script);
  if std::env::var_os("ISOS_CLI").is_none_or(|value| value.is_empty()) {
    command.env("ISOS_CLI", std::env::current_exe()?);
  }
  Ok(command)
}

fn install_source_candidate(
  paths: &Paths,
  source: &Path,
  expected_id: Option<&str>,
  expected_version: Option<&str>,
  authorization: sync::Authorization<'_>,
  offline: bool,
  approve: impl FnOnce(&Release) -> Result<()>,
) -> Result<(Release, PathBuf)> {
  ensure!(
    source.is_absolute(),
    "--source must be an absolute checkout path"
  );
  let source = checked_root(source)?;
  let staging = tempfile::Builder::new()
    .prefix("isos-source-build-")
    .tempdir()?;
  let mut command = source_build_command(&source)?;
  command.arg("--output").arg(staging.path());
  if let Some(version) = expected_version.filter(|version| *version != "source") {
    command.arg("--version").arg(version);
  }
  if offline {
    let mut isolated = Command::new("unshare");
    isolated.args(["--user", "--map-current-user", "--net", "--"]);
    isolated.arg(command.get_program()).args(command.get_args());
    for (name, value) in command.get_envs() {
      if let Some(value) = value {
        isolated.env(name, value);
      } else {
        isolated.env_remove(name);
      }
    }
    isolated.env("CARGO_NET_OFFLINE", "true");
    command = isolated;
  }
  command.current_dir(&source);
  let status = run_source_build(&mut command, None)?;
  ensure!(status.success(), "package source build failed: {status}");
  let manifest = checked_file(staging.path(), "release.json", false)?;
  let release = read_manifest(&manifest)?;
  let archive = checked_file(staging.path(), &selected_asset_name(&release)?, false)?;
  if let Some(id) = expected_id {
    ensure!(
      release.id == id,
      "source package ID differs from requested ID"
    );
  }
  if let Some(version) = expected_version.filter(|version| *version != "source") {
    ensure!(
      release.version == version,
      "source package version differs from requested version"
    );
  }
  let selector = expected_version.unwrap_or(&release.version);
  approve(&release)?;
  install_source_archive(
    paths,
    &release,
    &archive,
    &source,
    selector,
    authorization,
    offline,
  )
}

fn verify_installed_dependency_uuids(paths: &Paths, release: &Release) -> Result<()> {
  for dependency in &release.dependencies {
    if let Some(uuid) = &dependency.uuid {
      let package = verify(paths, &dependency.id, &dependency.version)?;
      lineage::require_dependency_uuid(
        &dependency.id,
        &dependency.version,
        Some(uuid),
        package.receipt.package_uuid.as_deref(),
      )?;
    }
  }
  Ok(())
}

fn read_receipt(paths: &Paths, id: &str, version: &str) -> Result<Receipt> {
  let path = package_path(paths, id, version)?.join("receipt.json");
  Ok(serde_json::from_slice(&read_bounded(&path, 65_536)?)?)
}

fn install_source_archive(
  paths: &Paths,
  release: &Release,
  archive: &Path,
  source: &Path,
  selector: &str,
  authorization: sync::Authorization<'_>,
  offline: bool,
) -> Result<(Release, PathBuf)> {
  let _lock = Lock::take(paths)?;
  let _store_lock = crate::domain::profiles::StoreLock::take(paths)?;
  if !offline {
    verify_installed_dependency_uuids(paths, release)?;
  }
  let target = package_path(paths, &release.id, selector)?;
  let existing = if target.exists() {
    let existing = read_receipt(paths, &release.id, selector)?;
    crate::domain::profiles::ensure_source_refresh_safe(paths, &release.id, selector)?;
    ensure!(
      matches!(
        existing.source_kind.as_deref(),
        Some("local_candidate" | "local_source")
      ),
      "source build cannot replace a published or linked package"
    );
    Some(existing)
  } else {
    None
  };
  if matches!(authorization, sync::Authorization::Refresh) {
    ensure!(
      existing
        .as_ref()
        .and_then(|receipt| receipt.source_kind.as_deref())
        == Some("local_source"),
      "installed source slot changed during rebuild"
    );
  }
  fs::create_dir_all(target.parent().unwrap())?;
  let temporary = tempfile::Builder::new()
    .prefix(".source-stage-")
    .tempdir_in(target.parent().unwrap())?;
  let isolated = Paths {
    config: temporary.path().join("config"),
    data: temporary.path().join("data"),
    runtime: temporary.path().join("runtime"),
    qualification_projection: None,
  };
  let built = install_local(&isolated, release, archive)?;
  let mut receipt = read_receipt(&isolated, &release.id, &release.version)?;
  if let Some(previous_uuid) = existing
    .as_ref()
    .and_then(|receipt| receipt.package_uuid.as_ref())
  {
    ensure!(
      receipt.package_uuid.as_ref() == Some(previous_uuid),
      "source package lineage changed; choose a different package ID"
    );
  }
  let binding =
    sync::prepare_source_binding(paths, &receipt, source, existing.as_ref(), authorization)?;
  receipt.version = selector.into();
  receipt.source_kind = Some("local_source".into());
  receipt.source_checkout = Some(source.to_owned());
  config::atomic_write(&built.join("receipt.json"), &canonical_json(&receipt)?)?;
  let mut projection: Release = serde_json::from_slice(&canonical_json(release)?)?;
  projection.version = selector.into();
  if let Some(sidecar) = sidecar_bytes(&projection)? {
    receipt.sidecar_sha256 = Some(digest(&sidecar));
    config::atomic_write(&built.join("node-types.json"), &sidecar)?;
    config::atomic_write(&built.join("receipt.json"), &canonical_json(&receipt)?)?;
  }
  let selected_build = package_path(&isolated, &release.id, selector)?;
  if built != selected_build {
    fs::rename(&built, &selected_build)?;
  }
  let built = selected_build;
  let candidate = verify(&isolated, &release.id, selector)?;
  if offline {
    resolve_candidate_dependencies(candidate, |pin| {
      verify(paths, &pin.id, &pin.version).with_context(|| {
        format!(
          "offline install requires local dependency {}@{}",
          pin.id, pin.version
        )
      })
    })?;
  }
  let backup = target.with_file_name(format!(".{selector}-source-backup"));
  ensure!(
    !backup.exists(),
    "previous source replacement needs recovery"
  );
  if existing.is_some() {
    fs::rename(&target, &backup)?;
  }
  if let Err(error) = fs::rename(&built, &target) {
    if existing.is_some() {
      fs::rename(&backup, &target)
        .with_context(|| format!("restore previous source package: {error:#}"))?;
    }
    return Err(error.into());
  }
  let publish = (|| {
    let verified = verify(paths, &release.id, selector)?;
    if let Some(binding) = binding {
      sync::commit_source_binding(paths, &binding)?;
    }
    Ok::<_, anyhow::Error>(verified.release)
  })();
  match publish {
    Ok(release) => {
      if existing.is_some()
        && let Err(error) = fs::remove_dir_all(&backup)
      {
        tracing::warn!(%error, "could not remove previous source package backup");
      }
      Ok((release, target))
    }
    Err(error) => {
      fs::rename(&target, &built)
        .with_context(|| format!("roll back failed source install: {error:#}"))?;
      if existing.is_some() {
        fs::rename(&backup, &target)
          .with_context(|| format!("restore previous source package: {error:#}"))?;
      }
      Err(error)
    }
  }
}

pub(crate) fn git_identity(source: &Path) -> Result<(String, bool)> {
  let top = Command::new("git")
    .arg("-C")
    .arg(source)
    .args(["rev-parse", "--show-toplevel"])
    .output()?;
  ensure!(top.status.success(), "source is not a Git checkout");
  let top = PathBuf::from(String::from_utf8(top.stdout)?.trim());
  ensure!(
    fs::canonicalize(top)? == fs::canonicalize(source)?,
    "--source must be the Git checkout root"
  );
  let head = Command::new("git")
    .arg("-C")
    .arg(source)
    .args(["rev-parse", "HEAD"])
    .output()?;
  ensure!(head.status.success(), "source is not a Git checkout");
  let commit = String::from_utf8(head.stdout)?.trim().to_owned();
  let status = Command::new("git")
    .arg("-C")
    .arg(source)
    .args(["status", "--porcelain", "--untracked-files=normal"])
    .output()?;
  ensure!(
    status.status.success(),
    "cannot inspect source checkout status"
  );
  Ok((commit, status.stdout.is_empty()))
}

pub(crate) fn selected_asset_name(release: &Release) -> Result<String> {
  let asset = release.select_asset(&release::Platform::current())?;
  let name = asset
    .name
    .as_deref()
    .or_else(|| asset.url.rsplit('/').next())
    .ok_or_else(|| anyhow::anyhow!("selected asset has no filename"))?;
  ensure!(
    name.ends_with(".tar.gz")
      && name.len() <= 200
      && name
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
      && asset.url.ends_with(&format!("/{name}")),
    "selected asset filename is invalid or differs from URL"
  );
  Ok(name.to_owned())
}

fn checked_patch_version(version: &str) -> Result<u32> {
  let patch = version
    .strip_prefix("0.2.")
    .ok_or_else(|| anyhow::anyhow!("checked package releases require version 0.2.x"))?;
  ensure!(
    !patch.is_empty()
      && (patch == "0" || !patch.starts_with('0'))
      && patch.bytes().all(|byte| byte.is_ascii_digit()),
    "checked package releases require canonical version 0.2.x"
  );
  Ok(patch.parse()?)
}

pub(crate) fn github_release_repository(source: &str) -> Result<&str> {
  let repo = source
    .strip_prefix("https://github.com/")
    .unwrap_or("")
    .trim_end_matches(".git")
    .trim_end_matches('/');
  ensure!(
    repo.split('/').count() == 2
      && repo.split('/').all(|part| {
        !part.is_empty()
          && part
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
      }),
    "checked release source_url must identify one GitHub repository"
  );
  Ok(repo)
}

pub(crate) fn checked_release_repository(release: &Release) -> Result<String> {
  let source = release
    .source_url
    .as_deref()
    .context("checked release requires source_url")?;
  let repo = github_release_repository(source)?;
  let expected_url = format!(
    "https://github.com/{repo}/releases/tag/v{}",
    release.version
  );
  ensure!(
    release.release_url.as_deref() == Some(expected_url.as_str()),
    "checked release_url must use its exact immutable version tag"
  );
  Ok(repo.to_owned())
}

/// New releases follow the package repository’s contiguous v0.2.x sequence.
fn checked_release_sequence(release: &Release, github_tags: &[String]) -> Result<()> {
  let candidate = checked_patch_version(&release.version)?;
  let mut latest = None;
  for tag in github_tags {
    if let Some(version) = tag.strip_prefix('v')
      && let Ok(patch) = checked_patch_version(version)
      && patch != candidate
    {
      latest = Some(latest.map_or(patch, |previous: u32| previous.max(patch)));
    }
  }
  let expected = latest.map_or(Ok(0), |patch: u32| {
    patch
      .checked_add(1)
      .context("v0.2.x patch sequence exhausted")
  })?;
  ensure!(
    candidate == expected,
    "checked release must be the next v0.2.x patch: expected 0.2.{expected}"
  );
  Ok(())
}

fn checked_git_tag(release: &Release, repo: &str, gh: &str) -> Result<()> {
  let tag = format!("v{}", release.version);
  let reference = Command::new(gh)
    .args(["api", &format!("repos/{repo}/git/ref/tags/{tag}")])
    .output()
    .context("inspect candidate Git tag")?;
  ensure!(reference.status.success(), "candidate Git tag is missing");
  let reference: serde_json::Value = serde_json::from_slice(&reference.stdout)?;
  let mut sha = reference["object"]["sha"]
    .as_str()
    .context("Git tag target SHA missing")?
    .to_owned();
  if reference["object"]["type"] == "tag" {
    let annotated = Command::new(gh)
      .args(["api", &format!("repos/{repo}/git/tags/{sha}")])
      .output()
      .context("inspect annotated Git tag")?;
    ensure!(
      annotated.status.success(),
      "cannot inspect annotated Git tag"
    );
    let object: serde_json::Value = serde_json::from_slice(&annotated.stdout)?;
    ensure!(
      object["object"]["type"] == "commit",
      "tag does not target a commit"
    );
    sha = object["object"]["sha"]
      .as_str()
      .context("annotated Git tag commit SHA missing")?
      .to_owned();
  } else {
    ensure!(
      reference["object"]["type"] == "commit",
      "tag does not target a commit"
    );
  }
  ensure!(
    sha == release.source_commit,
    "immutable tag differs from checked source_commit"
  );
  Ok(())
}

/// Read-only publication preflight. It never creates a tag, release, asset,
/// catalog submission, or package record.
fn checked_release_preflight(release: &Release, gh: &str) -> Result<bool> {
  let repo = checked_release_repository(release)?;
  let listing = Command::new(gh)
    .args([
      "release",
      "list",
      "--repo",
      &repo,
      "--limit",
      "1000",
      "--json",
      "tagName,isDraft",
    ])
    .output()
    .context("inspect GitHub releases")?;
  ensure!(listing.status.success(), "cannot inspect GitHub releases");
  let entries: Vec<serde_json::Value> = serde_json::from_slice(&listing.stdout)?;
  ensure!(entries.len() < 1000, "GitHub release list may be truncated");
  let tags: Vec<String> = entries
    .iter()
    .map(|entry| entry["tagName"].as_str().map(str::to_owned))
    .collect::<Option<_>>()
    .context("GitHub release list has a missing tag")?;
  let published_exact = entries
    .iter()
    .any(|entry| entry["tagName"] == format!("v{}", release.version) && entry["isDraft"] == false);
  checked_git_tag(release, &repo, gh)?;
  if let Some(manifest) = catalog::find_manifest(&release.id, &release.version)? {
    ensure!(
      published_exact,
      "cataloged package has no published exact GitHub Release"
    );
    ensure!(
      manifest == serde_json::to_value(release)?,
      "existing Island-port record differs from checked release"
    );
    return Ok(true);
  }
  // A missing catalog record can be recovered from an already published GitHub
  // release. publish_checked rechecks its exact assets before submission.
  if !published_exact {
    checked_release_sequence(release, &tags)?;
  }
  Ok(false)
}

pub(super) fn uses_managed_qualification(release: &Release) -> bool {
  matches!(
    release.schema_version.as_str(),
    "0.2.1" | "0.2.2" | "0.2.3" | release::UUID_DEPENDENCY_SCHEMA
  )
}

fn requires_candidate_config(release: &Release) -> bool {
  release.schema_version == "0.2.1"
    || (matches!(
      release.schema_version.as_str(),
      "0.2.2" | "0.2.3" | release::UUID_DEPENDENCY_SCHEMA
    ) && (release.package_config.is_some()
      || release
        .node_contributions
        .as_ref()
        .is_some_and(|contributions| !contributions.runtime_services.is_empty())))
}

fn expected_probe_abi(release: &Release, library: &str) -> Result<&'static str> {
  if !matches!(
    release.schema_version.as_str(),
    "0.2.2" | "0.2.3" | release::UUID_DEPENDENCY_SCHEMA
  ) {
    return Ok(if release.schema_version == "0.2.1" {
      "isos_node_v2"
    } else {
      "isos_node_v1"
    });
  }
  let mut claims = BTreeSet::new();
  if release
    .adapters
    .iter()
    .any(|adapter| adapter.library == library)
  {
    claims.insert("isos_node_v2");
  }
  for node in release
    .node_contributions
    .as_ref()
    .into_iter()
    .flat_map(|contributions| &contributions.node_types)
  {
    let implementation = &node["implementation"];
    if implementation["kind"] == "native_plugin" && implementation["library"] == library {
      let abi = match implementation["abi"].as_str() {
        Some("isos_node_v1") => "isos_node_v1",
        Some("isos_node_v2") => "isos_node_v2",
        Some("isos_node_v3") => "isos_node_v3",
        _ => anyhow::bail!("unsupported declared native ABI for {library}"),
      };
      claims.insert(abi);
    }
  }
  ensure!(
    claims.len() == 1,
    "native qualification requires one explicit ABI per library: {library}"
  );
  Ok(*claims.first().unwrap())
}

/// Probe verified native libraries in a separate EOS process. Loading a
/// candidate library in the manager would execute untrusted constructors in
/// the manager address space, even if no node instance is created.
fn probe_native_adapters(paths: &Paths, release: &Release) -> Result<&'static str> {
  let native_libraries: BTreeSet<&str> = release
    .node_contributions
    .as_ref()
    .into_iter()
    .flat_map(|contributions| &contributions.node_types)
    .filter(|node| node["implementation"]["kind"] == "native_plugin")
    .filter_map(|node| node["implementation"]["library"].as_str())
    .collect();
  if release.adapters.is_empty() && native_libraries.is_empty() {
    return Ok("not_applicable");
  }
  let binary = if let Some(directory) = std::env::var_os("ISOS_AETHER_BIN_DIR") {
    let directory = PathBuf::from(directory);
    ensure!(
      directory.is_absolute(),
      "ISOS_AETHER_BIN_DIR must be absolute"
    );
    directory.join("aether-runtime")
  } else {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/release/aether-runtime")
  };
  ensure!(
    fs::metadata(&binary)
      .is_ok_and(|metadata| { metadata.is_file() && metadata.permissions().mode() & 0o111 != 0 }),
    "EOS native ABI probe is unavailable: {}",
    binary.display()
  );
  let verified = verify(paths, &release.id, &release.version)?;
  let mut candidates = BTreeSet::new();
  for adapter in &release.adapters {
    let (library, _) = verify_adapter_file(&verified.root, &adapter.library, &adapter.sha256)?;
    candidates.insert((library, expected_probe_abi(release, &adapter.library)?));
  }
  if let Some(contributions) = &release.node_contributions {
    for name in native_libraries {
      let library = contributions
        .libraries
        .iter()
        .find(|library| library.path == name)
        .with_context(|| format!("native node library {name} is undeclared"))?;
      let (library, _) = verify_adapter_file(&verified.root, &library.path, &library.sha256)?;
      candidates.insert((library, expected_probe_abi(release, name)?));
    }
  }
  for (library, expected_abi) in candidates {
    let mut child = Command::new(&binary)
      .arg("--probe-adapter")
      .arg(&library)
      .stdout(Stdio::piped())
      .stderr(Stdio::piped())
      .spawn()
      .with_context(|| format!("EOS adapter probe failed for {}", library.display()))?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
      if child.try_wait()?.is_some() {
        break;
      }
      if Instant::now() >= deadline {
        let _ = child.kill();
        let _ = child.wait();
        anyhow::bail!("EOS adapter probe timed out for {}", library.display());
      }
      thread::sleep(Duration::from_millis(20));
    }
    let output = child.wait_with_output()?;
    ensure!(
      output.status.success(),
      "EOS adapter probe rejected {}: {}",
      library.display(),
      String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value =
      serde_json::from_slice(&output.stdout).context("EOS adapter probe returned invalid JSON")?;
    ensure!(
      report["ok"] == true && report["abi"] == expected_abi,
      "EOS adapter probe returned incomplete proof for {}",
      library.display()
    );
  }
  Ok("passed")
}

/// Produce immutable candidate bytes and a local verification report. Runtime
/// qualification is deliberately fail-closed until the owner replay can prove
/// readiness, every declared interface, and Stop in this isolated deployment.
pub fn check_source(
  paths: &Paths,
  source: &Path,
  expected_version: &str,
  output: &Path,
  graphs: &[PathBuf],
  package_config_file: Option<&Path>,
  center: Option<&str>,
) -> Result<serde_json::Value> {
  ensure!(
    source.is_absolute() && output.is_absolute(),
    "--source and --output must be absolute paths"
  );
  ensure!(
    !output.exists() || fs::read_dir(output)?.next().is_none(),
    "check output directory must be empty"
  );
  let host = release::Platform::current();
  let platform_evidence = serde_json::json!({
    "os": host.os, "arch": host.arch,
    "python_version": host.python_version, "system_profile": host.system_profile
  });
  let graph_sources: Vec<PathBuf> = graphs
    .iter()
    .map(fs::canonicalize)
    .collect::<std::io::Result<_>>()?;
  let config_source = package_config_file.map(fs::canonicalize).transpose()?;
  let source = checked_root(source)?;
  checked_patch_version(expected_version)?;
  let (source_commit, clean) = git_identity(&source)?;
  ensure!(clean, "source checkout has uncommitted or untracked files");
  fs::create_dir_all(output)?;
  let verified_inputs = tempfile::tempdir()?;
  let graphs = graph_sources
    .iter()
    .enumerate()
    .map(|(index, graph)| {
      publication::stage_file(
        graph,
        &verified_inputs.path().join(format!("graph-{index}.json")),
      )
    })
    .collect::<Result<Vec<_>>>()?;
  let package_config_file = config_source
    .as_deref()
    .map(|file| publication::stage_file(file, &verified_inputs.path().join("package.toml")))
    .transpose()?;
  let log = output.join("build.log");
  let command_output = source_build_command(&source)?
    .arg("--output")
    .arg(output)
    .arg("--version")
    .arg(expected_version)
    .current_dir(&source)
    .output()
    .context("failed to execute package source build")?;
  let mut output_bytes = command_output.stdout;
  output_bytes.extend_from_slice(&command_output.stderr);
  config::atomic_write(&log, &output_bytes)?;
  ensure!(
    command_output.status.success(),
    "package build failed; see {}",
    log.display()
  );
  let manifest = checked_file(output, "release.json", false)?;
  let release = read_manifest(&manifest)?;
  let archive = checked_file(output, &selected_asset_name(&release)?, false)?;
  ensure!(
    release.version == expected_version,
    "built release version differs from --version"
  );
  checked_patch_version(&release.version)?;
  let (after_commit, after_clean) = git_identity(&source)?;
  ensure!(
    after_clean && after_commit == source_commit,
    "source checkout changed during build"
  );
  ensure!(
    source_commit == release.source_commit,
    "manifest source_commit differs from source HEAD"
  );
  let store = output.join("isolated-store");
  // Unix-domain socket names have a small kernel limit. Keep the isolated
  // service runtime short even when the caller chooses a deep evidence path.
  let runtime_dir = tempfile::Builder::new().prefix("isq-").tempdir()?;
  let mut isolated = Paths {
    config: store.join("config"),
    data: store.join("data"),
    runtime: runtime_dir.path().to_path_buf(),
    qualification_projection: None,
  };
  let installed = install_local(&isolated, &release, &archive)?;
  let candidate = verify(&isolated, &release.id, &release.version)?;
  let dependencies = qualification::check_dependencies(paths, &mut isolated, candidate, center)?;
  let composition = replay::composition::plan(&isolated, &release, &graphs)?;
  let replay_evidence = if graphs.is_empty() {
    // Build and verify the archive for diagnosis; there is no owner replay to seal.
    [
      ("ei_replay", None),
      ("eos_software_replay", None),
      ("composition_replay", None),
    ]
  } else {
    qualification_replay_evidence(&isolated, &release, &graphs, composition.as_ref())?
  };
  let graph_hashes = qualification_graph_hashes(&graphs)?;
  let config_sha256 = if requires_candidate_config(&release) {
    let file = package_config_file
      .as_deref()
      .context("service configuration check requires --package-config")?;
    let source = fs::read_to_string(file)?;
    if composition.is_none() {
      let selected = qualification_service_instances(&graphs, &release)?;
      let declared = release
        .node_contributions
        .as_ref()
        .context("release has no node contributions")?
        .runtime_services
        .iter()
        .map(|service| service.config_service_type.as_str())
        .collect::<std::collections::BTreeSet<_>>();
      let covered = selected
        .iter()
        .map(String::as_str)
        .collect::<std::collections::BTreeSet<_>>();
      ensure!(
        covered == declared,
        "candidate graphs must cover every declared runtime service"
      );
    }
    prepare_candidate_config(&isolated, &release, &graphs, file, composition.as_ref())?;
    Some(digest(source.as_bytes()))
  } else {
    ensure!(
      package_config_file.is_none(),
      "package without a configuration contract does not accept --package-config"
    );
    None
  };
  let owner_validation = if graphs.is_empty() {
    "not_requested".to_owned()
  } else {
    crate::domain::registry::node_library::build(&isolated)?;
    let mut outcome = "passed".to_owned();
    for (index, graph) in graphs.iter().enumerate() {
      let value = crate::runtime::process::normalize_source(&fs::read_to_string(graph)?)?;
      if uses_managed_qualification(&release) {
        match apply_qualification_graph(&isolated, &value) {
          Ok(applied) => {
            let path = output.join(format!("graph-{index}/apply.json"));
            config::atomic_write(
              &path,
              &serde_json::to_vec_pretty(
                &serde_json::json!({"revision":applied.revision,"applied":true}),
              )?,
            )?;
          }
          Err(error) => {
            outcome = format!("failed Apply: {error:?}");
            break;
          }
        }
      } else if let Err(error) = crate::runtime::process::validate_value(&isolated, &value) {
        outcome = format!("failed: {error:#}");
        break;
      }
    }
    outcome
  };
  let preview = download_preview(&release)?;
  let native_abi = match probe_native_adapters(&isolated, &release) {
    Ok(status) => status.to_owned(),
    Err(error) => format!("failed: {error:#}"),
  };
  let managed_replay = if owner_validation == "passed" {
    let mut outcome = "passed".to_owned();
    for (index, graph) in graphs.iter().enumerate() {
      let replay_output = output.join(format!("graph-{index}"));
      let planned = composition.as_ref().map(|plan| &plan.graphs[index]);
      if let Err(error) =
        replay::managed_replay(&isolated, &release, graph, &replay_output, planned)
      {
        outcome = format!("failed: {error:#}");
        break;
      }
    }
    outcome
  } else {
    "not_admitted".to_owned()
  };
  let qualified = matches!(native_abi.as_str(), "passed" | "not_applicable")
    && owner_validation == "passed"
    && managed_replay == "passed";
  let qualification_sha256 = if qualified {
    ensure!(
      !graphs.is_empty(),
      "qualified package check requires candidate graphs"
    );
    let confirmed = replay::composition::plan(&isolated, &release, &graphs)?;
    ensure!(
      qualification_graph_hashes(&graph_sources)? == graph_hashes
        && config_source
          .as_deref()
          .map(|file| fs::read(file).map(|bytes| digest(&bytes)))
          .transpose()?
          == config_sha256
        && qualification_replay_evidence(&isolated, &release, &graphs, confirmed.as_ref())?
          == replay_evidence,
      "qualification graph, configuration or owner evidence changed during Check"
    );
    let evidence_hashes = (0..graphs.len())
      .map(|index| payload_digest(&output.join(format!("graph-{index}/managed-replay")), false))
      .collect::<Result<Vec<_>>>()?;
    let mut attestation = serde_json::json!({
      "schema_version": 1,
      "contract": "isos.package-qualification@v1",
      "id": release.id,
      "version": release.version,
      "source_commit": source_commit,
      "manifest_sha256": digest(&fs::read(&manifest)?),
      "asset_sha256": digest(&fs::read(&archive)?),
      "graph_sha256": graph_hashes,
      "package_config_sha256": config_sha256,
      "replay_evidence_sha256": evidence_hashes,
      "platform": platform_evidence,
      "isos_version": env!("CARGO_PKG_VERSION"),
      "isos_build_sha256": digest(&fs::read(std::env::current_exe()?)?),
      "eos_profile_sha256": digest(&fs::read(crate::runtime::process::core_bins::resolve("aether-profile")?)?),
      "eos_runtime_sha256": digest(&fs::read(crate::runtime::process::core_bins::resolve("aether-runtime")?)?),
      "static_verification": "passed",
      "native_abi": native_abi,
      "owner_validation": owner_validation,
      "managed_replay": managed_replay
    });
    for (key, value) in replay_evidence {
      if let Some(value) = value {
        attestation[key] = value;
      }
    }
    qualification::add_inputs(&mut attestation, dependencies.as_ref())?;
    let bytes = canonical_json(&attestation)?;
    config::atomic_write(&output.join("qualification.json"), &bytes)?;
    Some(digest(&bytes))
  } else {
    None
  };
  let result = serde_json::json!({
    "schema_version": 1,
    "id": release.id,
    "version": release.version,
    "source": source,
    "graphs": graph_sources,
    "package_config": config_source,
    "package_config_sha256": config_sha256,
    "source_commit": source_commit,
    "manifest_sha256": digest(&fs::read(&manifest)?),
    "asset_sha256": digest(&fs::read(&archive)?),
    "asset_name": archive.file_name().and_then(|name| name.to_str()),
    "approval": preview.approval,
    "platform": platform_evidence,
    "compatibility": release.compatibility,
    "isos_version": env!("CARGO_PKG_VERSION"),
    "static_verification": "passed",
    "native_abi": native_abi,
    "publication_preflight": "deferred_to_release",
    "owner_validation": owner_validation,
    "isolated_install": installed,
    "managed_replay": managed_replay,
    "qualification_sha256": qualification_sha256,
    "qualified": qualified
  });
  config::atomic_write(&output.join("check.json"), &canonical_json(&result)?)?;
  Ok(result)
}

fn apply_qualification_graph(
  paths: &Paths,
  graph: &serde_json::Value,
) -> Result<crate::domain::graph::graph_apply::Proposal> {
  use crate::domain::graph::{graph_apply, graph_contract};

  let name = replay::qualification_name(graph)?;
  let saved = replay::qualification_graph(graph)?;
  let expected = match fs::read(paths.graph_pool_path(&name)) {
    Ok(bytes) => {
      ensure!(
        bytes == serde_json::to_vec_pretty(&saved)?,
        "qualification graph identity matches a different saved graph"
      );
      graph_contract::revision(&bytes)
    }
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
    Err(error) => return Err(error.into()),
  };
  fs::create_dir_all(&paths.config)?;
  // Each qualification graph owns its pool entry, including graphs without package config.
  paths.bind_graph(&name, &name)?;
  let applied = graph_apply::apply_new(paths, &name, saved, &expected)?;
  paths.bind_graph(&name, &name)?;
  Ok(applied)
}

fn qualification_graph_hashes(graphs: &[PathBuf]) -> Result<Vec<String>> {
  Ok(
    graphs
      .iter()
      .map(|graph| fs::read(graph).map(|bytes| digest(&bytes)))
      .collect::<std::io::Result<_>>()?,
  )
}

fn qualification_service_instances(graphs: &[PathBuf], release: &Release) -> Result<Vec<String>> {
  if replay::software_qualification(release) {
    return Ok(Vec::new());
  }
  replay::selected_service_instances(graphs, release)
}

fn qualification_replay_evidence(
  paths: &Paths,
  release: &Release,
  graphs: &[PathBuf],
  composition: Option<&replay::composition::Plan>,
) -> Result<[(&'static str, Option<serde_json::Value>); 3]> {
  let software_graphs;
  let software = if let Some(plan) = composition {
    software_graphs = graphs
      .iter()
      .zip(&plan.graphs)
      .filter(|(_, graph)| graph.role.has_software())
      .map(|(path, _)| path.clone())
      .collect::<Vec<_>>();
    &software_graphs
  } else {
    graphs
  };
  Ok([
    ("ei_replay", replay::ei_evidence(paths, release, software)?),
    (
      "eos_software_replay",
      replay::eos_software_evidence(paths, release, software)?,
    ),
    (
      "composition_replay",
      composition.map(replay::composition::Plan::evidence),
    ),
  ])
}

fn verify_qualification_replay_evidence(
  paths: &Paths,
  release: &Release,
  graphs: &[PathBuf],
  composition: Option<&replay::composition::Plan>,
  attestation: &serde_json::Value,
) -> Result<()> {
  let evidence = qualification_replay_evidence(paths, release, graphs, composition)?;
  for ((key, expected), profile) in evidence
    .into_iter()
    .zip(["EI", "EOS software", "composition"])
  {
    ensure!(
      attestation.get(key) == expected.as_ref(),
      "checked {profile} replay evidence differs from the current probes or owner build"
    );
  }
  Ok(())
}

fn prepare_candidate_config(
  paths: &Paths,
  release: &Release,
  graphs: &[PathBuf],
  file: &Path,
  composition: Option<&replay::composition::Plan>,
) -> Result<()> {
  let source = fs::read_to_string(file)?;
  let selected = if composition.is_none() {
    qualification_service_instances(graphs, release)?
  } else {
    Vec::new()
  };
  fs::create_dir_all(&paths.config)?;
  for (index, graph) in graphs.iter().enumerate() {
    let value = crate::runtime::process::normalize_source(&fs::read_to_string(graph)?)?;
    let name = replay::qualification_name(&value)?;
    paths.bind_graph(&name, &name)?;
    let saved = package_config::show(paths, &name, &release.id, &release.version)?;
    let config_types = composition.map_or(&selected, |plan| &plan.graphs[index].config_types);
    package_config::validate(&saved.descriptor, &source, config_types)?;
    package_config::save(
      paths,
      &name,
      &release.id,
      &release.version,
      &saved.revision,
      &source,
    )?;
  }
  Ok(())
}

pub fn release_checked(paths: &Paths, checked: &Path) -> Result<()> {
  ensure!(checked.is_absolute(), "--checked must be an absolute path");
  let checked = checked_root(checked)?;
  let report_path = checked_file(&checked, "check.json", false)?;
  let report: serde_json::Value = serde_json::from_slice(&read_bounded(&report_path, 65_536)?)?;
  ensure!(report["schema_version"] == 1, "unsupported check report");
  ensure!(
    report["static_verification"] == "passed",
    "static package check did not pass"
  );
  ensure!(
    matches!(
      report["native_abi"].as_str(),
      Some("passed" | "not_applicable")
    ),
    "native ABI check did not pass"
  );
  ensure!(
    report["owner_validation"] == "passed",
    "owner graph validation did not pass"
  );
  ensure!(
    report["publication_preflight"] == "deferred_to_release",
    "unsupported publication preflight state"
  );
  ensure!(
    report["managed_replay"] == "passed" && report["qualified"] == true,
    "passing managed replay cannot be verified by this IsOS build; release refused"
  );
  let stage = tempfile::Builder::new()
    .prefix("isos-checked-publication-")
    .tempdir()?;
  let manifest = publication::stage_file(
    &checked_file(&checked, "release.json", false)?,
    &stage.path().join("release.json"),
  )?;
  let record: serde_json::Value = serde_json::from_slice(&read_bounded(&manifest, 4_194_304)?)?;
  catalog::require_current_schema(&record["schema_version"])?;
  let release: Release = serde_json::from_value(record)?;
  release.validate()?;
  ensure!(
    report["id"] == release.id && report["version"] == release.version,
    "checked report package identity differs from release manifest"
  );
  ensure!(
    report["manifest_sha256"] == digest(&fs::read(&manifest)?),
    "checked release manifest changed"
  );
  let asset_name = selected_asset_name(&release)?;
  let asset = publication::stage_file(
    &checked_file(&checked, &asset_name, false)?,
    &stage.path().join(&asset_name),
  )?;
  release::verify_file(release.select_asset(&release::Platform::current())?, &asset)?;
  ensure!(
    report["asset_sha256"] == digest(&fs::read(&asset)?),
    "checked release asset changed"
  );
  let qualification_bytes = read_bounded(
    &checked_file(&checked, "qualification.json", false)?,
    qualification::attestation_limit(&release),
  )?;
  ensure!(
    report["qualification_sha256"] == digest(&qualification_bytes),
    "package qualification attestation changed"
  );
  let qualification = stage.path().join("qualification.json");
  config::atomic_write(&qualification, &qualification_bytes)?;
  fs::set_permissions(&qualification, fs::Permissions::from_mode(0o400))?;
  let attestation: serde_json::Value = serde_json::from_slice(&qualification_bytes)?;
  let expected_dependencies = qualification::read_inputs(&release, &attestation)?;
  ensure!(
    attestation["id"] == release.id
      && attestation["version"] == release.version
      && attestation["manifest_sha256"] == report["manifest_sha256"]
      && attestation["asset_sha256"] == report["asset_sha256"]
      && attestation["source_commit"] == report["source_commit"]
      && (attestation.get("platform").is_none() || attestation["platform"] == report["platform"]),
    "qualification attestation differs from checked source"
  );
  let source = report["source"]
    .as_str()
    .context("checked source path missing")?;
  let graph_paths = report["graphs"]
    .as_array()
    .context("checked graph paths missing")?;
  ensure!(!graph_paths.is_empty(), "checked graphs missing");
  let mut graphs = Vec::new();
  for (index, path) in graph_paths.iter().enumerate() {
    let path = path.as_str().context("checked graph path is invalid")?;
    graphs.push(publication::stage_file(
      Path::new(path),
      &stage.path().join(format!("graph-{index}.json")),
    )?);
  }
  let package_config_file = report["package_config"]
    .as_str()
    .map(|path| publication::stage_file(Path::new(path), &stage.path().join("package.toml")))
    .transpose()?;
  let source = checked_root(Path::new(source))?;
  let (source_commit, clean) = git_identity(&source)?;
  ensure!(
    clean && source_commit == release.source_commit && report["source_commit"] == source_commit,
    "checked source checkout changed or differs from release"
  );
  publication::verify_source_payload(&source, &release, &asset)?;
  let graph_hashes = qualification_graph_hashes(&graphs)?;
  ensure!(
    attestation["graph_sha256"] == serde_json::json!(graph_hashes),
    "checked graph changed"
  );
  let replay_hashes = (0..graphs.len())
    .map(|index| {
      payload_digest(
        &checked.join(format!("graph-{index}/managed-replay")),
        false,
      )
    })
    .collect::<Result<Vec<_>>>()?;
  ensure!(
    attestation["replay_evidence_sha256"] == serde_json::json!(replay_hashes),
    "checked replay evidence changed"
  );
  if requires_candidate_config(&release) {
    let file = package_config_file
      .as_deref()
      .context("checked package config missing")?;
    ensure!(
      attestation["package_config_sha256"] == digest(&fs::read(file)?),
      "checked package config changed"
    );
  }
  let mut binary_hashes_match =
    attestation["isos_build_sha256"] == digest(&fs::read(std::env::current_exe()?)?);
  if let Some(platform) = attestation.get("platform") {
    let host = release::Platform::current();
    binary_hashes_match &= *platform == serde_json::json!({
      "os": host.os, "arch": host.arch,
      "python_version": host.python_version, "system_profile": host.system_profile
    });
  }
  for (field, binary) in [
    ("eos_profile_sha256", "aether-profile"),
    ("eos_runtime_sha256", "aether-runtime"),
  ] {
    binary_hashes_match &= attestation[field]
      == digest(&fs::read(crate::runtime::process::core_bins::resolve(
        binary,
      )?)?);
  }
  let rerun_dir = tempfile::Builder::new()
    .prefix("isos-release-recheck-")
    .tempdir()?;
  let mut isolated = Paths {
    config: rerun_dir.path().join("config"),
    data: rerun_dir.path().join("data"),
    runtime: rerun_dir.path().join("run"),
    qualification_projection: None,
  };
  install_local(&isolated, &release, &asset)?;
  let candidate = verify(&isolated, &release.id, &release.version)?;
  let checked_store = checked.join("isolated-store");
  let checked_inputs = Paths {
    config: rerun_dir.path().join("check-input-config"),
    data: checked_store.join("data"),
    runtime: checked_store.join("run"),
    qualification_projection: None,
  };
  qualification::replay_dependencies(
    &checked_inputs,
    &mut isolated,
    candidate,
    expected_dependencies.as_ref(),
  )?;
  let composition = replay::composition::plan(&isolated, &release, &graphs)?;
  verify_qualification_replay_evidence(
    &isolated,
    &release,
    &graphs,
    composition.as_ref(),
    &attestation,
  )?;
  let gh = std::env::var("ISOS_GH").unwrap_or_else(|_| "gh".into());
  if !binary_hashes_match {
    publication::verify_published_assets(&gh, &release, &[&manifest, &asset, &qualification])
      .context("qualification binaries changed; published release proof failed")?;
  }
  if let Some(file) = &package_config_file {
    prepare_candidate_config(&isolated, &release, &graphs, file, composition.as_ref())?;
  }
  ensure!(
    matches!(
      probe_native_adapters(&isolated, &release)?,
      "passed" | "not_applicable"
    ),
    "native ABI recheck failed"
  );
  crate::domain::registry::node_library::build(&isolated)?;
  for (index, graph) in graphs.iter().enumerate() {
    let graph_value = crate::runtime::process::normalize_source(&fs::read_to_string(graph)?)?;
    if uses_managed_qualification(&release) {
      apply_qualification_graph(&isolated, &graph_value).context("fresh Apply failed")?;
    } else {
      crate::runtime::process::validate_value(&isolated, &graph_value)?;
    }
    replay::managed_replay(
      &isolated,
      &release,
      graph,
      &rerun_dir.path().join(format!("graph-{index}")),
      composition.as_ref().map(|plan| &plan.graphs[index]),
    )?;
  }
  let already_cataloged = checked_release_preflight(&release, &gh)?;
  publication::publish_checked(
    paths,
    &release,
    publication::CheckedFiles {
      manifest: &manifest,
      archive: &asset,
      qualification: &qualification,
      graphs: &graphs,
      package_config_file: package_config_file.as_deref(),
      dependency_store: &isolated,
      expected_dependencies: expected_dependencies.as_ref(),
    },
    &gh,
    already_cataloged,
  )
}

#[cfg(test)]
mod source_install_tests {
  use super::*;

  #[test]
  fn cancelled_source_build_reaps_its_process_group() {
    let cancel = std::sync::Arc::new(AtomicBool::new(false));
    let worker_cancel = std::sync::Arc::clone(&cancel);
    let started = Instant::now();
    let worker = std::thread::spawn(move || {
      run_source_build(
        Command::new("sh").arg("-c").arg("sleep 30"),
        Some(&worker_cancel),
      )
    });
    std::thread::sleep(Duration::from_millis(100));
    cancel.store(true, Ordering::SeqCst);
    assert!(
      worker
        .join()
        .unwrap()
        .unwrap_err()
        .to_string()
        .contains("cancelled")
    );
    assert!(started.elapsed() < Duration::from_secs(3));
  }

  #[test]
  fn checked_release_versions_are_canonical_patch_versions() {
    assert_eq!(checked_patch_version("0.2.0").unwrap(), 0);
    assert_eq!(checked_patch_version("0.2.17").unwrap(), 17);
    for version in [
      "0.1.1",
      "0.3.0",
      "0.2.01",
      "0.2.-1",
      "0.2.1-beta",
      "0.2.1.1",
    ] {
      assert!(checked_patch_version(version).is_err(), "{version}");
    }
  }

  #[test]
  fn extension_schema_qualification_uses_declared_abi_and_optional_configuration() {
    let mut release: Release = serde_json::from_value(serde_json::json!({
      "contract":"isos.package@v1","schema_version":"0.2.2","id":"vendor/example","kind":"component","version":"0.2.0","source_commit":"a".repeat(40),"assets":[],
      "node_contributions":{"node_types":[{"core":"ei","implementation":{"kind":"native_plugin","abi":"isos_node_v1","library":"lib/node.so"}}]}
    })).unwrap();
    assert!(uses_managed_qualification(&release));
    assert!(!requires_candidate_config(&release));
    release.schema_version = "0.2.3".into();
    assert!(uses_managed_qualification(&release));
    assert!(!requires_candidate_config(&release));
    assert_eq!(
      expected_probe_abi(&release, "lib/node.so").unwrap(),
      "isos_node_v1"
    );
    release.node_contributions.as_mut().unwrap().node_types[0]["implementation"]["abi"] =
      serde_json::json!("isos_node_v2");
    assert_eq!(
      expected_probe_abi(&release, "lib/node.so").unwrap(),
      "isos_node_v2"
    );
    release.node_contributions.as_mut().unwrap().node_types[0]["implementation"]["abi"] =
      serde_json::json!("isos_node_v3");
    assert_eq!(
      expected_probe_abi(&release, "lib/node.so").unwrap(),
      "isos_node_v3"
    );
    release.node_contributions.as_mut().unwrap().node_types[0]["implementation"]["abi"] =
      serde_json::json!("unknown");
    assert!(expected_probe_abi(&release, "lib/node.so").is_err());
    release.package_config = Some(serde_json::from_value(serde_json::json!({"descriptor":"config/form.json","descriptor_sha256":"b".repeat(64),"template":"config/default.toml","template_sha256":"c".repeat(64)})).unwrap());
    assert!(requires_candidate_config(&release));
    release.package_config = None;
    release.schema_version = "0.2.1".into();
    assert!(requires_candidate_config(&release));
    assert_eq!(
      expected_probe_abi(&release, "lib/node.so").unwrap(),
      "isos_node_v2"
    );
    release.schema_version = "0.2.0".into();
    assert!(!uses_managed_qualification(&release));
    assert_eq!(
      expected_probe_abi(&release, "lib/node.so").unwrap(),
      "isos_node_v1"
    );
  }

  #[test]
  fn dependency_library_does_not_require_node_abi() {
    let release: Release = serde_json::from_value(serde_json::json!({
      "contract":"isos.package@v1", "schema_version":"0.2.0", "id":"vendor/example",
      "kind":"component", "version":"0.2.0", "source_commit":"a".repeat(40),
      "node_contributions":{"libraries":[{"path":"lib/dependency.so","sha256":"b".repeat(64)}]},
      "assets":[{"os":std::env::consts::OS,"arch":std::env::consts::ARCH,
        "url":"https://github.com/vendor/example/releases/download/v0.2.0/bundle.tar.gz",
        "size_bytes":1,"sha256":"c".repeat(64)}]
    }))
    .unwrap();
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    assert_eq!(
      probe_native_adapters(&paths, &release).unwrap(),
      "not_applicable"
    );
  }

  #[test]
  fn checked_release_sequence_requires_next_patch() {
    let mut release: Release = serde_json::from_value(serde_json::json!({
      "contract":"isos.package@v1", "schema_version":"0.2.0", "id":"vendor/example",
      "kind":"component", "version":"0.2.2", "source_commit":"a".repeat(40),
      "source_url":"https://github.com/vendor/example",
      "release_url":"https://github.com/vendor/example/releases/tag/v0.2.2",
      "node_contributions":{},
      "assets":[{"os":std::env::consts::OS,"arch":std::env::consts::ARCH,
        "url":"https://github.com/vendor/example/releases/download/v0.2.2/bundle.tar.gz",
        "size_bytes":1,"sha256":"b".repeat(64)}]
    }))
    .unwrap();
    assert_eq!(
      checked_release_repository(&release).unwrap(),
      "vendor/example"
    );
    let tags = [
      "v0.1.1".to_owned(),
      "v0.2.0".to_owned(),
      "v0.2.1".to_owned(),
    ];
    checked_release_sequence(&release, &tags).unwrap();
    checked_release_sequence(
      &release,
      &[tags.as_slice(), &["v0.2.2".to_owned()]].concat(),
    )
    .unwrap();
    let later = [tags.as_slice(), &["v0.2.3".to_owned()]].concat();
    assert!(checked_release_sequence(&release, &later).is_err());
    release.version = "0.2.4".into();
    assert!(checked_release_sequence(&release, &tags).is_err());
    release.release_url = Some("https://github.com/vendor/example/releases/tag/v0.2.4".into());
    assert!(checked_release_repository(&release).is_ok());
    release.release_url = Some("https://github.com/vendor/example/releases/tag/v0.2.3".into());
    assert!(checked_release_repository(&release).is_err());
    release.version = "0.2.2".into();
    let directory = tempfile::tempdir().unwrap();
    let mock = directory.path().join("gh-missing");
    fs::write(&mock, b"#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&mock, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
      checked_git_tag(&release, "vendor/example", mock.to_str().unwrap())
        .unwrap_err()
        .to_string()
        .contains("missing")
    );
    let mock = directory.path().join("gh-mismatch");
    fs::write(&mock, b"#!/bin/sh\necho '{\"object\":{\"type\":\"commit\",\"sha\":\"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\"}}'\n").unwrap();
    fs::set_permissions(&mock, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
      checked_git_tag(&release, "vendor/example", mock.to_str().unwrap())
        .unwrap_err()
        .to_string()
        .contains("differs")
    );
    let mock = directory.path().join("gh-matching");
    fs::write(
      &mock,
      format!(
        "#!/bin/sh\necho '{{\"object\":{{\"type\":\"commit\",\"sha\":\"{}\"}}}}'\n",
        release.source_commit
      ),
    )
    .unwrap();
    fs::set_permissions(&mock, fs::Permissions::from_mode(0o700)).unwrap();
    checked_git_tag(&release, "vendor/example", mock.to_str().unwrap()).unwrap();
  }

  #[test]
  fn failed_source_build_publishes_no_package() {
    let root = tempfile::tempdir().unwrap();
    let checkout = root.path().join("source");
    fs::create_dir(&checkout).unwrap();
    let script = checkout.join("build.sh");
    fs::write(&script, b"#!/bin/sh\nexit 7\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let paths = Paths {
      config: root.path().join("config"),
      data: root.path().join("data"),
      runtime: root.path().join("run"),
      qualification_projection: None,
    };
    assert!(install_source(&paths, &checkout, None, None, None).is_err());
    assert!(!paths.data.join("state/packages").exists());
  }

  #[test]
  fn source_check_rejects_nested_directory_of_parent_checkout() {
    let root = tempfile::tempdir().unwrap();
    let nested = root.path().join("nested");
    fs::create_dir(&nested).unwrap();
    fs::write(nested.join("build.sh"), b"#!/bin/sh\nexit 0\n").unwrap();
    assert!(
      Command::new("git")
        .arg("-C")
        .arg(root.path())
        .arg("init")
        .arg("-q")
        .status()
        .unwrap()
        .success()
    );
    assert!(
      Command::new("git")
        .arg("-C")
        .arg(root.path())
        .args(["add", "nested/build.sh"])
        .status()
        .unwrap()
        .success()
    );
    assert!(
      Command::new("git")
        .arg("-C")
        .arg(root.path())
        .args([
          "-c",
          "user.name=Test",
          "-c",
          "user.email=test@example.invalid",
          "commit",
          "-qm",
          "fixture"
        ])
        .status()
        .unwrap()
        .success()
    );
    assert!(
      git_identity(&nested)
        .unwrap_err()
        .to_string()
        .contains("Git checkout root")
    );
  }

  #[test]
  fn release_rejects_unqualified_check_before_publication() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
      root.path().join("check.json"),
      br#"{"schema_version":1,"static_verification":"passed","native_abi":"passed","owner_validation":"passed","publication_preflight":"deferred_to_release","qualified":true,"managed_replay":"passed"}"#,
    )
    .unwrap();
    let paths = Paths {
      config: root.path().join("config"),
      data: root.path().join("data"),
      runtime: root.path().join("run"),
      qualification_projection: None,
    };
    assert!(release_checked(&paths, root.path()).is_err());
  }

  #[test]
  fn checked_publication_rejects_a_retired_manifest_before_reading_assets() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
      root.path().join("check.json"),
      br#"{"schema_version":1,"static_verification":"passed","native_abi":"passed","owner_validation":"passed","publication_preflight":"deferred_to_release","qualified":true,"managed_replay":"passed"}"#,
    )
    .unwrap();
    let paths = Paths {
      config: root.path().join("config"),
      data: root.path().join("data"),
      runtime: root.path().join("run"),
      qualification_projection: None,
    };
    for schema in [serde_json::json!("0.2.3"), serde_json::json!(4)] {
      fs::write(
        root.path().join("release.json"),
        serde_json::to_vec(&serde_json::json!({
          "contract":"isos.package@v1", "schema_version":schema,
          "id":"vendor/sample", "kind":"component", "version":"0.2.8",
          "source_commit":"a".repeat(40), "node_contributions":{},
          "assets":[{
            "os":"linux", "arch":"x86_64", "size_bytes":1, "sha256":"b".repeat(64),
            "url":"https://github.com/vendor/sample/releases/download/v0.2.8/asset.tar.gz"
          }]
        }))
        .unwrap(),
      )
      .unwrap();
      let error = release_checked(&paths, root.path()).unwrap_err();
      assert!(
        error.to_string().contains("PACKAGE_SCHEMA_RETIRED"),
        "{error:#}"
      );
      assert!(error.to_string().contains(release::UUID_DEPENDENCY_SCHEMA));
    }
  }

  #[test]
  fn download_approval_changes_with_selected_asset() {
    let mut release: Release = serde_json::from_value(serde_json::json!({
      "contract":"isos.package@v1", "schema_version":"0.2.0", "id":"vendor/sample",
      "kind":"component", "version":"0.2.0", "source_commit":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "node_contributions":{},
      "assets":[{"os":std::env::consts::OS,"arch":std::env::consts::ARCH,
        "url":"https://github.com/vendor/sample/releases/download/v0.2.0/asset.tar.gz",
        "size_bytes":10,"sha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}]
    })).unwrap();
    let first = download_preview(&release).unwrap();
    assert_eq!(first.trust, "approved_catalog");
    assert_eq!(selected_asset_name(&release).unwrap(), "asset.tar.gz");
    release.assets[0].name = Some("different.tar.gz".into());
    assert!(selected_asset_name(&release).is_err());
    release.assets[0].name = None;
    release.assets[0].size_bytes += 1;
    let changed = download_preview(&release).unwrap();
    assert_ne!(first.approval, changed.approval);
    let root = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: root.path().join("config"),
      data: root.path().join("data"),
      runtime: root.path().join("run"),
      qualification_projection: None,
    };
    assert!(install_approved(&paths, &release, &first.approval).is_err());
    assert!(!paths.data.join("state/packages").exists());
  }
}

pub fn link_with_manifest(
  paths: &Paths,
  id: &str,
  version: &str,
  source: &Path,
  manifest: Option<&Path>,
) -> Result<PathBuf> {
  let _lock = Lock::take(paths)?;
  let _store_lock = crate::domain::profiles::StoreLock::take(paths)?;
  let source = if source.is_absolute() {
    source.to_path_buf()
  } else {
    std::env::current_dir()?.join(source)
  };
  let source = checked_root(&source).map_err(|error| {
    failure(
      id,
      version,
      if error.to_string().contains("symlink") {
        "package_unsafe_path"
      } else {
        "package_missing_file"
      },
      "payload",
    )
  })?;
  let discovered = source.join("release.json");
  let manifest = manifest
    .or_else(|| {
      fs::symlink_metadata(&discovered)
        .is_ok()
        .then_some(discovered.as_path())
    })
    .ok_or_else(|| failure(id, version, "unsupported_package_contract", "manifest"))?;
  let release = checked_manifest_path(manifest)
    .and_then(|path| read_manifest(&path))
    .map_err(|error| {
      failure(
        id,
        version,
        if error.to_string().contains("unsupported_package_contract")
          || error.to_string().contains("unsupported package contract")
        {
          "unsupported_package_contract"
        } else if error.to_string().contains("symlink") {
          "package_unsafe_path"
        } else {
          "package_invalid_manifest"
        },
        "manifest",
      )
    })?;
  if release.id != id || release.version != version {
    return Err(failure(id, version, "package_invalid_manifest", "manifest"));
  }
  release
    .select_asset(&release::Platform::current())
    .map_err(|error| platform_failure(id, version, error))?;
  let target = package_path(paths, id, version)?;
  if target.exists() {
    return Err(failure(id, version, "package_version_exists", "admission"));
  }
  fs::create_dir_all(target.parent().unwrap())?;
  let staging_guard = tempfile::Builder::new()
    .prefix(".package-stage-")
    .tempdir_in(target.parent().unwrap())?;
  let staging = staging_guard.path();
  let result = (|| -> Result<()> {
    let package_uuid = validate_payload(&source, &release)
      .map_err(|error| descriptor_failure(id, version, &error))?;
    let tree = payload_digest(&source, false)
      .map_err(|_| failure(id, version, "package_unsafe_path", "payload"))?;
    let release_bytes = canonical_json(&release)?;
    let sidecar = sidecar_bytes(&release)?;
    let receipt = Receipt {
      center: None,
      schema_version: 2,
      id: id.into(),
      version: version.into(),
      source_commit: Some(release.source_commit),
      asset_sha256: None,
      local_link: Some(source),
      source_checkout: None,
      source_kind: Some("local_link".into()),
      release_sha256: Some(digest(&release_bytes)),
      payload_sha256: Some(tree),
      sidecar_sha256: sidecar.as_ref().map(|bytes| digest(bytes)),
      historical_attestation_sha256: None,
      package_uuid,
      dependency_aliases: BTreeMap::new(),
    };
    config::atomic_write(&staging.join("receipt.json"), &canonical_json(&receipt)?)?;
    config::atomic_write(&staging.join("release.json"), &release_bytes)?;
    if let Some(bytes) = sidecar {
      config::atomic_write(&staging.join("node-types.json"), &bytes)?;
    }
    for name in ["receipt.json", "release.json", "node-types.json"] {
      let path = staging.join(name);
      if path.exists() {
        fs::File::open(path)?.sync_all()?;
      }
    }
    fs::File::open(staging)?.sync_all()?;
    fs::rename(staging, &target)?;
    fs::File::open(target.parent().unwrap())?.sync_all()?;
    Ok(())
  })();
  result?;
  Ok(target)
}

pub(crate) struct NodeLibraryInputs {
  pub sidecars: Vec<(PathBuf, Option<String>)>,
  pub graph_packages: BTreeMap<String, serde_json::Value>,
}

/// Build the declarations and exact package profiles for saved graph revisions.
pub(crate) fn node_library_inputs(paths: &Paths) -> Result<NodeLibraryInputs> {
  use crate::domain::graph::{generated, graph_apply, graph_contract, requirements};

  let mut graph_packages = BTreeMap::new();

  let sidecars = |packages: Vec<VerifiedPackage>| {
    let mut slots = BTreeMap::new();
    for package in packages {
      let uuid = package.store_uuid().map(str::to_owned);
      if let Some(path) = package.sidecar {
        slots.insert((package.release.id, package.release.version, uuid), path);
      }
    }
    slots
      .into_iter()
      .map(|((_, _, uuid), path)| (path, uuid))
      .collect()
  };
  if let Some(projection) = &paths.qualification_projection {
    return Ok(NodeLibraryInputs {
      sidecars: sidecars(projection.node_library_packages(paths)?),
      graph_packages,
    });
  }
  let mut verified = if let Some(selected) = crate::domain::profiles::selected_uuid_packages(paths)?
  {
    selected
  } else {
    list(paths)?
      .into_iter()
      .filter(|receipt| {
        crate::domain::profiles::ensure_selected(paths, &receipt.id, &receipt.version).is_ok()
      })
      .filter_map(|receipt| verify(paths, &receipt.id, &receipt.version).ok())
      .collect()
  };
  let pool = paths.config.join("graph-pool");
  match fs::read_dir(pool) {
    Ok(entries) => {
      let mut checked = BTreeSet::new();
      for entry in entries {
        let entry = entry?;
        let file = entry.file_name();
        let Some(name) = file
          .to_str()
          .and_then(|file| file.strip_suffix(".nodes.json"))
        else {
          continue;
        };
        let Ok(bytes) = graph_apply::read_pool(paths, name) else {
          continue;
        };
        let Ok(graph) = graph_contract::parse(&bytes) else {
          continue;
        };
        if requirements::check_isos(&graph.value, env!("CARGO_PKG_VERSION")).is_ok()
          && let Ok(closure) = resolve_verified_graph_packages(paths, &graph.value)
        {
          let packages: Vec<_> = closure.into_iter().map(|(_, package)| package).collect();
          graph_packages.insert(
            graph.revision,
            serde_json::to_value(generated::package_inventory(&packages)?)?,
          );
          verified.extend(packages);
          continue;
        }
        // Keep verified UUID declarations visible for drafts with missing dependencies.
        let Ok(Some(bindings)) = requirements::uuid_store_bindings(&graph.value) else {
          continue;
        };
        for (id, binding) in bindings {
          let key = (id.clone(), binding.version.clone(), binding.uuid.clone());
          if checked.contains(&key) {
            continue;
          }
          if let Ok(package) =
            requirements::verify_graph_pin(paths, &graph.value, &id, &binding.version)
            && package.store_uuid() == Some(binding.uuid.as_str())
          {
            checked.insert(key);
            verified.push(package);
          }
        }
      }
    }
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
    Err(error) => return Err(error).context("list saved graphs for the node library"),
  }
  Ok(NodeLibraryInputs {
    sidecars: sidecars(verified),
    graph_packages,
  })
}

pub fn node_type_sidecars_for_graph(
  paths: &Paths,
  graph: &serde_json::Value,
) -> Result<Vec<PathBuf>> {
  Ok(
    verify_graph_packages(paths, graph)?
      .into_iter()
      .filter_map(|package| package.sidecar)
      .collect(),
  )
}

/// Resolve the complete installed dependency closure without granting graph wiring.
#[cfg(test)]
pub fn required_pins(paths: &Paths, graph: &serde_json::Value) -> Result<Vec<PackagePin>> {
  Ok(
    resolve_verified_graph_packages(paths, graph)?
      .into_iter()
      .map(|(pin, _)| pin)
      .collect(),
  )
}

// Retain each verified handle while traversing dependencies so shared packages
// are verified once, including when they are also direct graph references.
fn resolve_graph_packages<P: std::borrow::Borrow<VerifiedPackage>>(
  graph: &serde_json::Value,
  load: impl FnMut(&PackagePin) -> Result<P>,
) -> Result<Vec<(PackagePin, P)>> {
  let selected = resolve_installed_packages(collect_pins(graph)?, load)?;
  crate::domain::graph::requirements::check_package_lineage(graph, &selected)?;
  Ok(selected)
}

fn resolve_installed_dependencies(
  paths: &Paths,
  candidate: VerifiedPackage,
) -> Result<Vec<VerifiedPackage>> {
  resolve_candidate_dependencies(candidate, |pin| {
    verify(paths, &pin.id, &pin.version)
      .with_context(|| format!("verify qualification dependency {}@{}", pin.id, pin.version))
  })
}

fn resolve_candidate_dependencies(
  candidate: VerifiedPackage,
  mut load: impl FnMut(&PackagePin) -> Result<VerifiedPackage>,
) -> Result<Vec<VerifiedPackage>> {
  let root = PackagePin {
    id: candidate.release.id.clone(),
    version: candidate.release.version.clone(),
    path: String::new(),
  };
  let mut candidate = Some(candidate);
  let closure = resolve_installed_packages([root.clone()], |pin| {
    if pin.id == root.id {
      return candidate
        .take()
        .context("qualification candidate was visited twice");
    }
    load(pin)
  })?;
  Ok(
    closure
      .into_iter()
      .filter_map(|(pin, package)| (pin.id != root.id).then_some(package))
      .collect(),
  )
}

pub(crate) fn resolve_installed_packages<P: std::borrow::Borrow<VerifiedPackage>>(
  roots: impl IntoIterator<Item = PackagePin>,
  mut load: impl FnMut(&PackagePin) -> Result<P>,
) -> Result<Vec<(PackagePin, P)>> {
  fn visit<P: std::borrow::Borrow<VerifiedPackage>>(
    pin: PackagePin,
    expected_uuid: Option<&str>,
    load: &mut impl FnMut(&PackagePin) -> Result<P>,
    selected: &mut BTreeMap<String, (PackagePin, P)>,
    visiting: &mut BTreeSet<String>,
  ) -> Result<()> {
    if let Some((previous, package)) = selected.get(&pin.id) {
      ensure!(
        previous.version == pin.version,
        "conflicting package versions for {}: {} and {}",
        pin.id,
        previous.version,
        pin.version
      );
      return lineage::require_dependency_uuid(
        &pin.id,
        &pin.version,
        expected_uuid,
        package.borrow().receipt.package_uuid.as_deref(),
      );
    }
    ensure!(
      !visiting.contains(&pin.id),
      "package dependency cycle at {}",
      pin.id
    );
    ensure!(
      selected.len() + visiting.len() < MAX_DEPENDENCY_CLOSURE,
      "dependency closure exceeds {MAX_DEPENDENCY_CLOSURE} packages"
    );
    visiting.insert(pin.id.clone());
    let package = load(&pin).map_err(|error| match error.downcast::<PackageFailure>() {
      Ok(failure) => anyhow::Error::new(failure.at(pin.path.clone())),
      Err(error) => error,
    })?;
    lineage::require_dependency_uuid(
      &pin.id,
      &pin.version,
      expected_uuid,
      package.borrow().receipt.package_uuid.as_deref(),
    )?;
    let verified = package.borrow();
    for dependency in &verified.release.dependencies {
      visit(
        PackagePin {
          id: verified.receipt.dependency_name(&dependency.id).to_owned(),
          version: dependency.version.clone(),
          path: pin.path.clone(),
        },
        dependency.uuid.as_deref(),
        load,
        selected,
        visiting,
      )?;
    }
    visiting.remove(&pin.id);
    selected.insert(pin.id.clone(), (pin, package));
    Ok(())
  }
  let mut selected = BTreeMap::new();
  let mut visiting = BTreeSet::new();
  for pin in roots {
    visit(pin, None, &mut load, &mut selected, &mut visiting)?;
  }
  let selected: Vec<_> = selected.into_values().collect();
  lineage::verify_dependency_closure(selected.iter().map(|(_, package)| {
    let package = package.borrow();
    (&package.release, package.receipt.package_uuid.as_deref())
  }))?;
  Ok(selected)
}

/// Select an owner projection from this request's verified package closure.
/// This does not re-read payloads or provide verification across requests.
pub(crate) fn selected_graph_packages<'a>(
  graph: &serde_json::Value,
  verified: &'a [VerifiedPackage],
) -> Result<Vec<&'a VerifiedPackage>> {
  let available: BTreeMap<_, _> = verified
    .iter()
    .map(|package| {
      (
        (
          package.release.id.as_str(),
          package.release.version.as_str(),
        ),
        package,
      )
    })
    .collect();
  Ok(
    resolve_graph_packages(graph, |pin| {
      available
        .get(&(pin.id.as_str(), pin.version.as_str()))
        .copied()
        .ok_or_else(|| failure(&pin.id, &pin.version, "package_missing_file", "manifest"))
    })?
    .into_iter()
    .map(|(_, package)| package)
    .collect(),
  )
}

/// Resolve an authored UUID selection without consulting a Center or named slot.
pub(crate) fn resolve_verified_graph_packages(
  paths: &Paths,
  graph: &serde_json::Value,
) -> Result<Vec<(PackagePin, VerifiedPackage)>> {
  let bindings = crate::domain::graph::requirements::uuid_store_bindings(graph)?;
  resolve_graph_packages(graph, |pin| match &bindings {
    Some(bindings) => {
      let binding = bindings
        .get(&pin.id)
        .with_context(|| format!("{} has no UUID store binding", pin.id))?;
      let package = identity_store::verify(paths, &binding.uuid, &pin.version)?;
      ensure!(
        package.release.id == pin.id,
        "UUID slot does not contain the bound manifest {}",
        pin.id
      );
      Ok(package)
    }
    None => verify(paths, &pin.id, &pin.version),
  })
}

/// Admit a new UUID graph binding using one authenticated index snapshot.
pub(crate) fn verify_graph_from_uuid_store(
  paths: &Paths,
  graph: &serde_json::Value,
  source: &str,
) -> Result<Vec<VerifiedPackage>> {
  let index = catalog_index::for_install(paths, source)?;
  let packages = resolve_graph_packages(graph, |pin| {
    let release = index.resolve_for_uuid_store(&pin.id, &pin.version)?;
    plan::signed_slot(paths, &index.origin, &release, true)?.with_context(|| {
      format!(
        "install {}@{} in the UUID store before binding",
        pin.id, pin.version
      )
    })
  })?;
  Ok(packages.into_iter().map(|(_, package)| package).collect())
}

pub fn verify_graph_packages(
  paths: &Paths,
  graph: &serde_json::Value,
) -> Result<Vec<VerifiedPackage>> {
  let selected = resolve_verified_graph_packages(paths, graph)?;
  crate::domain::profiles::check_graph_pins(paths, &selected)?;
  Ok(selected.into_iter().map(|(_, package)| package).collect())
}

pub(crate) fn verify_deployment_packages(
  paths: &Paths,
  deployment: &str,
  graph: &serde_json::Value,
) -> Result<Vec<VerifiedPackage>> {
  crate::runtime::process::validate_deployment_name(deployment)?;
  let selected = resolve_verified_graph_packages(paths, graph)?;
  crate::domain::profiles::check_graph_pins_except(paths, &selected, Some(deployment))?;
  Ok(selected.into_iter().map(|(_, package)| package).collect())
}

pub fn list(paths: &Paths) -> Result<Vec<Receipt>> {
  let base = crate::domain::profiles::store(paths)?;
  if !base.exists() {
    return Ok(Vec::new());
  }
  let mut receipts: Vec<Receipt> = Vec::new();
  for ns in fs::read_dir(base)? {
    let ns = ns?;
    if ns.file_name().to_string_lossy().starts_with('.') {
      continue;
    }
    for name in fs::read_dir(ns.path())? {
      for version in fs::read_dir(name?.path())? {
        let path = version?.path().join("receipt.json");
        if path.is_file()
          && let Ok(receipt) = read_bounded(&path, 65_536)
            .and_then(|bytes| serde_json::from_slice(&bytes).map_err(Into::into))
        {
          receipts.push(receipt);
        }
      }
    }
  }
  receipts.sort_by(|a, b| (&a.id, &a.version).cmp(&(&b.id, &b.version)));
  Ok(receipts)
}

pub fn listing(paths: &Paths) -> Result<Vec<serde_json::Value>> {
  let base = crate::domain::profiles::store(paths)?;
  if !base.exists() {
    return Ok(Vec::new());
  }
  let mut rows = Vec::new();
  for namespace in fs::read_dir(base)? {
    let namespace = namespace?;
    if namespace.file_name().to_string_lossy().starts_with('.') {
      continue;
    }
    for name in fs::read_dir(namespace.path())? {
      let name = name?;
      for version in fs::read_dir(name.path())? {
        let version = version?;
        let id = format!(
          "{}/{}",
          namespace.file_name().to_string_lossy(),
          name.file_name().to_string_lossy()
        );
        let version = version.file_name().to_string_lossy().into_owned();
        if validate_identity(&id, &version).is_err() {
          continue;
        }
        let receipt = read_bounded(
          &package_path(paths, &id, &version)?.join("receipt.json"),
          65_536,
        )
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Receipt>(&bytes).ok());
        let checked = verify(paths, &id, &version);
        let mut row = receipt
          .as_ref()
          .and_then(|receipt| serde_json::to_value(receipt).ok())
          .unwrap_or_else(|| serde_json::json!({"id":id,"version":version}));
        if let Some(uuid) = checked
          .as_ref()
          .ok()
          .and_then(|package| package.receipt.package_uuid.as_deref())
        {
          row["package_uuid"] = serde_json::json!(uuid);
        } else if let Some(row) = row.as_object_mut() {
          row.remove("package_uuid");
        }
        row["available"] = serde_json::json!(checked.is_ok());
        row["configurable"] = serde_json::json!(
          checked
            .as_ref()
            .is_ok_and(|package| package.release.package_config.is_some())
        );
        row["status"] = serde_json::json!(if checked.is_ok() {
          "verified"
        } else {
          "unavailable"
        });
        row["reason"] = if checked.is_ok() {
          serde_json::Value::Null
        } else {
          serde_json::json!(format!("Reinstall or relink {id}@{version}"))
        };
        rows.push(row);
      }
    }
  }
  rows.sort_by(|a, b| {
    (a["id"].as_str(), a["version"].as_str()).cmp(&(b["id"].as_str(), b["version"].as_str()))
  });
  Ok(rows)
}

#[cfg(test)]
mod adapter_library_tests {
  use super::*;
  use std::os::unix::fs::symlink;

  fn release(hash: &str) -> Release {
    serde_json::from_value(serde_json::json!({
            "contract":"isos.package@v1","schema_version":"0.2.0", "id": "vendor/devices", "kind": "backend", "version": "2.0.0",
            "source_commit": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "node_contributions":{}, "adapters": [{"family": "vendor-base", "library": "lib/base.so", "sha256": hash}],
            "assets": [{"os": "linux", "arch": "x86_64", "url": "https://github.com/vendor/devices/releases/download/v2.0.0/devices.tar.gz", "size_bytes": 1, "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}]
        })).unwrap()
  }

  #[test]
  fn link_verifies_adapter_library_before_writing_receipt() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    fs::create_dir_all(source.join("lib")).unwrap();
    fs::write(source.join("lib/base.so"), b"adapter-v1").unwrap();
    let hash = hex::encode(Sha256::digest(b"adapter-v1"));
    let release = release(&hash);
    fs::write(
      source.join("release.json"),
      serde_json::to_vec(&release).unwrap(),
    )
    .unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("runtime"),
      qualification_projection: None,
    };
    let target = link_with_manifest(&paths, "vendor/devices", "2.0.0", &source, None).unwrap();
    assert!(target.join("receipt.json").is_file());
    let (path, actual) =
      verified_adapter_library(&paths, "vendor/devices", "2.0.0", "vendor-base").unwrap();
    assert_eq!(path, source.join("lib/base.so"));
    assert_eq!(actual, hash);
    fs::write(source.join("lib/base.so"), b"changed").unwrap();
    assert!(verified_adapter_library(&paths, "vendor/devices", "2.0.0", "vendor-base").is_err());
  }

  #[test]
  fn link_rejects_missing_changed_and_escaped_libraries() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    fs::create_dir_all(source.join("lib")).unwrap();
    let hash = hex::encode(Sha256::digest(b"adapter-v1"));
    let release = release(&hash);
    fs::write(
      source.join("release.json"),
      serde_json::to_vec(&release).unwrap(),
    )
    .unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("runtime"),
      qualification_projection: None,
    };
    assert!(link_with_manifest(&paths, "vendor/devices", "2.0.0", &source, None).is_err());
    assert!(
      !package_path(&paths, "vendor/devices", "2.0.0")
        .unwrap()
        .exists()
    );
    fs::write(source.join("lib/base.so"), b"wrong").unwrap();
    assert!(link_with_manifest(&paths, "vendor/devices", "2.0.0", &source, None).is_err());
    fs::remove_file(source.join("lib/base.so")).unwrap();
    fs::write(temp.path().join("outside.so"), b"adapter-v1").unwrap();
    symlink(temp.path().join("outside.so"), source.join("lib/base.so")).unwrap();
    assert!(link_with_manifest(&paths, "vendor/devices", "2.0.0", &source, None).is_err());
    assert!(
      !package_path(&paths, "vendor/devices", "2.0.0")
        .unwrap()
        .exists()
    );
  }
}

#[cfg(test)]
mod verification_tests {
  use super::*;
  use std::os::unix::fs::symlink;

  fn fixture() -> (tempfile::TempDir, Paths, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let source = temp.path().join("bundle");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("payload.bin"), b"original").unwrap();
    let platform = release::Platform::current();
    let release = serde_json::json!({"contract":"isos.package@v1","schema_version":"0.2.0","id":"test/verified","kind":"skill","version":"0.1.1",
            "source_commit":"a".repeat(40),"node_contributions":{"node_types":[],"safety_adapters":[],"adapter_families":[],"data_types":[],"node_sets":[]},
            "assets":[{"os":platform.os,"arch":platform.arch,"url":"https://github.com/test/verified/releases/download/v0.1.1/bundle.tar.gz","size_bytes":1,"sha256":"b".repeat(64)}]});
    fs::write(
      source.join("release.json"),
      serde_json::to_vec(&release).unwrap(),
    )
    .unwrap();
    (temp, paths, source)
  }

  fn graph_with_packages(pins: &[(&str, &str)]) -> serde_json::Value {
    let nodes: serde_json::Map<String, serde_json::Value> = pins
      .iter()
      .enumerate()
      .map(|(index, (id, version))| {
        (
          format!("node{index}"),
          serde_json::json!({"package":{"id":id,"version":version}}),
        )
      })
      .collect();
    serde_json::json!({"cores":{"ei":{"layers":{"process":{"groups":{"custom":{"nodes":nodes}}}}}}})
  }

  #[test]
  fn reviewed_uninstall_binds_exact_receipt_bytes_and_preserves_linked_payload() {
    use removal::{UninstallError, preview_uninstall, uninstall_reviewed};

    let (_temp, paths, source) = fixture();
    let (id, version) = ("test/verified", "0.1.1");
    let slot = link_with_manifest(&paths, id, version, &source, None).unwrap();
    let first =
      serde_json::to_value(preview_uninstall(&paths, id, version, None).unwrap()).unwrap();
    assert!(first.get("package_uuid").is_none());
    let approval = first["approval"].as_str().unwrap();

    let receipt = slot.join("receipt.json");
    let mut bytes = fs::read(&receipt).unwrap();
    bytes.push(b'\n');
    fs::write(receipt, bytes).unwrap();
    assert!(matches!(
      uninstall_reviewed(&paths, id, version, None, approval),
      Err(UninstallError::StaleApproval)
    ));
    assert!(slot.is_dir());

    let second =
      serde_json::to_value(preview_uninstall(&paths, id, version, None).unwrap()).unwrap();
    assert_ne!(first["receipt_sha256"], second["receipt_sha256"]);
    uninstall_reviewed(
      &paths,
      id,
      version,
      None,
      second["approval"].as_str().unwrap(),
    )
    .unwrap();
    assert!(!slot.exists());
    assert_eq!(fs::read(source.join("payload.bin")).unwrap(), b"original");
    assert!(matches!(
      preview_uninstall(&paths, id, version, None),
      Err(UninstallError::NotInstalled)
    ));
  }

  #[test]
  fn graph_closure_loads_shared_transitive_packages_once_and_selects_without_io() {
    let mut fixtures = Vec::new();
    let mut verified = Vec::new();
    for id in [
      "test/root",
      "test/second",
      "test/shared",
      "test/leaf",
      "test/unselected",
    ] {
      let (temp, paths, source) = fixture();
      link_with_manifest(&paths, "test/verified", "0.1.1", &source, None).unwrap();
      let mut package = verify(&paths, "test/verified", "0.1.1").unwrap();
      package.release.id = id.into();
      verified.push(package);
      fixtures.push(temp);
    }
    for (index, dependency) in [(0, "test/shared"), (1, "test/shared"), (2, "test/leaf")] {
      verified[index].release.dependencies =
        serde_json::from_value(serde_json::json!([{"id":dependency,"version":"0.1.1"}])).unwrap();
    }
    let graph = graph_with_packages(&[
      ("test/root", "0.1.1"),
      ("test/second", "0.1.1"),
      ("test/shared", "0.1.1"),
    ]);
    let mut calls = BTreeMap::new();
    let resolved = resolve_graph_packages(&graph, |pin| {
      *calls.entry(pin.id.clone()).or_insert(0) += 1;
      Ok(
        verified
          .iter()
          .find(|package| package.release.id == pin.id)
          .unwrap(),
      )
    })
    .unwrap();
    assert_eq!(resolved.len(), 4);
    assert_eq!(calls.len(), 4);
    assert!(calls.values().all(|count| *count == 1));
    drop(resolved);
    let uuid = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
    verified[2].receipt.package_uuid = Some(uuid.into());
    verified[1].release.dependencies[0].uuid = Some("17ed24c7-fa43-49d5-9de4-90a74915966b".into());
    assert!(
      selected_graph_packages(&graph, &verified)
        .unwrap_err()
        .to_string()
        .contains("test/shared@0.1.1 requires UUID")
    );
    verified[1].release.dependencies[0].uuid = Some(uuid.into());
    // The handle selection is request-local: even missing payload files cause
    // no filesystem reads. A later verification must still reject tampering.
    drop(fixtures);
    let selected =
      selected_graph_packages(&graph_with_packages(&[("test/root", "0.1.1")]), &verified).unwrap();
    assert_eq!(
      selected
        .iter()
        .map(|package| package.release.id.as_str())
        .collect::<Vec<_>>(),
      ["test/leaf", "test/root", "test/shared"]
    );
    // Owner-local projections can reuse the same node ID while selecting
    // distinct packages. Neither projection inherits the other's root.
    let second =
      selected_graph_packages(&graph_with_packages(&[("test/second", "0.1.1")]), &verified)
        .unwrap();
    assert_eq!(
      second
        .iter()
        .map(|package| package.release.id.as_str())
        .collect::<Vec<_>>(),
      ["test/leaf", "test/second", "test/shared"]
    );
    let conflict = graph_with_packages(&[("test/root", "0.1.1"), ("test/shared", "2.0.0")]);
    assert!(
      selected_graph_packages(&conflict, &verified)
        .unwrap_err()
        .to_string()
        .contains("conflicting")
    );
    verified[3].release.dependencies =
      serde_json::from_value(serde_json::json!([{"id":"test/root","version":"0.1.1"}])).unwrap();
    assert!(
      selected_graph_packages(&graph, &verified)
        .unwrap_err()
        .to_string()
        .contains("cycle")
    );
  }

  #[test]
  fn graph_closure_missing_dependency_preserves_referencing_node_path() {
    let (_temp, paths, source) = fixture();
    link_with_manifest(&paths, "test/verified", "0.1.1", &source, None).unwrap();
    let mut package = verify(&paths, "test/verified", "0.1.1").unwrap();
    package.release.dependencies =
      serde_json::from_value(serde_json::json!([{"id":"test/missing","version":"1.0.0"}])).unwrap();
    let graph = graph_with_packages(&[("test/verified", "0.1.1")]);
    let expected = collect_pins(&graph).unwrap()[0].path.clone();
    let error = selected_graph_packages(&graph, &[package]).unwrap_err();
    let failure = error.downcast_ref::<PackageFailure>().unwrap();
    assert_eq!(failure.id, "test/missing");
    assert_eq!(failure.path, expected);
  }

  #[test]
  fn installed_dependency_closure_verifies_missing_conflicts_cycles_and_removal() {
    let (temp, paths, source) = fixture();
    let mut value: serde_json::Value =
      serde_json::from_slice(&fs::read(source.join("release.json")).unwrap()).unwrap();
    value["schema_version"] = serde_json::json!("0.2.3");
    value["dependencies"] = serde_json::json!([{"id":"test/dependency","version":"1.0.0"}]);
    fs::write(
      source.join("release.json"),
      serde_json::to_vec(&value).unwrap(),
    )
    .unwrap();
    link_with_manifest(&paths, "test/verified", "0.1.1", &source, None).unwrap();
    let graph = serde_json::json!({"cores":{"ei":{"layers":{"process":{"groups":{"custom":{"nodes":{"one":{"package":{"id":"test/verified","version":"0.1.1"}}}}}}}}}});
    assert!(required_pins(&paths, &graph).is_err());
    let dependency = temp.path().join("dependency");
    fs::create_dir(&dependency).unwrap();
    value["id"] = serde_json::json!("test/dependency");
    value["version"] = serde_json::json!("1.0.0");
    value["dependencies"] = serde_json::json!([]);
    fs::write(
      dependency.join("release.json"),
      serde_json::to_vec(&value).unwrap(),
    )
    .unwrap();
    link_with_manifest(&paths, "test/dependency", "1.0.0", &dependency, None).unwrap();
    let pins = required_pins(&paths, &graph).unwrap();
    assert_eq!(pins.len(), 2);
    assert_eq!(verify_graph_packages(&paths, &graph).unwrap().len(), 2);
    let profile = crate::domain::profiles::Profile {
      name: "dependency-test".into(),
      home: temp.path().to_owned(),
      store: crate::domain::profiles::store(&paths).unwrap(),
    };
    config::atomic_write(
      &paths.config.join("profile.json"),
      &serde_json::to_vec(&profile).unwrap(),
    )
    .unwrap();
    config::atomic_write(&paths.config.join("package-selections.json"), b"{}").unwrap();
    crate::domain::profiles::commit(&paths, &graph).unwrap();
    let selected = crate::domain::profiles::selections(&paths)
      .unwrap()
      .unwrap();
    assert_eq!(selected["test/verified"], "0.1.1");
    assert_eq!(selected["test/dependency"], "1.0.0");
    config::atomic_write(
      &paths.config.join("package-selections.json"),
      br#"{"test/verified":"0.1.1"}"#,
    )
    .unwrap();
    assert!(crate::domain::packages::verify_graph_packages(&paths, &graph).is_err());
    crate::domain::profiles::commit(&paths, &graph).unwrap();

    assert!(
      remove(&paths, "test/dependency", "1.0.0")
        .unwrap_err()
        .to_string()
        .contains("required by")
    );
    let second_dependency = temp.path().join("dependency-v2");
    fs::create_dir(&second_dependency).unwrap();
    value["version"] = serde_json::json!("2.0.0");
    fs::write(
      second_dependency.join("release.json"),
      serde_json::to_vec(&value).unwrap(),
    )
    .unwrap();
    link_with_manifest(&paths, "test/dependency", "2.0.0", &second_dependency, None).unwrap();
    value["version"] = serde_json::json!("1.0.0");
    let mut conflicting = graph.clone();
    conflicting["cores"]["ei"]["layers"]["process"]["groups"]["custom"]["nodes"]["two"] =
      serde_json::json!({"package":{"id":"test/dependency","version":"2.0.0"}});
    assert!(
      required_pins(&paths, &conflicting)
        .unwrap_err()
        .to_string()
        .contains("conflicting")
    );
    value["dependencies"] = serde_json::json!([{"id":"test/verified","version":"0.1.1"}]);
    fs::write(
      dependency.join("release.json"),
      serde_json::to_vec(&value).unwrap(),
    )
    .unwrap();
    // Relink updates this explicit local candidate after its authored bytes change.
    let store = package_path(&paths, "test/dependency", "1.0.0").unwrap();
    fs::remove_dir_all(store).unwrap();
    link_with_manifest(&paths, "test/dependency", "1.0.0", &dependency, None).unwrap();
    assert!(
      required_pins(&paths, &graph)
        .unwrap_err()
        .to_string()
        .contains("cycle")
    );
  }

  #[test]
  fn source_selector_builds_disk_contents_without_git_and_preserves_failed_candidate() {
    let (_temp, paths, source) = fixture();
    let script = source.join("build.sh");
    fs::write(
      &script,
      r#"#!/usr/bin/env python3
import hashlib, json, pathlib, sys, tarfile
assert sys.argv[1] == '--output' and len(sys.argv) == 3
output = pathlib.Path(sys.argv[2])
manifest = json.loads(pathlib.Path('release.json').read_text())
archive = output / 'bundle.tar.gz'
with tarfile.open(archive, 'w:gz') as bundle:
    bundle.add('payload.bin', arcname='payload.bin')
manifest['assets'][0]['size_bytes'] = archive.stat().st_size
manifest['assets'][0]['sha256'] = hashlib.sha256(archive.read_bytes()).hexdigest()
(output / 'release.json').write_text(json.dumps(manifest))
"#,
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let (release, installed) =
      install_source(&paths, &source, Some("test/verified"), Some("source"), None).unwrap();
    assert_eq!(release.version, "source");
    assert_eq!(installed.file_name().unwrap(), "source");
    let raw = read_manifest(&installed.join("release.json")).unwrap();
    assert_eq!(raw.version, "0.1.1");
    let checked = verify(&paths, "test/verified", "source").unwrap();
    assert_eq!(checked.receipt.source_kind.as_deref(), Some("local_source"));
    let sidecar: serde_json::Value =
      serde_json::from_slice(&fs::read(checked.sidecar.unwrap()).unwrap()).unwrap();
    assert_eq!(sidecar["package"]["version"], "source");
    let graph = serde_json::json!({"cores":{"ei":{"layers":{"process":{"groups":{"custom":{"nodes":{"one":{"package":{"id":"test/verified","version":"source"}}}}}}}}}});
    assert_eq!(collect_pins(&graph).unwrap()[0].version, "source");
    fs::write(source.join("payload.bin"), b"edited uncommitted bytes").unwrap();
    sync::refresh_source_slots(&paths).unwrap();
    assert_eq!(
      fs::read(installed.join("payload.bin")).unwrap(),
      b"edited uncommitted bytes"
    );
    let other = source.with_file_name("replacement-checkout");
    fs::create_dir(&other).unwrap();
    for name in ["build.sh", "release.json", "payload.bin"] {
      fs::copy(source.join(name), other.join(name)).unwrap();
    }
    fs::write(other.join("payload.bin"), b"staged replacement").unwrap();
    let blocked_write = paths
      .config
      .join(format!(".package-sources.json.{}.tmp", std::process::id()));
    fs::write(&blocked_write, b"force source binding write failure").unwrap();
    let before = fs::read(installed.join("receipt.json")).unwrap();
    let error =
      install_source(&paths, &other, Some("test/verified"), Some("source"), None).unwrap_err();
    assert!(
      error.to_string().contains("package-sources.json"),
      "{error:#}"
    );
    assert_eq!(fs::read(installed.join("receipt.json")).unwrap(), before);
    assert_eq!(
      sync::source_path(&paths, "test/verified").unwrap(),
      Some(source.clone())
    );
    fs::remove_file(blocked_write).unwrap();
    fs::write(&script, b"#!/bin/sh\nexit 7\n").unwrap();
    assert!(sync::refresh_source_slots(&paths).is_err());
    assert_eq!(
      fs::read(installed.join("payload.bin")).unwrap(),
      b"edited uncommitted bytes"
    );
    assert!(verify(&paths, "test/verified", "source").is_ok());
    // Admission must use the prepared candidate, even if the source tree can no
    // longer build. Nondeterministic archive metadata must not rewrite Apply inputs.
    fs::write(
      &script,
      b"#!/bin/sh\ntouch implicit-build-attempted\nexit 7\n",
    )
    .unwrap();
    let receipt_before = fs::read(installed.join("receipt.json")).unwrap();
    let mut draft = crate::domain::graph::starter::test_draft_flat(&paths, "default").unwrap();
    draft["nodes"]
      .as_object_mut()
      .unwrap()
      .values_mut()
      .next()
      .unwrap()["package"] = serde_json::json!({"id":"test/verified","version":"source"});
    let error = crate::domain::graph::graph_apply::apply_new(&paths, "default", draft, "")
      .err()
      .unwrap();
    assert!(matches!(
      error,
      crate::domain::graph::graph_apply::ApplyError::Diagnostic(_)
        | crate::domain::graph::graph_apply::ApplyError::Generated(_)
    ));
    assert!(!source.join("implicit-build-attempted").exists());
    assert_eq!(
      fs::read(installed.join("receipt.json")).unwrap(),
      receipt_before
    );
  }

  #[test]
  fn archive_install_is_idempotent_and_repair_preserves_release_identity() {
    let (temp, paths, source) = fixture();
    let archive = temp.path().join("bundle.tar.gz");
    assert!(
      Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(&source)
        .arg("payload.bin")
        .status()
        .unwrap()
        .success()
    );
    let mut value: serde_json::Value =
      serde_json::from_slice(&fs::read(source.join("release.json")).unwrap()).unwrap();
    let bytes = fs::read(&archive).unwrap();
    value["assets"][0]["size_bytes"] = serde_json::json!(bytes.len());
    value["assets"][0]["sha256"] = serde_json::json!(digest(&bytes));
    let release: Release = serde_json::from_value(value.clone()).unwrap();
    let target = install_local(&paths, &release, &archive).unwrap();
    assert_eq!(install_local(&paths, &release, &archive).unwrap(), target);
    // Archive packages place their payload at the installed release root.
    fs::write(target.join("payload.bin"), b"corrupted").unwrap();
    assert!(install_local(&paths, &release, &archive).is_err());
    install_local_with_reinstall(&paths, &release, &archive, true).unwrap();
    assert_eq!(fs::read(target.join("payload.bin")).unwrap(), b"original");
    value["description"] = serde_json::json!("changed release");
    let changed: Release = serde_json::from_value(value).unwrap();
    assert!(install_local_with_reinstall(&paths, &changed, &archive, true).is_err());
    assert_eq!(fs::read(target.join("payload.bin")).unwrap(), b"original");
  }

  #[test]
  fn path_only_receipts_are_unavailable_and_never_written_by_link() {
    let (_temp, paths, source) = fixture();
    let id = "test/verified";
    let version = "0.1.1";
    let slot = package_path(&paths, id, version).unwrap();
    fs::remove_file(source.join("release.json")).unwrap();

    let error = link_with_manifest(&paths, id, version, &source, None).unwrap_err();
    assert_eq!(
      error.downcast_ref::<PackageFailure>().unwrap().code,
      "unsupported_package_contract"
    );
    assert!(!slot.exists());

    fs::create_dir_all(&slot).unwrap();
    let historic = serde_json::json!({
      "schema_version": 1, "id": id, "version": version, "local_link": source
    });
    fs::write(
      slot.join("receipt.json"),
      serde_json::to_vec(&historic).unwrap(),
    )
    .unwrap();
    let rows = listing(&paths).unwrap();
    assert_eq!(rows[0]["status"], "unavailable");
    assert_eq!(rows[0]["available"], false);
    assert!(verify(&paths, id, version).is_err());

    removal::remove(&paths, id, version).unwrap();
    assert!(!slot.exists());
    assert_eq!(fs::read(source.join("payload.bin")).unwrap(), b"original");
  }

  #[test]
  fn retired_release_schema_rejects_local_install_and_existing_store_verification() {
    let (_temp, paths, source) = fixture();
    let manifest = source.join("release.json");
    let supported_manifest = fs::read(&manifest).unwrap();
    let mut value: serde_json::Value = serde_json::from_slice(&supported_manifest).unwrap();
    value["schema_version"] = serde_json::json!("0.1.0");
    fs::write(&manifest, serde_json::to_vec(&value).unwrap()).unwrap();
    let release: Release = serde_json::from_value(value).unwrap();

    let error = read_manifest(&manifest).unwrap_err();
    assert!(error.to_string().contains("unsupported_package_contract"));
    let error =
      link_with_manifest(&paths, &release.id, &release.version, &source, None).unwrap_err();
    assert_eq!(
      error.downcast_ref::<PackageFailure>().unwrap().code,
      "unsupported_package_contract"
    );
    let error = install_local(&paths, &release, &source.join("absent.tar.gz")).unwrap_err();
    assert_eq!(
      error.downcast_ref::<PackageFailure>().unwrap().code,
      "unsupported_package_contract"
    );
    assert!(
      !package_path(&paths, &release.id, &release.version)
        .unwrap()
        .exists()
    );

    fs::write(&manifest, supported_manifest).unwrap();
    let slot = link_with_manifest(&paths, &release.id, &release.version, &source, None).unwrap();
    let release_bytes = canonical_json(&release).unwrap();
    fs::write(slot.join("release.json"), &release_bytes).unwrap();
    let receipt_path = slot.join("receipt.json");
    let mut receipt: Receipt = serde_json::from_slice(&fs::read(&receipt_path).unwrap()).unwrap();
    receipt.release_sha256 = Some(digest(&release_bytes));
    fs::write(receipt_path, canonical_json(&receipt).unwrap()).unwrap();
    let error = verify(&paths, &release.id, &release.version).unwrap_err();
    assert_eq!(
      error.downcast_ref::<PackageFailure>().unwrap().code,
      "unsupported_package_contract"
    );
  }

  #[test]
  fn legacy_schema_pins_and_extension_schema_remain_linkable() {
    for schema in ["0.2.0", "0.2.1", "0.2.2", "0.2.3"] {
      let (_temp, paths, source) = fixture();
      let manifest = source.join("release.json");
      let mut release: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
      release["schema_version"] = serde_json::json!(schema);
      fs::write(&manifest, serde_json::to_vec(&release).unwrap()).unwrap();
      assert_eq!(read_manifest(&manifest).unwrap().schema_version, schema);
      link_with_manifest(&paths, "test/verified", "0.1.1", &source, None).unwrap();
      let verified = verify(&paths, "test/verified", "0.1.1").unwrap();
      assert_eq!(verified.release.schema_version, schema);
      assert_eq!(verified.receipt.schema_version, 2);
      assert_eq!(verified.release.version, "0.1.1");
    }
  }

  #[test]
  fn legacy_extension_schema_archive_remains_locally_installable() {
    for schema in ["0.2.2", "0.2.3"] {
      let (temp, paths, source) = fixture();
      let manifest = source.join("release.json");
      let mut value: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
      value["schema_version"] = serde_json::json!(schema);
      fs::write(&manifest, serde_json::to_vec(&value).unwrap()).unwrap();
      let archive = temp.path().join("bundle.tar.gz");
      assert!(
        Command::new("tar")
          .arg("-czf")
          .arg(&archive)
          .arg("-C")
          .arg(&source)
          .arg("payload.bin")
          .status()
          .unwrap()
          .success()
      );
      let bytes = fs::read(&archive).unwrap();
      value["assets"][0]["size_bytes"] = serde_json::json!(bytes.len());
      value["assets"][0]["sha256"] = serde_json::json!(digest(&bytes));
      fs::write(&manifest, serde_json::to_vec(&value).unwrap()).unwrap();
      let release = read_manifest(&manifest).unwrap();
      install_local(&paths, &release, &archive).unwrap();
      assert_eq!(
        verify(&paths, "test/verified", "0.1.1")
          .unwrap()
          .release
          .schema_version,
        schema
      );
    }
  }

  #[test]
  fn verified_link_detects_payload_manifest_sidecar_and_symlink_mutation() {
    for mutation in ["payload", "manifest", "sidecar", "symlink"] {
      let (temp, paths, source) = fixture();
      let store = link_with_manifest(&paths, "test/verified", "0.1.1", &source, None).unwrap();
      let checked = verify(&paths, "test/verified", "0.1.1").unwrap();
      assert_eq!(checked.receipt.schema_version, 2);
      assert_eq!(checked.receipt.source_kind.as_deref(), Some("local_link"));
      match mutation {
        "payload" => fs::write(source.join("payload.bin"), b"changed").unwrap(),
        "manifest" => fs::write(store.join("release.json"), b"{}").unwrap(),
        "sidecar" => fs::write(store.join("node-types.json"), b"{}").unwrap(),
        _ => {
          symlink(temp.path().join("outside"), source.join("escape")).unwrap();
        }
      }
      let error = verify(&paths, "test/verified", "0.1.1").unwrap_err();
      let failure = error.downcast_ref::<PackageFailure>().unwrap();
      assert_eq!(
        (failure.code, failure.stage),
        match mutation {
          "payload" => ("package_changed", "payload"),
          "manifest" => ("package_changed", "manifest"),
          "sidecar" => ("package_invalid_sidecar", "sidecar"),
          _ => ("package_unsafe_path", "payload"),
        }
      );
    }
  }

  #[test]
  fn verified_package_rechecks_same_size_payload_on_every_request() {
    let (_temp, paths, source) = fixture();
    link_with_manifest(&paths, "test/verified", "0.1.1", &source, None).unwrap();
    let graph = graph_with_packages(&[("test/verified", "0.1.1")]);
    assert!(verify_graph_packages(&paths, &graph).is_ok());
    assert!(verify(&paths, "test/verified", "0.1.1").is_ok());
    // The linked tree has the same length after this edit; a metadata or
    // size-only cache would incorrectly continue to admit it.
    fs::write(source.join("payload.bin"), b"replaced").unwrap();
    assert!(verify(&paths, "test/verified", "0.1.1").is_err());
    assert!(verify_graph_packages(&paths, &graph).is_err());
  }

  #[test]
  fn link_rejects_symlinked_manifest_before_publication() {
    let (temp, paths, source) = fixture();
    fs::rename(
      source.join("release.json"),
      temp.path().join("real-release.json"),
    )
    .unwrap();
    symlink(
      temp.path().join("real-release.json"),
      source.join("release.json"),
    )
    .unwrap();
    let error = link_with_manifest(&paths, "test/verified", "0.1.1", &source, None).unwrap_err();
    let failure = error.downcast_ref::<PackageFailure>().unwrap();
    assert_eq!(
      (failure.code, failure.stage),
      ("package_unsafe_path", "manifest")
    );
    assert!(
      !package_path(&paths, "test/verified", "0.1.1")
        .unwrap()
        .exists()
    );
  }

  #[test]
  fn link_rejects_wrong_host_asset_before_receipt() {
    let (_temp, paths, source) = fixture();
    let mut release: serde_json::Value =
      serde_json::from_slice(&fs::read(source.join("release.json")).unwrap()).unwrap();
    release["assets"][0]["arch"] = serde_json::json!("other-architecture");
    fs::write(
      source.join("release.json"),
      serde_json::to_vec(&release).unwrap(),
    )
    .unwrap();
    let error = link_with_manifest(&paths, "test/verified", "0.1.1", &source, None).unwrap_err();
    let failure = error.downcast_ref::<PackageFailure>().unwrap();
    assert_eq!(
      (failure.code, failure.stage),
      ("package_platform_mismatch", "asset")
    );
    assert!(
      !package_path(&paths, "test/verified", "0.1.1")
        .unwrap()
        .exists()
    );
  }

  #[test]
  fn verifier_rejects_symlinked_metadata_and_store_root() {
    for name in ["receipt.json", "release.json", "node-types.json", "store"] {
      let (temp, paths, source) = fixture();
      let store = link_with_manifest(&paths, "test/verified", "0.1.1", &source, None).unwrap();
      if name == "store" {
        let outside = temp.path().join("relocated-store");
        fs::rename(&store, &outside).unwrap();
        symlink(&outside, &store).unwrap();
      } else {
        let outside = temp.path().join(name);
        fs::copy(store.join(name), &outside).unwrap();
        fs::remove_file(store.join(name)).unwrap();
        symlink(&outside, store.join(name)).unwrap();
      }
      let error = verify(&paths, "test/verified", "0.1.1").unwrap_err();
      let failure = error.downcast_ref::<PackageFailure>().unwrap();
      assert_eq!(failure.code, "package_unsafe_path", "{name}");
      assert_eq!(
        failure.stage,
        if name == "node-types.json" {
          "sidecar"
        } else {
          "manifest"
        }
      );
    }
  }

  #[test]
  fn tree_digest_is_order_independent_and_tracks_executable_bit() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("a")).unwrap();
    fs::write(root.join("z"), b"z").unwrap();
    fs::write(root.join("a/x"), b"x").unwrap();
    let first = payload_digest(root, false).unwrap();
    assert_eq!(first, payload_digest(root, false).unwrap());
    fs::set_permissions(root.join("a/x"), fs::Permissions::from_mode(0o700)).unwrap();
    assert_ne!(first, payload_digest(root, false).unwrap());
  }
}
