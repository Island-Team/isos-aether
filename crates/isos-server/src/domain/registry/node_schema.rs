//! Generic registered node declaration and instance-setting admission.

use anyhow::{Result, ensure};
use serde_json::Value;
use std::collections::BTreeSet;
use std::sync::LazyLock;

static TYPE_SCHEMA: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
  let schema: Value = serde_json::from_str(include_str!(
    "../../../../../contract/foundation/schemas/graph/node-type.v3.schema.json"
  ))
  .expect("embedded node type IDL is JSON");
  jsonschema::validator_for(&schema).expect("embedded node type IDL is valid")
});

static INSTANCE_SCHEMA: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
  let schema: Value = serde_json::from_str(include_str!(
    "../../../../../contract/foundation/schemas/graph/node-instance.v3.schema.json"
  ))
  .expect("embedded node instance IDL is JSON");
  jsonschema::validator_for(&schema).expect("embedded node instance IDL is valid")
});

fn idl_valid(validator: &jsonschema::Validator, value: &Value) -> Result<()> {
  if let Err(error) = validator.validate(value) {
    anyhow::bail!("node IDL validation failed: {error}");
  }
  Ok(())
}

fn validate_private_declarations(definition: &Value) -> Result<bool> {
  let settings = definition["settings"]
    .as_array()
    .ok_or_else(|| anyhow::anyhow!("registered settings missing"))?;
  let enabled = island_node_sdk::private_settings::validate_declarations(settings)?;
  if enabled {
    ensure!(
      definition["core"] == "ei"
        && definition["lifecycle"] == "internal"
        && definition["kind"] == "software"
        && definition["package"].is_null()
        && definition["implementation"]["kind"] == "external"
        && definition["implementation"]["interface"] == "ei.owner.stage.v1"
        && definition["implementation"]["version"] == "1"
        && definition["implementation"]["lifecycle_adapter"] == "ei-owner-stage",
      "private settings profiles require the built-in EI node owner"
    );
  }
  Ok(enabled)
}

// Keep the pinned IDL and exact installed declaration bytes intact.
pub(crate) fn strip_legacy_port_rates(definition: &mut Value) {
  for direction in ["inputs", "outputs"] {
    if let Some(ports) = definition.get_mut(direction).and_then(Value::as_array_mut) {
      for port in ports.iter_mut().filter_map(Value::as_object_mut) {
        port.remove("frequency_hz");
        port.remove("max_rate_hz");
      }
    }
  }
}

pub fn validate_type_idl(value: &Value) -> Result<()> {
  validate_private_declarations(value)?;
  let mut projected = value.clone();
  strip_legacy_port_rates(&mut projected);
  idl_valid(&TYPE_SCHEMA, &projected)
}

fn nonempty(value: &Value) -> bool {
  value.as_str().is_some_and(|s| !s.trim().is_empty())
}

fn endpoint_matches(value: &Value) -> bool {
  let Some(endpoint) = value.as_object() else {
    return false;
  };
  match endpoint.get("transport").and_then(Value::as_str) {
    Some("tcp") => {
      endpoint.len() == 3
        && endpoint.get("host").is_some_and(nonempty)
        && endpoint
          .get("port")
          .and_then(Value::as_u64)
          .is_some_and(|port| (1..=65535).contains(&port))
    }
    Some("uds") => {
      endpoint.len() == 2
        && endpoint
          .get("path")
          .and_then(Value::as_str)
          .is_some_and(|path| std::path::Path::new(path).is_absolute())
    }
    _ => false,
  }
}

fn value_matches(value: &Value, kind: &str) -> bool {
  match kind {
    "string" => value.is_string(),
    "number" => value.as_f64().is_some_and(f64::is_finite),
    "integer" => value.as_i64().is_some(),
    "boolean" => value.is_boolean(),
    "array" => value.is_array(),
    "object" => value.is_object(),
    "object_array" => value
      .as_array()
      .is_some_and(|items| items.iter().all(Value::is_object)),
    // Existing catalog names remain valid aliases of the generic value kinds.
    "string_array" => value
      .as_array()
      .is_some_and(|a| a.iter().all(Value::is_string)),
    "string_table" => value
      .as_object()
      .is_some_and(|o| o.values().all(Value::is_string)),
    "positive_integer" => value.as_u64().is_some_and(|n| n > 0),
    "positive_number" => value.as_f64().is_some_and(|n| n.is_finite() && n > 0.0),
    "nonnegative_integer" => value.as_u64().is_some(),
    "endpoint" => endpoint_matches(value),
    _ => false,
  }
}

fn valid_setting_type(kind: &str) -> bool {
  matches!(
    kind,
    "string"
      | "number"
      | "integer"
      | "boolean"
      | "array"
      | "object"
      | "object_array"
      | "string_array"
      | "string_table"
      | "positive_integer"
      | "positive_number"
      | "nonnegative_integer"
      | "endpoint"
  )
}

fn selector_valid(selector: &Value) -> bool {
  let Some(selector) = selector.as_object() else {
    return false;
  };
  selector.get("provider").is_some_and(nonempty)
    && selector.get("resource").is_some_and(nonempty)
    && selector.get("package_from").is_none_or(nonempty)
    && selector.get("filter").is_none_or(Value::is_object)
    && selector.keys().all(|key| {
      matches!(
        key.as_str(),
        "provider" | "resource" | "package_from" | "filter"
      )
    })
}

pub fn validate_type(node: &Value) -> Result<()> {
  validate_type_idl(node)?;
  // Package and native built-in declarations arrive through this full validator.
  // Only the trusted EI stage catalog uses validate_type_idl directly.
  ensure!(
    !validate_private_declarations(node)?,
    "private settings profiles cannot be contributed by a package or native node"
  );
  super::node_extensions::validate_type(node)?;
  island_node_sdk::validate_endpoints(node)?;
  let id = node["id"].as_str().unwrap_or("<missing>");
  if let Some(roles) = node.get("interaction_roles").and_then(Value::as_array) {
    for (role, direction) in [("publisher", "outputs"), ("subscriber", "inputs")] {
      if roles.iter().any(|item| item == role) {
        ensure!(
          node[direction].as_array().is_some_and(|ports| ports
            .iter()
            .any(|port| { port["transport"] != "none" && port["delivery_mode"] != "declaration" })),
          "{id}: {role} requires a live {direction} port"
        );
      }
    }
  }
  if let Some(implementation) = node.get("implementation") {
    match implementation["kind"].as_str() {
      Some("built_in") => ensure!(
        implementation.get("abi").is_none(),
        "{id}: built-in type cannot select an ABI"
      ),
      Some("native_plugin") => {
        ensure!(
          matches!(
            implementation["abi"].as_str(),
            Some("isos_node_v1" | "isos_node_v2" | "isos_node_v3")
          ),
          "{id}: unsupported native ABI"
        );
        if implementation["abi"] == "isos_node_v3" {
          ensure!(
            node["core"] == "eos"
              && matches!(node["kind"].as_str(), Some("camera" | "software"))
              && node.get("safety_adapter_type").is_none_or(Value::is_null)
              && ["inputs", "outputs"]
                .into_iter()
                .all(
                  |direction| node[direction].as_array().is_some_and(|ports| ports
                    .iter()
                    .all(|port| port["data_type"] == "image_frame@v0.2"
                      && port.get("data_class").is_none_or(|class| class == "image")))
                ),
            "{id}: v3 supports only EOS observation/software image ports"
          );
        }
        let library = implementation["library"].as_str().unwrap_or("");
        ensure!(
          library.ends_with(".so")
            && !library.starts_with('/')
            && library
              .split('/')
              .all(|part| !matches!(part, "" | "." | "..")),
          "{id}: native library must be a safe package-relative .so path"
        );
      }
      Some("external") => ensure!(
        implementation["version"] == "1"
          && implementation["interface"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty())
          && implementation["lifecycle_adapter"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty()),
        "{id}: unsupported external interface"
      ),
      Some("managed_process") => ensure!(
        node["layer"] == "process",
        "{id}: managed process requires a process owner layer"
      ),
      _ => anyhow::bail!("{id}: implementation kind is unsupported"),
    }
  }
  for port in ["inputs", "outputs"]
    .into_iter()
    .flat_map(|key| node[key].as_array().into_iter().flatten())
  {
    ensure!(
      port["transport"] == "none"
        || port["transport"] == "in_process"
        || port["transport"] == "unix_socket",
      "{id}: unsupported carrier"
    );
  }
  ensure!(
    node["service_inputs"]
      .as_object()
      .is_none_or(|inputs| inputs.is_empty())
      && node["service_outputs"]
        .as_object()
        .is_none_or(|outputs| outputs.is_empty()),
    "{id}: package service declarations are unavailable in this reader"
  );
  ensure!(
    nonempty(&node["description"]),
    "{id}: description is required"
  );
  for field in ["core", "layer", "group", "kind", "lifecycle"] {
    ensure!(
      nonempty(&node[field]),
      "{id}: {field} must be a nonblank string"
    );
  }
  ensure!(
    node["capabilities"]
      .as_array()
      .is_some_and(|items| items.iter().all(nonempty)),
    "{id}: capabilities must be strings"
  );
  let settings = node["settings"]
    .as_array()
    .ok_or_else(|| anyhow::anyhow!("{id}: settings must be an array"))?;
  let mut names = BTreeSet::new();
  for setting in settings {
    let name = setting["name"].as_str().unwrap_or("");
    let kind = setting["data_type"].as_str().unwrap_or("");
    ensure!(
      !name.is_empty() && names.insert(name),
      "{id}: duplicate or missing setting name"
    );
    ensure!(
      valid_setting_type(kind),
      "{id}.{name}: unsupported setting type"
    );
    ensure!(
      setting["required"].is_boolean(),
      "{id}.{name}: required must be boolean"
    );
    ensure!(
      nonempty(&setting["description"]),
      "{id}.{name}: description is required"
    );
    if let Some(default) = setting.get("default") {
      ensure!(
        value_matches(default, kind),
        "{id}.{name}: default has wrong type"
      );
      if let Some(number) = default.as_f64() {
        ensure!(
          setting["min"].as_f64().is_none_or(|min| number >= min),
          "{id}.{name}: default is below min"
        );
        ensure!(
          setting["max"].as_f64().is_none_or(|max| number <= max),
          "{id}.{name}: default exceeds max"
        );
      }
    }
    if let Some(unit) = setting.get("unit") {
      ensure!(nonempty(unit), "{id}.{name}: unit must be nonblank");
    }
    if let Some(min) = setting.get("min") {
      ensure!(
        min.as_f64().is_some_and(f64::is_finite),
        "{id}.{name}: min must be finite"
      );
    }
    if let Some(max) = setting.get("max") {
      ensure!(
        max.as_f64().is_some_and(f64::is_finite),
        "{id}.{name}: max must be finite"
      );
    }
    if let (Some(min), Some(max)) = (setting["min"].as_f64(), setting["max"].as_f64()) {
      ensure!(min <= max, "{id}.{name}: min exceeds max");
    }
    if let Some(choices) = setting.get("choices") {
      ensure!(
        choices.as_array().is_some_and(
          |values| !values.is_empty() && values.iter().all(|value| value_matches(value, kind))
        ),
        "{id}.{name}: choices have wrong type"
      );
      if let Some(default) = setting.get("default") {
        ensure!(
          choices
            .as_array()
            .is_some_and(|values| values.contains(default)),
          "{id}.{name}: default is not a declared choice"
        );
      }
    }
    if let Some(selector) = setting.get("selector") {
      ensure!(
        selector_valid(selector),
        "{id}.{name}: invalid selector declaration"
      );
    }
  }
  for direction in ["inputs", "outputs"] {
    let ports = node[direction]
      .as_array()
      .ok_or_else(|| anyhow::anyhow!("{id}: {direction} must be an array"))?;
    let mut names = BTreeSet::new();
    for port in ports {
      let name = port["name"].as_str().unwrap_or("");
      ensure!(
        port.get("expected_rate_hz").is_none(),
        "{id}.{name}: expected_rate_hz is unsupported; remove it from the package declaration"
      );
      ensure!(
        !name.is_empty() && names.insert(name),
        "{id}: duplicate or missing {direction} port"
      );
      ensure!(
        nonempty(&port["data_type"]),
        "{id}.{name}: port data_type required"
      );
      ensure!(
        port["required"].is_boolean(),
        "{id}.{name}: port required must be boolean"
      );
      ensure!(
        nonempty(&port["description"]),
        "{id}.{name}: port description is required"
      );
      let transport = port["transport"].as_str().unwrap_or("in_process");
      ensure!(
        matches!(
          transport,
          "none" | "in_process" | "unix_socket" | "websocket" | "ros2" | "http"
        ),
        "{id}.{name}: invalid port transport"
      );
      let mode = port["delivery_mode"].as_str().unwrap_or("message");
      ensure!(
        matches!(mode, "declaration" | "message" | "event" | "stream"),
        "{id}.{name}: invalid delivery_mode"
      );
      ensure!(
        (transport == "none") == (mode == "declaration"),
        "{id}.{name}: declaration ports require no transport"
      );
      if mode == "declaration" {
        ensure!(
          port.get("contract").is_none(),
          "{id}.{name}: static port cannot declare a live contract"
        );
      } else {
        ensure!(
          port.get("transport").is_some(),
          "{id}.{name}: live port requires an explicit transport"
        );
        let contract = port
          .get("contract")
          .ok_or_else(|| anyhow::anyhow!("{id}.{name}: live port requires a protocol contract"))?;
        ensure!(
          ["owner", "id", "version"]
            .iter()
            .all(|field| contract.get(*field).is_some_and(nonempty)),
          "{id}.{name}: live port has an invalid protocol contract"
        );
      }
      let cardinality = port["cardinality"].as_str().unwrap_or("one");
      ensure!(
        matches!(cardinality, "one" | "many"),
        "{id}.{name}: invalid cardinality"
      );
    }
  }
  if let Some(bridge) = node.get("bridge") {
    ensure!(
      node["capabilities"]
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item == "bridge")),
      "{id}: bridge declaration requires bridge capability"
    );
    let adapter = bridge["adapter"].as_str().unwrap_or("");
    ensure!(
      matches!(adapter, "http" | "websocket" | "unix_socket" | "ros2"),
      "{id}: bridge adapter is invalid"
    );
    for direction in ["inputs", "outputs"] {
      let names = bridge[direction]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("{id}: bridge {direction} must be an array"))?;
      for name in names {
        ensure!(
          name
            .as_str()
            .is_some_and(|name| node[direction].as_array().is_some_and(|ports| ports
              .iter()
              .any(|port| port["name"] == name && port["transport"] == adapter))),
          "{id}: bridge {direction} refers to an undeclared adapter port"
        );
      }
    }
  }
  Ok(())
}

/// Admit only exact, owner-declared service identities. Endpoint addresses are
/// resolved after the saved graph is fixed and never enter this declaration.
fn validate_service_bindings(node: &Value, definition: &Value) -> Result<()> {
  let Some(bindings) = node.get("service_bindings") else {
    return Ok(());
  };
  let bindings = bindings
    .as_object()
    .ok_or_else(|| anyhow::anyhow!("service_bindings must be an object"))?;
  let inputs = definition["service_inputs"]
    .as_object()
    .ok_or_else(|| anyhow::anyhow!("type declares no service inputs"))?;
  for (name, binding) in bindings {
    let declared = inputs
      .get(name)
      .ok_or_else(|| anyhow::anyhow!("unknown service binding {name}"))?;
    for field in ["owner", "service", "version"] {
      ensure!(
        binding[field] == declared[field] && nonempty(&binding[field]),
        "service binding {name} has wrong {field}"
      );
    }
    ensure!(
      declared["protocol"] == "grpc" && declared["carrier"] == "tcp",
      "service binding {name} uses an unavailable protocol/carrier"
    );
    ensure!(
      node["node_type"] == "isos.ei_bridge.gateway@v0.2"
        && name == "gateway"
        && binding["owner"] == "eos"
        && binding["service"] == "island.eos.v1.GatewayService"
        && binding["version"] == "1.0.0"
        && binding.get("node").is_none(),
      "service binding {name} is not a supported core service"
    );
    ensure!(
      node["settings"].get(name).is_none(),
      "service binding {name} conflicts with an endpoint setting"
    );
  }
  Ok(())
}

/// Check private bindings without validating unrelated draft settings.
pub(crate) fn validate_private_selection(
  settings: &serde_json::Map<String, Value>,
  definition: &Value,
) -> Result<bool> {
  let declarations = definition["settings"]
    .as_array()
    .ok_or_else(|| anyhow::anyhow!("registered settings missing"))?;
  let private_enabled = validate_private_declarations(definition)?;
  let private_selected =
    if let Some(profile) = settings.get(island_node_sdk::private_settings::PROFILE_SETTING) {
      ensure!(
        private_enabled,
        "private profile requires a qualified built-in node declaration; run isos build"
      );
      ensure!(
        profile
          .as_str()
          .is_some_and(island_node_sdk::private_settings::valid_profile_name),
        "invalid private settings profile selector"
      );
      true
    } else {
      false
    };
  // Reject accidentally authored private values before reporting any IDL
  // validation error, since an IDL error can include offending JSON.
  for field in declarations {
    if let Some(name) = field["name"].as_str() {
      ensure!(
        !settings.contains_key(name)
          || (field["secret"] != true && !(private_selected && field["private"] == true)),
        "private setting {name} must come from the local private settings profile"
      );
    }
  }
  Ok(private_selected)
}

/// Selectively check private settings against a verified graph declaration.
/// Ordinary invalid draft values are left to the respective admission path.
pub(crate) fn validate_private_node(node: &Value, definition: Option<&Value>) -> Result<()> {
  let Some(settings) = node["settings"].as_object() else {
    return Ok(());
  };
  let selected = settings.contains_key(island_node_sdk::private_settings::PROFILE_SETTING);
  if selected {
    ensure!(
      definition.is_some() && node["package"].is_null(),
      "private profile requires a qualified built-in node declaration; run isos build"
    );
  }
  if let Some(definition) = definition
    && (selected
      || definition["settings"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|field| {
          (field["private"] == true || field["secret"] == true)
            && field["name"]
              .as_str()
              .is_some_and(|name| settings.contains_key(name))
        }))
  {
    validate_private_selection(settings, definition)?;
  }
  Ok(())
}

/// Validate only declared settings. Owner-specific settings are never inferred.
pub fn validate_instance_settings(node: &Value, definition: &Value) -> Result<()> {
  let empty = serde_json::Map::new();
  let settings = node
    .get("settings")
    .map(|settings| {
      settings
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("settings must be an object"))
    })
    .transpose()?
    .unwrap_or(&empty);
  let private_selected = validate_private_selection(settings, definition)?;
  let declarations = definition["settings"]
    .as_array()
    .ok_or_else(|| anyhow::anyhow!("registered settings missing"))?;
  if node.get("node_type").is_some() {
    idl_valid(&INSTANCE_SCHEMA, node)?;
  }
  if let Some(ports) = node["debug_inputs"].as_array() {
    ensure!(
      ports.is_empty()
        || ((definition["kind"] == "software")
          && definition["layer"] != "dispatcher"
          && definition["safety_adapter_type"].is_null()),
      "debug inputs require software nodes outside Dispatcher"
    );
    for port in ports {
      ensure!(
        definition["inputs"]
          .as_array()
          .is_some_and(|inputs| inputs.iter().any(|input| input["name"] == *port)),
        "debug input must name a registered input"
      );
    }
  }
  for name in node["debug_endpoints"].as_array().into_iter().flatten() {
    ensure!(
      definition["endpoints"]
        .as_array()
        .is_some_and(|endpoints| endpoints.iter().any(|endpoint| endpoint["name"] == *name)),
      "debug endpoint must name a declared service or action"
    );
  }
  validate_service_bindings(node, definition)?;
  for (name, value) in settings {
    let declaration = declarations
      .iter()
      .find(|item| item["name"] == *name)
      .ok_or_else(|| anyhow::anyhow!("unknown setting {name}"))?;
    let kind = declaration["data_type"].as_str().unwrap_or("");
    ensure!(
      value_matches(value, kind)
        || (value.is_null() && declaration["private"] == true && declaration["nullable"] == true),
      "setting {name} must be {kind}"
    );
    ensure!(
      serde_json::to_vec(value)?.len() <= 16_384,
      "setting {name} exceeds 16 KiB"
    );
    if let Some(number) = value.as_f64() {
      if let Some(min) = declaration["min"].as_f64() {
        ensure!(number >= min, "setting {name} is below min");
      }
      if let Some(max) = declaration["max"].as_f64() {
        ensure!(number <= max, "setting {name} exceeds max");
      }
    }
    if let Some(choices) = declaration["choices"].as_array() {
      ensure!(
        choices.contains(value),
        "setting {name} is not a declared choice"
      );
    }
  }
  for declaration in declarations {
    let name = declaration["name"].as_str().unwrap_or("");
    if declaration["required"] == true
      && !settings.contains_key(name)
      && declaration.get("default").is_none()
      && !(private_selected && declaration["private"] == true)
      && !(definition["service_inputs"].get(name).is_some()
        && node["service_bindings"].get(name).is_some())
    {
      ensure!(false, "required setting {name} is missing");
    }
  }
  if let Some(inputs) = definition["service_inputs"].as_object() {
    for (name, input) in inputs {
      ensure!(
        input["required"] != true
          || node["service_bindings"].get(name).is_some()
          || settings.contains_key(name),
        "required service binding {name} is missing"
      );
    }
  }
  super::node_extensions::validate_values(definition, settings)?;
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  fn private_model_declaration() -> Value {
    json!({
      "id":"ei.cognition.model.fixture@v0.2","core":"ei","layer":"cognition","group":"model",
      "kind":"software","description":"Private settings fixture","lifecycle":"internal","capabilities":[],
      "implementation":{"kind":"external","interface":"ei.owner.stage.v1","version":"1","lifecycle_adapter":"ei-owner-stage"},
      "settings":[
        {"name":"private_profile","data_type":"string","required":false,"description":"Private profile"},
        {"name":"model","data_type":"string","required":true,"description":"Model","private":true,"nullable":true},
        {"name":"token","data_type":"string","required":false,"description":"Token","private":true,"secret":true},
        {"name":"port","data_type":"integer","required":false,"description":"Port"}
      ],
      "inputs":[],"outputs":[]
    })
  }

  #[test]
  fn private_profiles_are_qualified_only_for_builtin_ei_stage_declarations() {
    let definition = private_model_declaration();
    validate_type_idl(&definition).unwrap();
    // Package and native declarations cannot claim the trusted EI stage interface.
    assert!(validate_type(&definition).is_err());
    for (field, value) in [
      ("core", json!("eos")),
      ("core", json!("isos")),
      ("package", json!({"id":"test/fixture","version":"1.0.0"})),
      (
        "implementation",
        json!({"kind":"external","interface":"ei.worker.http.v1","version":"1","lifecycle_adapter":"worker"}),
      ),
    ] {
      let mut unsupported = definition.clone();
      unsupported[field] = value;
      assert!(validate_type_idl(&unsupported).is_err(), "{field}");
    }
    for value in [
      json!({"name":"token","required":false,"description":"bad flag","data_type":"string","secret":true}),
      json!({"name":"token","required":false,"description":"bad shape","data_type":"array","private":true}),
      json!({"name":"token","required":false,"description":"bad default","data_type":"string","private":true,"secret":true,"default":"private-value"}),
    ] {
      let mut invalid = definition.clone();
      invalid["settings"][2] = value;
      let error = validate_type_idl(&invalid).unwrap_err().to_string();
      assert!(!error.contains("private-value"));
    }
  }

  #[test]
  fn private_profiles_disallow_authored_values_and_preserve_public_fields() {
    let definition = private_model_declaration();
    for settings in [
      json!({"private_profile":"demo","port":9000}),
      json!({"model":"local"}),
      json!({"model":null}),
    ] {
      validate_instance_settings(&json!({"settings":settings}), &definition).unwrap();
    }
    for settings in [
      json!({"private_profile":"demo","model":"private-value"}),
      json!({"private_profile":"demo","model":null}),
      json!({"private_profile":"demo","token":"private-value"}),
      json!({"model":"local","token":"private-value"}),
      json!({"model":"local","token":null}),
      json!({"private_profile":"../escape"}),
      json!({"private_profile":null}),
      json!({"private_profile":"demo","port":"not an integer"}),
      json!({}),
    ] {
      let error = validate_instance_settings(&json!({"settings":settings}), &definition)
        .unwrap_err()
        .to_string();
      assert!(!error.contains("private-value"));
    }
    let mut unsupported = definition;
    unsupported["package"] = json!({"id":"test/fixture","version":"1.0.0"});
    assert!(
      validate_instance_settings(
        &json!({"settings":{"private_profile":"demo"}}),
        &unsupported,
      )
      .is_err()
    );
  }

  #[test]
  fn media_v3_rejects_actuator_and_other_core_declarations() {
    let mut node = json!({"id":"eos.vision.custom.media@v0.2","core":"eos","layer":"vision","group":"custom",
      "kind":"software","description":"Media consumer","lifecycle":"internal","capabilities":[],
      "settings":[],"inputs":[],"outputs":[],
      "implementation":{"kind":"native_plugin","abi":"isos_node_v3","library":"lib/media.so"}});
    validate_type(&node).unwrap();
    node["kind"] = json!("manipulator");
    assert!(
      validate_type(&node)
        .unwrap_err()
        .to_string()
        .contains("v3 supports only")
    );
    node["kind"] = json!("software");
    node["core"] = json!("ei");
    assert!(validate_type(&node).is_err());
  }

  #[test]
  fn registered_extensions_enforce_effective_values_at_instance_admission() {
    let mut definition = json!({"id":"isos.ui.custom.instruction@v0.2","core":"isos","layer":"ui","group":"custom",
      "kind":"software","description":"Instruction configuration","lifecycle":"internal","capabilities":[],
      "settings":[{"name":"prompt","data_type":"string","required":false,"description":"Prompt","default":"好"}],
      "inputs":[],"outputs":[],"extensions":[{"id":"isos.node.string_constraints","version":"1","kind":"validation","required":true,
      "config":{"settings":{"prompt":{"min_length":1,"max_length":2}}}}]});
    validate_type(&definition).unwrap();
    let mut instance = json!({"id":"instruction","node_type":definition["id"],"settings":{}});
    validate_instance_settings(&instance, &definition).unwrap();
    instance["settings"]["prompt"] = json!("🤖中");
    validate_instance_settings(&instance, &definition).unwrap();
    instance["settings"]["prompt"] = json!("too long");
    assert!(validate_instance_settings(&instance, &definition).is_err());
    definition["extensions"][0]["version"] = json!("2");
    assert!(validate_type_idl(&definition).is_err());
    assert!(validate_instance_settings(&instance, &definition).is_err());
  }

  #[test]
  fn generic_setting_kinds_and_selector_are_checked() {
    let definition = json!({"id":"x.gate@v0.2","core":"isos","layer":"io","group":"gate","description":"Synthetic gate",
      "kind":"software","lifecycle":"internal","capabilities":["bridge"],
      "settings":[
        {"name":"key","data_type":"string","required":true,"description":"Key", "selector":{"provider":"ui","resource":"keys"}},
        {"name":"speed","data_type":"number","required":true,"description":"Speed"},
        {"name":"enabled","data_type":"boolean","required":false,"description":"Armed"},
        {"name":"axes","data_type":"array","required":false,"description":"Axes"},
        {"name":"metadata","data_type":"object","required":false,"description":"Metadata"}],
      "inputs":[],"outputs":[{"name":"event","data_type":"key_state","transport":"unix_socket","delivery_mode":"stream","cardinality":"one","required":true,"description":"Input event","contract":{"owner":"isos","id":"key-state","version":"1.0"}}]});
    validate_type(&definition).unwrap();
    let mut frequency = definition.clone();
    frequency["outputs"][0]["frequency_hz"] = json!(0.0);
    frequency["outputs"][0]["max_rate_hz"] = json!(-1.0);
    validate_type(&frequency).unwrap();
    assert_eq!(frequency["outputs"][0]["frequency_hz"], json!(0.0));
    strip_legacy_port_rates(&mut frequency);
    assert_eq!(frequency, definition);
    let mut legacy = definition.clone();
    legacy["outputs"][0]["expected_rate_hz"] = json!(30.0);
    assert!(
      validate_type(&legacy)
        .unwrap_err()
        .to_string()
        .contains("expected_rate_hz is unsupported")
    );
    validate_instance_settings(
      &json!({"settings":{"key":"w","speed":0.4,"enabled":true,"axes":[],"metadata":{}}}),
      &definition,
    )
    .unwrap();
    assert!(validate_instance_settings(&json!({}), &definition).is_err());
    assert!(
      validate_instance_settings(&json!({"settings":{"key":"w","speed":"fast"}}), &definition)
        .is_err()
    );
    assert!(
      validate_instance_settings(
        &json!({"settings":{"key":"w","speed":0.4,"other":1}}),
        &definition
      )
      .is_err()
    );
    let mut broken = definition.clone();
    broken["outputs"][0]["delivery_mode"] = json!("unknown");
    assert!(validate_type(&broken).is_err());
    broken = definition.clone();
    broken["outputs"][0]
      .as_object_mut()
      .unwrap()
      .remove("contract");
    assert!(validate_type(&broken).is_err());
    broken = definition.clone();
    broken["settings"][1]["min"] = json!(0.1);
    broken["settings"][1]["default"] = json!(0.0);
    assert!(validate_type(&broken).is_err());
    broken["settings"][1]["default"] = json!(0.2);
    broken["settings"][1]["choices"] = json!([0.1, 0.3]);
    assert!(validate_type(&broken).is_err());
    broken["settings"][1]["default"] = json!(0.3);
    validate_type(&broken).unwrap();
  }

  #[test]
  fn interaction_roles_require_live_ports_and_unique_known_names() {
    let mut definition = json!({"id":"isos.io.camera.test@v0.2","core":"isos","layer":"io",
      "group":"camera","description":"Test camera","kind":"software","lifecycle":"internal",
      "capabilities":[],"settings":[],"inputs":[],
      "outputs":[{"name":"frame","description":"Latest test frame","data_type":"image_frame@v0.2","transport":"unix_socket",
        "delivery_mode":"stream","cardinality":"one","required":false,
        "contract":{"owner":"isos","id":"test-frame","version":"1"}}],
      "interaction_roles":["publisher"]});
    validate_type(&definition).unwrap();
    definition["interaction_roles"] = json!(["subscriber"]);
    assert!(
      validate_type(&definition)
        .unwrap_err()
        .to_string()
        .contains("live inputs")
    );
    definition["interaction_roles"] = json!(["publisher", "publisher"]);
    assert!(validate_type(&definition).is_err());
    definition["interaction_roles"] = json!(["unknown"]);
    assert!(validate_type(&definition).is_err());
    definition["interaction_roles"] = json!(["service", "action"]);
    validate_type(&definition).unwrap();
  }

  #[test]
  fn endpoint_and_positive_number_settings_are_strict() {
    let definition = json!({"settings":[
      {"name":"gateway","data_type":"endpoint","required":true},
      {"name":"timeout","data_type":"positive_number","required":true}
    ]});
    let valid = json!({"settings":{"gateway":{"transport":"tcp","host":"127.0.0.1","port":17002},"timeout":0.5}});
    validate_instance_settings(&valid, &definition).unwrap();
    for gateway in [
      json!({"transport":"tcp","host":"127.0.0.1","port":0}),
      json!({"transport":"tcp","host":"127.0.0.1","port":17002,"path":"/tmp/socket"}),
      json!({"transport":"uds","path":"relative/socket"}),
      json!({"transport":"http","host":"127.0.0.1","port":17002}),
    ] {
      let mut invalid = valid.clone();
      invalid["settings"]["gateway"] = gateway;
      assert!(validate_instance_settings(&invalid, &definition).is_err());
    }
    let mut invalid = valid;
    invalid["settings"]["timeout"] = json!(0);
    assert!(validate_instance_settings(&invalid, &definition).is_err());
  }

  #[test]
  fn logical_eos_service_binding_requires_exact_contract_and_supported_channel() {
    let mut definition = json!({
      "settings":[{"name":"gateway","data_type":"endpoint","required":true}],
      "service_inputs":{"gateway":{"owner":"eos","service":"island.eos.v1.GatewayService",
        "version":"1.0.0","protocol":"grpc","carrier":"tcp","required":true}}
    });
    let node = json!({"id":"link","node_type":"isos.ei_bridge.gateway@v0.2",
      "references":[],
      "service_bindings":{"gateway":{"owner":"eos","service":"island.eos.v1.GatewayService",
        "version":"1.0.0"}}});
    validate_instance_settings(&node, &definition).unwrap();
    let mut invalid = node.clone();
    invalid["service_bindings"]["gateway"]["version"] = json!("2.0.0");
    assert!(validate_instance_settings(&invalid, &definition).is_err());
    invalid = node.clone();
    invalid["settings"] = json!({"gateway":{"transport":"tcp","host":"127.0.0.1","port":17002}});
    assert!(validate_instance_settings(&invalid, &definition).is_err());
    definition["service_inputs"]["gateway"]["carrier"] = json!("unix_socket");
    assert!(validate_instance_settings(&node, &definition).is_err());
  }

  #[test]
  fn object_array_setting_accepts_objects_and_rejects_other_items() {
    let definition = json!({"settings":[
      {"name":"skill_executables","data_type":"object_array","required":false,
       "description":"Selected skill executables"}
    ]});
    validate_instance_settings(
      &json!({"settings":{"skill_executables":[{"package":{"id":"test/skill"}}]}}),
      &definition,
    )
    .unwrap();
    assert!(
      validate_instance_settings(
        &json!({"settings":{"skill_executables":["test/skill"]}}),
        &definition,
      )
      .is_err()
    );
  }
  #[test]
  fn debug_inputs_are_explicit_registered_software_ports() {
    let definition = serde_json::json!({"core":"eos","kind":"software","layer":"interface","inputs":[{"name":"activation"}],"settings":[]});
    let node = serde_json::json!({"id":"debug","node_type":"eos.interface.test.debug@v0.2","debug_inputs":["activation"]});
    assert!(validate_instance_settings(&node, &definition).is_ok());
    for ports in [
      serde_json::json!(["missing"]),
      serde_json::json!(["activation", "activation"]),
      serde_json::json!([1]),
    ] {
      let mut invalid = node.clone();
      invalid["debug_inputs"] = ports;
      assert!(validate_instance_settings(&invalid, &definition).is_err());
    }
    let mut hardware = definition.clone();
    hardware["kind"] = serde_json::json!("manipulator");
    assert!(validate_instance_settings(&node, &hardware).is_err());
    let mut dispatcher = definition.clone();
    dispatcher["layer"] = serde_json::json!("dispatcher");
    assert!(validate_instance_settings(&node, &dispatcher).is_err());
  }
}
