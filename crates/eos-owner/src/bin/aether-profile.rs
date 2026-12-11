//! EOS owner setup and static graph catalog.
use std::{
  env,
  error::Error,
  fs,
  path::{Path, PathBuf},
};
use aether_node_profile::{NodeTypeRegistry, Profile};
#[path = "aether_profile/setup.rs"]
mod setup;
#[path = "aether_profile/bridge.rs"]
mod bridge;
#[path = "aether_profile/owner.rs"]
mod owner;
#[path = "aether_profile/owner_log.rs"]
mod owner_log;
#[path = "aether_profile/package_runtime.rs"]
mod package_runtime;
#[path = "aether_profile/package_registry.rs"]
mod package_registry;
#[path = "aether_profile/external_dispatcher.rs"]
mod external_dispatcher;
use crate::eos_log;
const PROFILE_FEATURES: [&str; 6] = [
  aether_node_profile::capability::FEATURE,
  "catalog",
  "node-extensions-v1",
  "setup-v3",
  "arm-activation-owner",
  "validate-file",
];

fn validate_file(path: &Path, registry: &NodeTypeRegistry) -> Result<(), Box<dyn Error>> {
  if fs::metadata(path)?.len() > 1024 * 1024 {
    return Err("EOS graph exceeds 1 MiB".into());
  }
  let bytes = fs::read(path)?;
  if bytes.len() > 1024 * 1024 {
    return Err("EOS graph exceeds 1 MiB".into());
  }
  let graph: serde_json::Value = serde_json::from_slice(&bytes)?;
  if graph["version"] != aether_node_profile::GRAPH_VERSION
    || graph["cores"]
      .as_object()
      .is_none_or(|cores| cores.len() != 1 || !cores.contains_key("eos"))
  {
    return Err("expected EOS-only graph 0.2.1 projection".into());
  }
  let profile = Profile::from_json_with_registry(&serde_json::to_string(&graph)?, registry)?;
  setup::execution_mode(&profile, registry)
    .map_err(|reason| format!("unsupported_execution: {reason}"))?;
  Ok(())
}
pub fn main() -> Result<(), Box<dyn Error>> {
  aether_lib::diagnostics::initialize()?;
  if env::args().nth(1).as_deref() == Some("--capabilities") {
    println!(
      "{}",
      serde_json::json!({"product_version":env!("CARGO_PKG_VERSION"),"graph_version":aether_node_profile::GRAPH_VERSION,
      "node_type_version":"0.2","supported_graph_versions":["0.2.1"],"supported_node_type_versions":["0.2"],
      "supported_node_types":aether_node_profile::builtin_reader_node_types(),"binary":"aether-profile","features":PROFILE_FEATURES})
    );
    return Ok(());
  }
  let mut input = Vec::new();
  let mut contributions = Vec::new();
  let mut datatype_providers = Vec::new();
  let mut adapter_arguments = Vec::new();
  let mut process_argument = None;
  let mut args = env::args().skip(1);
  while let Some(argument) = args.next() {
    if argument == "--node-types" {
      contributions.push(PathBuf::from(
        args.next().ok_or("--node-types requires a file")?,
      ));
    } else if argument == "--datatype-provider" {
      datatype_providers.push(PathBuf::from(
        args.next().ok_or("--datatype-provider requires a file")?,
      ));
    } else if argument == "--adapter-library" {
      adapter_arguments.push(
        args
          .next()
          .ok_or("--adapter-library requires family=path@sha256")?,
      );
    } else if argument == "--package-process" {
      if process_argument.is_some() {
        return Err("only one package process handoff is supported".into());
      }
      process_argument = Some(PathBuf::from(
        args.next().ok_or("--package-process requires a file")?,
      ));
    } else {
      input.push(argument);
    }
  }
  if !datatype_providers.is_empty() && input.as_slice() != ["catalog"] {
    return Err("--datatype-provider is only supported by catalog".into());
  }
  if let [verb, flag, socket] = input.as_slice() {
    if verb == "owner" && flag == "--socket" {
      return owner::serve_with_loader(Path::new(socket), || {
        let registry =
          NodeTypeRegistry::with_datatype_providers(&contributions, &datatype_providers)?;
        let mut package_inputs = package_runtime::PackageInputs {
          sidecars: contributions.clone(),
          ..Default::default()
        };
        for argument in adapter_arguments {
          let (family, adapter) = package_runtime::parse_adapter(&argument)?;
          if package_inputs.adapters.insert(family, adapter).is_some() {
            return Err("duplicate adapter library family".into());
          }
        }
        if let Some(path) = process_argument {
          package_inputs.process = Some(package_runtime::parse_process(&path, &contributions)?);
        }
        package_runtime::validate_inputs(&package_inputs, &registry)?;
        Ok((registry, package_inputs))
      });
    }
  }
  if !adapter_arguments.is_empty() || process_argument.is_some() {
    return Err("package runtime arguments require owner --socket".into());
  }
  let registry = NodeTypeRegistry::with_datatype_providers(&contributions, &datatype_providers)?;
  match input.as_slice() {
    [verb, flag, file] if verb == "validate" && flag == "--file" => {
      validate_file(Path::new(file), &registry)
    }
    [verb, flag] if verb == "setup" && flag == "--json" => setup::run(&registry),
    [verb] if verb == "catalog" => {
      println!(
        "{}",
        serde_json::json!({"types":registry.all().collect::<Vec<_>>(),
        "data_types":registry.data_types().collect::<Vec<_>>(),
        "adapter_families":registry.catalog_adapter_families(),"primitive_specs":[],
        "port_routes":registry.catalog_port_routes(),"bridge_adapters":registry.catalog_bridge_adapters()})
      );
      Ok(())
    }
    _ => {
      Err("usage: aether-profile catalog | validate --file <graph> | setup --json | owner --socket <absolute-path> [--node-types <sidecar>]... [--adapter-library family=path@sha256] [--package-process <file>]".into())
    }
  }
}
