//! Review and materialize package-owned schemas from the plain Protobuf projection.

use super::{Archive, CatalogFile, ProtoInputs, append, packages, stage_protos};
use crate::app::cli::package::{
  authoring::{TargetInterface, source_manifest},
  bindings,
};
use crate::domain::registry::{graph_contracts, release::DataType};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  collections::{BTreeMap, BTreeSet},
  fs,
  io::{ErrorKind, Write},
  path::{Path, PathBuf},
};

pub(crate) const LOCK_PATH: &str = "contracts.lock.json";
const CANDIDATE_LOCK: &str = "contracts.lock.candidate.json";
const POLICY: &str = "isos.proto.closed-json@v1";
const MAX_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Lock {
  policy: String,
  package_uuid: String,
  inputs: BTreeMap<String, String>,
  exports: BTreeMap<String, LockedExport>,
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub(super) node_profiles: BTreeMap<String, String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub(super) standalone: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct LockedExport {
  version: String,
  wire_sha256: String,
  descriptor_sha256: String,
}

#[derive(Deserialize)]
struct Projection {
  policy: String,
  files: Vec<String>,
  exports: BTreeMap<String, Export>,
}

#[derive(Deserialize)]
struct Export {
  descriptor: DataType,
  wire_sha256: String,
}

pub(super) struct Reviewed {
  pub(super) lock: Lock,
  projection: Projection,
}

fn digest(bytes: &[u8]) -> String {
  hex::encode(Sha256::digest(bytes))
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
  let parent = path
    .parent()
    .context("generated output needs a parent directory")?;
  fs::create_dir_all(parent)?;
  let mut stage = tempfile::NamedTempFile::new_in(parent)?;
  stage.write_all(bytes)?;
  stage.as_file().sync_all()?;
  stage.persist(path)?;
  Ok(())
}

fn version(value: &str) -> Result<(u64, u64)> {
  let (major, minor) = value
    .split_once('.')
    .context("expected a major.minor type version")?;
  Ok((major.parse()?, minor.parse()?))
}

pub(super) fn read_lock(source: &Path) -> Result<Option<Lock>> {
  match fs::symlink_metadata(source.join(LOCK_PATH)) {
    Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
    result => {
      result?;
      let path = packages::checked_file(source, LOCK_PATH, false)?;
      let lock: Lock = serde_json::from_slice(&packages::read_bounded(&path, MAX_BYTES)?)
        .context("invalid package contract lock")?;
      ensure!(
        lock.policy == POLICY && !lock.exports.is_empty(),
        "unknown or empty package contract lock"
      );
      Ok(Some(lock))
    }
  }
}

impl Lock {
  pub(super) fn selections(&self) -> Vec<String> {
    self
      .exports
      .iter()
      .map(|(symbol, entry)| format!("{symbol}@v{}", entry.version))
      .collect()
  }

  pub(super) fn verify(&self, generated: &Self) -> Result<()> {
    ensure!(
      self == generated,
      "{LOCK_PATH} differs from the generated contract; review with isos proto generate"
    );
    Ok(())
  }

  fn allows_update(&self, generated: &Self) -> Result<()> {
    ensure!(
      self.package_uuid == generated.package_uuid,
      "package UUID differs from the reviewed contract lock"
    );
    for (symbol, next) in &generated.exports {
      if let Some(previous) = self.exports.get(symbol) {
        ensure!(
          previous == next || version(&next.version)? > version(&previous.version)?,
          "published-shape change for {symbol}@v{} requires an explicit new export version",
          next.version
        );
      }
    }
    for (identity, next) in &generated.node_profiles {
      ensure!(
        self
          .node_profiles
          .get(identity)
          .is_none_or(|previous| previous == next),
        "public port profile changed for {identity}; select a new exact node type ID"
      );
    }
    Ok(())
  }
}

pub(super) fn compile(
  inputs: &ProtoInputs,
  work: &Path,
  uuid: &str,
  exports: &[String],
) -> Result<Reviewed> {
  ensure!(
    (1..=128).contains(&exports.len()),
    "select 1 to 128 graph payloads with --export"
  );
  inputs.compile(work, Some((uuid, exports, false)))?;
  review(inputs, uuid, read_projection(work)?, None)
}

fn read_projection(work: &Path) -> Result<Projection> {
  Ok(serde_json::from_slice(&packages::read_bounded(
    &work.join("plain_types.json"),
    MAX_BYTES,
  )?)?)
}

fn review(
  inputs: &ProtoInputs,
  uuid: &str,
  projection: Projection,
  standalone: Option<Vec<String>>,
) -> Result<Reviewed> {
  ensure!(
    projection.policy == POLICY,
    "unsupported package projection policy"
  );
  let mut locked = BTreeMap::new();
  for (symbol, export) in &projection.exports {
    locked.insert(
      symbol.clone(),
      LockedExport {
        version: export.descriptor.version.clone(),
        wire_sha256: export.wire_sha256.clone(),
        descriptor_sha256: digest(&serde_json::to_vec(&export.descriptor)?),
      },
    );
  }
  let files = projection
    .files
    .iter()
    .map(|path| {
      let bytes = inputs
        .files
        .get(Path::new(path))
        .context("Protobuf import escaped the verified snapshot")?;
      Ok((path.clone(), digest(bytes)))
    })
    .collect::<Result<_>>()?;
  Ok(Reviewed {
    lock: Lock {
      policy: POLICY.into(),
      package_uuid: uuid.into(),
      inputs: files,
      exports: locked,
      node_profiles: BTreeMap::new(),
      standalone,
    },
    projection,
  })
}

fn select_ports(projection: &Projection, nodes: &[Value]) -> BTreeSet<String> {
  let symbols: BTreeMap<_, _> = projection
    .exports
    .iter()
    .map(|(symbol, item)| (item.descriptor.id.as_str(), symbol))
    .collect();
  nodes
    .iter()
    .flat_map(crate::domain::registry::graph_contracts::ports)
    .filter_map(|(_, port)| port["data_type"].as_str())
    .filter_map(|id| symbols.get(id))
    .map(|name| (*name).clone())
    .collect()
}

fn discover(
  source: &Path,
  inputs: &ProtoInputs,
  work: &Path,
  spec: &crate::app::cli::package::authoring::Source,
  versions: &[String],
  standalone: Vec<String>,
  mut nodes: Vec<Value>,
) -> Result<Reviewed> {
  let uuid = &spec.package.uuid;
  inputs.compile(work, Some((uuid, versions, true)))?;
  let mut projection = read_projection(work)?;
  let candidates = work.join("plain_types.json");
  let headers = work.join("cpp-payloads");
  if spec
    .nodes
    .iter()
    .any(|target| target.interface == TargetInterface::EosNative)
  {
    projection.write_cpp_payloads(&headers)?;
  }
  for (name, target) in super::super::node_targets(&spec.nodes)? {
    let stage = tempfile::tempdir_in(work)?;
    let inventory: Value = match target.interface {
      TargetInterface::EiWorker => {
        super::super::python::export(source, target, stage.path(), Some(&candidates))?;
        serde_json::from_reader(fs::File::open(
          stage.path().join("inventory/inventory.json"),
        )?)?
      }
      TargetInterface::EosNative => {
        super::super::cpp::build(source, name, stage.path(), Some(&headers))?.1
      }
    };
    nodes.extend(
      inventory["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|node| node["node_type"].clone()),
    );
  }
  let mut selected = select_ports(&projection, &nodes);
  for symbol in &standalone {
    ensure!(
      projection.exports.contains_key(symbol),
      "standalone Protobuf export {symbol} is unavailable or unsupported"
    );
    selected.insert(symbol.clone());
  }
  ensure!(
    !selected.is_empty(),
    "no generated Protobuf payloads are used by graph ports; use --export for a standalone type"
  );
  projection
    .exports
    .retain(|symbol, _| selected.contains(symbol));
  let mut reviewed = review(inputs, uuid, projection, Some(standalone))?;
  reviewed.lock.node_profiles = graph_contracts::port_profile_digests(&nodes)?;
  Ok(reviewed)
}

impl Projection {
  fn write_cpp_payloads(&self, output: &Path) -> Result<()> {
    for (symbol, export) in &self.exports {
      bindings::write_cpp_payload(output, symbol, &export.descriptor)
        .with_context(|| format!("generate C++ payload for {symbol}"))?;
    }
    Ok(())
  }
}

impl Reviewed {
  pub(super) fn write_cpp_payloads(&self, output: &Path) -> Result<()> {
    self.projection.write_cpp_payloads(output)
  }

  pub(super) fn check_graph_exports(&self, contributions: &Value) -> Result<()> {
    let nodes = contributions["node_types"]
      .as_array()
      .map_or(&[][..], Vec::as_slice);
    ensure!(
      self.lock.node_profiles == graph_contracts::port_profile_digests(nodes)?,
      "public node ports differ from contracts.lock.json; review with isos proto generate --write-lock"
    );
    if let Some(standalone) = &self.lock.standalone {
      let mut selected = select_ports(&self.projection, nodes);
      selected.extend(standalone.iter().cloned());
      ensure!(
        selected == self.projection.exports.keys().cloned().collect(),
        "graph port usage differs from contracts.lock.json; review with isos proto generate --write-lock"
      );
    }
    Ok(())
  }

  pub(super) fn types(&self) -> Vec<Value> {
    self
      .projection
      .exports
      .values()
      .map(|item| json!(item.descriptor))
      .collect()
  }

  fn artifacts(&self, lock_name: &str) -> Result<BTreeMap<PathBuf, Vec<u8>>> {
    let mut artifacts = BTreeMap::new();
    let mut schemas = BTreeMap::new();
    let mut heads = Vec::new();
    let mut descriptors = BTreeMap::new();
    for (symbol, export) in &self.projection.exports {
      let descriptor = &export.descriptor;
      let path = format!("schemas/{symbol}.json");
      schemas.insert(&descriptor.id, path.clone());
      artifacts.insert(
        path.into(),
        source_manifest::encode_json(&descriptor.schema)?,
      );
      let descriptor_path = format!("descriptors/{symbol}.json");
      descriptors.insert(&descriptor.id, descriptor_path.clone());
      artifacts.insert(
        descriptor_path.into(),
        source_manifest::encode_json(descriptor)?,
      );
      heads.push(crate::domain::registry::graph_contracts::type_head(
        descriptor,
      ));
    }
    artifacts.insert(
      "type-heads.json".into(),
      source_manifest::encode_json(&heads)?,
    );
    artifacts.insert(
      "types.json".into(),
      source_manifest::encode_json(&self.types())?,
    );
    artifacts.insert(lock_name.into(), source_manifest::encode_json(&self.lock)?);
    artifacts.insert(
      "catalog.json".into(),
      source_manifest::encode_json(&json!({
        "type_heads": "type-heads.json",
        "types": "types.json",
        "lock": lock_name,
        "schemas": schemas,
        "descriptors": descriptors,
      }))?,
    );
    Ok(artifacts)
  }

  fn preview(&self) -> Result<BTreeMap<PathBuf, Vec<u8>>> {
    let mut artifacts = self.artifacts(CANDIDATE_LOCK)?;
    let mut index = BTreeMap::new();
    for (symbol, export) in &self.projection.exports {
      let directory = format!("bindings/{symbol}");
      let binding = match bindings::outputs(&export.descriptor) {
        Ok(files) => {
          for (name, contents) in files {
            artifacts.insert(Path::new(&directory).join(name), contents);
          }
          json!({"directory": directory})
        }
        Err(error) => json!({"reason": format!("{error:#}")}),
      };
      index.insert(&export.descriptor.id, binding);
    }
    let path = PathBuf::from("catalog.json");
    let contents = artifacts
      .get_mut(&path)
      .context("missing Protobuf preview catalog")?;
    let mut catalog: Value = serde_json::from_slice(contents)?;
    catalog["bindings"] = serde_json::to_value(index)?;
    *contents = source_manifest::encode_json(&catalog)?;
    Ok(artifacts)
  }

  pub(super) fn append(&self, archive: &mut Archive) -> Result<Vec<CatalogFile>> {
    self
      .artifacts(LOCK_PATH)?
      .into_iter()
      .map(|(path, bytes)| {
        append(
          archive,
          format!("generated/proto/{}", path.display()),
          &bytes,
        )
      })
      .collect()
  }
}

pub(in crate::app) fn generate(
  source: &Path,
  output: Option<&Path>,
  exports: &[String],
  write_lock: bool,
  check: bool,
) -> Result<()> {
  let source = source.canonicalize().context("locate package checkout")?;
  let spec = source_manifest::load(&source)?.spec;
  let uuid = &spec.package.uuid;
  crate::domain::packages::lineage::Lineage::new(&spec.package.id, &spec.package.version, uuid)?;
  let _review_lock = if write_lock {
    let directory = source.join("build/contracts");
    fs::create_dir_all(&directory)?;
    let file = fs::OpenOptions::new()
      .create(true)
      .truncate(false)
      .write(true)
      .open(directory.join(".review.lock"))?;
    file.lock().context("lock package contract review")?;
    Some(file)
  } else {
    None
  };
  let previous = read_lock(&source)?;
  let selected = if exports.is_empty() {
    previous.as_ref().map_or_else(Vec::new, Lock::selections)
  } else {
    exports
      .iter()
      .map(|selection| {
        if !selection.contains('@')
          && let Some(entry) = previous
            .as_ref()
            .and_then(|lock| lock.exports.get(selection))
        {
          return format!("{selection}@v{}", entry.version);
        }
        selection.clone()
      })
      .collect()
  };
  let defaults = super::ProtoSources::default();
  let inputs = stage_protos(&source, spec.protobuf.as_ref().unwrap_or(&defaults))?;
  let work = tempfile::tempdir()?;
  let linked_nodes = source_manifest::contributions(&source, &spec)?
    .map_or_else(Vec::new, |contributions| contributions.node_types);
  let result = if !spec.nodes.is_empty() || !linked_nodes.is_empty() {
    let mut versions = BTreeMap::new();
    if let Some(lock) = &previous {
      for selection in lock.selections() {
        versions.insert(
          selection.split('@').next().unwrap_or_default().to_owned(),
          selection,
        );
      }
    }
    let standalone = if exports.is_empty() {
      previous
        .as_ref()
        .map_or_else(Vec::new, |lock| lock.standalone.clone().unwrap_or_default())
    } else {
      let mut names = BTreeSet::new();
      for selection in selected {
        let symbol = selection.split('@').next().unwrap_or_default().to_owned();
        ensure!(
          names.insert(symbol.clone()),
          "duplicate Protobuf export {symbol}"
        );
        versions.insert(symbol, selection);
      }
      names.into_iter().collect()
    };
    discover(
      &source,
      &inputs,
      work.path(),
      &spec,
      &versions.into_values().collect::<Vec<_>>(),
      standalone,
      linked_nodes,
    )?
  } else {
    ensure!(
      !selected.is_empty(),
      "select local messages with --export when creating the package lock"
    );
    compile(&inputs, work.path(), uuid, &selected)?
  };
  if write_lock && let Some(previous) = &previous {
    previous.allows_update(&result.lock)?;
  }
  let default_output = source.join("build/contracts");
  if check {
    previous
      .as_ref()
      .context("package contract lock is missing")?
      .verify(&result.lock)?;
    if output.is_none() && !default_output.join("catalog.json").try_exists()? {
      println!("{}", source.join(LOCK_PATH).display());
      return Ok(());
    }
  }
  let output = output.unwrap_or(&default_output);
  if !check {
    fs::create_dir_all(output)?;
  }
  ensure!(
    output.canonicalize()? != source,
    "generated contracts require a separate output directory"
  );
  for (relative, bytes) in result.preview()? {
    let path = output.join(relative);
    if check {
      ensure!(
        fs::read(&path).ok().as_deref() == Some(&bytes),
        "stale generated file: {}",
        path.display()
      );
    } else {
      atomic_write(&path, &bytes)?;
    }
  }
  if write_lock {
    atomic_write(
      &source.join(LOCK_PATH),
      &source_manifest::encode_json(&result.lock)?,
    )?;
  } else if !check && previous.as_ref() != Some(&result.lock) {
    eprintln!("generated a candidate lock; review it before using --write-lock");
  }
  println!("{}", output.join("catalog.json").display());
  Ok(())
}
