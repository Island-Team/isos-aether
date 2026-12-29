mod catalog;
mod checker;
mod configuration;
mod cpp;
mod dependency;
mod metadata;
pub(super) mod official_sdk;
mod python;
mod python_runtime;
mod qualification;
mod rust;
mod service;
mod source_manifest;

pub(crate) use dependency::add_dependency;
pub(in crate::app) use catalog::plain::generate as generate_proto;

use super::PackageCommand;
use crate::domain::{
  packages::{self, lineage},
  registry::release::{
    Compatibility, EI_PYTHON_WORKER, PackageDependency, Platform, UUID_DEPENDENCY_SCHEMA,
    validate_dependencies,
  },
};
use anyhow::{Context, Result, ensure};
use clap::ValueEnum;
use flate2::{Compression, write::GzEncoder};
use metadata::ReleaseMetadata;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  collections::{BTreeMap, btree_map::Entry},
  fs::{self, File},
  path::{Path, PathBuf},
};

const VERSION: &str = "0.2.0";
const ARCHIVE: &str = "payload.tar.gz";

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Language {
  Rust,
  Python,
  Cpp,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Package {
  id: String,
  version: String,
  uuid: String,
  #[serde(default = "component_kind")]
  kind: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  description: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  license: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  source_url: Option<String>,
}

fn component_kind() -> String {
  "component".into()
}

/// Supported SDK build paths, identified by the runtime boundary they produce.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ValueEnum)]
pub(crate) enum TargetInterface {
  #[serde(rename = "ei.owner.stage.v1")]
  #[value(name = "ei.owner.stage.v1")]
  EiWorker,
  #[serde(rename = "isos_node_v1")]
  #[value(name = "isos_node_v1")]
  EosNative,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct NodeTarget {
  interface: TargetInterface,
  target: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  python: Option<PathBuf>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Source {
  package: Package,
  #[serde(default)]
  nodes: Vec<NodeTarget>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  package_config: Option<configuration::Configuration>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  compatibility: Option<Compatibility>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  dependencies: Vec<PackageDependency>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  contributions: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  launch: Option<String>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  files: Vec<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  protobuf: Option<catalog::ProtoSources>,
}

pub(crate) fn run(command: &PackageCommand) -> Result<bool> {
  match command {
    PackageCommand::New {
      id,
      interface,
      sdk_source,
      with_check,
      with_proto,
      output,
    } => {
      let (_, name) = packages::validate_identity(id, VERSION)?;
      let output = output.clone().unwrap_or_else(|| PathBuf::from(name));
      scaffold(
        id,
        *interface,
        sdk_source.as_deref(),
        *with_check,
        *with_proto,
        &output,
      )?;
      println!("{}", output.display());
    }
    PackageCommand::Build {
      source,
      output,
      version,
    } => {
      build(source, output, version.as_deref())?;
      println!("{}", output.join("release.json").display());
    }
    PackageCommand::Sdk { type_id, json } => {
      official_sdk::inspect(type_id.as_deref(), *json)?;
    }
    PackageCommand::PrepareCheckerRuntime {
      python,
      kit,
      sha256,
      output,
    } => {
      python_runtime::prepare(
        python.as_deref(),
        kit.as_deref().zip(sha256.as_deref()),
        output,
      )?;
      println!("{}", output.display());
    }
    _ => return Ok(false),
  }
  Ok(true)
}

fn scaffold(
  id: &str,
  interface: Option<TargetInterface>,
  sdk_source: Option<&Path>,
  with_check: bool,
  with_proto: bool,
  output: &Path,
) -> Result<()> {
  let parent = output
    .parent()
    .filter(|p| !p.as_os_str().is_empty())
    .unwrap_or_else(|| Path::new("."));
  let stage = tempfile::tempdir_in(parent)?;
  let uuid = lineage::new_uuid()?;
  let mut source = Source {
    package: Package {
      id: id.to_owned(),
      version: VERSION.into(),
      uuid,
      kind: component_kind(),
      description: None,
      license: None,
      source_url: None,
    },
    nodes: Vec::new(),
    package_config: None,
    compatibility: None,
    dependencies: Vec::new(),
    contributions: None,
    launch: None,
    files: Vec::new(),
    protobuf: None,
  };
  if let Some(interface) = interface {
    source.nodes.push(scaffold_node(
      stage.path(),
      interface,
      sdk_source,
      id,
      &source.package.uuid,
      with_proto,
    )?);
    if with_check {
      source.package_config = Some(scaffold_configuration(stage.path(), id, interface)?);
    }
  } else {
    ensure!(
      sdk_source.is_none() && !with_proto && !with_check,
      "--sdk-source, --with-proto and --with-check require an explicit --interface"
    );
    service::scaffold(stage.path(), &mut source)?;
  }
  fs::write(
    stage.path().join(packages::TOML_SOURCE_ENTRY),
    source_manifest::encode_toml(&source)?,
  )?;
  fs::write(
    stage.path().join(".gitignore"),
    "/target/\n/dist/\n/build/contracts/\n/__pycache__/\n",
  )?;
  // A fresh output directory avoids replacing even an empty user directory.
  fs::create_dir(output)
    .with_context(|| format!("create fresh package directory {}", output.display()))?;
  for entry in fs::read_dir(stage.path())? {
    let entry = entry?;
    fs::rename(entry.path(), output.join(entry.file_name()))?;
  }
  Ok(())
}

fn scaffold_node(
  stage: &Path,
  interface: TargetInterface,
  sdk_source: Option<&Path>,
  id: &str,
  uuid: &str,
  with_proto: bool,
) -> Result<NodeTarget> {
  let (namespace, name) = packages::validate_identity(id, VERSION)?;
  let payload_namespace = format!("p{}", uuid.replace('-', ""));
  let group = format!("pkg-{namespace}-{name}");
  let proto_package = with_proto.then(|| {
    // The leading components keep package IDs valid as Protobuf identifiers.
    format!("vendor_{namespace}.package_{name}").replace('-', "_")
  });
  if let Some(package) = &proto_package {
    let proto = stage.join("proto");
    fs::create_dir(&proto)?;
    fs::write(
      proto.join("types.proto"),
      format!(
        "syntax = \"proto3\";\n\npackage {package};\n\nmessage Sample {{\n  int32 value = 1;\n}}\n"
      ),
    )?;
  }
  Ok(match interface {
    TargetInterface::EiWorker => {
      python::scaffold(stage, sdk_source, id, uuid, proto_package.as_deref())?
    }
    TargetInterface::EosNative => {
      ensure!(
        sdk_source.is_none(),
        "the C++ scaffold includes its SDK headers"
      );
      cpp::scaffold(stage, &payload_namespace, &group, proto_package.as_deref())?;
      NodeTarget {
        interface,
        target: cpp::TARGET.into(),
        python: None,
      }
    }
  })
}

fn scaffold_configuration(
  stage: &Path,
  id: &str,
  interface: TargetInterface,
) -> Result<configuration::Configuration> {
  let language = match interface {
    TargetInterface::EiWorker => Language::Python,
    TargetInterface::EosNative => Language::Cpp,
  };
  let runtime = matches!(interface, TargetInterface::EiWorker).then(|| "checker-runtime".into());
  let checker = checker::scaffold(stage, language, runtime)?;
  let descriptor = configuration::SOURCE_DESCRIPTOR;
  let template = configuration::SOURCE_TEMPLATE;
  fs::create_dir(stage.join("config"))?;
  let package = json!({"en":"Package","cn":"软件包"});
  let host = json!({"en":"Host settings","cn":"本地设置"});
  let width = json!({"en":"Width (px)","cn":"宽度（像素）"});
  let width_description =
    json!({"en":"Width must be divisible by 32.","cn":"宽度须为 32 的倍数。"});
  let form = json!({
    "contract": "isos.package-config@v1",
    "schema_version": "0.1.0",
    "sections": [
      {"id":"package","label":package,"description":package,"fields":[
        {"name":"id","type":"string","required":true,"label":package,"description":package}
      ]},
      {"id":"host","label":host,"description":host,"fields":[
        {"name":"width","type":"integer","required":true,"default":1280,"min":64,"max":2048,
         "label":width,"description":width_description}
      ]}
    ]
  });
  serde_json::to_writer_pretty(File::create(stage.join(descriptor))?, &form)?;
  fs::write(
    stage.join(template),
    format!("[package]\nid = {id:?}\n\n[host]\nwidth = 1280\n"),
  )?;
  Ok(configuration::Configuration {
    descriptor: descriptor.into(),
    template: template.into(),
    checker: Some(checker),
  })
}

fn build(source: &Path, output: &Path, version: Option<&str>) -> Result<()> {
  let source = source.canonicalize().context("locate package source")?;
  let spec = source_manifest::load(&source)?.spec;
  let linked = source_manifest::contributions(&source, &spec)?;
  let version = version.unwrap_or(&spec.package.version);
  semver::Version::parse(version).context("package build requires a numeric release version")?;
  packages::validate_identity(&spec.package.id, version)?;
  let lineage = lineage::Lineage::new(&spec.package.id, version, &spec.package.uuid)?;
  let schema_version = UUID_DEPENDENCY_SCHEMA;
  validate_dependencies(
    &spec.package.id,
    Some(&spec.package.uuid),
    schema_version,
    &spec.dependencies,
  )?;
  let targets = node_targets(&spec.nodes)?;
  let has_contract_lock = source.join(catalog::plain::LOCK_PATH).try_exists()?;
  ensure!(
    spec.protobuf.is_some()
      || has_contract_lock
      || !source.join("proto/types.proto").try_exists()?,
    "plain Protobuf sources require contracts.lock.json; use isos proto generate --write-lock"
  );
  ensure!(
    !targets.is_empty()
      || spec.package_config.is_some()
      || spec.contributions.is_some()
      || spec.protobuf.is_some()
      || has_contract_lock,
    "package build requires SDK nodes, linked contributions, Protobuf types, or a configuration"
  );
  let has_python = targets
    .values()
    .any(|target| target.interface == TargetInterface::EiWorker);
  let mut metadata = ReleaseMetadata::resolve(
    &source,
    &spec.package,
    version,
    spec.compatibility,
    has_python,
    has_python && has_contract_lock,
  )?;

  fs::create_dir_all(output)?;
  let output = output.canonicalize()?;
  let stage = tempfile::tempdir_in(&output)?;
  let archive_path = stage.path().join(ARCHIVE);
  let release_path = stage.path().join("release.json");
  ensure!(
    ["release.json", ARCHIVE]
      .iter()
      .all(|name| !output.join(name).exists()),
    "package output already contains release artifacts"
  );

  let platform = Platform::current();
  let mut archive = tar::Builder::new(GzEncoder::new(
    File::create(&archive_path)?,
    Compression::default(),
  ));
  // Package admission accepts regular file contents, including holes read as zeroes.
  archive.sparse(false);
  for (interface, probe) in [
    (TargetInterface::EiWorker, packages::EI_WORKER_PROBE_PATH),
    (
      TargetInterface::EosNative,
      packages::EOS_SOFTWARE_PROBE_PATH,
    ),
    (
      TargetInterface::EosNative,
      packages::EOS_POOL_ROUTE_PROBE_PATH,
    ),
  ] {
    if targets.values().any(|target| target.interface == interface) {
      qualification::append_probe(&source, probe, &mut archive)?;
    }
  }
  let configuration = spec
    .package_config
    .as_ref()
    .map(|config| configuration::stage(&source, stage.path(), config, &spec.package.id))
    .transpose()?;
  let prepared = catalog::prepare_plain(
    &source,
    stage.path(),
    spec.protobuf.as_ref(),
    &spec.package.uuid,
  )?;
  let cpp_headers = if targets
    .values()
    .any(|target| target.interface == TargetInterface::EosNative)
  {
    prepared
      .as_ref()
      .map(|contracts| {
        let headers = stage.path().join("cpp-contracts");
        contracts.write_cpp_payloads(&headers)?;
        Ok::<_, anyhow::Error>(headers)
      })
      .transpose()?
  } else {
    None
  };
  let mut inventory = PackageInventory::default();
  for (name, target) in &targets {
    let output = stage.path().join(name);
    fs::create_dir(&output)?;
    match target.interface {
      TargetInterface::EiWorker => {
        let binary = python::export(
          &source,
          target,
          &output,
          prepared.as_ref().map(|types| types.types_path.as_path()),
        )?;
        let entrypoint = format!("workers/{name}.py");
        let worker_inventory = serde_json::from_reader(File::open(output.join("inventory/inventory.json"))?)?;
        metadata.observe_python_inventory(&worker_inventory)?;
        inventory.add_worker(target, &entrypoint, worker_inventory)?;
        archive.append_path_with_name(&binary, entrypoint)?;
      }
      TargetInterface::EosNative => {
        let (binary, result) = cpp::build(&source, name, &output, cpp_headers.as_deref())?;
        let library = format!("lib/{name}.so");
        let mut digest = Sha256::new();
        std::io::copy(&mut File::open(&binary)?, &mut digest)?;
        inventory.add_library(target, &library, &hex::encode(digest.finalize()), result)?;
        archive.append_path_with_name(&binary, library)?;
      }
    }
  }
  let lineage_file = stage.path().join(lineage::PATH);
  serde_json::to_writer(File::create(&lineage_file)?, &lineage)?;
  archive.append_path_with_name(&lineage_file, lineage::PATH)?;
  if let Some(config) = &configuration {
    config.append(&mut archive)?;
  }
  for relative in &spec.files {
    let path = packages::checked_file(&source, relative, false)
      .with_context(|| format!("resolve package payload file {relative}"))?;
    archive.append_path_with_name(path, relative)?;
  }
  let mut contributions = source_manifest::merge(inventory.contributions(), linked)?;
  catalog::build(
    &source,
    stage.path(),
    spec.protobuf.as_ref(),
    prepared,
    &mut contributions,
    &mut archive,
  )?;
  archive.into_inner()?.finish()?;
  // Hash the archive without retaining its bytes in memory.
  let mut hash = Sha256::new();
  let size_bytes = std::io::copy(&mut File::open(&archive_path)?, &mut hash)?;
  let mut manifest = File::create(&release_path)?;
  let mut release = json!({
      "contract":"isos.package@v1",
      "schema_version":schema_version,
      "id":spec.package.id, "version":version, "kind":spec.package.kind,
      "dependencies":spec.dependencies,
      "contracts":[lineage::CONTRACT, format!("{}{}", lineage::UUID_PREFIX, spec.package.uuid)],
      "assets":[{"os":platform.os,"arch":platform.arch,
        "url":metadata.asset_url,
        "size_bytes":size_bytes,"sha256":hex::encode(hash.finalize())}],
      "node_contributions":contributions
  });
  if let Some(config) = configuration {
    release["package_config"] = serde_json::to_value(config.manifest)?;
  }
  metadata.apply(&mut release, &spec.package)?;
  serde_json::to_writer_pretty(&mut manifest, &release)?;
  let checked = packages::read_manifest(&release_path)?;
  if checked.source_url.is_some() {
    packages::checked_release_repository(&checked)?;
    ensure!(
      packages::selected_asset_name(&checked)? == ARCHIVE,
      "release asset does not match the package archive"
    );
  }
  packages::validate_authored_archive(&checked, &archive_path)?;
  let destination_archive = output.join(ARCHIVE);
  fs::hard_link(&archive_path, &destination_archive).context("publish package archive")?;
  if let Err(error) = fs::hard_link(&release_path, output.join("release.json")) {
    let _ = fs::remove_file(destination_archive);
    return Err(error).context("publish package release manifest");
  }
  Ok(())
}

fn node_targets(nodes: &[NodeTarget]) -> Result<BTreeMap<&str, &NodeTarget>> {
  let mut targets = BTreeMap::new();
  for node in nodes {
    let target = node.target.as_str();
    ensure!(
      node.python.is_none() || node.interface == TargetInterface::EiWorker,
      "a Python interpreter is supported only for the EI worker build path"
    );
    ensure!(
      !target.is_empty()
        && target.len() <= 128
        && target
          .bytes()
          .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')),
      "invalid node target name {target}"
    );
    ensure!(
      targets.insert(target, node).is_none(),
      "duplicate node target {target}"
    );
  }
  Ok(targets)
}

#[derive(Default)]
struct PackageInventory {
  nodes: BTreeMap<String, Value>,
  processes: Vec<Value>,
  libraries: Vec<Value>,
  data_types: BTreeMap<String, Value>,
}

impl PackageInventory {
  fn add_worker(&mut self, target: &NodeTarget, entrypoint: &str, inventory: Value) -> Result<()> {
    let id = self.insert(target, inventory, None)?;
    self.processes.push(json!({
      "node_type":id,"entrypoint":entrypoint,"lifecycle_adapter":EI_PYTHON_WORKER,"resources":[]
    }));
    Ok(())
  }

  fn add_library(
    &mut self,
    target: &NodeTarget,
    library: &str,
    sha256: &str,
    inventory: Value,
  ) -> Result<()> {
    let implementation = json!({"kind":"native_plugin","abi":"isos_node_v1","library":library});
    self.insert(target, inventory, Some(implementation))?;
    self.libraries.push(json!({"path":library,"sha256":sha256}));
    Ok(())
  }

  fn insert(
    &mut self,
    target: &NodeTarget,
    inventory: Value,
    implementation: Option<Value>,
  ) -> Result<String> {
    let (core, format) = match target.interface {
      TargetInterface::EiWorker => ("ei", EI_PYTHON_WORKER),
      TargetInterface::EosNative => ("eos", island_node_sdk::Owner::Eos.inventory_format()),
    };
    ensure!(
      inventory["format"] == format,
      "{}: target did not export a supported {core} SDK inventory",
      target.target
    );
    let [node] = inventory["nodes"]
      .as_array()
      .context("invalid SDK inventory")?
      .as_slice()
    else {
      anyhow::bail!("{}: SDK inventory must export one node", target.target);
    };
    ensure!(
      node["node_type"]["core"] == core,
      "{}: inventory node must declare the {core} owner",
      target.target
    );
    if target.interface == TargetInterface::EosNative {
      ensure!(
        node["node_type"]["kind"] == "software" && node["node_type"]["lifecycle"] == "internal",
        "{}: the native SDK interface requires an ordinary EOS software node",
        target.target
      );
    }
    let id = node["node_type"]["id"]
      .as_str()
      .context("SDK node has no ID")?;
    ensure!(
      !self.nodes.contains_key(id),
      "{}: duplicate node type {id}",
      target.target
    );
    for descriptor in node["data_types"]
      .as_array()
      .context("SDK node has no datatype list")?
    {
      let id = descriptor["id"]
        .as_str()
        .context("SDK datatype has no ID")?;
      match self.data_types.entry(id.into()) {
        Entry::Occupied(existing) => {
          ensure!(
            existing.get() == descriptor,
            "{}: conflicting datatype descriptor for {id}",
            target.target
          );
        }
        Entry::Vacant(entry) => {
          entry.insert(descriptor.clone());
        }
      }
    }
    let mut definition = node["node_type"].clone();
    if let Some(implementation) = implementation {
      ensure!(
        definition.get("implementation").is_none(),
        "native SDK export contains an implementation binding"
      );
      definition["implementation"] = implementation;
    }
    self.nodes.insert(id.into(), definition);
    Ok(id.to_owned())
  }

  fn contributions(mut self) -> Value {
    self
      .processes
      .sort_by(|left, right| left["node_type"].as_str().cmp(&right["node_type"].as_str()));
    json!({
      "node_types":self.nodes.into_values().collect::<Vec<_>>(),
      "data_types":self.data_types.into_values().collect::<Vec<_>>(),
      "processes":self.processes,
      "libraries":self.libraries
    })
  }
}

fn cargo_executable(stdout: Vec<u8>, target: &str) -> Result<PathBuf> {
  String::from_utf8(stdout)?
    .lines()
    .filter_map(|line| serde_json::from_str::<Value>(line).ok())
    .find_map(|record| {
      (record["reason"] == "compiler-artifact"
        && record["target"]["name"] == target
        && record["target"]["kind"] == json!(["bin"]))
      .then(|| record["executable"].as_str().map(PathBuf::from))
      .flatten()
    })
    .with_context(|| format!("Cargo did not report an executable for {target}"))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn sdk_target_requires_an_explicit_interface() {
    let target: NodeTarget = serde_json::from_value(json!({
      "interface": "ei.owner.stage.v1", "target": "worker", "python": "/sdk/bin/python"
    }))
    .unwrap();
    assert_eq!(target.interface, TargetInterface::EiWorker);
    assert!(target.python.is_some());
    let mut invalid_interpreter = target;
    invalid_interpreter.interface = TargetInterface::EosNative;
    assert!(node_targets(&[invalid_interpreter]).is_err());
    for invalid in [
      json!({"target":"example"}),
      json!({"target":"example","interface":"unknown"}),
      json!({"target":"example","language":"rust"}),
      json!({"target":"example","interface":"isos.ui.external.v1"}),
    ] {
      assert!(serde_json::from_value::<NodeTarget>(invalid).is_err());
    }
  }

  #[test]
  fn inventory_accepts_equal_descriptors_and_rejects_conflicting_ids() {
    let target = NodeTarget {
      interface: TargetInterface::EiWorker,
      target: "test".into(),
      python: None,
    };
    let export = |node: &str, bound: u16| {
      json!({
        "format":EI_PYTHON_WORKER,
        "nodes":[{"node_type":{"id":node,"core":"ei"},"data_types":[{"id":"test.sample@v0.1","max_payload_bytes":bound}]}]
      })
    };
    let mut inventory = PackageInventory::default();
    inventory
      .add_worker(&target, "bin/z", export("z", 128))
      .unwrap();
    inventory
      .add_worker(&target, "bin/a", export("a", 128))
      .unwrap();
    assert!(
      inventory
        .add_worker(&target, "bin/duplicate", export("a", 128))
        .unwrap_err()
        .to_string()
        .contains("duplicate node type")
    );
    assert!(
      inventory
        .add_worker(&target, "bin/conflict", export("b", 256))
        .unwrap_err()
        .to_string()
        .contains("conflicting datatype descriptor")
    );
    let merged = inventory.contributions();
    assert_eq!(
      merged["node_types"],
      json!([{"id":"a","core":"ei"}, {"id":"z","core":"ei"}])
    );
    assert_eq!(merged["data_types"].as_array().unwrap().len(), 1);
    assert_eq!(merged["processes"][0]["entrypoint"], "bin/a");
  }
}
