//! Selected node and adapter catalogs from the verified graph and package pins.

use super::*;
use std::time::Instant;
use island_node_sdk::{DataTypeDescriptor, DataTypeOrigin, DataTypeRegistry};

pub fn catalog_at(paths: &Paths) -> Result<Value> {
  let catalog = catalog_with_sidecars(packages::node_type_sidecars(paths)?)?;
  // Named drafts use discovery before they have an applied owner catalog. Read
  // EI's built-ins from a package-free graph so the active graph and its pins
  // cannot determine which built-in declarations the editor sees.
  let graph = crate::domain::graph::starter::mock_draft("default")?;
  match with_ei_stage_catalog(paths, &graph, catalog.clone(), true, None, true) {
    Ok(complete) => Ok(complete),
    Err(error) => {
      tracing::debug!("EI built-in discovery unavailable: {error:#}");
      Ok(catalog)
    }
  }
}

/// Built-in EOS registry without installed package contributions. Option
/// projection resolves package selectors and selected EI stages from the draft.
pub fn catalog_base() -> Result<Value> {
  catalog_with_sidecars(Vec::new())
}

/// Resolve only the package process pins used by an editable draft. A
/// missing or changed pin is omitted so node-options can show a repair row.
/// Installed releases outside this graph cannot contribute selector metadata.
pub fn catalog_for_option_graph(paths: &Paths, graph: &Value) -> Result<Value> {
  ensure!(
    graph["version"] == "0.2.1" || graph["version"] == "0.3.1",
    "node graph must be version 0.2.1 or 0.3.1"
  );
  let mut sidecars = BTreeSet::new();
  let mut seen_pins = BTreeSet::new();
  let mut verification_ms = 0_u64;
  let mut verification_count = 0_u64;
  let mut selected_nodes: Vec<&Value> = graph["cores"]
    .as_object()
    .into_iter()
    .flat_map(|cores| cores.values())
    .flat_map(|core| {
      core["layers"]
        .as_object()
        .into_iter()
        .flat_map(|layers| layers.values())
    })
    .flat_map(|layer| {
      layer["groups"]
        .as_object()
        .into_iter()
        .flat_map(|groups| groups.values())
    })
    .flat_map(|group| {
      group["nodes"]
        .as_object()
        .into_iter()
        .flat_map(|nodes| nodes.values())
    })
    .collect();
  for instance in graph["eos_instances"]
    .as_object()
    .into_iter()
    .flat_map(|map| map.values())
  {
    for layer in instance["layers"]
      .as_object()
      .into_iter()
      .flat_map(|map| map.values())
    {
      for group in layer["groups"]
        .as_object()
        .into_iter()
        .flat_map(|map| map.values())
      {
        selected_nodes.extend(
          group["nodes"]
            .as_object()
            .into_iter()
            .flat_map(|map| map.values()),
        );
      }
    }
  }
  let mut pins: Vec<_> = selected_nodes
    .into_iter()
    .flat_map(|node| [node.get("package"), node.pointer("/adapter/package")])
    .flatten()
    .filter_map(|package| {
      Some((
        package["id"].as_str()?.to_owned(),
        package["version"].as_str()?.to_owned(),
      ))
    })
    .collect();
  while let Some((id, version)) = pins.pop() {
    // Every exact pin is still verified once per request, even when many nodes use it.
    if !seen_pins.insert((id.to_owned(), version.to_owned())) {
      continue;
    }
    ensure!(
      seen_pins.len() <= packages::MAX_DEPENDENCY_CLOSURE,
      "dependency closure exceeds {} packages",
      packages::MAX_DEPENDENCY_CLOSURE
    );
    let started = Instant::now();
    let verified =
      crate::domain::graph::requirements::verify_graph_pin(paths, graph, &id, &version);
    verification_ms += started.elapsed().as_millis() as u64;
    verification_count += 1;
    if let Ok(verified) = verified {
      pins.extend(verified.release.dependencies.iter().map(|pin| {
        (
          verified.receipt.dependency_name(&pin.id).to_owned(),
          pin.version.clone(),
        )
      }));
      if let Some(sidecar) = verified.sidecar {
        sidecars.insert(sidecar);
      }
    }
  }
  tracing::debug!(
    event_code = "node_options_stage",
    stage = "package_verify",
    elapsed_ms = verification_ms,
    count = verification_count
  );
  let catalog = match sidecars.is_empty() {
    false => catalog_with_sidecars(sidecars.into_iter().collect())?,
    true => catalog_base()?,
  };
  with_ei_stage_catalog(
    paths,
    graph,
    catalog,
    crate::domain::graph::graph_contract::ei_owner_selected(graph),
    None,
    true,
  )
}

pub fn catalog_for_graph(paths: &Paths, graph: &Value) -> Result<Value> {
  let verified = packages::verify_graph_packages(paths, graph)?;
  catalog_for_graph_with_verified_packages(paths, graph, &verified)
}

/// Build a projection catalog using only its selected, already verified closure.
pub(crate) fn catalog_for_graph_with_verified_packages(
  paths: &Paths,
  graph: &Value,
  verified: &[packages::VerifiedPackage],
) -> Result<Value> {
  let catalog = catalog_for_projection(graph, verified)?;
  with_ei_stage_catalog(
    paths,
    graph,
    catalog,
    crate::domain::graph::graph_contract::ei_owner_selected(graph),
    Some(verified),
    false,
  )
}

pub(crate) fn catalog_for_projection(
  graph: &Value,
  verified: &[packages::VerifiedPackage],
) -> Result<Value> {
  let selected = packages::selected_graph_packages(graph, verified)?;
  // EOS currently keys its runtime registry by type ID. Two selected releases
  // with the same contributed EOS ID cannot both be loaded into one owner.
  let mut eos_types = BTreeMap::new();
  for package in &selected {
    if let Some(contributions) = &package.release.node_contributions {
      for node_type in &contributions.node_types {
        if node_type["core"] != "eos" {
          continue;
        }
        let id = node_type["id"]
          .as_str()
          .context("EOS contribution lacks type ID")?;
        let pin = format!("{}@{}", package.release.id, package.release.version);
        if let Some(previous) = eos_types.insert(id, pin.clone()) {
          ensure!(
            previous == pin,
            "selected EOS node type {id} conflicts between {previous} and {pin}; select one package release for this type ID"
          );
        }
      }
    }
  }
  let sidecars = selected
    .iter()
    .filter_map(|package| package.sidecar.clone())
    .collect();
  catalog_with_sidecars(sidecars)
}

fn with_ei_stage_catalog(
  paths: &Paths,
  graph: &Value,
  mut catalog: Value,
  include: bool,
  verified: Option<&[packages::VerifiedPackage]>,
  preview: bool,
) -> Result<Value> {
  if graph_contract::uses_revisioned_generation(graph) && include {
    let bytes = serde_json::to_vec(graph)?;
    let revision = graph_contract::revision(&bytes);
    let reply = if graph["version"] == "0.3.1" {
      if let Some(verified) = verified {
        crate::runtime::owners::core_setup::call_multi_ei_with_verified_packages(
          paths, "default", "catalog", graph, &revision, verified,
        )?
      } else {
        crate::runtime::owners::core_setup::call_multi_ei(
          paths, "default", "catalog", graph, &revision,
        )?
      }
    } else if preview {
      crate::runtime::owners::core_setup::preview_catalog(paths, "default", "ei", graph, &revision)?
    } else if let Some(verified) = verified {
      crate::runtime::owners::core_setup::catalog_with_verified_packages(
        paths, "default", "ei", graph, &revision, verified,
      )?
    } else {
      crate::runtime::owners::core_setup::call(paths, "default", "ei", "catalog", graph, &revision)?
    };
    merge_ei_stage_catalog(&mut catalog, &reply)?;
    finalize_owner_routes(&mut catalog)?;
  }
  Ok(catalog)
}

pub(crate) fn finalize_owner_routes(catalog: &mut Value) -> Result<()> {
  let eos = catalog["port_routes"]
    .as_array()
    .cloned()
    .unwrap_or_default();
  let ei = catalog["ei_port_routes"]
    .as_array()
    .cloned()
    .unwrap_or_default();
  let types = catalog["types"]
    .as_array()
    .context("aggregate catalog lacks types")?;
  let core = |id: &Value| -> Option<&str> {
    types
      .iter()
      .find(|node| node["id"] == *id)
      .and_then(|node| node["core"].as_str())
  };
  let mut accepted = Vec::new();
  for route in eos.iter().chain(&ei) {
    let source = core(&route["source_type"]);
    let target = core(&route["target_type"]);
    let (Some(source), Some(target)) = (source, target) else {
      continue;
    };
    let isos_claim = isos_builtin_nodes::accepts_route(route)?;
    let claimed = |owner: &str| match owner {
      "eos" => eos.contains(route),
      "ei" => ei.contains(route),
      "isos" => isos_claim,
      _ => false,
    };
    if claimed(source) && claimed(target) && !accepted.contains(route) {
      accepted.push(route.clone());
    }
  }
  catalog["port_routes"] = Value::Array(accepted);
  let bridges = catalog["ei_bridge_adapters"]
    .as_array()
    .cloned()
    .unwrap_or_default();
  let target = catalog["bridge_adapters"]
    .as_array_mut()
    .context("aggregate catalog lacks bridges")?;
  for bridge in bridges {
    ensure!(
      bridge["core"] == "ei",
      "EI owner claimed another core's bridge"
    );
    if !target.contains(&bridge) {
      target.push(bridge);
    }
  }
  Ok(())
}

// Package provenance is separate from the descriptor's immutable meaning.
fn payload_descriptor(value: &Value) -> Result<DataTypeDescriptor> {
  let mut descriptor = value.clone();
  if let Some(object) = descriptor.as_object_mut() {
    object.remove("package");
  }
  serde_json::from_value(descriptor).context("invalid payload descriptor")
}

fn payload_registry(values: &[Value]) -> Result<DataTypeRegistry> {
  let mut registry = DataTypeRegistry::new();
  for value in values {
    registry.insert(
      payload_descriptor(value)?,
      if value.get("package").is_some() {
        DataTypeOrigin::Contributed
      } else {
        DataTypeOrigin::Canonical
      },
    )?;
  }
  Ok(registry)
}

// Contributions arrive in package-release BTreeMap order. Retain one canonical definition
// and its deterministic first attribution; executable package pins remain on node types.
fn merge_package_payloads(
  data_types: &mut Vec<Value>,
  contributed: impl IntoIterator<Item = Value>,
) -> Result<()> {
  let mut registry = DataTypeRegistry::new();
  for value in data_types.iter() {
    registry.insert(payload_descriptor(value)?, DataTypeOrigin::Canonical)?;
  }
  for data_type in contributed {
    let descriptor = payload_descriptor(&data_type)?;
    let id = descriptor.id.clone();
    ensure!(
      registry.origin(&id) != Some(DataTypeOrigin::Canonical),
      "package data type {id} conflicts with built-in type"
    );
    let exists = registry.get(&id).is_some();
    registry
      .insert(descriptor, DataTypeOrigin::Contributed)
      .with_context(|| format!("conflicting package payload definition for {id}"))?;
    if !exists {
      data_types.push(data_type);
    }
  }
  Ok(())
}

pub(crate) fn merge_ei_stage_catalog(catalog: &mut Value, reply: &Value) -> Result<()> {
  ensure!(reply["ok"] == true, "EI owner catalog rejected graph");
  let stages = reply["catalog"]["stage_types"]
    .as_array()
    .context("EI owner catalog lacks stage_types")?;
  let mut actual = BTreeSet::new();
  for stage in stages {
    let id = stage["id"].as_str().context("EI wrapper lacks id")?;
    ensure!(
      id.starts_with("ei.") && id.ends_with("@v0.2") && actual.insert(id),
      "EI owner catalog has unsupported or duplicate wrapper {id}"
    );
    let layer = stage["layer"].as_str().context("EI wrapper lacks layer")?;
    let group = stage["group"].as_str().context("EI wrapper lacks group")?;
    ensure!(
      stage["core"] == "ei" && id.starts_with(&format!("ei.{layer}.{group}.")),
      "EI wrapper {id} has invalid placement"
    );
    let mut normalized = stage.clone();
    normalized["settings"] = Value::Array(
      stage["settings_fields"]
        .as_array()
        .or_else(|| stage["settings"].as_array())
        .context("EI wrapper settings missing")?
        .clone(),
    );
    normalized
      .as_object_mut()
      .unwrap()
      .remove("settings_fields");
    crate::domain::registry::node_schema::validate_type_idl(&normalized)
      .with_context(|| format!("EI wrapper {id} violates shared node IDL"))?;
    island_node_sdk::validate_endpoints(&normalized)
      .with_context(|| format!("EI wrapper {id} has inconsistent port types or endpoints"))?;
    let types = catalog["types"]
      .as_array_mut()
      .context("aggregate catalog lacks types")?;
    if let Some(existing) = types.iter().find(|item| item["id"] == id) {
      let mut expected = normalized.clone();
      expected["package"] = existing["package"].clone();
      ensure!(
        existing == &expected,
        "EI wrapper {id} disagrees with verified package declaration"
      );
    } else {
      types.push(normalized);
    }
  }
  if let Some(data_types) = reply["catalog"]["data_types"].as_array() {
    let catalog_data = catalog["data_types"]
      .as_array_mut()
      .context("aggregate catalog lacks data_types")?;
    // Older EI stages advertise schema-only values. Preserve that legacy shape;
    // complete descriptors always pass the shared registry and collision rules.
    let complete = catalog_data
      .iter()
      .filter(|value| value.get("codec").is_some())
      .cloned()
      .collect::<Vec<_>>();
    let mut registry = payload_registry(&complete)?;
    for data_type in data_types {
      let id = data_type["id"].as_str().context("EI data type lacks id")?;
      ensure!(
        data_type["schema"].is_object(),
        "EI data type {id} lacks a schema"
      );
      let existing = catalog_data.iter().find(|item| item["id"] == id);
      if data_type.get("codec").is_some() {
        let descriptor = payload_descriptor(data_type)?;
        let origin = registry.origin(id).unwrap_or(DataTypeOrigin::Canonical);
        registry
          .insert(descriptor, origin)
          .with_context(|| format!("conflicting payload definition for {id}"))?;
        ensure!(
          existing.is_none_or(|value| value.get("codec").is_some()),
          "conflicting payload definition for {id}"
        );
      } else {
        ensure!(
          data_type.as_object().is_some_and(|object| object.len() == 2
            && object.contains_key("id")
            && object.contains_key("schema")),
          "EI data type {id} has an incomplete descriptor"
        );
        island_node_sdk::compiled_data_schema(&data_type["schema"])?;
        ensure!(
          existing.is_none_or(|value| value == data_type),
          "conflicting payload definition for {id}"
        );
      }
      if existing.is_none() {
        catalog_data.push(data_type.clone());
      }
    }
  }
  catalog["ei_port_routes"] = reply["catalog"]["port_routes"].clone();
  catalog["ei_bridge_adapters"] = reply["catalog"]["bridge_adapters"].clone();
  Ok(())
}

fn catalog_with_sidecars(sidecars: Vec<PathBuf>) -> Result<Value> {
  let program = catalog_program()?;
  let mut command = Command::new(&program);
  command.arg("catalog");
  let output = command
    .output()
    .with_context(|| format!("run EOS type catalog {}", Path::new(&program).display()))?;
  ensure!(
    output.status.success(),
    "EOS catalog failed: {}",
    String::from_utf8_lossy(&output.stderr).trim()
  );
  ensure!(
    output.stdout.len() <= MAX_GRAPH_BYTES as usize,
    "EOS catalog exceeds 1 MiB"
  );
  let mut catalog: Value = serde_json::from_slice(&output.stdout)?;
  ensure!(
    catalog.get("types").and_then(Value::as_array).is_some(),
    "EOS catalog has no types array"
  );
  let mut eos_routes = catalog["port_routes"]
    .as_array()
    .cloned()
    .unwrap_or_default();
  let mut eos_bridges = catalog["bridge_adapters"]
    .as_array()
    .cloned()
    .unwrap_or_default();
  let mut contributed = BTreeMap::new();
  let mut contributed_data = BTreeMap::new();
  let mut contributed_adapters = BTreeMap::new();
  let sidecars = sidecars
    .into_iter()
    .map(|path| {
      let value = serde_json::from_slice::<Value>(&fs::read(&path)?)?;
      Ok((path, value))
    })
    .collect::<Result<Vec<_>>>()?;
  let datatype_ids = |value: &Value| -> BTreeSet<String> {
    value["data_types"]
      .as_array()
      .into_iter()
      .flatten()
      .filter_map(|descriptor| descriptor["id"].as_str().map(str::to_owned))
      .collect()
  };
  let builtin_data = datatype_ids(&catalog);
  let providers: BTreeMap<_, _> = sidecars
    .iter()
    .map(|(path, value)| (path, datatype_ids(value)))
    .filter(|(_, types)| !types.is_empty())
    .collect();
  for (sidecar, value) in &sidecars {
    let package_id = value["package"]["id"]
      .as_str()
      .context("sidecar lacks package id")?;
    let package_version = value["package"]["version"]
      .as_str()
      .context("sidecar lacks package version")?;
    if let Some(data_types) = value["data_types"].as_array() {
      for data_type in data_types {
        let id = data_type["id"]
          .as_str()
          .context("contributed data type lacks id")?;
        let mut data_type = data_type.clone();
        data_type["package"] = value["package"].clone();
        ensure!(
          contributed_data
            .insert(
              (
                package_id.to_owned(),
                package_version.to_owned(),
                id.to_owned()
              ),
              data_type
            )
            .is_none(),
          "package release contributes duplicate data type {id}"
        );
      }
    }
    let mut command = Command::new(&program);
    command.arg("catalog").arg("--node-types").arg(sidecar);
    let local_types = providers.get(sidecar);
    let referenced: BTreeSet<_> = value["node_types"]
      .as_array()
      .into_iter()
      .flatten()
      .filter(|node| node["core"] == "eos")
      .flat_map(|node| {
        ["inputs", "outputs"]
          .into_iter()
          .flat_map(|key| node[key].as_array().into_iter().flatten())
      })
      .filter_map(|port| port["data_type"].as_str())
      .filter(|id| {
        !builtin_data.contains(*id) && local_types.is_none_or(|types| !types.contains(*id))
      })
      .collect();
    for (provider, types) in &providers {
      if referenced.iter().any(|id| types.contains(*id)) {
        command.arg("--datatype-provider").arg(provider);
      }
    }
    let admitted = command
      .output()
      .with_context(|| format!("catalog package sidecar {}", sidecar.display()))?;
    ensure!(
      admitted.status.success(),
      "EOS rejected package sidecar {}: {}",
      sidecar.display(),
      String::from_utf8_lossy(&admitted.stderr).trim()
    );
    let admitted: Value = serde_json::from_slice(&admitted.stdout)?;
    // The EOS owner also derives routes from verified contributed port declarations.
    for route in admitted["port_routes"].as_array().into_iter().flatten() {
      let eos_endpoint = route["source_type"]
        .as_str()
        .is_some_and(|id| id.starts_with("eos."))
        || route["target_type"]
          .as_str()
          .is_some_and(|id| id.starts_with("eos."));
      if !eos_endpoint {
        continue;
      }
      if !eos_routes.contains(route) {
        eos_routes.push(route.clone());
      }
    }
    for bridge in value["bridge_adapters"].as_array().into_iter().flatten() {
      if bridge["core"] != "eos" {
        continue;
      }
      ensure!(
        admitted["bridge_adapters"]
          .as_array()
          .is_some_and(|bridges| bridges.contains(bridge)),
        "EOS did not confirm package bridge"
      );
      if !eos_bridges.contains(bridge) {
        eos_bridges.push(bridge.clone());
      }
    }
    if let Some(types) = value["node_types"].as_array() {
      for node_type in types {
        let id = node_type["id"]
          .as_str()
          .context("contributed node type lacks id")?;
        let mut node_type = node_type.clone();
        node_type["package"] = value["package"].clone();
        ensure!(
          contributed
            .insert(
              (
                package_id.to_owned(),
                package_version.to_owned(),
                id.to_owned()
              ),
              node_type
            )
            .is_none(),
          "package release contributes duplicate node type {id}"
        );
      }
    }
    if let Some(adapters) = admitted["adapter_families"].as_array() {
      for adapter in adapters {
        let id = adapter["id"]
          .as_str()
          .context("contributed adapter family lacks id")?;
        if !value["adapter_families"]
          .as_array()
          .is_some_and(|families| families.iter().any(|family| family["id"] == id))
        {
          continue;
        }
        let mut adapter = adapter.clone();
        adapter["package"] = value["package"].clone();
        ensure!(
          contributed_adapters
            .insert(
              (
                package_id.to_owned(),
                package_version.to_owned(),
                id.to_owned()
              ),
              adapter
            )
            .is_none(),
          "installed packages contribute duplicate adapter family {id}"
        );
      }
    }
  }
  let types = catalog["types"].as_array_mut().unwrap();
  for declaration in isos_builtin_nodes::declarations()? {
    crate::domain::registry::node_schema::validate_type(&declaration)?;
    types.push(declaration);
  }
  let builtin: BTreeSet<_> = types
    .iter()
    .filter_map(|value| value["id"].as_str().map(str::to_owned))
    .collect();
  for ((_, _, id), node_type) in contributed {
    ensure!(
      !builtin.contains(&id),
      "package node type {id} conflicts with built-in type"
    );
    types.push(node_type);
  }
  for bridge in isos_builtin_nodes::bridge_adapters()? {
    if !eos_bridges.contains(&bridge) {
      eos_bridges.push(bridge);
    }
  }
  catalog["bridge_adapters"] = Value::Array(eos_bridges);
  catalog["port_routes"] = Value::Array(eos_routes);
  for route in isos_builtin_nodes::routes() {
    if ["source_type", "target_type"].iter().all(|endpoint| {
      catalog["types"]
        .as_array()
        .is_some_and(|types| types.iter().any(|entry| entry["id"] == route[endpoint]))
    }) {
      catalog["port_routes"].as_array_mut().unwrap().push(route);
    }
  }
  if !catalog["data_types"].is_array() {
    catalog["data_types"] = serde_json::json!([]);
  }
  let data_types = catalog["data_types"].as_array_mut().unwrap();
  merge_package_payloads(data_types, contributed_data.into_values())?;
  if !catalog["adapter_families"].is_array() {
    catalog["adapter_families"] = serde_json::json!([]);
  }
  let families = catalog["adapter_families"].as_array_mut().unwrap();
  let builtin_families: BTreeSet<_> = families
    .iter()
    .filter_map(|value| value["id"].as_str().map(str::to_owned))
    .collect();
  for ((_, _, id), family) in contributed_adapters {
    ensure!(
      !builtin_families.contains(&id),
      "package adapter family {id} conflicts with built-in family"
    );
    families.push(family);
  }
  Ok(catalog)
}

fn catalog_program() -> Result<PathBuf> {
  #[cfg(test)]
  if let Some(path) = std::env::var_os("ISOS_TEST_CATALOG_PROFILE") {
    return checked_test_catalog_program(PathBuf::from(path));
  }
  core_bins::resolve("aether-profile")
}

#[cfg(test)]
pub(super) fn checked_test_catalog_program(path: PathBuf) -> Result<PathBuf> {
  ensure!(
    path.is_absolute(),
    "test EOS catalog profile must be absolute"
  );
  ensure!(
    fs::metadata(&path)
      .is_ok_and(|metadata| { metadata.is_file() && metadata.permissions().mode() & 0o111 != 0 }),
    "test EOS catalog profile is missing or not executable"
  );
  Ok(path)
}

#[cfg(test)]
mod ei_stage_catalog_tests {
  use super::*;
  use serde_json::json;

  fn ei_wrapper(id: &str, layer: &str, group: &str) -> Value {
    let monitor = id.ends_with(".arm_status@v0.2");
    let first = layer == "bridge" && group == "input" && !monitor;
    let last = id == "ei.bridge.output.forwarder@v0.2";
    let port = |transport: &str, owner: &str, contract: &str, required: bool| {
      json!({
        "name":if monitor {"observation"} else {"activation"},
        "description":if monitor {"Read-only six-joint arm state."} else {"General button activation event."},
        "data_type":if monitor {"arm_monitor_state@v0.2"} else {"button_activation@v0.2"},
        "data_class":if monitor {"observation"} else {"event"},
        "transport":transport,"delivery_mode":"event","cardinality":"one",
        "required":required,"contract":{"owner":owner,"id":contract,"version":"1"}
      })
    };
    json!({
      "id":id,"core":"ei","layer":layer,"group":group,
      "description":if monitor {"Consume a fenced read-only arm observation locally."} else {"Pass one activation through the EI bridge input and output path."},
      "kind":"software","lifecycle":"internal","capabilities":if first || last { json!(["bridge"]) } else { json!([]) },
      "settings_fields":[],
      "service_inputs":{},
      "inputs":[port(if first {"unix_socket"} else {"in_process"},if first {"isos"} else {"ei"},if first {"button-activation"} else {if monitor {"arm-monitor-local"} else {"activation-local"}},true)],
      "outputs":[port(if last {"unix_socket"} else {"in_process"},"ei",if last {"activation-to-eos"} else {if monitor {"arm-monitor-local"} else {"activation-local"}},false)],
      "bridge":if first || last { json!({"adapter":"unix_socket","inputs":if first { json!([if monitor {"observation"} else {"activation"}]) } else { json!([]) },"outputs":if last { json!([if monitor {"observation"} else {"activation"}]) } else { json!([]) }}) } else { Value::Null }
    })
  }

  fn ei_pipeline(id: &str, layer: &str, group: &str) -> Value {
    json!({
      "id":id,"core":"ei","layer":layer,"group":group,
      "description":"Full cognition pipeline stage.",
      "kind":"software","lifecycle":"internal","capabilities":[],
      "settings_fields":[],"service_inputs":{},
      "inputs":[],"outputs":[],"bridge":Value::Null
    })
  }

  fn ei_reply() -> Value {
    json!({"ok":true,"catalog":{"stage_types":[
      ei_wrapper("ei.bridge.input.trigger@v0.2","bridge","input"),
      ei_wrapper("ei.bridge.output.forwarder@v0.2","bridge","output")
      ,ei_wrapper("ei.bridge.input.arm_status@v0.2","bridge","input")
      ,ei_wrapper("ei.bridge.monitor.arm_status@v0.2","bridge","monitor")
      ,ei_pipeline("ei.bridge.link.gateway@v0.2","bridge","link")
      ,ei_pipeline("ei.mission.queue.priority@v0.2","mission","queue")
      ,ei_pipeline("ei.mission.decision.planner@v0.2","mission","decision")
      ,ei_pipeline("ei.bridge.monitor.health@v0.2","bridge","monitor")
    ],"data_types":[],"routed_edges":[]}})
  }

  #[test]
  fn demo_fixture_passes_selected_catalog_admission() {
    let path =
      Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/graph/demo-only.nodes.json");
    let graph: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let mut catalog = catalog_base().unwrap();
    merge_ei_stage_catalog(&mut catalog, &ei_reply()).unwrap();
    assert!(
      graph_contract::admission_diagnostic(&graph, Some(&catalog)).is_none(),
      "{:#?}",
      graph_contract::admission_diagnostic(&graph, Some(&catalog))
    );
  }

  #[test]
  fn demo_isos_nodes_pass_compiled_builtin_catalog_admission() {
    let path =
      Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/graph-pool/demo-mujoco.nodes.json");
    let mut graph: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    graph["nodes"]
      .as_object_mut()
      .unwrap()
      .retain(|path, _| path.starts_with("isos/"));
    // This test qualifies IsOS declarations only, not the discarded EOS graph.
    graph["eos_instances"]["primary"]
      .as_object_mut()
      .unwrap()
      .remove("pools");
    for node in graph["nodes"].as_object_mut().unwrap().values_mut() {
      node.as_object_mut().unwrap().remove("inputs");
    }
    crate::domain::graph::requirements::refresh(&mut graph).unwrap();
    let catalog = catalog_base().unwrap();
    assert!(
      graph_contract::admission_diagnostic(&graph, Some(&catalog)).is_none(),
      "{:#?}",
      graph_contract::admission_diagnostic(&graph, Some(&catalog))
    );
  }

  #[test]
  fn builtin_catalog_contains_isolated_eos_library_without_routes() {
    let catalog = catalog_base().unwrap();
    let actual: BTreeSet<_> = catalog["types"]
      .as_array()
      .unwrap()
      .iter()
      .map(|entry| entry["id"].as_str().unwrap())
      .collect();
    let expected: BTreeSet<_> = [
      "isos.ui.button.trigger@v0.2",
      "isos.ui.text.speak_text@v0.2",
      "isos.ui.text.hear_text@v0.2",
      "isos.ui.monitor.camera@v0.2",
      "isos.ui.model.monitor@v0.2",
      "isos.ui.control.camera@v0.2",
      "eos.interface.ingress.trigger@v0.2",
      "eos.interface.ingress.command@v0.2",
      "eos.interface.ingress.command_event@v0.2",
      "eos.interface.ingress.camera_control@v0.2",
      "eos.skill.demo.joint_position@v0.2",
      "eos.hardware.mock.arm@v0.2",
      "eos.hardware.mock.arm_observer@v0.2",
      "eos.hardware.status.pool@v0.2",
      "eos.pool.vision.export@v0.2",
      "eos.pool.status.export@v0.2",
      "eos.pool.status.joint_export@v0.2",
      "eos.interface.egress.status_snapshot@v0.2",
      "eos.interface.egress.image_snapshot@v0.2",
      "eos.pool.ingest.writer@v0.2",
      "eos.pool.point_cloud.export@v0.2",
      "eos.inference.vision.objects@v0.2",
      "eos.inference.vision.humans@v0.2",
      "eos.inference.vision.pose@v0.2",
      "eos.inference.vision.faces@v0.2",
      "eos.inference.language.vlm@v0.2",
      "eos.inference.audio.asr@v0.2",
      "eos.inference.audio.vad@v0.2",
      "eos.inference.audio.tts@v0.2",
      "eos.interface.egress.standard_vision_flow@v0.2",
      "eos.hardware.mock.camera@v0.2",
      "eos.perception.physical.features@v0.2",
      "eos.dispatcher.parts.control@v0.2",
      "eos.dispatcher.parts.control_event@v0.2",
      "eos.dispatcher.parts.part@v0.2",
      "eos.safety.device.guard@v0.2",
      "eos.safety.device.estop@v0.2",
      "eos.evidence.episode.recorder@v0.2",
      "eos.dataset.export.manifest@v0.2",
    ]
    .into_iter()
    .collect();
    assert_eq!(actual, expected);
    for id in [
      "eos.hardware.mock.camera@v0.2",
      "eos.perception.physical.features@v0.2",
      "eos.safety.device.guard@v0.2",
      "eos.safety.device.estop@v0.2",
      "eos.evidence.episode.recorder@v0.2",
      "eos.dataset.export.manifest@v0.2",
    ] {
      let descriptor = catalog["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == id)
        .unwrap();
      assert!(
        descriptor["inputs"]
          .as_array()
          .unwrap()
          .iter()
          .all(|port| port["required"] == false)
      );
      assert!(
        !catalog["port_routes"]
          .as_array()
          .unwrap()
          .iter()
          .any(|route| route["source_type"] == id || route["target_type"] == id)
      );
    }
    for id in ["joint_position_command@v0.2", "joint_delta_command@v0.2"] {
      assert!(
        catalog["data_types"]
          .as_array()
          .unwrap()
          .iter()
          .any(|entry| entry["id"] == id),
        "missing {id}"
      );
    }
    assert_eq!(
      catalog["types"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["deprecated"] == true)
        .count(),
      0
    );
  }

  #[test]
  fn ei_wrapper_catalog_completes_three_core_types() {
    let mut catalog = catalog_base().unwrap();
    let builtin_count = catalog["types"].as_array().unwrap().len();
    merge_ei_stage_catalog(&mut catalog, &ei_reply()).unwrap();
    let actual: BTreeSet<_> = catalog["types"]
      .as_array()
      .unwrap()
      .iter()
      .map(|entry| entry["id"].as_str().unwrap())
      .collect();
    assert_eq!(actual.len(), builtin_count + 8);
    assert!(actual.contains("isos.ui.monitor.camera@v0.2"));
    assert!(!actual.contains("ei.governance.safety.gate@v0.2"));
    assert!(actual.contains("ei.bridge.input.trigger@v0.2"));
    assert_eq!(
      catalog["types"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["deprecated"] == true)
        .count(),
      0
    );
    assert!(catalog["ei_port_routes"].is_null());
  }

  #[test]
  fn ei_wrapper_catalog_allows_partial_catalog_but_rejects_duplicates() {
    let mut missing = ei_reply();
    missing["catalog"]["stage_types"]
      .as_array_mut()
      .unwrap()
      .pop();
    assert!(merge_ei_stage_catalog(&mut json!({"types":[],"data_types":[]}), &missing).is_ok());
    let mut duplicate = ei_reply();
    duplicate["catalog"]["stage_types"][1] = duplicate["catalog"]["stage_types"][0].clone();
    assert!(merge_ei_stage_catalog(&mut json!({"types":[],"data_types":[]}), &duplicate).is_err());
  }

  #[test]
  fn ei_wrapper_catalog_rejects_wrong_placement_and_accepts_new_owner_type() {
    let mut wrong = ei_reply();
    wrong["catalog"]["stage_types"][0]["group"] = json!("wrong");
    assert!(merge_ei_stage_catalog(&mut json!({"types":[],"data_types":[]}), &wrong).is_err());
    let mut unknown = ei_reply();
    unknown["catalog"]["stage_types"][0]["id"] = json!("ei.bridge.input.unknown@v0.2");
    assert!(merge_ei_stage_catalog(&mut json!({"types":[],"data_types":[]}), &unknown).is_ok());
  }

  #[test]
  fn package_payloads_deduplicate_equal_definitions_and_preserve_first_attribution() {
    let first = json!({"id":"vendor.sample@v1.0","version":"1.0","purpose":"sample","codec":"json_v1","media_type":"application/json","max_payload_bytes":1024,"schema":{"type":"object"},"package":{"id":"vendor/first","version":"1.0.0"}});
    let mut second = first.clone();
    second["package"] = json!({"id":"vendor/second","version":"2.0.0"});
    let mut catalog = Vec::new();
    merge_package_payloads(&mut catalog, [first.clone(), second.clone()]).unwrap();
    assert_eq!(catalog, vec![first.clone()]);
    second["schema"] = json!({"type":"string"});
    assert!(
      merge_package_payloads(&mut Vec::new(), [first.clone(), second])
        .unwrap_err()
        .to_string()
        .contains("conflicting package payload")
    );
    assert!(
      merge_package_payloads(&mut vec![first.clone()], [first])
        .unwrap_err()
        .to_string()
        .contains("built-in")
    );
  }

  #[test]
  fn payload_merge_validates_new_descriptors_and_preserves_legacy_ei_schemas() {
    let descriptor = json!({"id":"vendor.sample@v1.0","version":"1.0","purpose":"sample","codec":"json_v1","media_type":"application/json","max_payload_bytes":1024,"schema":{"type":"object"}});
    for key in ["purpose", "codec", "version"] {
      let mut invalid = descriptor.clone();
      invalid[key] = json!("");
      assert!(
        merge_package_payloads(&mut Vec::new(), [invalid.clone()]).is_err(),
        "{key}"
      );
      let mut incoming = ei_reply();
      incoming["catalog"]["data_types"] = json!([invalid]);
      assert!(
        merge_ei_stage_catalog(&mut json!({"types":[],"data_types":[]}), &incoming).is_err(),
        "{key}"
      );
    }
    let mut incomplete = descriptor.clone();
    incomplete.as_object_mut().unwrap().remove("codec");
    let mut incoming = ei_reply();
    incoming["catalog"]["data_types"] = json!([incomplete]);
    assert!(merge_ei_stage_catalog(&mut json!({"types":[],"data_types":[]}), &incoming).is_err());
    let legacy = json!({"id":"ei.stage.resource@v0.1", "schema":{"type":"object"}});
    let mut incoming = ei_reply();
    incoming["catalog"]["stage_types"] = json!([]);
    incoming["catalog"]["data_types"] = json!([legacy.clone()]);
    let mut catalog = json!({"types":[],"data_types":[]});
    merge_ei_stage_catalog(&mut catalog, &incoming).unwrap();
    merge_ei_stage_catalog(&mut catalog, &incoming).unwrap();
    assert_eq!(catalog["data_types"], json!([legacy]));
    incoming["catalog"]["data_types"][0]["schema"] = json!({"type":"string"});
    assert!(merge_ei_stage_catalog(&mut catalog, &incoming).is_err());
  }

  #[test]
  fn owner_payload_identity_cannot_silently_change_meaning() {
    let descriptor = json!({"id":"vendor.sample@v1.0","version":"1.0","purpose":"sample","codec":"json_v1","media_type":"application/json","max_payload_bytes":1024,"schema":{"type":"object"}});
    let mut incoming = ei_reply();
    incoming["catalog"]["data_types"] = json!([descriptor.clone()]);
    let mut catalog = json!({"types":[],"data_types":[descriptor.clone()]});
    assert!(merge_ei_stage_catalog(&mut catalog, &incoming).is_ok());
    assert_eq!(catalog["data_types"].as_array().unwrap().len(), 1);
    for key in ["schema", "codec", "max_payload_bytes", "version"] {
      let mut changed = incoming.clone();
      changed["catalog"]["data_types"][0][key] = match key {
        "schema" => json!({"type":"string"}),
        "max_payload_bytes" => json!(2048),
        _ => json!("different"),
      };
      assert!(
        merge_ei_stage_catalog(&mut catalog.clone(), &changed).is_err(),
        "{key}"
      );
    }
  }

  #[test]
  fn cross_core_routes_require_both_owner_claims() {
    let route = json!({"source_type":"ei.bridge.input.custom@v0.2","target_type":"eos.io.output.custom@v0.2"});
    let mut catalog = json!({
      "types":[
        {"id":"ei.bridge.input.custom@v0.2","core":"ei"},
        {"id":"eos.io.output.custom@v0.2","core":"eos"}
      ],
      "port_routes":[route],
      "ei_port_routes":[],
      "bridge_adapters":[],
      "ei_bridge_adapters":[]
    });
    finalize_owner_routes(&mut catalog).unwrap();
    assert!(catalog["port_routes"].as_array().unwrap().is_empty());
    catalog["port_routes"] = json!([route]);
    catalog["ei_port_routes"] = json!([route]);
    finalize_owner_routes(&mut catalog).unwrap();
    assert_eq!(catalog["port_routes"], json!([route]));
  }

  #[test]
  fn unimplemented_isos_endpoint_cannot_claim_route() {
    let route = json!({"source_type":"isos.ui.custom.source@v0.2","target_type":"ei.bridge.input.custom@v0.2"});
    let mut catalog = json!({
      "types":[
        {"id":"isos.ui.custom.source@v0.2","core":"isos"},
        {"id":"ei.bridge.input.custom@v0.2","core":"ei"}
      ],
      "port_routes":[],
      "ei_port_routes":[route],
      "bridge_adapters":[],
      "ei_bridge_adapters":[]
    });
    finalize_owner_routes(&mut catalog).unwrap();
    assert!(catalog["port_routes"].as_array().unwrap().is_empty());
  }
}
