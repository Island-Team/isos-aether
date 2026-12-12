//! Selector options derived from the EOS registry and the current draft graph.
use crate::{
  app::config::Paths, domain::graph::graph_contract, domain::launch as package_process,
  domain::packages, runtime::process,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{collections::BTreeMap, time::Instant};

fn all_instances(graph: &Value) -> Vec<(String, String, &Value)> {
  let mut result: Vec<_> = graph_contract::instances(graph)
    .into_iter()
    .map(|entry| (entry.path, entry.pointer, entry.node))
    .collect();
  for (owner, instance) in graph["eos_instances"].as_object().into_iter().flatten() {
    for (layer, layer_value) in instance["layers"].as_object().into_iter().flatten() {
      for (group, group_value) in layer_value["groups"].as_object().into_iter().flatten() {
        for (id, node) in group_value["nodes"].as_object().into_iter().flatten() {
          result.push((
            format!("eos/{owner}/{layer}/{group}/{id}"),
            format!(
              "/eos_instances/{}/layers/{}/groups/{}/nodes/{}",
              pointer_segment(owner),
              pointer_segment(layer),
              pointer_segment(group),
              pointer_segment(id)
            ),
            node,
          ));
        }
      }
    }
  }
  result
}

fn device_kind<'a>(catalog: &'a Value, node_type: &str) -> Option<&'a str> {
  catalog["types"].as_array()?.iter().find(|entry| {
    entry["id"] == node_type && entry["core"] == "isos" && entry["layer"] == "eos_hardware"
  })?["kind"]
    .as_str()
}

pub fn compose(graph: &Value, catalog: &Value) -> Result<Value> {
  ensure!(
    graph["version"] == "0.2.1" || graph["version"] == "0.3.1",
    "node graph must be version 0.2.1 or 0.3.1"
  );
  let families = catalog["adapter_families"]
    .as_array()
    .context("catalog lacks adapter_families")?;
  let specs = catalog["primitive_specs"]
    .as_array()
    .context("catalog lacks primitive_specs")?;
  let mut adapter_families = Vec::new();
  for family in families {
    let compiled = family["compiled"].as_bool().unwrap_or(false);
    let available = compiled || family["loadable"].as_bool().unwrap_or(false);
    let reason = if available {
      Value::Null
    } else {
      family.get("reason").cloned().unwrap_or(json!(
        "adapter is not compiled into the selected EOS runtime"
      ))
    };
    adapter_families.push(json!({
            "id":family["id"],"device_kinds":family["device_kinds"],"package":family.get("package"),
            "compiled":compiled,"transport":family["transport"],"description":family["description"],
            "supported_primitives":family.get("supported_primitives"),"available":available,"reason":reason
        }));
  }
  let mut primitive_bindings = Vec::new();
  for (kind, node_type) in [
    ("base", "isos.eos_dispatcher.primitive_base@v0.2"),
    (
      "manipulator",
      "isos.eos_dispatcher.primitive_manipulator@v0.2",
    ),
  ] {
    if graph["version"] == "0.3.1" {
      continue;
    }
    let primitives: Vec<_> = specs.iter().filter(|spec| spec["device_class"] == kind).map(|spec| json!({
            "name":spec["name"],"version":spec["version"],"movement_type":spec["movement_type"],"description":spec["description"]
        })).collect();
    let available = catalog["types"]
      .as_array()
      .is_some_and(|types| types.iter().any(|entry| entry["id"] == node_type))
      && !primitives.is_empty();
    let movement_types: Vec<_> = primitives
      .iter()
      .map(|p| p["movement_type"].clone())
      .collect();
    primitive_bindings.push(json!({
            "node_type":node_type,"device_kind":kind,"movement_types":movement_types,
            "available":available,"reason":if available {Value::Null} else {json!("binding type or primitive implementation is unavailable")},"primitives":primitives
        }));
  }
  let mut targets = Vec::new();
  if let Some(cores) = graph["cores"].as_object() {
    for (core_id, core) in cores {
      if let Some(layers) = core["layers"].as_object() {
        for (layer_id, layer) in layers {
          if let Some(groups) = layer["groups"].as_object() {
            for (group_id, group) in groups {
              if let Some(nodes) = group["nodes"].as_object() {
                for (node_id, node) in nodes {
                  let Some(kind) = node["node_type"]
                    .as_str()
                    .and_then(|id| device_kind(catalog, id))
                  else {
                    continue;
                  };
                  let adapter_type = node["adapter"]["type"].as_str().unwrap_or("");
                  let family = adapter_families
                    .iter()
                    .find(|family| family["id"] == adapter_type);
                  let available = family.is_some_and(|family| {
                    family["available"] == true
                      && family["device_kinds"]
                        .as_array()
                        .is_some_and(|kinds| kinds.iter().any(|entry| entry == kind))
                  });
                  let movement_types: Vec<_> = specs
                    .iter()
                    .filter(|spec| {
                      if spec["device_class"] != kind {
                        return false;
                      }
                      family.is_none_or(|family| {
                        family["supported_primitives"]
                          .as_array()
                          .is_none_or(|supported| {
                            let identity = format!(
                              "{}@{}",
                              spec["name"].as_str().unwrap_or(""),
                              spec["version"].as_str().unwrap_or("")
                            );
                            supported.iter().any(|entry| entry == &identity)
                          })
                      })
                    })
                    .map(|spec| spec["movement_type"].clone())
                    .collect();
                  targets.push(json!({
                                        "path":format!("{core_id}/{layer_id}/{group_id}/{node_id}"),
                                        "node_type":node["node_type"],"device_kind":kind,"adapter_type":adapter_type,
                                        "movement_types":movement_types,"available":available,
                                        "reason":if available {Value::Null} else {json!("selected adapter is unavailable or incompatible with device kind")}
                                    }));
                }
              }
            }
          }
        }
      }
    }
  }
  Ok(
    json!({"adapter_families":adapter_families,"primitive_bindings":primitive_bindings,"targets":targets}),
  )
}

fn pointer_segment(segment: &str) -> String {
  segment.replace('~', "~0").replace('/', "~1")
}

fn stable_id(value: &str) -> bool {
  (1..=128).contains(&value.len())
    && value.split('-').all(|part| {
      !part.is_empty()
        && part
          .bytes()
          .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    })
}

fn node_path(value: &str) -> bool {
  (value.split('/').count() == 4 || (value.starts_with("eos/") && value.split('/').count() == 5))
    && value.split('/').all(|part| {
      !part.is_empty()
        && part.len() <= 48
        && part
          .bytes()
          .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    })
}

fn option_error(code: &'static str, path: String, node: &Value) -> anyhow::Error {
  let pin = if path.contains("/adapter/") {
    &node["adapter"]["package"]
  } else {
    &node["package"]
  };
  packages::PackageFailure {
    code,
    path,
    stage: "admission",
    id: pin["id"].as_str().unwrap_or("").to_owned(),
    version: pin["version"].as_str().unwrap_or("").to_owned(),
  }
  .into()
}

fn group(
  node_path: &str,
  setting: &str,
  selected: Option<String>,
  mut options: Vec<Value>,
  absent_code: &str,
) -> Value {
  if let Some(id) = &selected
    && !options.iter().any(|row| row["value"] == *id)
  {
    options.push(json!({"value":id,"label":id,"description":"Saved value is not in the verified catalog",
            "available":false,"reason_code":absent_code,"reason":"Select a verified available value"}));
  }
  options.sort_by(|left, right| left["value"].as_str().cmp(&right["value"].as_str()));
  options.dedup_by(|left, right| left["value"] == right["value"]);
  json!({"node_path":node_path,"setting":setting,"selected":selected,"options":options})
}

fn reason(code: &str) -> String {
  match code {
    "package_missing_file" => "Install and verify the selected package version",
    "package_changed" => "Relink the changed package release",
    "package_host_input_unavailable" => "Provide the required package host input",
    "adapter_unavailable" => "Choose an EOS runtime with this adapter compiled",
    _ => "Select a verified available value",
  }
  .to_owned()
}

fn declared_process<'a>(
  verified: &'a packages::VerifiedPackage,
  node_type: &str,
) -> Option<&'a crate::domain::registry::release::ProcessDeclaration> {
  verified
    .release
    .node_contributions
    .as_ref()?
    .processes
    .iter()
    .find(|process| process.node_type == node_type)
}

fn resource_rows(
  verified: &packages::VerifiedPackage,
  process: &crate::domain::registry::release::ProcessDeclaration,
) -> Result<Vec<Value>> {
  package_process::option_resources(&verified.root, &verified.release, process)
}

fn host_input_unavailable(
  process: &crate::domain::registry::release::ProcessDeclaration,
  node: &Value,
) -> Option<&'static str> {
  process
    .host_inputs
    .iter()
    .find(|input| {
      input.required && {
        let value = node["settings"]["env"][&input.name]
          .as_str()
          .map(str::to_owned)
          .or_else(|| std::env::var(&input.name).ok());
        !value.is_some_and(|path| {
          std::path::Path::new(&path).is_absolute() && std::path::Path::new(&path).is_dir()
        })
      }
    })
    .map(|_| "package_host_input_unavailable")
}

fn check_selectors(definition: &Value, node: &Value, pointer: &str) -> Result<()> {
  if let Some(settings) = definition["settings"].as_array() {
    for setting in settings {
      if let Some(selector) = setting.get("selector") {
        let name = setting["name"].as_str().unwrap_or("");
        let package_selector = node["package"].is_object()
          && selector
            == &json!({"provider":"package","resource":name,"package_from":"node.package"});
        let graph_selector = selector["provider"] == "graph"
          && selector["resource"] == "node"
          && selector["filter"].as_object().is_some_and(|filter| {
            !filter.is_empty()
              && filter.keys().all(|key| {
                matches!(
                  key.as_str(),
                  "core" | "capability" | "output_data_type" | "output_transport"
                )
              })
              && filter.values().all(Value::is_string)
          });
        let ui_selector = selector == &json!({"provider":"ui","resource":"keys"});
        let owner_selector = selector["provider"] == "owner"
          && selector["resource"]
            .as_str()
            .is_some_and(|value| !value.is_empty())
          && selector.get("package_from").is_none()
          && selector.get("filter").is_none();
        let allowed = package_selector || graph_selector || ui_selector || owner_selector;
        if !allowed {
          return Err(option_error(
            "node_option_selector_invalid",
            format!("{pointer}/settings/{}", pointer_segment(name)),
            node,
          ));
        }
        if let Some(value) = node["settings"].get(name)
          && !value.as_str().is_some_and(|value| {
            if package_selector {
              stable_id(value)
            } else if ui_selector {
              (1..=64).contains(&value.len())
                && value.bytes().all(|byte| byte.is_ascii_alphanumeric())
            } else if owner_selector {
              (1..=128).contains(&value.len()) && !value.chars().any(char::is_control)
            } else {
              node_path(value)
            }
          })
        {
          return Err(option_error(
            "node_option_invalid_id",
            format!("{pointer}/settings/{}", pointer_segment(name)),
            node,
          ));
        }
      }
    }
  }
  Ok(())
}

fn graph_selector_rows(graph: &Value, catalog: &Value, filter: &Value) -> Vec<Value> {
  let mut rows = Vec::new();
  for (path, _pointer, node) in all_instances(graph) {
    let core_id = path.split('/').next().unwrap_or("");
    if filter["core"]
      .as_str()
      .is_some_and(|value| value != core_id)
    {
      continue;
    }
    let Some(definition) = graph_contract::type_for_node(catalog, node) else {
      continue;
    };
    if filter["capability"].as_str().is_some_and(|value| {
      !definition["capabilities"]
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item == value))
    }) {
      continue;
    }
    if filter.get("output_data_type").is_some() || filter.get("output_transport").is_some() {
      let compatible = definition["outputs"].as_array().is_some_and(|ports| {
        ports.iter().any(|port| {
          filter["output_data_type"]
            .as_str()
            .is_none_or(|value| port["data_type"] == value)
            && filter["output_transport"]
              .as_str()
              .is_none_or(|value| port["transport"] == value)
        })
      });
      if !compatible {
        continue;
      }
    }
    rows.push(
      json!({"value":path,"label":path,"description":definition["description"],"available":true}),
    );
  }
  rows
}

/// Project selectors from the current exact draft and exact verified package pins.
fn needs_owner_options(graph: &Value, catalog: &Value, role: &str) -> bool {
  let prefix = if role == "eos" { "eos_" } else { "ei_" };
  graph["cores"]
    .as_object()
    .into_iter()
    .flat_map(|cores| cores.iter())
    .any(|(core_id, core)| {
      core["layers"]
        .as_object()
        .into_iter()
        .flat_map(|layers| layers.iter())
        .any(|(layer_id, layer)| {
          if core_id != role && !(core_id == "isos" && layer_id.starts_with(prefix)) {
            return false;
          }
          layer["groups"]
            .as_object()
            .into_iter()
            .flat_map(|groups| groups.values())
            .any(|group| {
              group["nodes"]
                .as_object()
                .into_iter()
                .flat_map(|nodes| nodes.values())
                .any(|node| {
                  let Some(definition) = graph_contract::type_for_node(catalog, node) else {
                    return false;
                  };
                  (role == "eos" && definition["lifecycle"] == "adapter")
                    || definition["settings"].as_array().is_some_and(|settings| {
                      settings
                        .iter()
                        .any(|field| field["selector"]["provider"] == "owner")
                    })
                })
            })
        })
    })
}

fn selected_device_profile(profile: &Value, id: &str, version: &str) -> Value {
  let mut selected = profile.clone();
  for pointer in ["/package", "/adapter/package"] {
    if let Some(package) = selected.pointer_mut(pointer)
      && package["id"] == id
    {
      package["version"] = json!(version);
    }
  }
  selected
}

#[derive(Clone, Debug)]
struct ServiceProblem {
  code: &'static str,
  reason: String,
}

fn config_problem(error: &anyhow::Error) -> ServiceProblem {
  // Configuration parsers can include authored values and private paths in
  // their diagnostics. Only known validation fields enter public selectors.
  let text = error.to_string();
  let field = text
    .strip_prefix("required config field ")
    .and_then(|value| value.strip_suffix(" missing"))
    .filter(|value| {
      value.len() <= 128
        && !value.is_empty()
        && value
          .bytes()
          .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    });
  let detail = if let Some(field) = field {
    format!("Set required package configuration field {field}.")
  } else {
    match text.as_str() {
      "configured path missing" => {
        "A configured package path does not exist; review package host paths.".into()
      }
      "configured path has wrong kind" => {
        "A configured package path has the wrong file or directory type.".into()
      }
      "package config identity differs from exact package pin" => {
        "Package configuration does not match the selected exact package pin.".into()
      }
      _ => "Package configuration is invalid; review the selected package configuration.".into(),
    }
  };
  ServiceProblem {
    code: "package_service_config_invalid",
    reason: detail,
  }
}

fn requirement_fields(service: &crate::domain::registry::release::RuntimeService) -> String {
  let mut fields = std::collections::BTreeSet::new();
  for requirement in &service.requirements {
    let Some(rest) = requirement.path.strip_prefix("${config.") else {
      continue;
    };
    let Some((field, _)) = rest.split_once('}') else {
      continue;
    };
    if field.len() <= 128
      && !field.is_empty()
      && field
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
      fields.insert(field);
    }
  }
  fields.into_iter().take(16).collect::<Vec<_>>().join(", ")
}

fn service_problem(
  deployment: &str,
  services: &[crate::domain::registry::release::RuntimeService],
  instance: &str,
  load: impl FnOnce(&str, &str) -> Result<packages::package_config::Saved>,
) -> Option<ServiceProblem> {
  let Some(service) = services
    .iter()
    .find(|service| service.config_service_type == instance)
  else {
    return Some(ServiceProblem {
      code: "package_service_undeclared",
      reason: "The verified package does not declare this service instance.".into(),
    });
  };
  let saved = match load(deployment, instance) {
    Ok(saved) => saved,
    Err(error) => return Some(config_problem(&error)),
  };
  packages::package_config::external_inputs(service, &saved, instance)
    .err()
    .map(|error| {
      let (code, message) = error
        .chain()
        .find_map(|cause| match cause.to_string().as_str() {
          "required local path is missing" => Some((
            "package_service_requirement_missing",
            "Configure the required package host or service paths",
          )),
          "service requirement path is missing" => Some((
            "package_service_requirement_missing",
            "A required package file or directory is missing",
          )),
          "service requirement has wrong path kind" => Some((
            "package_service_requirement_invalid",
            "A required package path has the wrong file or directory type",
          )),
          "service requirement path is not absolute" => Some((
            "package_service_requirement_invalid",
            "Required package paths must be absolute",
          )),
          _ => None,
        })
        .unwrap_or((
          "package_service_requirement_invalid",
          "Package service requirements could not be verified",
        ));
      let fields = requirement_fields(service);
      ServiceProblem {
        code,
        reason: if fields.is_empty() {
          format!("{message}.")
        } else {
          format!("{message}: {fields}.")
        },
      }
    })
}

pub fn compose_with_paths(
  paths: &Paths,
  deployment: &str,
  graph: &Value,
  catalog: &Value,
) -> Result<Value> {
  process::validate_deployment_name(deployment)?;
  let diagnostic = if graph["version"] == "0.3.1" {
    graph_contract::to_internal(graph).err()
  } else {
    graph_contract::admission_diagnostic(graph, Some(catalog))
  };
  if let Some(diagnostic) = diagnostic {
    anyhow::bail!(diagnostic);
  }
  let mut data = compose(graph, catalog)?;
  let mut groups: BTreeMap<(String, String), Value> = BTreeMap::new();
  if graph["version"] == "0.2.1" || graph["version"] == "0.3.1" {
    let nodes = all_instances(graph);
    // The process type is package-contributed. A damaged exact pin still
    // produces a repairable unavailable selected row.
    for (short, pointer, node) in nodes {
      if let Some(definition) = graph_contract::type_for_node(catalog, node) {
        check_selectors(definition, node, &pointer)?;
        if graph["version"] == "0.3.1" && definition["lifecycle"] == "adapter" {
          let options = data["adapter_families"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|family| {
              family.get("package").filter(|pin| !pin.is_null()) == node.get("package")
                && family["device_kinds"]
                  .as_array()
                  .is_some_and(|kinds| kinds.contains(&definition["kind"]))
            })
            .map(|family| json!({
              "value":family["id"],"label":family["id"],
              "description":family["description"],"available":family["available"],
              "reason_code":if family["available"] == true {Value::Null} else {json!("adapter_unavailable")},
              "reason":family["reason"]
            }))
            .collect();
          groups.insert(
            (short.clone(), "adapter.type".into()),
            group(
              &short,
              "adapter.type",
              node["adapter"]["type"].as_str().map(str::to_owned),
              options,
              "adapter_unavailable",
            ),
          );
        }
        for setting in definition["settings"].as_array().into_iter().flatten() {
          let selector = &setting["selector"];
          if selector["provider"] != "graph" {
            continue;
          }
          let name = setting["name"].as_str().unwrap_or("");
          let selected = node["settings"][name].as_str().map(str::to_owned);
          groups.insert(
            (short.clone(), name.to_owned()),
            group(
              &short,
              name,
              selected,
              graph_selector_rows(graph, catalog, &selector["filter"]),
              "graph_node_unavailable",
            ),
          );
        }
      }
      if let (Some(node_type), Some(id), Some(version)) = (
        node["node_type"].as_str(),
        node["package"]["id"].as_str(),
        node["package"]["version"].as_str(),
      ) && let Ok(verified) = super::requirements::verify_graph_pin(paths, graph, id, version)
        && let Some(process) = declared_process(&verified, node_type)
      {
        let resources = resource_rows(&verified, process)?;
        for declaration in &process.resources {
          let setting = declaration.setting.as_str();
          let selected_value = node["settings"].get(setting);
          let selected_id = match selected_value {
            None => None,
            Some(Value::String(value)) if stable_id(value) => Some(value.clone()),
            Some(_) => {
              return Err(option_error(
                "node_option_invalid_id",
                format!("{pointer}/settings/{}", pointer_segment(setting)),
                node,
              ));
            }
          };
          let unavailable = host_input_unavailable(process, node);
          let rows = resources.iter().filter(|entry| entry["kind"] == declaration.kind).map(|entry| {
                            json!({"value":entry["id"],"label":entry["label"],"description":entry["description"],
                                "available":unavailable.is_none(),"reason_code":unavailable,"reason":unavailable.map(reason)})
                        }).collect();
          groups.insert(
            (short.clone(), setting.to_owned()),
            group(
              &short,
              setting,
              selected_id,
              rows,
              "package_resource_unavailable",
            ),
          );
        }
        continue;
      }
    }
  }
  for role in ["eos", "ei"] {
    if graph["version"] == "0.3.1" {
      continue;
    }
    let prefix = if role == "eos" { "eos_" } else { "ei_" };
    let legacy_selected = graph["cores"]["isos"]["layers"]
      .as_object()
      .is_some_and(|layers| layers.keys().any(|name| name.starts_with(prefix)));
    let selected = legacy_selected
      || graph["cores"][role]["layers"]
        .as_object()
        .is_some_and(|layers| !layers.is_empty());
    if !selected || !needs_owner_options(graph, catalog, role) {
      continue;
    }
    let revision = graph_contract::revision(&serde_json::to_vec(graph)?);
    let owner_started = Instant::now();
    let reply = crate::runtime::owners::core_setup::preview_options(
      paths, deployment, role, graph, &revision,
    );
    tracing::debug!(
      event_code = "node_options_stage",
      stage = "owner_preview",
      owner = role,
      success = reply.is_ok(),
      elapsed_ms = owner_started.elapsed().as_millis() as u64
    );
    let reply = reply?;
    ensure!(
      reply["ok"] == true,
      "{role} owner options rejected the draft"
    );
    let rows = reply["catalog"]["setting_options"]
      .as_array()
      .with_context(|| format!("{role} owner options lack setting_options"))?;
    ensure!(
      rows.len() <= 512,
      "{role} owner returned too many setting option groups"
    );
    for row in rows {
      let path = row["node_path"]
        .as_str()
        .context("owner option node_path is missing")?;
      let setting = row["setting"]
        .as_str()
        .context("owner option setting is missing")?;
      ensure!(
        path.len() <= 256 && setting.len() <= 128,
        "owner option identity is too long"
      );
      let parts: Vec<_> = path.split('/').collect();
      ensure!(
        parts.len() == 4
          && ((parts[0] == "isos" && parts[1].starts_with(prefix)) || parts[0] == role),
        "owner option path is outside its projection"
      );
      let node = graph
        .pointer(&format!(
          "/cores/{}/layers/{}/groups/{}/nodes/{}",
          parts[0], parts[1], parts[2], parts[3]
        ))
        .context("owner option node is absent from draft")?;
      let selected = if setting == "adapter.type" || setting == "adapter.settings.device_id" {
        ensure!(
          role == "eos"
            && ((parts[0] == "isos" && parts[1] == "eos_hardware")
              || (parts[0] == "eos" && parts[1] == "hardware")),
          "owner adapter selector is outside EOS hardware"
        );
        match setting {
          "adapter.type" => node["adapter"]["type"].as_str(),
          "adapter.settings.device_id" => node["adapter"]["settings"]["device_id"].as_str(),
          _ => unreachable!("only adapter type and device ID are special-cased"),
        }
      } else {
        let definition = graph_contract::type_for_node(catalog, node)
          .context("owner selector type is not registered")?;
        ensure!(
          definition["settings"]
            .as_array()
            .is_some_and(|settings| settings
              .iter()
              .any(|field| field["name"] == setting && field["selector"]["provider"] == "owner")),
          "owner option setting is not declared by the type"
        );
        node["settings"][setting].as_str()
      };
      ensure!(
        row["selected"].as_str() == selected || (row["selected"].is_null() && selected.is_none()),
        "owner option selected value differs from draft"
      );
      let options = row["options"]
        .as_array()
        .context("owner option choices are missing")?;
      ensure!(options.len() <= 512, "owner returned too many choices");
      let mut seen = std::collections::BTreeSet::new();
      for option in options {
        let value = option["value"]
          .as_str()
          .context("owner choice value is missing")?;
        ensure!(
          !value.is_empty() && value.len() <= 128 && seen.insert(value),
          "owner choice value is invalid or duplicated"
        );
        ensure!(
          option["label"]
            .as_str()
            .is_some_and(|text| text.len() <= 256)
            && option["description"]
              .as_str()
              .is_some_and(|text| text.len() <= 1024)
            && option["available"].is_boolean()
            && option.get("reason_code").is_none_or(
              |value| value.is_null() || value.as_str().is_some_and(|text| text.len() <= 128)
            )
            && option.get("reason").is_none_or(
              |value| value.is_null() || value.as_str().is_some_and(|text| text.len() <= 1024)
            ),
          "owner choice metadata is invalid"
        );
      }
      ensure!(
        groups
          .insert((path.to_owned(), setting.to_owned()), row.clone())
          .is_none(),
        "owner option group duplicates a selector"
      );
    }
  }
  // Verified package node sets are the package's camera inventory. Keep the
  // service and device choices separate so a new camera has no implicit source.
  // Share verification only within this draft request; later edits recheck it.
  let mut camera_packages = BTreeMap::new();
  let mut camera_services = BTreeMap::new();
  for (path, _pointer, node) in all_instances(graph) {
    if node["node_type"] != "eos.hardware.camera.device@v0.2" {
      continue;
    }
    let (Some(id), Some(version)) = (
      node["package"]["id"].as_str(),
      node["package"]["version"].as_str(),
    ) else {
      continue;
    };
    let Some(verified) = camera_packages
      .entry((id.to_owned(), version.to_owned()))
      .or_insert_with(|| super::requirements::verify_graph_pin(paths, graph, id, version).ok())
      .as_ref()
    else {
      continue;
    };
    let Some(contributions) = verified.release.node_contributions.as_ref() else {
      continue;
    };
    let mut services = BTreeMap::<String, Value>::new();
    let mut devices = Vec::new();
    for set in &contributions.node_sets {
      for template in &set.nodes {
        if template.profile["node_type"] != node["node_type"] {
          continue;
        }
        let profile = &template.profile;
        let (Some(service), Some(device)) = (
          profile["adapter"]["settings"]["service_instance"].as_str(),
          profile["adapter"]["settings"]["device_id"].as_str(),
        ) else {
          continue;
        };
        let problem = camera_services
          .entry((id.to_owned(), version.to_owned(), service.to_owned()))
          .or_insert_with(|| {
            service_problem(
              deployment,
              &contributions.runtime_services,
              service,
              |deployment, service| {
                packages::package_config::selected_verified(
                  paths,
                  deployment,
                  verified,
                  &[service.to_owned()],
                )
              },
            )
          });
        let available = problem.is_none();
        let reason_code = problem.as_ref().map(|problem| problem.code);
        let reason = problem.as_ref().map(|problem| problem.reason.as_str());
        services.entry(service.to_owned()).or_insert_with(|| {
          json!({"value":service,"label":service,
          "description":set.description.as_ref().map(|text| text.en.as_str()).unwrap_or(service),
          "available":available,"reason_code":reason_code,
          "reason":reason})
        });
        if node["adapter"]["settings"]["service_instance"] == service
          && (node["adapter"]["type"].as_str().is_none_or(str::is_empty)
            || node["adapter"]["type"] == profile["adapter"]["type"])
        {
          devices.push(
            json!({"value":device,"label":profile["label"].as_str().unwrap_or(device),
            "description":profile["description"].as_str().unwrap_or(""),"available":available,
            "reason_code":reason_code,
            "reason":reason,
            "profile":selected_device_profile(profile, id, version)}),
          );
        }
      }
    }
    if !services.is_empty() {
      groups.insert(
        (path.clone(), "adapter.settings.service_instance".into()),
        group(
          &path,
          "adapter.settings.service_instance",
          node["adapter"]["settings"]["service_instance"]
            .as_str()
            .map(str::to_owned),
          services.into_values().collect(),
          "package_service_unavailable",
        ),
      );
      groups.insert(
        (path.clone(), "adapter.settings.device_id".into()),
        group(
          &path,
          "adapter.settings.device_id",
          super::hardware_bindings::effective_device(graph, &path, node).map(str::to_owned),
          devices,
          "package_camera_unavailable",
        ),
      );
    }
  }
  data["setting_options"] = json!(groups.into_values().collect::<Vec<_>>());
  Ok(data)
}

pub fn for_graph(paths: &Paths, deployment: &str, graph: &Value) -> Result<Value> {
  if let Some(diagnostic) = graph_contract::version_diagnostic(graph) {
    anyhow::bail!(diagnostic);
  }
  let started = Instant::now();
  let catalog_started = Instant::now();
  let catalog = process::catalog_for_option_graph(paths, graph);
  tracing::debug!(
    event_code = "node_options_stage",
    stage = "catalog",
    success = catalog.is_ok(),
    elapsed_ms = catalog_started.elapsed().as_millis() as u64
  );
  let result = compose_with_paths(paths, deployment, graph, &catalog?);
  tracing::debug!(
    event_code = "node_options_stage",
    stage = "total",
    elapsed_ms = started.elapsed().as_millis() as u64
  );
  result
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn camera_device_profile_preserves_selected_source_pin_without_repinning_dependencies() {
    let profile = json!({"package":{"id":"vendor/camera","version":"0.2.8"},
      "adapter":{"package":{"id":"vendor/camera","version":"0.2.8"}},
      "datatype":{"package":{"id":"vendor/camera","version":"0.2.8"}}});
    let selected = selected_device_profile(&profile, "vendor/camera", "source");
    assert_eq!(selected["package"]["version"], "source");
    assert_eq!(selected["adapter"]["package"]["version"], "source");
    assert_eq!(selected["datatype"], profile["datatype"]);
    let mut dependency = profile.clone();
    dependency["adapter"]["package"]["id"] = json!("vendor/driver");
    assert_eq!(
      selected_device_profile(&dependency, "vendor/camera", "source")["adapter"],
      dependency["adapter"]
    );
    assert_eq!(profile["package"]["version"], "0.2.8");
  }

  fn camera_service() -> crate::domain::registry::release::RuntimeService {
    serde_json::from_value(json!({"id":"worker", "entrypoint":"bin/worker",
      "config_service_type":"camera", "node_types":["eos.hardware.camera.device@v0.2"],
      "requirements":[{"path":"${config.host.python_interpreter}","kind":"file"}]}))
    .unwrap()
  }

  fn saved_config(values: toml::Value) -> packages::package_config::Saved {
    packages::package_config::Saved {
      package_uuid: None,
      id: "vendor/camera".into(),
      version: "1.0.0".into(),
      deployment: "robot-a".into(),
      revision: String::new(),
      toml: String::new(),
      values,
      descriptor: serde_json::from_value(
        json!({"contract":"isos.package.config", "schema_version":"1", "sections":[]}),
      )
      .unwrap(),
    }
  }

  #[test]
  fn service_prerequisites_use_selected_deployment_and_config_service_type() {
    let temp = tempfile::NamedTempFile::new().unwrap();
    let values =
      toml::Value::try_from(json!({"host":{"python_interpreter":temp.path().to_str().unwrap()}}))
        .unwrap();
    let problem = service_problem(
      "robot-a",
      &[camera_service()],
      "camera",
      |deployment, instance| {
        assert_eq!(deployment, "robot-a");
        assert_eq!(instance, "camera");
        Ok(saved_config(values))
      },
    );
    assert!(problem.is_none());
  }

  #[test]
  fn missing_prerequisites_report_declared_fields_without_private_paths() {
    let problem = service_problem("robot-a", &[camera_service()], "camera", |_, _| {
      Ok(saved_config(
        toml::Value::try_from(json!({"host":{"python_interpreter":""}})).unwrap(),
      ))
    })
    .unwrap();
    assert_eq!(problem.code, "package_service_requirement_missing");
    assert!(problem.reason.contains("host.python_interpreter"));
    let problem = service_problem("robot-a", &[camera_service()], "camera", |_, _| {
      Ok(saved_config(
        toml::Value::try_from(
          json!({"host":{"python_interpreter":"/private/credential/not-present"}}),
        )
        .unwrap(),
      ))
    })
    .unwrap();
    assert_eq!(problem.code, "package_service_requirement_missing");
    assert!(!problem.reason.contains("/private"));
  }

  #[test]
  fn config_diagnostics_preserve_safe_keys_and_redact_authored_values() {
    let problem = config_problem(&anyhow::anyhow!(
      "required config field host.python_interpreter missing"
    ));
    assert!(problem.reason.contains("host.python_interpreter"));
    let problem = config_problem(&anyhow::anyhow!(
      "TOML parse error: password = /private/credential"
    ));
    assert_eq!(problem.code, "package_service_config_invalid");
    assert!(!problem.reason.contains("password"));
    assert!(!problem.reason.contains("/private"));
  }

  #[test]
  fn undeclared_service_does_not_load_configuration() {
    let problem = service_problem("robot-a", &[camera_service()], "unknown", |_, _| {
      panic!("must not load undeclared service")
    })
    .unwrap();
    assert_eq!(problem.code, "package_service_undeclared");
  }

  #[test]
  fn multi_eos_starter_exposes_editable_options_without_legacy_bindings() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let graph = super::super::starter::test_draft(&paths, "demo").unwrap();
    let catalog = json!({"adapter_families":[],"primitive_specs":[],"types":[]});
    let options = compose_with_paths(&paths, "demo", &graph, &catalog).unwrap();
    assert_eq!(options["primitive_bindings"], json!([]));
    assert!(options["setting_options"].is_array());
  }

  #[test]
  fn multi_eos_adapter_choices_match_exact_pin_kind_and_loadability() {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    let mut graph = super::super::starter::test_draft(&paths, "demo").unwrap();
    let arm = &mut graph["eos_instances"]["primary"]["layers"]["hardware"]["groups"]["mock"]["nodes"]
      ["arm"];
    arm["package"] = json!({"id":"vendor/robot","version":"1.2.3"});
    arm["adapter"]["type"] = json!("vendor-arm");
    let family = json!({"id":"vendor-arm","device_kinds":["manipulator"],"compiled":false,"loadable":true,"transport":"unix_socket","description":"Verified plugin","package":{"id":"vendor/robot","version":"1.2.3"}});
    let mut wrong_pin = family.clone();
    wrong_pin["package"]["version"] = json!("1.2.4");
    let mut wrong_kind = family.clone();
    wrong_kind["device_kinds"] = json!(["camera"]);
    let mut catalog = json!({"adapter_families":[family,wrong_pin,wrong_kind],"primitive_specs":[],"types":[{
      "id":"eos.hardware.mock.arm@v0.2","core":"eos","layer":"hardware","group":"mock","kind":"manipulator","lifecycle":"adapter","settings":[],"package":{"id":"vendor/robot","version":"1.2.3"}
    }]});
    let options = compose_with_paths(&paths, "demo", &graph, &catalog).unwrap();
    let group = &options["setting_options"][0];
    assert_eq!(group["node_path"], "eos/primary/hardware/mock/arm");
    assert_eq!(group["setting"], "adapter.type");
    assert_eq!(group["selected"], "vendor-arm");
    assert_eq!(group["options"].as_array().unwrap().len(), 1);
    assert_eq!(group["options"][0]["available"], true);
    catalog["adapter_families"][0]["loadable"] = json!(false);
    let options = compose_with_paths(&paths, "demo", &graph, &catalog).unwrap();
    assert_eq!(
      options["setting_options"][0]["options"][0]["available"],
      false
    );
    assert_eq!(
      options["setting_options"][0]["options"][0]["reason_code"],
      "adapter_unavailable"
    );
  }
  #[test]
  fn health_wrapper_has_no_runtime_selector() {
    let descriptor = json!({"id":"ei.mission.queue.priority@v0.2","settings":[]});
    let node = json!({"id":"builder","node_type":"ei.mission.queue.priority@v0.2"});
    check_selectors(
      &descriptor,
      &node,
      "/cores/ei/layers/mission/groups/queue/nodes/builder",
    )
    .unwrap();
  }

  #[test]
  fn owner_preview_is_skipped_without_an_owner_selector() {
    let graph = json!({"version":"0.2.1","cores":{"ei":{"layers":{"cognition":{"groups":{"planner":{"nodes":{"main":{"node_type":"ei.cognition.planner.main@v0.2"}}}}}}},"eos":{"layers":{"hardware":{"groups":{"camera":{"nodes":{"front":{"node_type":"eos.hardware.camera.device@v0.2"}}}}}}}}});
    let catalog = json!({"types":[
      {"id":"ei.cognition.planner.main@v0.2","core":"ei","layer":"cognition","lifecycle":"internal","settings":[]},
      {"id":"eos.hardware.camera.device@v0.2","core":"eos","layer":"hardware","lifecycle":"internal","settings":[]}
    ]});
    assert!(!needs_owner_options(&graph, &catalog, "ei"));
    assert!(!needs_owner_options(&graph, &catalog, "eos"));
  }

  #[test]
  fn owner_preview_runs_for_adapter_or_declared_owner_selector() {
    let graph = json!({"version":"0.2.1","cores":{"ei":{"layers":{"cognition":{"groups":{"planner":{"nodes":{"main":{"node_type":"ei.cognition.planner.main@v0.2"}}}}}}},"eos":{"layers":{"hardware":{"groups":{"camera":{"nodes":{"front":{"node_type":"eos.hardware.camera.device@v0.2"}}}}}}}}});
    let catalog = json!({"types":[
      {"id":"ei.cognition.planner.main@v0.2","core":"ei","layer":"cognition","lifecycle":"internal","settings":[{"name":"model","selector":{"provider":"owner"}}]},
      {"id":"eos.hardware.camera.device@v0.2","core":"eos","layer":"hardware","lifecycle":"adapter","settings":[]}
    ]});
    assert!(needs_owner_options(&graph, &catalog, "ei"));
    assert!(needs_owner_options(&graph, &catalog, "eos"));
  }

  #[test]
  fn selector_uses_short_paths_and_availability() {
    let graph = json!({"version":"0.2.1","cores":{"isos":{"layers":{"eos_hardware":{"groups":{"base":{"nodes":{"drive":{"node_type":"isos.eos_hardware.base@v0.2","adapter":{"type":"vendor-v1"}}}}}}}}}});
    let catalog = json!({"types":[{"id":"isos.eos_dispatcher.primitive_base@v0.2"},{"id":"isos.eos_hardware.base@v0.2","core":"isos","layer":"eos_hardware","kind":"base"}],"adapter_families":[{"id":"vendor-v1","device_kinds":["base"],"transport":"unix_socket","description":"sim","compiled":true}],"primitive_specs":[{"name":"base.velocity","version":"1.0.0","device_class":"base","movement_type":"body_velocity","description":"velocity"}]});
    let options = compose(&graph, &catalog).unwrap();
    assert_eq!(
      options["targets"][0]["path"],
      "isos/eos_hardware/base/drive"
    );
    assert_eq!(options["targets"][0]["available"], true);
    assert_eq!(
      options["primitive_bindings"][0]["primitives"][0]["name"],
      "base.velocity"
    );
  }

  #[test]
  fn selector_declaration_and_ids_fail_at_exact_pointer() {
    let pointer = "/cores/isos/layers/process/groups/demo/nodes/service";
    let node = json!({"node_type":"vendor.process.demo@v0.2","package":{"id":"vendor/demo","version":"1.0.0"},"settings":{"model":"small"}});
    let invalid = json!({"settings":[{"name":"model","selector":{"provider":"package","resource":"other","package_from":"node.package"}}]});
    let failure = check_selectors(&invalid, &node, pointer).unwrap_err();
    let failure = failure.downcast_ref::<packages::PackageFailure>().unwrap();
    assert_eq!(failure.code, "node_option_selector_invalid");
    assert_eq!(failure.path, format!("{pointer}/settings/model"));
    let valid = json!({"settings":[{"name":"model","selector":{"provider":"package","resource":"model","package_from":"node.package"}}]});
    let mut invalid_id = node;
    invalid_id["settings"]["model"] = json!("/tmp/secret");
    let failure = check_selectors(&valid, &invalid_id, pointer).unwrap_err();
    assert_eq!(
      failure
        .downcast_ref::<packages::PackageFailure>()
        .unwrap()
        .code,
      "node_option_invalid_id"
    );
  }

  #[test]
  fn ui_key_selector_accepts_bounded_code_without_package_identity() {
    let definition =
      json!({"settings":[{"name":"key","selector":{"provider":"ui","resource":"keys"}}]});
    let mut node = json!({"node_type":"isos.ui.keyboard@v0.2","settings":{"key":"KeyW"}});
    let pointer = "/cores/isos/layers/ui/groups/keyboard/nodes/drive";
    check_selectors(&definition, &node, pointer).unwrap();
    node["settings"]["key"] = json!("/tmp/unsafe");
    assert!(check_selectors(&definition, &node, pointer).is_err());
  }

  #[test]
  fn package_process_selector_is_identity_agnostic() {
    for (package, node_type, selected) in [
      ("field/sensor-rig", "field.process.capture@v0.2", "camera-a"),
      (
        "studio/synth-bank",
        "studio.process.render@v0.2",
        "preset-b",
      ),
    ] {
      let definition = json!({"settings":[{"name":"selection","selector":{
          "provider":"package","resource":"selection","package_from":"node.package"
      }}]});
      let node = json!({"node_type":node_type,"package":{
          "id":package,"version":"1.2.3"
      },"settings":{"selection":selected}});
      check_selectors(
        &definition,
        &node,
        "/cores/isos/layers/process/groups/component/nodes/instance",
      )
      .unwrap();

      let mut invalid = node.clone();
      invalid["settings"]["selection"] = json!("../escape");
      let failure = check_selectors(
        &definition,
        &invalid,
        "/cores/isos/layers/process/groups/component/nodes/instance",
      )
      .unwrap_err();
      assert_eq!(
        failure
          .downcast_ref::<packages::PackageFailure>()
          .unwrap()
          .code,
        "node_option_invalid_id",
        "{package}"
      );
    }
  }

  #[test]
  fn graph_selector_uses_registered_capability_and_port_not_package_identity() {
    let filter = json!({"core":"isos","capability":"primitive_binding",
      "output_data_type":"base_movement","output_transport":"in_process"});
    let graph = json!({"cores":{"isos":{"layers":{"eos_dispatcher":{"groups":{"base":{"nodes":{
      "target":{"node_type":"vendor.binding@v0.2"},
      "wrong":{"node_type":"vendor.other@v0.2"}
    }}}}}}}});
    let catalog = json!({"types":[
      {"id":"vendor.binding@v0.2","description":"Verified primitive binding",
        "capabilities":["primitive_binding"],"outputs":[{"data_type":"base_movement","transport":"in_process"}]},
      {"id":"vendor.other@v0.2","description":"Unrelated output",
        "capabilities":["primitive_binding"],"outputs":[{"data_type":"status","transport":"in_process"}]}
    ]});
    let rows = graph_selector_rows(&graph, &catalog, &filter);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["value"], "isos/eos_dispatcher/base/target");
    let definition = json!({"settings":[{"name":"target","selector":{
      "provider":"graph","resource":"node","filter":filter}}]});
    check_selectors(
      &definition,
      &json!({"settings":{"target":"isos/eos_dispatcher/base/target"}}),
      "/node",
    )
    .unwrap();
    let projected = group(
      "isos/interface/gateway/bridge",
      "target",
      Some("isos/eos_dispatcher/base/missing".into()),
      rows,
      "graph_node_unavailable",
    );
    assert!(
      projected["options"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["value"] == "isos/eos_dispatcher/base/missing" && row["available"] == false)
    );
  }
}
