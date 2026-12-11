//! Read and edit the manager's local Package Center trust configuration.

use super::{
  INDEX_SCHEMA, Paths, atomic_write, bounded, cache, identifier, load_source, read_cached_payload,
  retired_cache_state,
};
use crate::domain::packages::CATALOG;
use anyhow::{Context, Result, ensure};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
  collections::BTreeSet,
  fmt,
  fs::{self, File, OpenOptions},
  io::ErrorKind,
  os::unix::fs::OpenOptionsExt,
  path::{Path, PathBuf},
};
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item};

const FILE: &str = "package-centers.toml";
const MAX_CONFIG_BYTES: u64 = 64 * 1024;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Config {
  pub(super) sources: Vec<SourceInput>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SourceInput {
  pub id: String,
  pub url: String,
  pub public_key: String,
  pub namespaces: Vec<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub mirror: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub rotation_proof_file: Option<PathBuf>,
  #[serde(default = "index_schema")]
  pub index_schema: u32,
  #[serde(default = "enabled")]
  pub enabled: bool,
  #[serde(default = "refresh_interval")]
  pub refresh_interval_seconds: u64,
}

impl SourceInput {
  pub(super) fn public_key(&self) -> Result<[u8; 32]> {
    let mut key = [0u8; 32];
    hex::decode_to_slice(&self.public_key, &mut key)
      .context("invalid configured Package Center signing key")?;
    Ok(key)
  }

  pub(super) fn is_official(&self) -> bool {
    https_base(&self.url).is_ok_and(|url| {
      matches!(url.host_str(), Some("os-island.com" | "www.os-island.com"))
        && url.port().is_none()
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none()
    })
  }

  fn canonicalize_official_url(&mut self) {
    if self.is_official() {
      self.url = CATALOG.to_owned();
    }
  }

  fn entry(&self) -> Result<Value> {
    let mut entry = serde_json::to_value(self)?;
    entry["url"] = json!(self.reported_url());
    Ok(entry)
  }

  fn reported_url(&self) -> String {
    // Hand-authored entries bypass the managed add checks.
    let Ok(url) = Url::parse(&self.url) else {
      return String::new();
    };
    if !matches!(url.scheme(), "http" | "https") {
      return String::new();
    }
    if url.username().is_empty()
      && url.password().is_none()
      && url.query().is_none()
      && url.fragment().is_none()
    {
      self.url.clone()
    } else {
      url.origin().ascii_serialization()
    }
  }

  fn validate(&self) -> Result<()> {
    ensure!(
      identifier(&self.id),
      SourceEditError::Invalid("invalid Package Center source ID")
    );
    ensure!(
      self.index_schema == INDEX_SCHEMA,
      SourceEditError::Invalid("Package Center requires index_schema = 2")
    );
    ensure!(
      !self.namespaces.is_empty() && self.namespaces.iter().all(|name| identifier(name)),
      SourceEditError::Invalid("invalid Package Center namespace policy")
    );
    Ok(())
  }
}

/// Validation failures safe to return to a remote manager client.
#[derive(Debug)]
pub enum SourceEditError {
  Invalid(&'static str),
  Conflict(&'static str),
  Missing,
}

impl fmt::Display for SourceEditError {
  fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str(match self {
      Self::Invalid(message) | Self::Conflict(message) => message,
      Self::Missing => "Package Center source is not configured",
    })
  }
}

impl std::error::Error for SourceEditError {}

fn index_schema() -> u32 {
  INDEX_SCHEMA
}

fn enabled() -> bool {
  true
}

fn refresh_interval() -> u64 {
  24 * 60 * 60
}

pub(super) fn https_base(raw: &str) -> Result<Url> {
  let base = Url::parse(raw)?;
  ensure!(
    base.scheme() == "https" && base.username().is_empty() && base.password().is_none(),
    "Package Center URL must be HTTPS without credentials"
  );
  Ok(base)
}

fn read_text(config_dir: &Path) -> Result<Option<String>> {
  match File::open(config_dir.join(FILE)) {
    Ok(file) => Ok(Some(String::from_utf8(bounded(file, MAX_CONFIG_BYTES)?)?)),
    Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
    Err(error) => Err(error.into()),
  }
}

fn parse_config(text: Option<&str>) -> Result<Config> {
  let Some(text) = text else {
    return Ok(Config::default());
  };
  let mut config: Config = toml::from_str(text)?;
  for source in &mut config.sources {
    source
      .validate()
      .map_err(|error| anyhow::anyhow!("{error}"))?;
    source.canonicalize_official_url();
  }
  let mut ids = BTreeSet::new();
  for source in &config.sources {
    ensure!(
      ids.insert(source.id.as_str()),
      "duplicate Package Center source ID"
    );
  }
  for source in &config.sources {
    validate_mirror(source, &ids).map_err(|error| anyhow::anyhow!("{error}"))?;
  }
  Ok(config)
}

fn validate_mirror(source: &SourceInput, ids: &BTreeSet<&str>) -> Result<()> {
  ensure!(
    source
      .mirror
      .as_deref()
      .is_none_or(|mirror| mirror != source.id && ids.contains(mirror)),
    SourceEditError::Invalid("Package Center mirror must name another configured source")
  );
  Ok(())
}

pub(super) fn read_config(config_dir: &Path) -> Result<Config> {
  parse_config(read_text(config_dir)?.as_deref())
}

pub fn enabled_sources(paths: &Paths) -> Result<Vec<String>> {
  let mut ids: Vec<_> = read_config(&paths.config)?
    .sources
    .into_iter()
    .filter(|source| source.enabled)
    .map(|source| source.id)
    .collect();
  ids.sort_unstable();
  Ok(ids)
}

pub fn list_sources(paths: &Paths) -> Result<Value> {
  let mut config = read_config(&paths.config)?;
  config
    .sources
    .sort_unstable_by(|left, right| left.id.cmp(&right.id));
  let entries = config
    .sources
    .iter()
    .map(SourceInput::entry)
    .collect::<Result<Vec<_>>>()?;
  Ok(json!({"sources": entries}))
}

// Lock the configuration directory inode so atomic replacement of the TOML file
// keeps the same lock and a manager can refresh from a read-only configuration.
fn open_lock(paths: &Paths) -> Result<File> {
  Ok(
    OpenOptions::new()
      .read(true)
      .custom_flags(libc::O_DIRECTORY)
      .open(&paths.config)?,
  )
}

fn lock_write(paths: &Paths) -> Result<File> {
  fs::create_dir_all(&paths.config)?;
  let lock = open_lock(paths)?;
  lock.lock()?;
  Ok(lock)
}

// Keep the trust policy stable during cache publication. Refresh acquires this
// shared lock after the network request.
pub(super) fn lock_read(paths: &Paths) -> Result<File> {
  let lock = open_lock(paths)?;
  lock.lock_shared()?;
  Ok(lock)
}

fn write_config(paths: &Paths, document: &DocumentMut) -> Result<()> {
  let text = document.to_string();
  ensure!(
    text.len() as u64 <= MAX_CONFIG_BYTES,
    SourceEditError::Invalid("Package Center sources configuration exceeds its size limit")
  );
  atomic_write(&paths.config.join(FILE), text.as_bytes())
}

pub fn add_source(paths: &Paths, mut input: SourceInput) -> Result<Value> {
  input.validate()?;
  let url = https_base(&input.url).context(SourceEditError::Invalid(
    "Package Center URL must be HTTPS without credentials",
  ))?;
  ensure!(
    url.path() == "/" && url.query().is_none() && url.fragment().is_none(),
    SourceEditError::Invalid("Package Center URL must be an HTTPS origin")
  );
  input.public_key().context(SourceEditError::Invalid(
    "Package Center signing key must be 32 bytes in hex",
  ))?;
  let _lock = lock_write(paths)?;
  let text = read_text(&paths.config)?;
  let config = parse_config(text.as_deref())?;
  let ids: BTreeSet<_> = config
    .sources
    .iter()
    .map(|source| source.id.as_str())
    .collect();
  ensure!(
    !ids.contains(input.id.as_str()),
    SourceEditError::Conflict("Package Center source ID is already configured")
  );
  validate_mirror(&input, &ids)?;
  input.canonicalize_official_url();
  let entry = input.entry()?;
  let mut document: DocumentMut = text.as_deref().unwrap_or_default().parse()?;
  let table = toml_edit::ser::to_document(&input)
    .context(SourceEditError::Invalid(
      "Package Center source cannot be represented in the sources file",
    ))?
    .into_table();
  match document
    .entry("sources")
    .or_insert(Item::ArrayOfTables(ArrayOfTables::new()))
  {
    Item::ArrayOfTables(sources) => sources.push(table),
    Item::Value(toml_edit::Value::Array(sources)) => sources.push(table.into_inline_table()),
    _ => anyhow::bail!("Package Center sources must be a TOML array"),
  }
  let source = load_source(paths, input).context(SourceEditError::Invalid(
    "Package Center rotation proof does not match the local trust record",
  ))?;
  let path = cache(paths, &source);
  if let Some((payload, _)) = read_cached_payload(&source, &path).context(
    SourceEditError::Conflict("Package Center signing policy conflicts with the retained cache"),
  )? {
    super::verify_snapshot(&source, &payload, chrono::Utc::now().timestamp()).context(
      SourceEditError::Conflict("Package Center source policy conflicts with the retained index"),
    )?;
  }
  retired_cache_state(&source, &path).context(SourceEditError::Conflict(
    "Package Center signing policy conflicts with the retired cache",
  ))?;
  write_config(paths, &document)?;
  Ok(entry)
}

pub fn remove_source(paths: &Paths, id: &str) -> Result<Value> {
  ensure!(
    identifier(id),
    SourceEditError::Invalid("invalid Package Center source ID")
  );
  let _lock = lock_write(paths)?;
  let text = read_text(&paths.config)?;
  let config = parse_config(text.as_deref())?;
  let (index, selected) = config
    .sources
    .iter()
    .enumerate()
    .find(|(_, source)| source.id == id)
    .context(SourceEditError::Missing)?;
  ensure!(
    !config
      .sources
      .iter()
      .any(|source| source.mirror.as_deref() == Some(id)),
    SourceEditError::Conflict("Package Center source is configured as a mirror by another source")
  );
  let entry = selected.entry()?;
  let mut document: DocumentMut = text.as_deref().unwrap_or_default().parse()?;
  match &mut document["sources"] {
    Item::ArrayOfTables(sources) => {
      sources.remove(index);
      if sources.is_empty() {
        document["sources"] = Item::Value(Array::new().into());
      }
    }
    Item::Value(toml_edit::Value::Array(sources)) => {
      sources.remove(index);
    }
    _ => anyhow::bail!("Package Center sources must be a TOML array"),
  }
  write_config(paths, &document)?;
  Ok(entry)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn sources_default_to_v2_and_reject_explicit_v1_without_rewriting_configuration() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(temp.path()).unwrap();
    fs::create_dir_all(&paths.config).unwrap();
    let key = "ab".repeat(32);
    let raw = format!(
      "[[sources]]\nid = \"island\"\nurl = \"https://os-island.com\"\npublic_key = \"{key}\"\nnamespaces = [\"island\"]\n"
    );
    let config = paths.config.join(FILE);
    fs::write(&config, &raw).unwrap();
    let source = &list_sources(&paths).unwrap()["sources"][0];
    assert_eq!(source["url"], CATALOG);
    assert_eq!(source["index_schema"], 2);
    assert_eq!(source["public_key"], key);
    assert_eq!(fs::read_to_string(&config).unwrap(), raw);
    let explicit_v1 = format!("{raw}index_schema = 1\n");
    fs::write(&config, &explicit_v1).unwrap();
    assert!(
      list_sources(&paths)
        .unwrap_err()
        .to_string()
        .contains("requires index_schema = 2")
    );
    assert_eq!(fs::read_to_string(config).unwrap(), explicit_v1);
  }

  #[test]
  fn edits_preserve_inline_config_and_existing_advanced_fields() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(temp.path()).unwrap();
    fs::create_dir_all(&paths.config).unwrap();
    let config = paths.config.join(FILE);
    let key = "ab".repeat(32);
    let original = format!(
      "# offline lab settings\nsources = [{{ id = \"offline\", url = \"http://127.0.0.1\", public_key = \"{key}\", namespaces = [\"lab\"], enabled = false, refresh_interval_seconds = 0, index_schema = 2 }}] # operator comment\n"
    );
    fs::write(&config, &original).unwrap();
    let offline = list_sources(&paths).unwrap()["sources"][0].clone();
    let proposed = serde_json::from_value(json!({
      "id": "external",
      "url": "https://lab.invalid",
      "public_key": key,
      "namespaces": ["lab"],
    }))
    .unwrap();
    let entry = add_source(&paths, proposed).unwrap();
    assert_eq!(
      list_sources(&paths).unwrap(),
      json!({"sources": [entry, offline]})
    );
    assert_eq!(remove_source(&paths, "external").unwrap(), entry);
    assert_eq!(fs::read_to_string(&config).unwrap(), original);
  }
}
