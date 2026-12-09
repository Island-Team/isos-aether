//! Trust configuration and atomic local storage for signed Package Center indices.

use crate::app::config::{Paths, atomic_write};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
  collections::BTreeSet,
  fs,
  io::Read,
  ops::Deref,
  path::{Path, PathBuf},
};

mod discovery;
pub use discovery::CatalogFilters;
use discovery::{Availability, DiscoveryHost};
pub(crate) mod historical;
mod lineage;
mod names;
mod origin_proof;
pub(crate) use origin_proof::export_origin_proof;
pub(super) use origin_proof::fetch_origin_proof;
mod refresh;
mod rotation;
mod sources;
mod transfer;
pub use lineage::inspect_lineage;
pub use refresh::{import, refresh, refresh_all, refresh_if_stale, refresh_via};
pub use sources::{
  SourceEditError, SourceInput, add_source, enabled_sources, list_sources, remove_source,
};
pub use transfer::inspect_transfer;

const MAX_RELEASES: usize = 4096;
const MAX_PAYLOAD: usize = 4 * 1024 * 1024;
const MAX_ENVELOPE: u64 = 6 * 1024 * 1024;
const MAX_LIFETIME_SECONDS: i64 = 7 * 24 * 60 * 60;

struct Source {
  input: SourceInput,
  rotation: rotation::History,
}

impl Deref for Source {
  type Target = SourceInput;

  fn deref(&self) -> &Self::Target {
    &self.input
  }
}

fn key_id(public_key: &[u8; 32]) -> String {
  hex::encode(Sha256::digest(public_key))
}

#[derive(Deserialize)]
struct Envelope {
  success: bool,
  data: Signed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Signed {
  algorithm: String,
  key_id: String,
  payload: String,
  signature: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
  schema_version: u32,
  source_id: String,
  revision: u64,
  generated_at: i64,
  expires_at: i64,
  releases: Vec<IndexedRelease>,
  #[serde(
    default,
    deserialize_with = "names::deserialize",
    skip_serializing_if = "Option::is_none"
  )]
  package_names: Option<Vec<names::History>>,
}

/// Approved catalog records may use a legacy schema. Installation parses its own
/// current Release contract after resolving and verifying the selected release.
#[derive(Deserialize, PartialEq, Serialize)]
struct IndexedRelease {
  id: String,
  version: String,
  #[serde(flatten)]
  fields: Map<String, Value>,
}

impl IndexedRelease {
  fn parse_manifest(&self) -> Result<super::Release> {
    Ok(serde_json::from_value(serde_json::to_value(self)?)?)
  }

  fn decode(&self, source: &str) -> Result<super::Release> {
    let parsed = self.parse_manifest().with_context(|| {
      format!(
        "cannot read {}@{} from Package Center {}",
        self.id, self.version, source
      )
    })?;
    parsed.validate()?;
    Ok(parsed)
  }

  fn description(&self) -> Option<&str> {
    self.fields.get("description").and_then(Value::as_str)
  }

  fn summary(&self) -> Value {
    json!({
      "id": self.id,
      "version": self.version,
      "description": self.description(),
      "kind": self.fields.get("kind").and_then(Value::as_str),
    })
  }
}

impl Snapshot {
  fn name_history(&self) -> &[names::History] {
    self.package_names.as_deref().unwrap_or_default()
  }

  fn release_for_name(&self, id: &str, version: &str) -> Option<&IndexedRelease> {
    let physical_id = self
      .name_history()
      .iter()
      .find(|entry| entry.contains_name(id))
      .and_then(|entry| entry.pin(version))
      .map(|pin| pin.id.as_str());
    self
      .releases
      .iter()
      .find(|release| release.id == id && release.version == version)
      .or_else(|| {
        self
          .releases
          .iter()
          .find(|release| Some(release.id.as_str()) == physical_id && release.version == version)
      })
  }

  fn metadata(&self, now: i64) -> Value {
    json!({
      "source": self.source_id,
      "revision": self.revision,
      "generated_at": self.generated_at,
      "expires_at": self.expires_at,
      "expired": self.expires_at <= now,
    })
  }
}

fn bounded(mut input: impl Read, bound: u64) -> Result<Vec<u8>> {
  let mut bytes = Vec::new();
  input.by_ref().take(bound + 1).read_to_end(&mut bytes)?;
  ensure!(
    bytes.len() as u64 <= bound,
    "package index exceeds its size limit"
  );
  Ok(bytes)
}

fn identifier(s: &str) -> bool {
  !s.is_empty()
    && s.len() <= 64
    && s
      .bytes()
      .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn validate_source_id(id: &str) -> Result<()> {
  ensure!(identifier(id), "invalid Package Center source ID");
  Ok(())
}

fn source(paths: &Paths, id: &str) -> Result<Source> {
  validate_source_id(id)?;
  let input = sources::read_config(&paths.config)?
    .sources
    .into_iter()
    .find(|source| source.id == id && source.enabled)
    .context("Package Center source is unavailable")?;
  load_source(paths, input)
}

fn load_source(paths: &Paths, input: SourceInput) -> Result<Source> {
  let mut source = Source {
    input,
    rotation: rotation::History::default(),
  };
  source.rotation = rotation::History::read(&paths.config, &source)?;
  source
    .rotation
    .accepted(&rotation_path(&source, &cache(paths, &source)))?;
  Ok(source)
}

pub(super) fn trusted_origin(paths: &Paths, id: &str) -> Result<super::origin_transfer::Origin> {
  let source = source(paths, id)?;
  let key_id = key_id(&source.public_key()?);
  Ok(super::origin_transfer::Origin {
    source: source.input.id,
    key_id,
  })
}

fn verified_payload(source: &Source, bytes: &[u8], limit: usize) -> Result<Vec<u8>> {
  let envelope: Envelope = serde_json::from_slice(bytes)?;
  verify_envelope(envelope, &source.public_key()?, limit)
}

fn verify_envelope(envelope: Envelope, key: &[u8; 32], limit: usize) -> Result<Vec<u8>> {
  ensure!(
    envelope.success && envelope.data.algorithm == "ed25519",
    "unsupported package index envelope"
  );
  ensure!(
    envelope.data.key_id == key_id(key),
    "package index signing key mismatch"
  );
  let payload = STANDARD.decode(envelope.data.payload)?;
  ensure!(payload.len() <= limit, "package index payload is too large");
  let signature = STANDARD.decode(envelope.data.signature)?;
  UnparsedPublicKey::new(&ED25519, key)
    .verify(&payload, &signature)
    .map_err(|_| anyhow::anyhow!("invalid package index signature"))?;
  Ok(payload)
}

fn verify(source: &Source, bytes: &[u8], now: i64) -> Result<(Snapshot, String)> {
  let payload = verified_payload(source, bytes, MAX_PAYLOAD)?;
  verify_snapshot(source, &payload, now)
}

fn verify_snapshot(source: &Source, payload: &[u8], now: i64) -> Result<(Snapshot, String)> {
  let snapshot: Snapshot = serde_json::from_slice(payload)?;
  ensure!(
    snapshot.schema_version == source.index_schema
      && snapshot.source_id == source.id
      && snapshot.revision > 0,
    "package index identity mismatch"
  );
  ensure!(
    snapshot.generated_at >= 0
      && snapshot.generated_at <= now.saturating_add(300)
      && snapshot.expires_at > snapshot.generated_at
      && snapshot.expires_at - snapshot.generated_at <= MAX_LIFETIME_SECONDS,
    "invalid package index lifetime"
  );
  ensure!(
    snapshot.releases.len() <= MAX_RELEASES,
    "package index contains too many releases"
  );
  let mut pins = BTreeSet::new();
  for release in &snapshot.releases {
    let (namespace, _) = super::validate_identity(&release.id, &release.version)?;
    ensure!(
      release.version != "source" && source.namespaces.iter().any(|name| name == namespace),
      "unauthorized release in package index"
    );
    ensure!(
      pins.insert((&release.id, &release.version)),
      "duplicate pin in package index"
    );
  }
  match (snapshot.schema_version, &snapshot.package_names) {
    (1, None) => (),
    (2, Some(history)) => names::verify(source, history, &snapshot.releases)?,
    _ => anyhow::bail!("Package Center name history does not match the index schema"),
  }
  Ok((snapshot, hex::encode(Sha256::digest(payload))))
}

fn require_current_official_releases(source: &Source, snapshot: &Snapshot) -> Result<()> {
  if source.input.is_official() {
    for release in &snapshot.releases {
      super::catalog::require_current_schema(
        release.fields.get("schema_version").unwrap_or(&Value::Null),
      )
      .with_context(|| {
        format!(
          "official Package Center release {}@{}",
          release.id, release.version
        )
      })?;
    }
  }
  Ok(())
}

fn read(path: &Path) -> Result<Option<Vec<u8>>> {
  match fs::File::open(path) {
    Ok(file) => bounded(file, MAX_ENVELOPE).map(Some),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
    Err(error) => Err(error.into()),
  }
}

struct CachedSnapshot {
  snapshot: Snapshot,
  digest: String,
  current_key: bool,
}

fn read_cached_payload(source: &Source, path: &Path) -> Result<Option<(Vec<u8>, bool)>> {
  let Some(bytes) = read(path)? else {
    return Ok(None);
  };
  let envelope: Envelope = serde_json::from_slice(&bytes)?;
  let active_key = source.public_key()?;
  let current_key = envelope.data.key_id == key_id(&active_key);
  let key = if current_key {
    &active_key
  } else {
    ensure!(
      source.rotation.starts_at(&envelope.data.key_id)
        || source
          .rotation
          .accepted(&rotation_path(source, path))?
          .is_some(),
      "Package Center rotation proof does not start at the cached signing key"
    );
    source
      .rotation
      .previous_key(&envelope.data.key_id)
      .context("package index signing key mismatch; the cached key needs a rotation proof")?
  };
  let payload = verify_envelope(envelope, key, MAX_PAYLOAD)?;
  Ok(Some((payload, current_key)))
}

fn read_cache(source: &Source, path: &Path, now: i64) -> Result<Option<CachedSnapshot>> {
  let Some((payload, current_key)) = read_cached_payload(source, path)? else {
    return Ok(None);
  };
  let (snapshot, digest) = verify_snapshot(source, &payload, now)?;
  Ok(Some(CachedSnapshot {
    snapshot,
    digest,
    current_key,
  }))
}

fn alternate_cache_state(source: &Source, path: &Path) -> Result<Option<(u64, bool)>> {
  #[derive(Deserialize)]
  struct Identity {
    source_id: String,
    schema_version: u32,
    revision: u64,
  }

  let schema = if source.index_schema == 1 { 2 } else { 1 };
  let alternate = path.with_file_name(cache_name(source, schema));
  let Some((payload, current_key)) = read_cached_payload(source, &alternate)? else {
    return Ok(None);
  };
  let identity: Identity = serde_json::from_slice(&payload)?;
  ensure!(
    identity.source_id == source.id && identity.schema_version == schema && identity.revision > 0,
    "alternate package index cache identity mismatch"
  );
  Ok(Some((identity.revision, current_key)))
}

// The refresh caller holds the source lock across download and publication.
fn save(source: &Source, path: &Path, candidate: &[u8], now: i64) -> Result<Snapshot> {
  let (snapshot, digest) = verify(source, candidate, now)?;
  require_current_official_releases(source, &snapshot)?;
  ensure!(snapshot.expires_at > now, "package index is expired");
  let witness_path = rotation_path(source, path);
  let accepted = source.rotation.accepted(&witness_path)?;
  let proposed = source.rotation.witness();
  let current = read_cache(source, path, now)?;
  let official_cutover = source.index_schema == 2 && source.input.is_official();
  let other = if official_cutover || accepted.is_none() {
    alternate_cache_state(source, path)?
  } else {
    None
  };
  if official_cutover && let Some((legacy_revision, _)) = other {
    ensure!(
      snapshot.revision > legacy_revision,
      "official v2 index must advance beyond the retained v1 revision"
    );
  }
  let mut rotating = accepted.is_some() && accepted != proposed;
  if accepted.is_none() {
    let other_key = other.map(|(_, current_key)| current_key);
    rotating =
      other_key == Some(false) || (other_key.is_none() && current.is_none() && proposed.is_some());
  }
  let unchanged = if let Some(current) = current {
    rotating |= !current.current_key;
    ensure!(
      snapshot.revision >= current.snapshot.revision,
      "package index revision would roll back"
    );
    let same_revision = snapshot.revision == current.snapshot.revision;
    if same_revision {
      ensure!(
        current.current_key,
        "Package Center rotation requires a newer signed revision"
      );
      ensure!(
        digest == current.digest,
        "package index revision has conflicting content"
      );
    } else if snapshot.schema_version == 2 {
      names::preserve(&current.snapshot, &snapshot)?;
    }
    same_revision
  } else {
    false
  };
  if rotating {
    proposed
      .context("missing Package Center rotation witness")?
      .persist(&witness_path)?;
  }
  if !unchanged {
    atomic_write(path, candidate)?;
  }
  Ok(snapshot)
}

fn cache_name(source: &Source, schema: u32) -> String {
  match schema {
    2 => format!("{}.v2.json", source.id),
    _ => format!("{}.json", source.id),
  }
}

fn cache(paths: &Paths, source: &Source) -> PathBuf {
  paths
    .data
    .join("package-indices")
    .join(cache_name(source, source.index_schema))
}

fn rotation_path(source: &Source, cache: &Path) -> PathBuf {
  cache.with_file_name(format!("{}.rotation", source.id))
}

fn load(paths: &Paths, id: &str) -> Result<(Source, Snapshot, String, i64)> {
  let source = source(paths, id)?;
  let path = cache(paths, &source);
  let bytes = read(&path)?.context("no verified package index available")?;
  let now = chrono::Utc::now().timestamp();
  let (snapshot, digest) = verify(&source, &bytes, now)?;
  source.rotation.accepted(&rotation_path(&source, &path))?;
  require_current_official_releases(&source, &snapshot)?;
  Ok((source, snapshot, digest, now))
}

/// Authenticated catalog identity recorded by the install plan and receipt.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstallOrigin {
  pub source: String,
  pub key_id: String,
  pub revision: u64,
  pub snapshot_sha256: String,
  pub expires_at: i64,
}

pub(crate) struct InstallIndex {
  pub origin: InstallOrigin,
  snapshot: Snapshot,
}

impl InstallIndex {
  /// Resolve a dependency name with exact-release precedence. Only reviewed
  /// history may redirect a UUID-bearing edge.
  pub(crate) fn dependency_name<'a>(
    &'a self,
    id: &'a str,
    version: &str,
    uuid: &str,
  ) -> Result<&'a str> {
    validate_exact_pin(id, version)?;
    if self
      .snapshot
      .releases
      .iter()
      .any(|release| release.id == id && release.version == version)
    {
      return Ok(id);
    }
    let history = self
      .snapshot
      .name_history()
      .iter()
      .find(|history| history.uuid == uuid && history.contains_name(id))
      .with_context(|| {
        format!("dependency {id}@{version} has no signed name binding for UUID {uuid}")
      })?;
    Ok(
      history
        .pin(version)
        .with_context(|| format!("dependency {id}@{version} has no attested exact release"))?
        .id
        .as_str(),
    )
  }

  pub(crate) fn resolve_attested(&self, id: &str, version: &str) -> Result<super::Release> {
    let release = self.resolve_for_uuid_store(id, version)?;
    super::lineage::declared_uuid(&release)?
      .context("UUID store requires an advertised package UUID")?;
    Ok(release)
  }

  /// Resolve a graph pin and validate any advertised claim. A pin without a
  /// claim still requires an independently reviewed and installed UUID archive.
  pub(super) fn resolve_for_uuid_store(&self, id: &str, version: &str) -> Result<super::Release> {
    let release = self.resolve(id, version)?;
    if let Some(uuid) = super::lineage::declared_uuid(&release)? {
      ensure!(
        self.id_for_uuid(uuid, version)? == id,
        "selected release is not bound to its advertised UUID in this Center"
      );
    }
    Ok(release)
  }

  pub(super) fn id_for_selector<'a>(&'a self, selector: &'a str, version: &str) -> Result<&'a str> {
    if !selector.contains('/') {
      return self.id_for_uuid(selector, version);
    }
    validate_exact_pin(selector, version)?;
    Ok(
      self
        .snapshot
        .release_for_name(selector, version)
        .map_or(selector, |release| release.id.as_str()),
    )
  }

  pub fn resolve(&self, id: &str, version: &str) -> Result<super::Release> {
    validate_exact_pin(id, version)?;
    let release = self
      .snapshot
      .releases
      .iter()
      .find(|release| release.id == id && release.version == version)
      .with_context(|| {
        format!(
          "{id}@{version} is missing from Package Center {}",
          self.origin.source
        )
      })?;
    release.decode(&self.origin.source)
  }

  pub(crate) fn resolve_dependency(
    &self,
    id: &str,
    version: &str,
  ) -> Result<crate::domain::registry::release::PackageDependency> {
    let id = self.id_for_selector(id, version)?;
    let release = self.resolve_attested(id, version)?;
    let uuid = super::lineage::declared_uuid(&release)?
      .context("selected release does not advertise a package UUID")?
      .to_owned();
    Ok(crate::domain::registry::release::PackageDependency {
      id: release.id,
      version: release.version,
      uuid: Some(uuid),
    })
  }

  pub(super) fn id_for_uuid(&self, uuid: &str, version: &str) -> Result<&str> {
    self.find_id_for_uuid(uuid, version)?.with_context(|| {
      if self
        .snapshot
        .name_history()
        .iter()
        .any(|history| history.uuid == uuid)
      {
        format!(
          "UUID {uuid}@{version} is missing from the attested name history in Package Center {}",
          self.origin.source
        )
      } else {
        format!(
          "UUID {uuid}@{version} is missing from Package Center {}",
          self.origin.source
        )
      }
    })
  }

  fn find_id_for_uuid(&self, uuid: &str, version: &str) -> Result<Option<&str>> {
    super::lineage::validate_uuid(uuid)?;
    semver::Version::parse(version).context("UUID lookup requires an exact release version")?;
    if let Some(history) = self
      .snapshot
      .name_history()
      .iter()
      .find(|history| history.uuid == uuid)
    {
      return Ok(history.pin(version).map(|pin| pin.id.as_str()));
    }
    let claim = format!("{}{uuid}", super::lineage::UUID_PREFIX);
    let mut matches = self.snapshot.releases.iter().filter(|release| {
      release.version == version
        && release
          .fields
          .get("contracts")
          .and_then(Value::as_array)
          .is_some_and(|claims| claims.iter().any(|value| value == &claim))
    });
    let release = matches.next();
    ensure!(
      matches.next().is_none(),
      "UUID {uuid}@{version} matches multiple releases in Package Center {}",
      self.origin.source
    );
    Ok(release.map(|release| release.id.as_str()))
  }

  pub(super) fn update_patch(
    &self,
    id: &str,
    version: &str,
    uuid: Option<&str>,
    uuid_store: bool,
  ) -> Result<Option<super::Release>> {
    let release = if uuid_store {
      let uuid = uuid.context("UUID store update requires a package UUID")?;
      let Some(id) = self.find_id_for_uuid(uuid, version)? else {
        return Ok(None);
      };
      self.resolve_attested(id, version)?
    } else {
      let Some(entry) = self
        .snapshot
        .releases
        .iter()
        .find(|entry| entry.id == id && entry.version == version)
      else {
        return Ok(None);
      };
      entry.decode(&self.origin.source)?
    };
    ensure!(
      super::lineage::declared_uuid(&release)? == uuid,
      "package update changes the installed identity"
    );
    Ok(Some(release))
  }
}

pub(crate) fn for_install(paths: &Paths, id: &str) -> Result<InstallIndex> {
  let (source, snapshot, snapshot_sha256, now) = load(paths, id)?;
  ensure!(
    snapshot.expires_at > now,
    "Package Center index is expired; update it before installation"
  );
  let key_id = key_id(&source.public_key()?);
  Ok(InstallIndex {
    origin: InstallOrigin {
      source: source.input.id,
      key_id,
      revision: snapshot.revision,
      snapshot_sha256,
      expires_at: snapshot.expires_at,
    },
    snapshot,
  })
}

pub fn list(paths: &Paths, id: &str) -> Result<Value> {
  let (_, snapshot, _, now) = load(paths, id)?;
  Ok(json!({"expired":snapshot.expires_at <= now,"snapshot":snapshot}))
}

pub fn search(
  paths: &Paths,
  id: &str,
  query: &str,
  offset: u32,
  limit: u32,
  filters: &CatalogFilters,
) -> Result<Value> {
  super::catalog::validate_search(query, offset, limit)?;
  filters.validate()?;
  let (source, snapshot, _, now) = load(paths, id)?;
  let term = query.trim().to_lowercase();
  let alias_matches: BTreeSet<_> = snapshot
    .name_history()
    .iter()
    .filter(|history| history.names.iter().any(|name| name.contains(&term)))
    .flat_map(|history| {
      history
        .releases
        .iter()
        .map(|pin| (pin.id.as_str(), pin.version.as_str()))
    })
    .collect();
  let mut matching: Vec<_> = snapshot
    .releases
    .iter()
    .filter(|release| {
      (release.matches_discovery_text(&term)
        || alias_matches.contains(&(release.id.as_str(), release.version.as_str())))
        && filters.matches(release)
    })
    .map(|release| (release, semver::Version::parse(&release.version).ok()))
    .collect();
  matching.sort_unstable_by(|(a, a_version), (b, b_version)| {
    a.id
      .cmp(&b.id)
      .then_with(|| b_version.cmp(a_version))
      .then_with(|| b.version.cmp(&a.version))
  });
  let host = DiscoveryHost::current()?;
  let mut items = Vec::with_capacity(limit as usize);
  let next = if filters.compatible_only {
    let mut compatible = matching
      .iter()
      .filter(|(release, _)| matches!(host.availability(release), Availability::Compatible))
      .skip(offset as usize);
    items.extend(
      compatible
        .by_ref()
        .take(limit as usize)
        .map(|(release, _)| release.discovery_summary(Availability::Compatible)),
    );
    compatible
      .next()
      .is_some()
      .then_some(offset as usize + items.len())
  } else {
    items.extend(
      matching
        .iter()
        .skip(offset as usize)
        .take(limit as usize)
        .map(|(release, _)| release.discovery_summary(host.availability(release))),
    );
    let after_page = offset as usize + items.len();
    (after_page < matching.len()).then_some(after_page)
  };
  Ok(
    json!({"index":refresh::metadata(paths, &source, &snapshot, now),"items":items,"next_offset":next}),
  )
}

pub fn inspect(paths: &Paths, source: &str, id: &str, version: &str) -> Result<Option<Value>> {
  validate_exact_pin(id, version)?;
  let (source, snapshot, _, now) = load(paths, source)?;
  let release = snapshot.release_for_name(id, version);
  release
    .map(|release| {
      let host = DiscoveryHost::current()?;
      let (availability, parsed) = host.assess(release);
      let mut result = json!({
        "index": refresh::metadata(paths, &source, &snapshot, now),
        "release": release,
        "discovery": release.discovery_summary(availability),
        "versions": snapshot.discovery_history(release),
      });
      if let Some(parsed) = parsed {
        result["receipt_manifest_sha256"] = json!(super::release_sha256(&parsed)?);
      }
      Ok(result)
    })
    .transpose()
}

pub fn validate_exact_pin(id: &str, version: &str) -> Result<()> {
  super::validate_identity(id, version)?;
  ensure!(
    version != "source",
    "index inspection requires an exact release version"
  );
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
  };

  #[test]
  fn official_v2_cutover_preserves_the_signed_v1_revision_floor() {
    let key = Ed25519KeyPair::from_pkcs8(
      Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
        .unwrap()
        .as_ref(),
    )
    .unwrap();
    let source = Source {
      input: SourceInput {
        id: "official".into(),
        url: crate::domain::packages::CATALOG.into(),
        public_key: hex::encode(key.public_key()),
        namespaces: vec!["island".into()],
        mirror: None,
        rotation_proof_file: None,
        index_schema: 2,
        enabled: true,
        refresh_interval_seconds: 0,
      },
      rotation: rotation::History::default(),
    };
    let envelope = |schema, revision| {
      let mut value = json!({
        "schema_version":schema, "source_id":"official", "revision":revision,
        "generated_at":90, "expires_at":180, "releases":[]
      });
      if schema == 2 {
        value["package_names"] = json!([]);
      }
      let payload = serde_json::to_vec(&value).unwrap();
      serde_json::to_vec(&json!({"success":true,"data":{
        "algorithm":"ed25519", "key_id":hex::encode(Sha256::digest(key.public_key())),
        "payload":STANDARD.encode(&payload), "signature":STANDARD.encode(key.sign(&payload))
      }}))
      .unwrap()
    };
    let dir = tempfile::tempdir().unwrap();
    let legacy = dir.path().join("official.json");
    let current = dir.path().join("official.v2.json");
    let previous = envelope(1, 47);
    fs::write(&legacy, &previous).unwrap();
    assert!(save(&source, &current, &envelope(2, 47), 100).is_err());
    assert!(!current.exists());
    assert_eq!(
      save(&source, &current, &envelope(2, 48), 100)
        .unwrap()
        .revision,
      48
    );
    assert_eq!(fs::read(legacy).unwrap(), previous);
  }

  #[test]
  fn verified_cache_survives_expired_conflicting_and_rolled_back_updates() {
    let key = Ed25519KeyPair::from_pkcs8(
      Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
        .unwrap()
        .as_ref(),
    )
    .unwrap();
    let source = Source {
      input: SourceInput {
        id: "lab".into(),
        url: "https://example.com".into(),
        public_key: hex::encode(key.public_key()),
        namespaces: vec!["lab".into()],
        mirror: None,
        rotation_proof_file: None,
        index_schema: 1,
        enabled: true,
        refresh_interval_seconds: 24 * 60 * 60,
      },
      rotation: rotation::History::default(),
    };
    let envelope = |revision, expires_at| {
      let payload = serde_json::to_vec(&serde_json::json!({"schema_version":1,"source_id":"lab","revision":revision,"generated_at":90,"expires_at":expires_at,"releases":[]})).unwrap();
      serde_json::to_vec(&serde_json::json!({"success":true,"data":{"algorithm":"ed25519","key_id":hex::encode(Sha256::digest(key.public_key())),"payload":STANDARD.encode(&payload),"signature":STANDARD.encode(key.sign(&payload))}})).unwrap()
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lab.json");
    let current = envelope(2, 180);
    assert_eq!(save(&source, &path, &current, 100).unwrap().revision, 2);
    assert!(save(&source, &path, &envelope(1, 180), 100).is_err());
    assert!(save(&source, &path, &envelope(2, 181), 100).is_err());
    assert!(save(&source, &path, &envelope(3, 99), 100).is_err());
    let mut bad = serde_json::from_slice::<serde_json::Value>(&current).unwrap();
    bad["data"]["signature"] = serde_json::json!(STANDARD.encode([0; 64]));
    assert!(save(&source, &path, &serde_json::to_vec(&bad).unwrap(), 100).is_err());
    assert_eq!(fs::read(path).unwrap(), current);
  }

  #[test]
  fn v2_cache_preserves_reserved_names_and_published_exact_releases() {
    let key = Ed25519KeyPair::from_pkcs8(
      Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
        .unwrap()
        .as_ref(),
    )
    .unwrap();
    let mut source = Source {
      input: SourceInput {
        id: "lab".into(),
        url: "https://example.com".into(),
        public_key: hex::encode(key.public_key()),
        namespaces: vec!["lab".into()],
        mirror: None,
        rotation_proof_file: None,
        index_schema: 2,
        enabled: true,
        refresh_interval_seconds: 24 * 60 * 60,
      },
      rotation: rotation::History::default(),
    };
    let sign = |key: &Ed25519KeyPair, snapshot: &Value| {
      let payload = serde_json::to_vec(snapshot).unwrap();
      serde_json::to_vec(&json!({"success":true,"data":{
        "algorithm":"ed25519","key_id":hex::encode(Sha256::digest(key.public_key())),
        "payload":STANDARD.encode(&payload),"signature":STANDARD.encode(key.sign(&payload))
      }}))
      .unwrap()
    };
    let uuid = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
    let current = json!({
      "schema_version":2,"source_id":"lab","revision":1,"generated_at":90,"expires_at":180,
      "releases":[{"id":"lab/old","version":"1.0.0","contracts":[
        "isos.package-lineage.v1",format!("isos.package-uuid.{uuid}")]}],
      "package_names":[{"uuid":uuid,"current_id":"lab/new","names":["lab/new","lab/old"],
        "releases":[{"id":"lab/old","version":"1.0.0"}]}]
    });
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: dir.path().join("config"),
      data: dir.path().into(),
      runtime: dir.path().join("run"),
      qualification_projection: None,
    };
    let path = cache(&paths, &source);
    assert_eq!(path.file_name().unwrap(), "lab.v2.json");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let envelope = sign(&key, &current);
    save(&source, &path, &envelope, 100).unwrap();

    let mut revised = current.clone();
    revised["revision"] = json!(2);
    revised["package_names"][0]["current_id"] = json!("lab/old");
    assert!(save(&source, &path, &sign(&key, &revised), 100).is_err());
    revised["package_names"][0]["current_id"] = json!("lab/new");
    revised["releases"][0]["description"] = json!("changed existing manifest");
    assert!(save(&source, &path, &sign(&key, &revised), 100).is_err());
    revised["releases"] = current["releases"].clone();
    revised["package_names"][0]["releases"] = json!([]);
    assert!(save(&source, &path, &sign(&key, &revised), 100).is_err());
    revised["package_names"] = json!([]);
    assert!(save(&source, &path, &sign(&key, &revised), 100).is_err());
    revised["package_names"] = current["package_names"].clone();
    revised["package_names"][0]["names"] = json!(["another/reserved", "lab/new", "lab/old"]);
    assert!(save(&source, &path, &sign(&key, &revised), 100).is_err());
    assert_eq!(fs::read(&path).unwrap(), envelope);

    let next = Ed25519KeyPair::from_seed_unchecked(&[9; 32]).unwrap();
    source.input.public_key = hex::encode(next.public_key());
    source.input.rotation_proof_file = Some("rotation.json".into());
    fs::create_dir_all(&paths.config).unwrap();
    fs::write(
      paths.config.join("rotation.json"),
      serde_json::to_vec(&[rotation::test_link(&key, &next)]).unwrap(),
    )
    .unwrap();
    source.rotation = rotation::History::read(&paths.config, &source).unwrap();
    revised["package_names"] = json!([]);
    assert!(save(&source, &path, &sign(&next, &revised), 100).is_err());
    assert!(!rotation_path(&source, &path).exists());
    assert_eq!(fs::read(&path).unwrap(), envelope);

    revised["package_names"] = current["package_names"].clone();
    revised["package_names"][0]["names"] = json!(["lab/latest", "lab/new", "lab/old"]);
    revised["package_names"][0]["current_id"] = json!("lab/latest");
    revised["package_names"][0]["releases"] = json!([]);
    revised["releases"] = json!([]);
    save(&source, &path, &sign(&next, &revised), 100).unwrap();
    assert!(rotation_path(&source, &path).exists());
  }
}
