//! Common projection of a JSON schema into the supported package binding shapes.
use anyhow::{Context, Result, ensure};
use island_node_sdk::DataTypeDescriptor;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const MAX_NESTING: usize = 16;
const MAX_CHOICES: usize = 128;

pub(super) struct Field<'a> {
  pub(super) name: &'a str,
  pub(super) kind: Kind,
  pub(super) required: bool,
}

pub(super) struct Choice<'a> {
  pub(super) variants: Vec<ChoiceVariant<'a>>,
}

pub(super) struct ChoiceVariant<'a> {
  pub(super) wire: &'a str,
  pub(super) name: String,
}

pub(super) enum Kind {
  Boolean,
  String,
  Number,
  Integer,
  JsonValue,
  Array(Box<Kind>),
  Map(Box<Kind>),
  Nullable(Box<Kind>),
  Choice(usize),
  Record(usize),
}

#[derive(Clone, Copy)]
pub(super) enum Language {
  Rust,
  Python,
  Cpp,
}

impl Kind {
  pub(super) fn type_name(&self, language: Language) -> String {
    let (rust, python, cpp) = match self {
      Self::Boolean => ("bool", "bool", "bool"),
      Self::String => ("String", "str", "std::string"),
      Self::JsonValue => (
        "island_node_sdk::__serde_json::Value",
        "object",
        "::isos::eos::JsonValue",
      ),
      Self::Number | Self::Integer => (
        "island_node_sdk::__serde_json::Number",
        "int | float",
        "::isos::eos::JsonNumber",
      ),
      Self::Array(item) => {
        let item = item.type_name(language);
        return match language {
          Language::Rust => format!("Vec<{item}>"),
          Language::Python => format!("list[{item}]"),
          Language::Cpp => format!("std::vector<{item}>"),
        };
      }
      Self::Map(item) => return item.map_type_name(language),
      Self::Nullable(item) => {
        let item = item.type_name(language);
        return match language {
          Language::Rust => format!("Nullable<{item}>"),
          Language::Python => format!("{item} | None"),
          Language::Cpp => format!("::isos::eos::JsonNullable<{item}>"),
        };
      }
      Self::Choice(index) => return format!("Choice{index}"),
      Self::Record(index) => return format!("Record{index}"),
    };
    match language {
      Language::Rust => rust,
      Language::Python => python,
      Language::Cpp => cpp,
    }
    .to_owned()
  }

  pub(super) fn map_type_name(&self, language: Language) -> String {
    let item = self.type_name(language);
    match language {
      Language::Rust => format!("std::collections::BTreeMap<String, {item}>"),
      Language::Python => format!("dict[str, {item}]"),
      Language::Cpp => format!("std::map<std::string, {item}>"),
    }
  }

  fn has_nullable(&self) -> bool {
    match self {
      Self::Nullable(_) => true,
      Self::Array(item) | Self::Map(item) => item.has_nullable(),
      _ => false,
    }
  }
}

pub(super) enum Root<'a> {
  Record(Vec<Field<'a>>),
  Map(Box<Kind>),
}

pub(super) struct Model<'a> {
  // Children precede the records that refer to them in all three outputs.
  pub(super) nested: Vec<Vec<Field<'a>>>,
  pub(super) choices: Vec<Choice<'a>>,
  pub(super) root: Root<'a>,
}

impl<'a> Model<'a> {
  pub(super) fn project(descriptor: &'a DataTypeDescriptor, typed_choices: bool) -> Result<Self> {
    let schema = &descriptor.schema;
    ensure!(
      descriptor.codec == "json_v1"
        && descriptor.media_type == "application/json"
        && schema["type"] == "object"
        && !has_references(schema),
      "bindings require a JSON v1 object without schema references"
    );
    let mut projection = Projection {
      nested: Vec::new(),
      choices: Vec::new(),
      typed_choices,
    };
    let root = object(schema, 0, &mut projection)?;
    Ok(Self {
      nested: projection.nested,
      choices: projection.choices,
      root,
    })
  }

  pub(super) fn is_structured(&self) -> bool {
    !self.nested.is_empty()
      || match &self.root {
        Root::Record(fields) => fields.iter().any(|field| {
          matches!(
            field.kind,
            Kind::Array(_) | Kind::Nullable(_) | Kind::Map(_)
          )
        }),
        Root::Map(_) => true,
      }
  }

  pub(super) fn has_nullable(&self) -> bool {
    self.all_fields().any(|field| field.kind.has_nullable())
      || matches!(&self.root, Root::Map(item) if item.has_nullable())
  }

  pub(super) fn needs_nullable_presence(&self) -> bool {
    self
      .all_fields()
      .any(|field| !field.required && matches!(field.kind, Kind::Nullable(_)))
  }

  fn all_fields(&self) -> impl Iterator<Item = &Field<'a>> {
    let fields: &[_] = match &self.root {
      Root::Record(fields) => fields,
      Root::Map(_) => &[],
    };
    self.nested.iter().flatten().chain(fields)
  }
}

struct Projection<'a> {
  nested: Vec<Vec<Field<'a>>>,
  choices: Vec<Choice<'a>>,
  typed_choices: bool,
}

fn portable_variant(wire: &str) -> Option<String> {
  if !wire.as_bytes().first().is_some_and(u8::is_ascii_lowercase) {
    return None;
  }
  let mut name = String::from("Value");
  for segment in wire.split(['-', '_']) {
    if segment.is_empty()
      || !segment
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    {
      return None;
    }
    name.push(char::from(segment.as_bytes()[0].to_ascii_uppercase()));
    name.push_str(&segment[1..]);
  }
  Some(name)
}

fn finite_string_choices(values: &[Value], nullable: bool) -> Option<Choice<'_>> {
  if values.len() > MAX_CHOICES + usize::from(nullable) {
    return None;
  }
  let mut seen = BTreeSet::new();
  let mut null = false;
  let mut wires = Vec::new();
  for value in values {
    match value {
      Value::String(wire) if seen.insert(wire.as_str()) => wires.push(wire.as_str()),
      Value::Null if nullable && !null => null = true,
      _ => return None,
    }
  }
  if wires.is_empty() || wires.len() > MAX_CHOICES {
    return None;
  }
  let suggestions: Vec<_> = wires.iter().map(|wire| portable_variant(wire)).collect();
  let mut counts = BTreeMap::new();
  for name in suggestions.iter().flatten() {
    *counts.entry(name.as_str()).or_insert(0) += 1;
  }
  let variants = wires
    .into_iter()
    .zip(&suggestions)
    .enumerate()
    .map(|(index, (wire, suggestion))| ChoiceVariant {
      wire,
      name: suggestion
        .as_ref()
        .filter(|name| counts[name.as_str()] == 1)
        .cloned()
        .unwrap_or_else(|| format!("Value{}", index + 1)),
    })
    .collect();
  Some(Choice { variants })
}

fn accepts_field_name(name: &str) -> bool {
  name
    .bytes()
    .next()
    .is_some_and(|byte| byte.is_ascii_alphabetic())
    && name
      .bytes()
      .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    && !matches!(name, "self" | "Self" | "super" | "crate")
}

fn has_references(value: &Value) -> bool {
  match value {
    Value::Object(fields) => fields.iter().any(|(key, value)| {
      matches!(key.as_str(), "$ref" | "$dynamicRef" | "$recursiveRef") || has_references(value)
    }),
    Value::Array(values) => values.iter().any(has_references),
    _ => false,
  }
}

fn object<'a>(
  schema: &'a Value,
  depth: usize,
  projection: &mut Projection<'a>,
) -> Result<Root<'a>> {
  if schema["additionalProperties"] == false {
    return Ok(Root::Record(fields(schema, depth, projection)?));
  }
  ensure!(
    ["properties", "patternProperties"].iter().all(|key| {
      schema
        .get(key)
        .is_none_or(|value| value.as_object().is_some_and(|map| map.is_empty()))
    }) && schema
      .get("required")
      .is_none_or(|value| value.as_array().is_some_and(Vec::is_empty))
      && [
        "oneOf",
        "anyOf",
        "allOf",
        "not",
        "if",
        "then",
        "else",
        "dependentSchemas",
        "dependentRequired",
        "unevaluatedProperties"
      ]
      .iter()
      .all(|key| schema.get(key).is_none()),
    "bindings require a pure map without fixed or pattern properties or composed shapes"
  );
  let item = match schema.get("additionalProperties") {
    None | Some(Value::Bool(true)) => Kind::JsonValue,
    Some(item) if item.is_object() => {
      kind(item, depth + 1, projection).context("map value binding requires a supported schema")?
    }
    _ => anyhow::bail!("map additionalProperties must be true or a supported schema"),
  };
  Ok(Root::Map(Box::new(item)))
}

fn fields<'a>(
  schema: &'a Value,
  depth: usize,
  projection: &mut Projection<'a>,
) -> Result<Vec<Field<'a>>> {
  ensure!(
    schema["additionalProperties"] == false && schema.get("patternProperties").is_none(),
    "bindings require closed records without pattern properties"
  );
  let properties = schema["properties"]
    .as_object()
    .context("record requires properties")?;
  let required = schema["required"].as_array();
  ensure!(
    required.into_iter().flatten().all(|name| name
      .as_str()
      .is_some_and(|name| properties.contains_key(name))),
    "record requires an undeclared property"
  );
  let mut properties: Vec<_> = properties.iter().collect();
  properties.sort_unstable_by_key(|(name, _)| *name);
  properties
    .into_iter()
    .map(|(name, schema)| {
      ensure!(
        accepts_field_name(name),
        "unsupported binding field name {name:?}"
      );
      Ok(Field {
        name,
        kind: kind(schema, depth + 1, projection)
          .with_context(|| format!("binding field {name:?}"))?,
        required: required.is_some_and(|names| names.iter().any(|value| value == name)),
      })
    })
    .collect()
}

fn kind<'a>(schema: &'a Value, depth: usize, projection: &mut Projection<'a>) -> Result<Kind> {
  ensure!(
    depth <= MAX_NESTING,
    "binding schema exceeds {MAX_NESTING} levels below the root record"
  );
  if schema.get("type").is_none() {
    if schema.get("enum").is_none() && schema["const"].is_boolean() {
      return Ok(Kind::Boolean);
    }
    let values = match (schema.get("enum"), schema.get("const")) {
      (Some(values), None) => values.as_array().map(Vec::as_slice),
      (None, Some(value)) => Some(std::slice::from_ref(value)),
      _ => None,
    }
    .context("binding requires an explicit type or a finite string enum or const")?;
    let nullable = values.contains(&Value::Null);
    let choice = finite_string_choices(values, nullable).with_context(|| {
      format!("implicit choices require 1 to {MAX_CHOICES} unique strings and at most one null")
    })?;
    let inner = string_kind(Some(choice), projection);
    return Ok(if nullable {
      Kind::Nullable(Box::new(inner))
    } else {
      inner
    });
  }
  let field_type = &schema["type"];
  if let Some(types) = field_type.as_array() {
    let shape = match types.as_slice() {
      [first, second] if first == "null" && second != "null" => second.as_str(),
      [first, second] if second == "null" && first != "null" => first.as_str(),
      _ => None,
    }
    .context("nullable type requires null and one explicit supported type")?;
    let inner = typed_kind(schema, shape, depth, true, projection)?;
    if matches!(inner, Kind::Choice(_))
      && !schema["enum"]
        .as_array()
        .is_some_and(|values| values.contains(&Value::Null))
    {
      return Ok(inner);
    }
    return Ok(Kind::Nullable(Box::new(inner)));
  }
  typed_kind(
    schema,
    field_type
      .as_str()
      .context("binding requires an explicit type")?,
    depth,
    false,
    projection,
  )
}

fn typed_kind<'a>(
  schema: &'a Value,
  shape: &str,
  depth: usize,
  nullable: bool,
  projection: &mut Projection<'a>,
) -> Result<Kind> {
  Ok(match shape {
    "boolean" => Kind::Boolean,
    "string" => string_kind(
      projection
        .typed_choices
        .then(|| schema["enum"].as_array())
        .flatten()
        .and_then(|values| finite_string_choices(values, nullable)),
      projection,
    ),
    "integer" => Kind::Integer,
    "number" => Kind::Number,
    "array" => {
      ensure!(
        schema.get("prefixItems").is_none() && schema["items"].is_object(),
        "array requires one explicit homogeneous items schema"
      );
      Kind::Array(Box::new(kind(&schema["items"], depth + 1, projection)?))
    }
    "object" => match object(schema, depth, projection)? {
      Root::Record(fields) => {
        projection.nested.push(fields);
        Kind::Record(projection.nested.len())
      }
      Root::Map(item) => Kind::Map(item),
    },
    _ => anyhow::bail!(
      "requires a string, boolean, integer, number, closed record, object map or homogeneous array"
    ),
  })
}

fn string_kind<'a>(choice: Option<Choice<'a>>, projection: &mut Projection<'a>) -> Kind {
  if let Some(choice) = choice.filter(|_| projection.typed_choices) {
    projection.choices.push(choice);
    Kind::Choice(projection.choices.len())
  } else {
    Kind::String
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  fn project_field(schema: &Value, typed_choices: bool) -> Result<(Kind, Vec<Choice<'_>>)> {
    let mut projection = Projection {
      nested: Vec::new(),
      choices: Vec::new(),
      typed_choices,
    };
    let kind = kind(schema, 1, &mut projection)?;
    Ok((kind, projection.choices))
  }

  #[test]
  fn projects_plain_and_homogeneous_object_maps() {
    let descriptor = DataTypeDescriptor {
      id: "vendor.map@v0.1".into(),
      version: "0.1".into(),
      purpose: "map fixture".into(),
      media_type: "application/json".into(),
      codec: "json_v1".into(),
      schema: json!({"type": "object"}),
      max_payload_bytes: 4096,
    };
    let model = Model::project(&descriptor, true).unwrap();
    assert!(matches!(&model.root, Root::Map(item) if matches!(**item, Kind::JsonValue)));
    assert!(model.is_structured());
    assert!(!model.has_nullable());

    let schema = json!({"type": "object", "additionalProperties": true});
    let (shape, _) = project_field(&schema, true).unwrap();
    assert_eq!(shape.type_name(Language::Python), "dict[str, object]");
    assert_eq!(
      shape.type_name(Language::Rust),
      "std::collections::BTreeMap<String, island_node_sdk::__serde_json::Value>"
    );

    let schema = json!({"type": "object", "additionalProperties": {
      "type": "array", "items": {"type": ["string", "null"]}
    }});
    let (shape, _) = project_field(&schema, true).unwrap();
    assert!(shape.has_nullable());
    assert_eq!(
      shape.type_name(Language::Python),
      "dict[str, list[str | None]]"
    );
    assert_eq!(
      shape.type_name(Language::Rust),
      "std::collections::BTreeMap<String, Vec<Nullable<String>>>"
    );
  }

  #[test]
  fn rejects_ambiguous_or_untyped_object_maps() {
    for schema in [
      json!({"additionalProperties": {"type": "string"}}),
      json!({"type": "object", "additionalProperties": {}}),
      json!({"type": "object", "required": ["fixed"]}),
      json!({"type": "object", "properties": {"fixed": {"type": "string"}}}),
      json!({"type": "object", "patternProperties": {"^x": {"type": "string"}}}),
      json!({"type": "object", "oneOf": [{"type": "object"}]}),
      json!({"type": "object", "anyOf": [{"type": "object"}]}),
      json!({"type": "object", "allOf": [{"type": "object"}]}),
    ] {
      assert!(project_field(&schema, true).is_err(), "{schema}");
    }
  }

  #[test]
  fn infers_only_an_unambiguous_boolean_const() {
    for flag in [true, false] {
      let schema = json!({"const": flag});
      let (shape, choices) = project_field(&schema, true).unwrap();
      assert!(matches!(shape, Kind::Boolean));
      assert!(choices.is_empty());
    }
    let schema = json!({"const": true, "enum": [true]});
    assert!(project_field(&schema, true).is_err());
  }

  #[test]
  fn infers_finite_string_choices_without_altering_the_schema() {
    let schema = json!({"enum": ["ready", "idle", null]});
    let (shape, choices) = project_field(&schema, true).unwrap();
    assert_eq!(shape.type_name(Language::Rust), "Nullable<Choice1>");
    assert_eq!(choices[0].variants[0].wire, "ready");
    assert_eq!(choices[0].variants[0].name, "ValueReady");
    assert_eq!(choices[0].variants[1].wire, "idle");
    assert_eq!(choices[0].variants.len(), 2);
    assert!(schema.get("type").is_none());

    let (shape, choices) = project_field(&schema, false).unwrap();
    assert_eq!(shape.type_name(Language::Rust), "Nullable<String>");
    assert!(choices.is_empty());

    let schema = json!({"type": "array", "items": {"const": "simulation"}});
    let (shape, choices) = project_field(&schema, true).unwrap();
    assert_eq!(shape.type_name(Language::Rust), "Vec<Choice1>");
    assert_eq!(choices[0].variants[0].wire, "simulation");
  }

  #[test]
  fn retains_explicit_projections_and_rejects_other_implicit_shapes() {
    for schema in [
      json!({"const": null}),
      json!({"const": 1}),
      json!({"enum": ["ready", 1]}),
      json!({"enum": ["ready", "ready"]}),
      json!({"enum": ["ready", null, null]}),
      json!({"enum": []}),
      json!({"enum": ["ready"], "const": "ready"}),
      json!({"type": null, "enum": ["ready"]}),
      json!({"oneOf": [{"const": "ready"}, {"const": "idle"}]}),
    ] {
      assert!(project_field(&schema, true).is_err(), "{schema}");
    }

    let schema = json!({"type": "string", "const": "ready"});
    let (shape, choices) = project_field(&schema, true).unwrap();
    assert!(matches!(shape, Kind::String));
    assert!(choices.is_empty());

    let schema = json!({"type": ["null", "string"], "enum": ["ready"]});
    assert_eq!(
      project_field(&schema, true)
        .unwrap()
        .0
        .type_name(Language::Rust),
      "Choice1"
    );
    assert_eq!(
      project_field(&schema, false)
        .unwrap()
        .0
        .type_name(Language::Rust),
      "Nullable<String>"
    );
  }

  #[test]
  fn bounds_implicit_enums_with_or_without_null() {
    let mut values: Vec<_> = (0..MAX_CHOICES)
      .map(|index| json!(format!("v{index}")))
      .collect();
    values.push(Value::Null);
    let schema = json!({"enum": values});
    let (_, choices) = project_field(&schema, true).unwrap();
    assert_eq!(choices[0].variants.len(), MAX_CHOICES);

    values.push(json!("one-more"));
    let schema = json!({"enum": values});
    assert!(project_field(&schema, true).is_err());
  }
}
