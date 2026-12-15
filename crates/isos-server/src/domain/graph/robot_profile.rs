//! Merge independently admitted EOS references into one immutable robot profile.
use anyhow::{Context, Result, ensure};
use eos_lib::{ROBOT_PROFILE_FORMAT, ROBOT_PROFILE_MAX_BYTES};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

pub(crate) fn read(root: &std::path::Path, owner_key: &str) -> Result<Value> {
  use std::io::Read as _;
  let file = std::fs::File::open(root.join(owner_key).join(eos_lib::ROBOT_PROFILE_FILE))
    .context("applied robot profile missing")?;
  let limit = 3 * ROBOT_PROFILE_MAX_BYTES + 512;
  let mut bytes = Vec::new();
  file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
  ensure!(bytes.len() <= limit, "applied robot profile is oversized");
  Ok(serde_json::from_slice(&bytes)?)
}

pub(crate) fn render(
  graph: &Value,
  revision: &str,
  fragments: BTreeMap<String, Value>,
) -> Result<Value> {
  let mut devices = Vec::new();
  let mut observations = Vec::new();
  let mut controls = Vec::new();
  let mut types = BTreeMap::new();
  let mut legacy_control_policies = BTreeMap::new();
  let mut ids = BTreeSet::new();
  for (owner, fragment) in fragments {
    ensure!(fragment["owner"] == owner, "robot profile owner mismatch");
    for descriptor in rows(&fragment, "data_types")? {
      let id = descriptor["id"]
        .as_str()
        .context("missing datatype identity")?;
      if let Some(prior) = types.insert(id.to_owned(), descriptor.clone()) {
        ensure!(
          prior == *descriptor,
          "robot profile datatype {id} has conflicting descriptors"
        );
      }
    }
    for row in rows(&fragment, "devices")? {
      let mut row = row.clone();
      row["id"] = saved_path(&row["id"], &owner)?;
      if let Some(reference) = graph["nodes"][row["id"].as_str().unwrap()]["hardware_id"].as_str() {
        row["hardware_id"] = json!(reference);
      }
      row["owner"] = json!(owner);
      devices.push(row);
    }
    for row in rows(&fragment, "observations")? {
      let mut row = row.clone();
      row["source"] = saved_path(&row["source"], &owner)?;
      row["owner"] = json!(owner);
      observations.push(row);
    }
    for row in rows(&fragment, "controls")? {
      let mut row = row.clone();
      let id = row["id"].as_str().context("missing control ID")?;
      ensure!(
        ids.insert((owner.clone(), id.to_owned())),
        "duplicate robot control {owner}/{id}"
      );
      let name = callable(&owner, id);
      if let Some(policy) = row
        .as_object_mut()
        .and_then(|row| row.remove("legacy_policy"))
      {
        legacy_control_policies.insert(name.clone(), policy);
      }
      row["callable"] = json!(name);
      row["owner"] = json!(owner);
      for key in ["node", "dispatcher", "snapshot_node"] {
        row[key] = saved_path(&row[key], &owner)?;
      }
      controls.push(row);
    }
  }
  controls.sort_by(|a, b| a["callable"].as_str().cmp(&b["callable"].as_str()));
  let markdown = markdown(
    &graph["robot"],
    &devices,
    &observations,
    &controls,
    &types,
    &legacy_control_policies,
  )?;
  let mut raw = json!({"format":ROBOT_PROFILE_FORMAT,
    "robot":{"id":graph["robot"]["id"],"name":graph["robot"]["name"]},
    "revision":revision,"devices":devices,"observations":observations,
    "controls":controls,"data_types":types.into_values().collect::<Vec<_>>()});
  raw["digest"] = json!(super::graph_contract::revision(&serde_json::to_vec(&raw)?));
  for view in [&raw, &json!(markdown)] {
    ensure!(
      serde_json::to_vec(view)?.len() <= ROBOT_PROFILE_MAX_BYTES,
      "robot profile view exceeds {ROBOT_PROFILE_MAX_BYTES} bytes"
    );
  }
  let markdown_digest = super::graph_contract::revision(markdown.as_bytes());
  let mut artifact = json!({"node":graph["robot"]["profile_node"],"profile_raw":raw,
    "profile_markdown":markdown,"markdown_digest":markdown_digest});
  if !legacy_control_policies.is_empty() {
    let bytes = serde_json::to_vec(&legacy_control_policies)?;
    ensure!(
      bytes.len() <= ROBOT_PROFILE_MAX_BYTES,
      "robot profile legacy policies exceed {ROBOT_PROFILE_MAX_BYTES} bytes"
    );
    artifact["legacy_control_policies_digest"] = json!(super::graph_contract::revision(&bytes));
    artifact["legacy_control_policies"] = json!(legacy_control_policies);
  }
  Ok(artifact)
}

fn rows<'a>(fragment: &'a Value, key: &str) -> Result<&'a Vec<Value>> {
  fragment[key]
    .as_array()
    .with_context(|| format!("robot profile fragment missing {key}"))
}

fn saved_path(path: &Value, owner: &str) -> Result<Value> {
  let local = path
    .as_str()
    .and_then(|p| p.strip_prefix("eos/"))
    .context("missing EOS profile node path")?;
  Ok(json!(format!("eos/{owner}/{local}")))
}

/// An injective identifier encoding over owner and control ID. Underscores
/// introduced by the encoder delimit escaped bytes and the owner boundary.
fn callable(owner: &str, id: &str) -> String {
  fn append(output: &mut String, text: &str) {
    for b in text.bytes() {
      if b.is_ascii_alphanumeric() {
        output.push(char::from(b));
      } else {
        write!(output, "_{b:02x}").expect("string write");
      }
    }
  }
  let mut result = String::from("control_");
  append(&mut result, owner);
  result.push_str("__");
  append(&mut result, id);
  result
}

fn literal(text: &Value) -> String {
  text
    .to_string()
    .replace('&', "&amp;")
    .replace('<', "&lt;")
    .replace('>', "&gt;")
    .replace('`', "&#96;")
    .replace('[', "&#91;")
    .replace(']', "&#93;")
    .replace('*', "&#42;")
    .replace('_', "&#95;")
}

fn code(value: &Value) -> String {
  let encoded = value.to_string();
  let content = if value.is_string() {
    &encoded[1..encoded.len() - 1]
  } else {
    &encoded
  };
  format!("`{}`", content.replace('`', "\\u0060"))
}

fn markdown(
  robot: &Value,
  devices: &[Value],
  observations: &[Value],
  controls: &[Value],
  types: &BTreeMap<String, Value>,
  legacy_control_policies: &BTreeMap<String, Value>,
) -> Result<String> {
  let mut doc = format!(
    "# Robot hardware reference\n\nRobot {} ({})\n\n## Devices\n",
    literal(&robot["name"]),
    code(&robot["id"])
  );
  for row in devices {
    writeln!(
      doc,
      "- {} ({}) — {}",
      literal(&row["label"]),
      code(&row["id"]),
      literal(&row["description"])
    )?;
  }
  doc.push_str("\n## Observations\n");
  for row in observations {
    writeln!(
      doc,
      "\n### {} / {}\n\nSource {} port {}. Type {}.",
      code(&row["owner"]),
      code(&row["id"]),
      code(&row["source"]),
      code(&row["port"]),
      code(&row["data_type"])
    )?;
    describe_fields(&mut doc, "", schema_for(row, types)?)?;
  }
  doc.push_str("\n## Controls\n");
  if controls.is_empty() {
    doc.push_str("\nNo callable controls are selected.\n");
  }
  for row in controls {
    let name = row["callable"].as_str().context("callable missing")?;
    let schema = schema_for(row, types)?;
    let legacy_policy = legacy_control_policies.get(name);
    let arguments = legacy_policy.map_or(schema, |policy| &policy["argument_schema"]);
    let arguments_type = format!("{name}_args");
    writeln!(
      doc,
      "\n### `{name}`\n\n```python\n{arguments_type} = TypedDict({arguments_type:?}, {{"
    )?;
    for (key, field) in arguments["properties"].as_object().into_iter().flatten() {
      let required = arguments["required"]
        .as_array()
        .is_some_and(|keys| keys.contains(&json!(key)));
      let field_type = python_type(field);
      let key = json!(key).to_string().replace('`', "\\u0060");
      if required {
        writeln!(doc, "    {key}: {field_type},")?;
      } else {
        writeln!(doc, "    {key}: NotRequired[{field_type}],")?;
      }
    }
    writeln!(
      doc,
      "}})\ndef {name}(arguments: {arguments_type}) -> Action: ...\n```"
    )?;
    writeln!(
      doc,
      "\n{}\n\nTarget {}. Prerequisites {}.\n\nCompletion {}\n\nStop {}",
      literal(&row["description"]),
      code(&row["node"]),
      code(&row["prerequisites"]),
      literal(&row["completion_semantics"]),
      literal(&row["stop_semantics"])
    )?;
    describe_fields(&mut doc, "", schema)?;
    if let Some(policy) = legacy_policy {
      doc.push_str("\nDeployment argument constraints\n\n");
      describe_fields(&mut doc, "", &policy["argument_schema"])?;
      for (field, label) in [
        ("units", "Units"),
        ("frame", "Frame"),
        ("positive_directions", "Positive directions"),
        ("motion", "Motion"),
        ("stop_payload", "Documented Stop payload"),
      ] {
        if let Some(value) = policy.get(field) {
          writeln!(doc, "- {label} {}", code(value))?;
        }
      }
    }
  }
  Ok(doc)
}

fn schema_for<'a>(row: &Value, types: &'a BTreeMap<String, Value>) -> Result<&'a Value> {
  let id = row["data_type"]
    .as_str()
    .context("missing profile datatype identity")?;
  types
    .get(id)
    .and_then(|descriptor| descriptor.get("schema"))
    .with_context(|| format!("missing robot profile schema for {id}"))
}

fn python_type(field: &Value) -> String {
  if let Some(value) = field.get("const").filter(|value| value.is_string()) {
    return format!("Literal[{}]", value.to_string().replace('`', "\\u0060"));
  }
  if let Some(choices) = field["enum"]
    .as_array()
    .filter(|choices| !choices.is_empty() && choices.iter().all(Value::is_string))
  {
    let choices = choices
      .iter()
      .map(|choice| choice.to_string().replace('`', "\\u0060"))
      .collect::<Vec<_>>();
    return format!("Literal[{}]", choices.join(", "));
  }
  match field["type"].as_str() {
    Some("boolean") => "bool".into(),
    Some("integer") => "int".into(),
    Some("number") => "float".into(),
    Some("string") => "str".into(),
    Some("object") => "dict[str, object]".into(),
    Some("array") => format!("list[{}]", python_type(&field["items"])),
    _ => "object".into(),
  }
}

fn describe_fields(doc: &mut String, parent: &str, schema: &Value) -> Result<()> {
  for (key, field) in schema["properties"].as_object().into_iter().flatten() {
    let path = format!("{parent}/{}", key.replace('~', "~0").replace('/', "~1"));
    let required = schema["required"]
      .as_array()
      .is_some_and(|keys| keys.contains(&json!(key)));
    let description = field["description"].as_str().unwrap_or("Undocumented");
    writeln!(
      doc,
      "- {} ({}) — {}",
      code(&json!(path)),
      if required { "required" } else { "optional" },
      literal(&json!(description))
    )?;
    let details = [
      "type",
      "const",
      "enum",
      "minimum",
      "maximum",
      "minLength",
      "maxLength",
      "minItems",
      "maxItems",
      "x-unit",
      "x-frame",
      "x-positive-direction",
    ]
    .into_iter()
    .filter_map(|key| field.get(key).map(|value| format!("{key} {}", code(value))))
    .collect::<Vec<_>>();
    if !details.is_empty() {
      writeln!(doc, "  {}", details.join(", "))?;
    }
    describe_fields(doc, &path, field)?;
    if let Some(items) = field.get("items").filter(|items| items.is_object()) {
      let path = format!("{path}/*");
      writeln!(doc, "  Items {}", code(items))?;
      describe_fields(doc, &path, items)?;
    }
  }
  if let Some(alternatives) = schema.get("oneOf") {
    writeln!(
      doc,
      "- Alternatives at {} — {}",
      code(&json!(parent)),
      code(alternatives)
    )?;
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn robot_profile_keeps_both_owners_and_renders_exact_wire_keys() {
    let graph =
      json!({"robot":{"id":"r","name":"Robot","profile_node":"eos/left/pool/status/profile"}});
    let custom = json!({"id":"vendor.arm.open@v0.1","schema":{"type":"object","required":["opening-mm"],
      "properties":{"opening-mm":{"type":"number","description":"Measured opening","x-unit":"mm","maximum":30}}}});
    let mut owners = ["left","right"].into_iter().map(|owner| (owner.to_owned(),
      json!({"owner":owner, "devices":[], "observations":[], "data_types":[custom],
        "controls":[{"id":"open","node":"eos/hardware/gripper/hand","dispatcher":"eos/dispatcher/parts/hand",
          "snapshot_node":"eos/pool/status/state","data_type":"vendor.arm.open@v0.1","description":"Open hand",
          "prerequisites":[],"completion_semantics":"Observe the measured opening","stop_semantics":"Hold position"}]})))
      .collect::<BTreeMap<_,_>>();
    let policy = json!({"argument_schema":{"type":"object","properties":{
      "opening-mm":{"type":"number","minimum":5,"maximum":25}}},"units":"mm"});
    owners.get_mut("left").unwrap()["controls"][0]["legacy_policy"] = policy.clone();
    let revision = "b".repeat(64);
    let profile = render(&graph, &revision, owners.clone()).unwrap();
    assert_eq!(profile, render(&graph, &revision, owners).unwrap());
    assert_eq!(
      profile["profile_raw"]["data_types"]
        .as_array()
        .unwrap()
        .len(),
      1
    );
    assert_eq!(
      profile["profile_raw"]["controls"][1]["node"],
      "eos/right/hardware/gripper/hand"
    );
    assert_eq!(profile["profile_raw"]["revision"], revision);
    let policies = json!({"control_left__open":policy});
    assert_eq!(profile["legacy_control_policies"], policies);
    assert_eq!(
      profile["legacy_control_policies_digest"],
      super::super::graph_contract::revision(&serde_json::to_vec(&policies).unwrap())
    );
    assert!(
      profile["profile_raw"]["controls"][0]
        .get("legacy_policy")
        .is_none()
    );
    assert_eq!(profile["profile_raw"]["data_types"][0], custom);
    let doc = profile["profile_markdown"].as_str().unwrap();
    assert!(doc.contains("def control_left__open(arguments: control_left__open_args) -> Action"));
    assert!(doc.contains("def control_right__open("));
    assert!(
      doc.contains("/opening-mm")
        && doc.contains("Measured opening")
        && doc.contains("maximum `30`")
        && doc.contains("maximum `25`")
    );
  }

  #[test]
  fn selected_robot_profile_cannot_be_removed_or_duplicated() {
    let path = "eos/primary/pool/status/profile";
    let mut graph = json!({"version": super::super::multi_eos::MULTI_VERSION,
      "robot":{"id":"r","name":"Robot","profile_node":path},"eos_instances":{"primary":{}},"nodes":{}});
    let validate = super::super::multi_eos::to_multi_internal;
    assert_eq!(validate(&graph).unwrap_err().code, "robot_profile_required");
    graph["nodes"][path] = json!({"node_type":eos_lib::ROBOT_PROFILE_NODE});
    assert!(validate(&graph).is_ok(), "{:?}", validate(&graph));
    graph["nodes"]["eos/primary/pool/status/duplicate"] = graph["nodes"][path].clone();
    assert_eq!(validate(&graph).unwrap_err().code, "robot_profile_required");
  }
}
