//! Verify the generated inventory and retained Protobuf sources of a package.

use super::release::{
  DataType, EI_PYTHON_PACKAGE_PAYLOADS, EI_PYTHON_WORKER, NodeContributions, Release,
};
use crate::domain::packages::{checked_file, read_bounded};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
  collections::{BTreeMap, BTreeSet},
  fs,
  io::ErrorKind,
  path::Path,
};

pub(crate) const INDEX_PATH: &str = "generated/catalog.json";
pub(crate) const CONTRACT: &str = "isos.package-catalog@v3";
pub(crate) const FOUNDATION_PATH: &str = "generated/foundation-catalog.json";
const CATALOG_BYTES: u64 = 4 * 1024 * 1024;
const PROTO_BYTES: u64 = 1024 * 1024;
const MAX_PROTO_SOURCES: usize = 128;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedCatalog {
  pub contract: String,
  pub node_types: CatalogFile,
  pub types: CatalogFile,
  pub type_usage: CatalogFile,
  pub foundation_catalog: CatalogFile,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub proto_sources: Vec<CatalogFile>,
  #[serde(
    default,
    skip_serializing_if = "Option::is_none",
    deserialize_with = "present_plain_catalog"
  )]
  pub plain_catalog: Option<Vec<CatalogFile>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogFile {
  pub path: String,
  pub sha256: String,
}

fn present_plain_catalog<'de, D: serde::Deserializer<'de>>(
  deserializer: D,
) -> Result<Option<Vec<CatalogFile>>, D::Error> {
  Vec::deserialize(deserializer).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlainCatalog {
  type_heads: String,
  types: String,
  lock: String,
  schemas: BTreeMap<String, String>,
  descriptors: BTreeMap<String, String>,
}

fn verify_plain_catalog(
  files: &[CatalogFile],
  root: &Path,
  types: &[DataType],
  nodes: &[Value],
) -> Result<()> {
  let locate = |relative: &str| {
    let archive_path = format!("generated/proto/{relative}");
    files
      .iter()
      .find(|file| file.path == archive_path)
      .with_context(|| format!("missing Protobuf catalog artifact {relative}"))
  };
  let catalog: PlainCatalog = locate("catalog.json")?.read_json(root)?;
  ensure!(
    catalog.type_heads == "type-heads.json"
      && catalog.types == "types.json"
      && catalog.lock == "contracts.lock.json",
    "invalid Protobuf catalog artifact paths"
  );
  let exported: Vec<DataType> = locate(&catalog.types)?.read_json(root)?;
  let heads: Vec<Value> = locate(&catalog.type_heads)?.read_json(root)?;
  ensure!(
    heads
      == exported
        .iter()
        .map(super::graph_contracts::type_head)
        .collect::<Vec<_>>(),
    "Protobuf type heads differ from exported descriptors"
  );
  #[derive(Deserialize)]
  struct ReviewedProfiles {
    #[serde(default)]
    node_profiles: BTreeMap<String, String>,
  }
  let lock: ReviewedProfiles = locate(&catalog.lock)?.read_json(root)?;
  ensure!(
    lock.node_profiles == super::graph_contracts::port_profile_digests(nodes)?,
    "reviewed Protobuf port profiles differ from the release contributions"
  );
  ensure!(
    catalog.schemas.len() == exported.len()
      && catalog.descriptors.len() == exported.len()
      && files.len() == exported.len() * 2 + 4,
    "inconsistent Protobuf catalog coverage"
  );
  let mut seen = BTreeSet::new();
  for descriptor in &exported {
    ensure!(
      seen.insert(descriptor.id.as_str()) && types.contains(descriptor),
      "Protobuf descriptor differs from release contributions"
    );
    let schema = catalog
      .schemas
      .get(&descriptor.id)
      .context("missing exported schema")?;
    let binding = catalog
      .descriptors
      .get(&descriptor.id)
      .context("missing exported descriptor")?;
    ensure!(
      schema.starts_with("schemas/") && binding.starts_with("descriptors/"),
      "invalid Protobuf descriptor or schema path"
    );
    let actual: Value = locate(schema)?.read_json(root)?;
    let actual_binding: DataType = locate(binding)?.read_json(root)?;
    ensure!(
      actual == descriptor.schema && &actual_binding == descriptor,
      "Protobuf schema files differ from exported descriptor"
    );
  }
  Ok(())
}

pub(crate) fn verify_payload(root: &Path, release: &Release) -> Result<()> {
  let python_descriptors = root.join("generated/proto/types.json").try_exists()?;
  match fs::symlink_metadata(root.join(INDEX_PATH)) {
    Err(error) if error.kind() == ErrorKind::NotFound => {
      ensure!(
        !python_descriptors,
        "plain Protobuf descriptors require a generated package catalog"
      );
      return Ok(());
    }
    result => result?,
  };
  let path =
    checked_file(root, INDEX_PATH, false).context("unsafe generated package catalog index")?;
  let catalog: GeneratedCatalog = serde_json::from_slice(&read_bounded(&path, 64 * 1024)?)
    .context("invalid generated package catalog index")?;
  let contributions = release
    .node_contributions
    .as_ref()
    .context("generated catalog requires release contributions")?;
  ensure!(
    !python_descriptors || catalog.plain_catalog.is_some(),
    "plain Protobuf descriptors require a plain catalog"
  );
  if python_descriptors
    && contributions
      .processes
      .iter()
      .any(|process| process.lifecycle_adapter == EI_PYTHON_WORKER)
  {
    ensure!(
      release
        .compatibility
        .as_ref()
        .is_some_and(|compatibility| compatibility
          .required_owner_capabilities
          .iter()
          .any(|capability| capability.owner == "ei"
            && capability.capability == EI_PYTHON_PACKAGE_PAYLOADS)),
      "plain Protobuf Python workers require the {EI_PYTHON_PACKAGE_PAYLOADS} capability"
    );
  }
  catalog.verify(root, contributions)
}

impl GeneratedCatalog {
  pub(super) fn validate(&self) -> Result<()> {
    ensure!(
      self.contract == CONTRACT,
      "unsupported generated package catalog contract"
    );
    ensure!(
      self.proto_sources.len() <= MAX_PROTO_SOURCES,
      "too many package Protobuf sources"
    );
    ensure!(
      self.node_types.path.ends_with("/node-types.json"),
      "invalid generated node catalog file name"
    );
    ensure!(
      self.types.path.ends_with("/types.json") || self.types.path == "types.json",
      "invalid generated type catalog file name"
    );
    if let Some(files) = &self.plain_catalog {
      ensure!(
        !self.proto_sources.is_empty()
          && (6..=260).contains(&files.len())
          && files
            .iter()
            .any(|file| file.path == "generated/proto/catalog.json")
          && files
            .iter()
            .all(|file| file.path.starts_with("generated/proto/") && file.path.ends_with(".json")),
        "invalid generated plain Protobuf catalog"
      );
    }
    let mut paths = BTreeSet::new();
    for reference in [
      &self.node_types,
      &self.types,
      &self.type_usage,
      &self.foundation_catalog,
    ]
    .into_iter()
    .chain(&self.proto_sources)
    .chain(self.plain_catalog.iter().flatten())
    {
      ensure!(
        reference.path.len() <= 240
          && reference.path.split('/').all(|part| {
            !matches!(part, "" | "." | "..")
              && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
          })
          && paths.insert(reference.path.as_str()),
        "invalid or duplicate generated catalog path"
      );
      ensure!(
        reference.sha256.len() == 64
          && reference
            .sha256
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f')),
        "invalid generated catalog digest"
      );
    }
    ensure!(
      self
        .proto_sources
        .iter()
        .all(|reference| reference.path.ends_with(".proto")),
      "generated catalog Protobuf source must have a .proto extension"
    );
    Ok(())
  }

  pub(crate) fn verify(&self, root: &Path, contributions: &NodeContributions) -> Result<()> {
    self.validate()?;
    let nodes: Vec<Value> = self.node_types.read_json(root)?;
    ensure!(
      nodes == contributions.node_types,
      "generated node catalog differs from release contributions"
    );
    let types: Vec<DataType> = self.types.read_json(root)?;
    ensure!(
      types == contributions.data_types,
      "generated type catalog differs from release contributions"
    );
    ensure!(
      self.type_usage.path == "generated/type-usage.json",
      "invalid generated type usage file name"
    );
    let actual: Value = self.type_usage.read_json(root)?;
    let expected = serde_json::to_value(super::graph_contracts::type_usage(&nodes))?;
    ensure!(
      actual == expected,
      "generated type usage differs from node catalog"
    );
    ensure!(
      self.foundation_catalog.path == FOUNDATION_PATH,
      "invalid foundation catalog file name"
    );
    let actual: Value = self.foundation_catalog.read_json(root)?;
    ensure!(
      actual == super::graph_contracts::foundation_catalog(&nodes, &types),
      "foundation catalog differs from declared ports and datatypes"
    );
    if let Some(files) = &self.plain_catalog {
      verify_plain_catalog(files, root, &types, &nodes)?;
    }
    for reference in &self.proto_sources {
      let bytes = reference.read_checked(root, PROTO_BYTES)?;
      std::str::from_utf8(&bytes).context("generated catalog Protobuf source must be UTF-8")?;
    }
    Ok(())
  }
}

impl CatalogFile {
  fn read_json<T: DeserializeOwned>(&self, root: &Path) -> Result<T> {
    serde_json::from_slice(&self.read_checked(root, CATALOG_BYTES)?)
      .context("invalid generated package catalog JSON")
  }

  fn read_checked(&self, root: &Path, max: u64) -> Result<Vec<u8>> {
    let path = checked_file(root, &self.path, false)
      .context("unsafe or missing generated package catalog file")?;
    let bytes = read_bounded(&path, max)?;
    ensure!(
      hex::encode(Sha256::digest(&bytes)) == self.sha256,
      "generated package catalog digest mismatch"
    );
    Ok(bytes)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;
  use std::{fs, fs::File};

  #[test]
  fn verifies_type_usage_against_declared_ports() {
    let (root, mut index, mut contributions) = fixture();
    contributions.node_types[0]["inputs"] = json!([{"name":"input","data_type":"sample@v1.0"}]);
    let nodes = serde_json::to_vec(&contributions.node_types).unwrap();
    fs::write(root.path().join(&index.node_types.path), &nodes).unwrap();
    index.node_types.sha256 = hex::encode(Sha256::digest(&nodes));
    let path = "generated/type-usage.json";
    let usage = br#"{"sample@v1.0":[{"node_type":"ei.bridge.input.sample@v0.2","direction":"inputs","port":"input"}]}"#;
    fs::write(root.path().join(path), usage).unwrap();
    index.type_usage = CatalogFile {
      path: path.into(),
      sha256: hex::encode(Sha256::digest(usage)),
    };
    let foundation = serde_json::to_vec(&super::super::graph_contracts::foundation_catalog(
      &contributions.node_types,
      &[],
    ))
    .unwrap();
    fs::write(root.path().join(FOUNDATION_PATH), &foundation).unwrap();
    index.foundation_catalog.sha256 = hex::encode(Sha256::digest(&foundation));
    index.verify(root.path(), &contributions).unwrap();

    fs::write(root.path().join(path), "{}").unwrap();
    index.type_usage.sha256 = hex::encode(Sha256::digest(b"{}"));
    let failure = index.verify(root.path(), &contributions).unwrap_err();
    assert!(failure.to_string().contains("differs from node catalog"));
  }

  #[test]
  fn rejects_foundation_profile_changes_even_with_a_matching_digest() {
    let (root, mut index, contributions) = fixture();
    let bytes = br#"{"type_heads":[],"node_profiles":[]}"#;
    fs::write(root.path().join(FOUNDATION_PATH), bytes).unwrap();
    index.foundation_catalog.sha256 = hex::encode(Sha256::digest(bytes));
    let error = index.verify(root.path(), &contributions).unwrap_err();
    assert!(error.to_string().contains("foundation catalog differs"));
  }

  #[test]
  fn superseded_catalog_layouts_require_a_rebuild() {
    let (_root, catalog, _) = fixture();
    for version in ["v1", "v2"] {
      let mut index = serde_json::to_value(&catalog).unwrap();
      index["contract"] = json!(format!("isos.package-catalog@{version}"));
      let converted: GeneratedCatalog = serde_json::from_value(index.clone()).unwrap();
      assert!(converted.validate().is_err());
      index.as_object_mut().unwrap().remove("foundation_catalog");
      assert!(serde_json::from_value::<GeneratedCatalog>(index).is_err());
    }
  }

  fn fixture() -> (tempfile::TempDir, GeneratedCatalog, NodeContributions) {
    let root = tempfile::tempdir().unwrap();
    let file = |path: &str, value: &[u8]| {
      let target = root.path().join(path);
      fs::create_dir_all(target.parent().unwrap()).unwrap();
      fs::write(target, value).unwrap();
      CatalogFile {
        path: path.into(),
        sha256: hex::encode(Sha256::digest(value)),
      }
    };
    let catalog = GeneratedCatalog {
      contract: CONTRACT.into(),
      node_types: file(
        "generated/node-types.json",
        br#"[{"id":"ei.bridge.input.sample@v0.2"}]"#,
      ),
      types: file("generated/types.json", b"[]"),
      type_usage: file("generated/type-usage.json", b"{}"),
      foundation_catalog: file(FOUNDATION_PATH,
        br#"{"type_heads":[],"node_profiles":[{"node_type":"ei.bridge.input.sample@v0.2","inputs":[],"outputs":[]}]}"#),
      plain_catalog: None,
      proto_sources: vec![file("sample.proto", b"syntax = \"proto3\";")],
    };
    let contributions = serde_json::from_value(json!({
      "node_types": [{"id":"ei.bridge.input.sample@v0.2"}]
    }))
    .unwrap();
    (root, catalog, contributions)
  }

  #[test]
  fn verifies_exact_generated_catalog_and_proto_bytes() {
    let (root, catalog, contributions) = fixture();
    catalog.verify(root.path(), &contributions).unwrap();
    for path in [
      "generated/node-types.json",
      "generated/types.json",
      "sample.proto",
    ] {
      let file = root.path().join(path);
      let original = fs::read(&file).unwrap();
      fs::write(&file, b"changed").unwrap();
      assert!(
        catalog
          .verify(root.path(), &contributions)
          .unwrap_err()
          .to_string()
          .contains("digest mismatch")
      );
      fs::write(&file, original).unwrap();
    }
  }

  #[test]
  fn archive_receipt_binds_generated_proto_and_catalog() {
    use crate::app::config::Paths;
    use crate::domain::{packages, registry::release::Release};

    let (root, mut catalog, _) = fixture();
    fs::write(root.path().join(&catalog.node_types.path), b"[]").unwrap();
    catalog.node_types.sha256 = hex::encode(Sha256::digest(b"[]"));
    let foundation = br#"{"type_heads":[],"node_profiles":[]}"#;
    fs::write(root.path().join(FOUNDATION_PATH), foundation).unwrap();
    catalog.foundation_catalog.sha256 = hex::encode(Sha256::digest(foundation));
    let uuid = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
    let lineage_file = root.path().join("package-lineage.json");
    fs::write(
      &lineage_file,
      serde_json::to_vec(&json!({
        "contract":"isos.package-lineage.v1","id":"test/inventory","version":"0.2.0","uuid":uuid
      }))
      .unwrap(),
    )
    .unwrap();
    fs::write(
      root.path().join(INDEX_PATH),
      serde_json::to_vec(&catalog).unwrap(),
    )
    .unwrap();
    let archive = root.path().join("package.tar.gz");
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
      File::create(&archive).unwrap(),
      flate2::Compression::default(),
    ));
    for reference in [
      &catalog.node_types,
      &catalog.types,
      &catalog.type_usage,
      &catalog.foundation_catalog,
      &catalog.proto_sources[0],
    ] {
      builder
        .append_path_with_name(root.path().join(&reference.path), &reference.path)
        .unwrap();
    }
    builder
      .append_path_with_name(lineage_file, "package-lineage.json")
      .unwrap();
    builder
      .append_path_with_name(root.path().join(INDEX_PATH), INDEX_PATH)
      .unwrap();
    builder.into_inner().unwrap().finish().unwrap();
    let archive_bytes = fs::read(&archive).unwrap();
    let archive_sha256 = hex::encode(Sha256::digest(&archive_bytes));
    let mut manifest = json!({
      "contract":"isos.package@v1", "schema_version":"0.2.4", "id":"test/inventory",
      "kind":"component", "version":"0.2.0", "source_commit":"a".repeat(40),
      "node_contributions":{},
      "contracts":["isos.package-lineage.v1",format!("isos.package-uuid.{uuid}")],
      "assets":[{
        "os":std::env::consts::OS, "arch":std::env::consts::ARCH,
        "url":"https://github.com/test/inventory/releases/download/v0.2.0/package.tar.gz",
        "size_bytes":archive_bytes.len(), "sha256":archive_sha256
      }]
    });
    let release: Release = serde_json::from_value(manifest.clone()).unwrap();
    release.validate().unwrap();
    manifest["generated_catalog"] = serde_json::to_value(&catalog).unwrap();
    assert!(serde_json::from_value::<Release>(manifest).is_err());

    let paths = Paths {
      config: root.path().join("config"),
      data: root.path().join("data"),
      runtime: root.path().join("run"),
      qualification_projection: None,
    };
    let installed = packages::install_local(&paths, &release, &archive).unwrap_or_else(|error| {
      panic!(
        "{error:#} {:?}",
        error.downcast_ref::<packages::PackageFailure>()
      )
    });
    let verified = packages::verify(&paths, "test/inventory", "0.2.0").unwrap();
    assert_eq!(
      verified.receipt.asset_sha256.as_deref(),
      Some(archive_sha256.as_str())
    );
    assert!(verified.receipt.payload_sha256.is_some());
    assert_eq!(
      fs::read(installed.join("sample.proto")).unwrap(),
      b"syntax = \"proto3\";"
    );
    fs::write(installed.join("sample.proto"), b"changed source").unwrap();
    assert!(packages::verify(&paths, "test/inventory", "0.2.0").is_err());
  }

  #[test]
  fn rejects_catalogs_with_other_contributions_even_when_file_digest_matches() {
    let (root, catalog, mut contributions) = fixture();
    contributions.node_types.clear();
    assert!(
      catalog
        .verify(root.path(), &contributions)
        .unwrap_err()
        .to_string()
        .contains("differs from release")
    );
  }

  #[test]
  fn rejects_traversal_duplicates_and_symlinks() {
    let (root, catalog, contributions) = fixture();
    let mut invalid = catalog.clone();
    invalid.proto_sources[0].path = "../sample.proto".into();
    assert!(invalid.validate().is_err());
    invalid = catalog.clone();
    invalid.proto_sources.push(invalid.proto_sources[0].clone());
    assert!(invalid.validate().is_err());
    let source = root.path().join("sample.proto");
    fs::rename(&source, root.path().join("other.proto")).unwrap();
    std::os::unix::fs::symlink("other.proto", source).unwrap();
    assert!(
      catalog
        .verify(root.path(), &contributions)
        .unwrap_err()
        .to_string()
        .contains("unsafe or missing")
    );
  }
}
