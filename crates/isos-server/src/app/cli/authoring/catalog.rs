//! Build archive-owned catalog files and project explicitly selected Protobuf inputs.
use super::{File, Path, Sha256, packages};
use crate::domain::registry::{
  generated_catalog::{CONTRACT, CatalogFile, GeneratedCatalog, INDEX_PATH},
  graph_contracts, proto_pool,
};
use anyhow::{Context, Result, ensure};
use flate2::write::GzEncoder;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::Digest;
use std::{
  collections::{BTreeMap, BTreeSet},
  io::Cursor,
};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ProtoSources {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  root: Option<String>,
  sources: Vec<String>,
}

pub(super) mod plain;

impl Default for ProtoSources {
  fn default() -> Self {
    Self {
      root: None,
      sources: vec!["types.proto".into()],
    }
  }
}

type Archive = tar::Builder<GzEncoder<File>>;

fn append(archive: &mut Archive, path: String, bytes: &[u8]) -> Result<CatalogFile> {
  let mut header = tar::Header::new_gnu();
  header.set_mode(0o644);
  header.set_size(bytes.len() as u64);
  header.set_cksum();
  archive.append_data(&mut header, &path, Cursor::new(bytes))?;
  Ok(CatalogFile {
    path,
    sha256: hex::encode(Sha256::digest(bytes)),
  })
}

struct ProtoInputs {
  root: std::path::PathBuf,
  files: BTreeMap<std::path::PathBuf, Vec<u8>>,
  sources: Vec<String>,
}

fn stage_protos(source: &Path, spec: &ProtoSources) -> Result<ProtoInputs> {
  ensure!(
    (1..=128).contains(&spec.sources.len()),
    "protobuf.sources must contain one to 128 files"
  );
  let root = spec.root.as_deref().unwrap_or("proto");
  ensure!(!root.is_empty(), "protobuf.root cannot be empty");
  let mut inputs = BTreeMap::new();
  proto_pool::collect_canonical(&super::python::canonical_proto_root()?, &mut inputs)?;
  let mut compiler_inputs = BTreeMap::new();
  let compiler_root = super::python::compiler_proto_root()?.join("google/protobuf");
  match compiler_root.try_exists() {
    Ok(true) => proto_pool::collect_canonical(&compiler_root, &mut compiler_inputs)?,
    Ok(false) => (),
    Err(error) => return Err(error).context("inspect compiler Protobuf includes"),
  }
  for (name, bytes) in compiler_inputs {
    let path = Path::new("google/protobuf").join(name);
    ensure!(
      !inputs.contains_key(&path),
      "duplicated compiler Protobuf input: {}",
      path.display()
    );
    inputs.insert(path, bytes);
  }
  let mut seen = BTreeSet::new();
  for name in &spec.sources {
    ensure!(
      name.len() <= 234
        && name.ends_with(".proto")
        && name.split('/').all(|part| {
          !matches!(part, "" | "." | "..")
            && part
              .bytes()
              .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
        && !name.starts_with('-')
        && seen.insert(name),
      "invalid or duplicate package Protobuf source"
    );
  }
  for &name in &seen {
    let original = packages::checked_file(source, &format!("{root}/{name}"), false)
      .with_context(|| format!("resolve Protobuf source {name}"))?;
    let bytes = packages::read_bounded(&original, 1024 * 1024)?;
    std::str::from_utf8(&bytes).context("Protobuf source must be UTF-8")?;
    ensure!(
      !inputs.contains_key(Path::new(name)),
      "package Protobuf import path overlaps a canonical input: {name}"
    );
    inputs.insert(name.into(), bytes);
  }
  let root = proto_pool::snapshot(&crate::app::config::contract_pool_root()?, &inputs)?;
  Ok(ProtoInputs {
    root,
    files: inputs,
    sources: seen.into_iter().cloned().collect(),
  })
}

impl ProtoInputs {
  fn compile(&self, output: &Path, plain: Option<(&str, &[String])>) -> Result<()> {
    let mut command = super::python::proto_compiler(&self.root, output)?;
    if let Some((uuid, exports)) = plain {
      command.args(["--package-uuid", uuid]);
      for export in exports {
        command.args(["--export", export]);
      }
    }
    let result = command
      .arg("--")
      .args(&self.sources)
      .current_dir(&self.root)
      .output()
      .context("run the prepared EI Protobuf compiler")?;
    ensure!(
      result.status.success(),
      "package Protobuf compilation failed: {}",
      String::from_utf8_lossy(&result.stderr).trim()
    );
    Ok(())
  }

  fn append_sources(&self, archive: &mut Archive) -> Result<Vec<CatalogFile>> {
    self
      .sources
      .iter()
      .map(|name| {
        append(
          archive,
          format!("proto/{name}"),
          &self.files[Path::new(name)],
        )
      })
      .collect()
  }
}

pub(super) fn build(
  source: &Path,
  staging: &Path,
  spec: Option<&ProtoSources>,
  package_uuid: &str,
  contributions: &mut Value,
  archive: &mut Archive,
) -> Result<()> {
  let lock = plain::read_lock(source)?;
  let defaults = ProtoSources::default();
  let spec = spec.or_else(|| lock.as_ref().map(|_| &defaults));
  let mut plain_catalog = None;
  let proto_sources = if let Some(proto) = spec {
    let inputs = stage_protos(source, proto)?;
    let work = tempfile::tempdir_in(staging)?;
    let compiled: Vec<Value> = if let Some(lock) = lock {
      let reviewed = plain::compile(&inputs, work.path(), package_uuid, &lock.selections())?;
      lock.verify(&reviewed.lock)?;
      plain_catalog = Some(reviewed.append(archive)?);
      reviewed.types()
    } else {
      inputs.compile(work.path(), None)?;
      serde_json::from_slice(&packages::read_bounded(
        &work.path().join("data_types.json"),
        4 * 1024 * 1024,
      )?)?
    };
    let references = inputs.append_sources(archive)?;
    let object = contributions
      .as_object_mut()
      .context("SDK contributions must be an object")?;
    let types = object
      .entry("data_types")
      .or_insert_with(|| Value::Array(Vec::new()))
      .as_array_mut()
      .context("SDK data types must be an array")?;
    for descriptor in compiled {
      match types
        .iter()
        .find(|existing| existing["id"] == descriptor["id"])
      {
        Some(existing) => ensure!(
          existing == &descriptor,
          "Protobuf descriptor conflicts with declared type {}",
          descriptor["id"]
        ),
        None => types.push(descriptor),
      }
    }
    references
  } else {
    Vec::new()
  };
  let empty = Vec::new();
  let mut copied = |key: &str, path: &str| -> Result<CatalogFile> {
    let values = contributions[key].as_array().unwrap_or(&empty);
    let json = super::source_manifest::encode_json(values)?;
    ensure!(
      json.len() <= 4 * 1024 * 1024,
      "generated catalog file is too large"
    );
    append(archive, path.into(), &json)
  };
  let node_types = copied("node_types", "generated/node-types.json")?;
  let types = copied("data_types", "generated/types.json")?;
  let nodes = contributions["node_types"]
    .as_array()
    .map_or(&[][..], Vec::as_slice);
  let usage = super::source_manifest::encode_json(&graph_contracts::type_usage(nodes))?;
  ensure!(
    usage.len() <= 4 * 1024 * 1024,
    "generated type usage is too large"
  );
  let index = GeneratedCatalog {
    contract: CONTRACT.into(),
    node_types,
    types,
    type_usage: Some(append(archive, "generated/type-usage.json".into(), &usage)?),
    proto_sources,
    plain_catalog,
  };
  append(archive, INDEX_PATH.into(), &serde_json::to_vec(&index)?)?;
  Ok(())
}
