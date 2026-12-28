//! Compile and exercise the Rust, Python and C++ projections of one descriptor.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
  fs,
  path::{Path, PathBuf},
  process::{Command, Output},
};

fn success(output: Output) -> Vec<u8> {
  assert!(
    output.status.success(),
    "{}\n{}",
    String::from_utf8_lossy(&output.stdout),
    String::from_utf8_lossy(&output.stderr)
  );
  output.stdout
}

fn run_isos(root: &Path, args: &[&str]) -> Output {
  Command::new(env!("CARGO_BIN_EXE_isos"))
    .current_dir(root)
    .args(args)
    .env("ISOS_HOME", root.join("home"))
    .env_remove("ISOS_CONFIG")
    .env_remove("ISOS_PROFILE")
    .output()
    .unwrap()
}

fn fixture() -> Value {
  json!({
    "id":"vendor.test.calibration@v0.1","version":"0.1","purpose":"供校准使用",
    "media_type":"application/json","codec":"json_v1","max_payload_bytes":80,
    "schema":{
      "type":"object","additionalProperties":false,
      "properties":{
        "enabled":{"type":"boolean"},
        "offset":{"type":"integer","minimum":-20,"maximum":20},
        "text__Z":{"type":"string"},
        "type":{"type":"string","maxLength":100}
      },
      "required":["enabled","offset"]
    }
  })
}

fn generate_structured_fixture(root: &Path) {
  let descriptor = json!({
    "id":"vendor.test.readings@v0.1","version":"0.1","purpose":"Nested sensor readings",
    "media_type":"application/json","codec":"json_v1","max_payload_bytes":128,
    "schema":{
      "type":"object","additionalProperties":false,
      "required":["samples"],
      "properties":{
        "samples":{
          "type":"array","maxItems":2,
          "items":{
            "type":"object","additionalProperties":false,"required":["value"],
            "properties":{"value":{"type":"number","minimum":0},"label":{"type":"string"}}
          }
        },
        "settings":{
          "type":"object","additionalProperties":false,"required":["flags","matrix"],
          "properties":{
            "flags":{"type":"array","items":{"type":"boolean"}},
            "matrix":{"type":"array","items":{"type":"array","items":{"type":"integer"}}}
          }
        }
      }
    }
  });
  fs::write(
    root.join("structured.json"),
    serde_json::to_vec(&descriptor).unwrap(),
  )
  .unwrap();
  let command = [
    "pkg",
    "bindings",
    "structured.json",
    "--output",
    "structured",
  ];
  success(run_isos(root, &command));
  let mut check = command.to_vec();
  check.push("--check");
  success(run_isos(root, &check));
  assert_eq!(
    serde_json::from_slice::<Value>(&fs::read(root.join("structured/descriptor.json")).unwrap())
      .unwrap(),
    descriptor
  );
}

fn generate_nullable_fixture(root: &Path) {
  let descriptor = json!({
    "id":"vendor.test.nullable@v0.1","version":"0.1","purpose":"Missing or reported observations",
    "media_type":"application/json","codec":"json_v1","max_payload_bytes":256,
    "schema":{
      "type":"object","additionalProperties":false,"required":["count","levels"],
      "properties":{
        "count":{"type":["null","integer"],"minimum":0},
        "levels":{"type":"array","items":{"type":["integer","null"],"minimum":0}},
        "note":{"type":["string","null"],"maxLength":6},
        "details":{
          "type":["null","object"],"additionalProperties":false,"required":["active"],
          "properties":{"active":{"type":"boolean"}}
        }
      }
    }
  });
  fs::write(
    root.join("nullable.json"),
    serde_json::to_vec(&descriptor).unwrap(),
  )
  .unwrap();
  let command = ["pkg", "bindings", "nullable.json", "--output", "nullable"];
  success(run_isos(root, &command));
  success(run_isos(root, &[command.as_slice(), &["--check"]].concat()));
  assert_eq!(
    serde_json::from_slice::<Value>(&fs::read(root.join("nullable/descriptor.json")).unwrap())
      .unwrap(),
    descriptor
  );
}

fn generate_string_choices_fixture(root: &Path) {
  let descriptor = json!({
    "id":"vendor.test.choices@v0.1","version":"0.1","purpose":"Reported state and history",
    "media_type":"application/json","codec":"json_v1","max_payload_bytes":256,
    "schema":{
      "type":"object","additionalProperties":false,"required":["mode","nested"],
      "properties":{
        "mode":{"type":"string","enum":["ready","off: 高/低 \"😀\"\\",""]},
        "nested":{
          "type":"object","additionalProperties":false,"required":["states"],
          "properties":{
            "states":{"type":"array","items":{"type":["null","string"],"enum":["busy","idle",null]}}
          }
        },
        "override":{"type":["string","null"],"enum":["auto",null]},
        "restricted":{"type":["string","null"],"enum":["strict"]}
      }
    }
  });
  fs::write(
    root.join("choices.json"),
    serde_json::to_vec(&descriptor).unwrap(),
  )
  .unwrap();
  let command = ["pkg", "bindings", "choices.json", "--output", "choices"];
  success(run_isos(root, &command));
  let check = [command.as_slice(), &["--check"]].concat();
  success(run_isos(root, &check));
  let output = root.join("choices");
  let bytes = fs::read(output.join("descriptor.json")).unwrap();
  assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap(), descriptor);
  let lock: Value =
    serde_json::from_slice(&fs::read(output.join("bindings.lock.json")).unwrap()).unwrap();
  assert_eq!(lock["format"], "isos.package-bindings.v4");
  for name in [
    "descriptor.json",
    "bindings.rs",
    "bindings.py",
    "bindings.hpp",
  ] {
    let file = fs::read(output.join(name)).unwrap();
    assert_eq!(lock["files"][name], hex::encode(Sha256::digest(file)));
  }
  assert_eq!(
    lock["descriptor_sha256"],
    hex::encode(Sha256::digest(bytes))
  );

  let path = output.join("bindings.py");
  let original = fs::read(&path).unwrap();
  fs::write(&path, "# locally edited\n").unwrap();
  let stale = run_isos(root, &check);
  assert!(!stale.status.success());
  assert!(String::from_utf8_lossy(&stale.stderr).contains("generated binding drift"));
  fs::write(path, original).unwrap();
}

fn generate_map_fixture(root: &Path) {
  let descriptor = json!({
    "id":"vendor.test.maps@v0.1","version":"0.1","purpose":"Named dynamic observations",
    "media_type":"application/json","codec":"json_v1","max_payload_bytes":256,
    "schema":{
      "type":"object","minProperties":1,"maxProperties":2,
      "propertyNames":{"minLength":1,"maxLength":12},
      "additionalProperties":{
        "type":"object","additionalProperties":false,"required":["enabled","labels"],
        "properties":{
          "enabled":{"const":true},
          "labels":{"type":"object","maxProperties":3},
          "counters":{"type":"object","additionalProperties":{"type":"integer"}}
        }
      }
    }
  });
  fs::write(
    root.join("maps.json"),
    serde_json::to_vec(&descriptor).unwrap(),
  )
  .unwrap();
  let command = ["pkg", "bindings", "maps.json", "--output", "maps"];
  success(run_isos(root, &command));
  success(run_isos(root, &[command.as_slice(), &["--check"]].concat()));
  let exact: Value =
    serde_json::from_slice(&fs::read(root.join("maps/descriptor.json")).unwrap()).unwrap();
  assert_eq!(exact, descriptor);
}

#[test]
fn generated_binding_roundtrip_and_drift() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../..")
    .canonicalize()
    .unwrap();
  let descriptor = fixture();
  fs::write(
    root.join("type.json"),
    serde_json::to_vec(&descriptor).unwrap(),
  )
  .unwrap();
  let command = ["pkg", "bindings", "type.json", "--output", "generated"];
  let generated_reply = String::from_utf8(success(run_isos(root, &command))).unwrap();
  let cpp_type = format!(
    "isos::bindings::type_{}::Payload",
    hex::encode(descriptor["id"].as_str().unwrap())
  );
  assert_eq!(generated_reply.trim(), format!("C++ payload: {cpp_type}"));
  assert!(!root.join("home").exists());
  assert!(!run_isos(root, &command).status.success());

  let check = [
    "pkg",
    "bindings",
    "type.json",
    "--output",
    "generated",
    "--check",
  ];
  success(run_isos(root, &check));
  let generated = root.join("generated");
  let bytes = fs::read(generated.join("descriptor.json")).unwrap();
  assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap(), descriptor);
  let expected_digest = hex::encode(Sha256::digest(&bytes));
  let lock: Value =
    serde_json::from_slice(&fs::read(generated.join("bindings.lock.json")).unwrap()).unwrap();
  assert_eq!(lock["type_id"], descriptor["id"]);
  assert_eq!(lock["format"], "isos.package-bindings.v4");
  assert_eq!(lock["descriptor_sha256"], expected_digest);
  for name in [
    "descriptor.json",
    "bindings.rs",
    "bindings.py",
    "bindings.hpp",
  ] {
    let file = fs::read(generated.join(name)).unwrap();
    assert_eq!(lock["files"][name], hex::encode(Sha256::digest(file)));
  }
  generate_structured_fixture(root);
  generate_nullable_fixture(root);
  generate_string_choices_fixture(root);
  generate_map_fixture(root);

  fs::create_dir(root.join("src")).unwrap();
  fs::write(
    root.join("Cargo.toml"),
    toml::to_string(&json!({
      "workspace":{},
      "package":{"name":"bindings-proof","version":"0.1.0","edition":"2024"},
      "dependencies":{"island-node-sdk":{"path":repository.join("crates/island-node-sdk")}}
    }))
    .unwrap(),
  )
  .unwrap();
  fs::copy(repository.join("Cargo.lock"), root.join("Cargo.lock")).unwrap();
  fs::write(
    root.join("src/main.rs"),
    r#"
#[path = "../generated/bindings.rs"]
mod generated;
#[path = "../structured/bindings.rs"]
mod structured;
#[path = "../nullable/bindings.rs"]
mod nullable;
#[path = "../choices/bindings.rs"]
mod choices;
#[path = "../maps/bindings.rs"]
mod maps;
use island_node_sdk::{Payload, __serde_json::json};
fn main() {
    let valid = json!({"enabled":true,"offset":1.0});
    let model = generated::Payload::from_value(valid.clone()).unwrap();
    assert!(model.enabled);
    assert!(model.r#type.is_none());
    assert_eq!(model.to_value().unwrap(), valid);
    let tagged = json!({"enabled":true,"offset":1,"type":"标记"});
    assert_eq!(generated::Payload::from_value(tagged.clone()).unwrap().to_value().unwrap(), tagged);
    for invalid in [
        json!({"enabled":true,"offset":21}),
        json!({"enabled":true,"offset":1.1}),
        json!({"enabled":true,"offset":1,"type":null}),
        json!({"enabled":true,"offset":1,"type":"a".repeat(65)}),
    ] {
        assert!(generated::Payload::from_value(invalid).is_err());
    }
    let mut setup = island_node_sdk::Setup::default();
    setup.input::<generated::Payload>("sample").unwrap();
    let datatype = generated::Payload::datatype();
    assert!(!datatype.canonical);
    assert_eq!(datatype.id, generated::TYPE_ID);
    assert_eq!(datatype.descriptor(), island_node_sdk::__serde_json::from_str::<island_node_sdk::__serde_json::Value>(generated::DESCRIPTOR_JSON).unwrap());

    let readings = json!({"samples":[{"value":1.25},{"value":0}],"settings":{"flags":[true,false],"matrix":[[7],[]]}});
    let mut model = structured::Payload::from_value(readings.clone()).unwrap();
    assert_eq!(model.settings.as_ref().unwrap().flags, [true, false]);
    assert_eq!(model.to_value().unwrap(), readings);
    model.samples[0].value = (-1).into();
    assert!(model.to_value().is_err());
    for invalid in [
        json!({"samples":[{"value":1,"unknown":false}]}),
        json!({"samples":[{"value":1,"label":null}]}),
        json!({"samples":[{"value":0},{"value":1},{"value":2}]}),
        json!({"samples":[],"settings":{"flags":[true],"matrix":[[1.5]]}}),
        json!({"samples":[{"value":1,"label":"x".repeat(128)}]}),
    ] {
        assert!(structured::Payload::from_value(invalid).is_err());
    }
    setup.input::<structured::Payload>("readings").unwrap();
    assert_eq!(structured::Payload::datatype().id, structured::TYPE_ID);
    assert_eq!(structured::DESCRIPTOR_SHA256.len(), 64);

    use nullable::Nullable;
    let missing = json!({"count":null,"levels":[null,2]});
    let model = nullable::Payload::from_value(missing.clone()).unwrap();
    assert!(matches!(model.count, Nullable::Null));
    assert!(matches!(model.levels[0], Nullable::Null));
    assert!(matches!(model.levels[1], Nullable::Value(_)));
    assert!(model.note.is_none());
    assert!(model.details.is_none());
    assert_eq!(model.to_value().unwrap(), missing);
    let explicit = json!({"count":5,"levels":[],"note":null,"details":null});
    let model = nullable::Payload::from_value(explicit.clone()).unwrap();
    assert!(matches!(model.count, Nullable::Value(_)));
    assert!(matches!(model.note, Some(Nullable::Null)));
    assert!(matches!(model.details, Some(Nullable::Null)));
    assert_eq!(model.to_value().unwrap(), explicit);
    let present = json!({"count":0,"levels":[0],"note":"known","details":{"active":true}});
    let model = nullable::Payload::from_value(present.clone()).unwrap();
    assert!(matches!(model.note.as_ref(), Some(Nullable::Value(note)) if note == "known"));
    assert!(matches!(model.details.as_ref(), Some(Nullable::Value(details)) if details.active));
    assert_eq!(model.to_value().unwrap(), present);
    for invalid in [
        json!({"levels":[]}),
        json!({"count":true,"levels":[]}),
        json!({"count":1.5,"levels":[]}),
        json!({"count":-1,"levels":[]}),
        json!({"count":null,"levels":[1.5]}),
        json!({"count":null,"levels":[],"note":9}),
        json!({"count":null,"levels":[],"note":"too long"}),
        json!({"count":null,"levels":[],"details":{}}),
    ] {
        assert!(nullable::Payload::from_value(invalid).is_err());
    }
    setup.input::<nullable::Payload>("nullable").unwrap();

    let missing = json!({"mode":"ready","nested":{"states":["busy",null]}});
    let model = choices::Payload::from_value(missing.clone()).unwrap();
    assert!(matches!(model.mode, choices::Choice1::ValueReady));
    assert!(matches!(model.nested.states[0], choices::Nullable::Value(_)));
    assert!(matches!(model.nested.states[1], choices::Nullable::Null));
    assert!(model.r#override.is_none());
    assert_eq!(model.to_value().unwrap(), missing);
    for value in [
        json!({"mode":"off: 高/低 \"😀\"\\","nested":{"states":["idle"]},"override":"auto"}),
        json!({"mode":"","nested":{"states":[]},"override":null,"restricted":"strict"}),
    ] {
        assert_eq!(choices::Payload::from_value(value.clone()).unwrap().to_value().unwrap(), value);
    }
    for invalid in [
        json!({"nested":{"states":[]}}),
        json!({"mode":"Ready","nested":{"states":[]}}),
        json!({"mode":null,"nested":{"states":[]}}),
        json!({"mode":"ready","nested":{"states":["unknown"]}}),
        json!({"mode":"ready","nested":{"states":[]},"override":"manual"}),
        json!({"mode":"ready","nested":{"states":[]},"restricted":null}),
    ] {
        assert!(choices::Payload::from_value(invalid).is_err());
    }

    let objects = json!({"alpha":{"enabled":true,"labels":{"flags":[null,1]},"counters":{"left":2}}});
    let map = maps::Payload::from_value(objects.clone()).unwrap();
    assert!(map.fields["alpha"].enabled);
    assert_eq!(map.fields["alpha"].labels["flags"], json!([null,1]));
    assert_eq!(map.to_value().unwrap(), objects);
    assert!(!maps::Payload::datatype().canonical);
    setup.input::<maps::Payload>("objects").unwrap();
    for invalid in [
        json!([]),
        json!({}),
        json!({"":{"enabled":true,"labels":{}}}),
        json!({"alpha":{"enabled":false,"labels":{}}}),
        json!({"alpha":{"enabled":true,"labels":[]}}),
        json!({"alpha":{"enabled":true,"labels":{},"counters":{"left":1.5}}}),
    ] {
        assert!(maps::Payload::from_value(invalid).is_err());
    }

    println!("{}", generated::DESCRIPTOR_SHA256);
    print!("{}", generated::DESCRIPTOR_JSON);
}
"#,
  ).unwrap();
  let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
  let rust = success(
    Command::new(cargo)
      .current_dir(root)
      .args(["run", "--quiet", "--offline"])
      .env("CARGO_BUILD_JOBS", "2")
      .env("CARGO_TARGET_DIR", root.join("target"))
      .output()
      .unwrap(),
  );
  let expected = [expected_digest.as_bytes(), b"\n", &bytes].concat();
  assert_eq!(rust, expected);

  let python = std::env::var_os("EI_PYTHON")
    .map(PathBuf::from)
    .unwrap_or_else(|| repository.join("ei/.venv/bin/python"));
  let python = success(
    Command::new(python)
      .current_dir(root)
      .env(
        "PYTHONPATH",
        std::env::join_paths([
          generated.as_path(),
          repository.join("crates/island-foundation/python").as_path(),
          repository.as_path(),
        ])
        .unwrap(),
      )
      .args([
        "-c",
        r#"
import hashlib, sys
from typing import Literal, NotRequired, get_args, get_origin
import bindings
from ei.lib.node import Setup
from structured import bindings as structured
from nullable import bindings as nullable
from choices import bindings as choices
from maps import bindings as maps

valid = {"enabled": True, "offset": 1.0}
assert bindings.validate(valid) == valid
tagged = {"enabled": True, "offset": 1, "type": "标记"}
assert bindings.validate(tagged) == tagged
for invalid in [
    {"enabled": True, "offset": 21},
    {"enabled": True, "offset": 1.1},
    {"enabled": True, "offset": 1, "type": None},
    {"enabled": True, "offset": 1, "type": "a" * 65},
]:
    try:
        bindings.validate(invalid)
    except (TypeError, ValueError):
        continue
    raise AssertionError(invalid)

readings = {"samples": [{"value": 1.25}, {"value": 0}], "settings": {"flags": [True, False], "matrix": [[7], []]}}
assert structured.validate(readings) == readings
assert structured.Payload.__annotations__["samples"] == list[structured.Record1]
assert structured.Record1.__required_keys__ == {"value"}
for invalid in [
    {"samples": [{"value": 1, "unknown": False}]},
    {"samples": [{"value": 1, "label": None}]},
    {"samples": [{"value": -1}]},
    {"samples": [{"value": 0}, {"value": 1}, {"value": 2}]},
    {"samples": [], "settings": {"flags": [True], "matrix": [[1.5]]}},
    {"samples": [{"value": 1, "label": "x" * 128}]},
]:
    try:
        structured.validate(invalid)
    except (TypeError, ValueError):
        continue
    raise AssertionError(invalid)

assert nullable.Payload.__required_keys__ == {"count", "levels"}
assert nullable.Payload.__optional_keys__ == {"details", "note"}
assert nullable.Payload.__annotations__["count"] == int | float | None
assert nullable.Payload.__annotations__["levels"] == list[int | float | None]
assert nullable.Payload.__annotations__["note"] == NotRequired[str | None]
for value in [
    {"count": None, "levels": [None, 2]},
    {"count": 5, "levels": [], "note": None, "details": None},
    {"count": 0, "levels": [0], "note": "known", "details": {"active": True}},
]:
    assert nullable.validate(value) == value
for invalid in [
    {"levels": []},
    {"count": True, "levels": []},
    {"count": 1.5, "levels": []},
    {"count": -1, "levels": []},
    {"count": None, "levels": [1.5]},
    {"count": None, "levels": [], "note": 9},
    {"count": None, "levels": [], "note": "too long"},
    {"count": None, "levels": [], "details": {}},
]:
    try:
        nullable.validate(invalid)
    except (TypeError, ValueError):
        continue
    raise AssertionError(invalid)

state = choices.Payload.__annotations__["mode"]
assert get_origin(state) is Literal
assert set(get_args(state)) == {"ready", 'off: 高/低 "😀"\\', ""}
assert choices.Payload.__annotations__["override"] == NotRequired[Literal["auto"] | None]
assert choices.Payload.__annotations__["restricted"] == NotRequired[Literal["strict"]]
assert choices.Record1.__annotations__["states"] == list[Literal["busy", "idle"] | None]
for value in [
    {"mode": "ready", "nested": {"states": ["busy", None]}},
    {"mode": 'off: 高/低 "😀"\\', "nested": {"states": ["idle"]}, "override": "auto"},
    {"mode": "", "nested": {"states": []}, "override": None, "restricted": "strict"},
]:
    assert choices.validate(value) == value
for invalid in [
    {"nested": {"states": []}},
    {"mode": "Ready", "nested": {"states": []}},
    {"mode": None, "nested": {"states": []}},
    {"mode": "ready", "nested": {"states": ["unknown"]}},
    {"mode": "ready", "nested": {"states": []}, "override": "manual"},
    {"mode": "ready", "nested": {"states": []}, "restricted": None},
]:
    try:
        choices.validate(invalid)
    except (TypeError, ValueError):
        continue
    raise AssertionError(invalid)

objects = {"alpha": {"enabled": True, "labels": {"flags": [None, 1]}, "counters": {"left": 2}}}
assert maps.validate(objects) == objects
assert get_args(maps.Payload) == (str, maps.Record1)
for invalid in [
    [],
    {},
    {"": {"enabled": True, "labels": {}}},
    {"alpha": {"enabled": False, "labels": {}}},
    {"alpha": {"enabled": True, "labels": []}},
    {"alpha": {"enabled": True, "labels": {}, "counters": {"left": 1.5}}},
]:
    try:
        maps.validate(invalid)
    except (TypeError, ValueError):
        continue
    raise AssertionError(invalid)

class Owner:
    def accept(self, value): pass

owner = Owner()
setup = Setup(owner, "ei.bridge.example.package@v0.2")
setup.input("sample", bindings.CODEC, owner.accept)
assert setup.inputs["sample"].codec.descriptor["id"] == bindings.TYPE_ID
assert hashlib.sha256(bindings.DESCRIPTOR_JSON).hexdigest() == bindings.DESCRIPTOR_SHA256
sys.stdout.buffer.write(bindings.DESCRIPTOR_SHA256.encode() + b"\n" + bindings.DESCRIPTOR_JSON)
"#,
      ])
      .output()
      .unwrap(),
  );
  assert_eq!(python, expected);

  fs::write(
    root.join("proof.cpp"),
    r#"
#include "generated/bindings.hpp"
#include "structured/bindings.hpp"
#include "nullable/bindings.hpp"
#include "choices/bindings.hpp"
#include "maps/bindings.hpp"
#include <cassert>
#include <limits>

using Generated = @PAYLOAD@;
using Structured = @STRUCTURED@;
using Nullable = @NULLABLE@;
using Choices = @CHOICES@;
using Maps = @MAPS@;
static constexpr isos::eos::Output<Generated> output{"sample"};
static constexpr isos::eos::Input<Structured> sample{"sample"};

int main() {
  Generated payload{};
  payload.field_enabled = true;
  payload.field_offset = 1.0;
  assert(payload.encode_json() == R"({"enabled":true,"offset":1.0})");
  payload.field_offset = std::numeric_limits<std::int64_t>::min();
  assert(payload.encode_json() == R"({"enabled":true,"offset":-9223372036854775808})");
  payload.field_offset = std::numeric_limits<std::uint64_t>::max();
  assert(payload.encode_json() == R"({"enabled":true,"offset":18446744073709551615})");
  payload.field_offset = -0.0;
  assert(payload.encode_json() == R"({"enabled":true,"offset":-0.0})");
  for (const double value : {std::numeric_limits<double>::infinity(),
                             std::numeric_limits<double>::quiet_NaN()}) {
    payload.field_offset = value;
    try {
      payload.encode_json();
      return 1;
    } catch (const std::invalid_argument&) {
    }
  }
  payload.field_enabled = false;
  payload.field_offset = std::int64_t{-2};
  payload.field_type = "标记";
  payload.field_textZ5fZ5fZ5a = std::string{"a\0\"\\", 4};

  Structured readings{};
  readings.field_samples = {{std::nullopt, 1.25}, {std::nullopt, std::int64_t{0}}};
  readings.field_settings.emplace();
  readings.field_settings->field_flags = {true, false};
  readings.field_settings->field_matrix = {{std::int64_t{7}}, {}};
  assert(readings.encode_json() ==
      R"({"samples":[{"value":1.25},{"value":0}],"settings":{"flags":[true,false],"matrix":[[7],[]]}})");


  const auto owned = Generated::decode_json(payload.encode_json());
  assert(owned && owned->encode_json() == payload.encode_json());
  const auto escaped = Generated::decode_json(
      R"({"text__Z":"\u0000\b\f\n\r\t\/\ud83d\ude00","offset":2e0,"enabl\u0065d":true})");
  assert(escaped && escaped->field_textZ5fZ5fZ5a == std::string("\0\b\f\n\r\t/😀", 11));
  assert(std::get<double>(escaped->field_offset) == 2.0);
  const auto minimum = Generated::decode_json(R"({"enabled":true,"offset":-9223372036854775808})");
  const auto maximum = Generated::decode_json(R"({"enabled":true,"offset":18446744073709551615})");
  assert(minimum && std::get<std::int64_t>(minimum->field_offset) ==
                        std::numeric_limits<std::int64_t>::min());
  assert(maximum && std::get<std::uint64_t>(maximum->field_offset) ==
                        std::numeric_limits<std::uint64_t>::max());
  const auto underflow = Generated::decode_json(R"({"enabled":true,"offset":-1e-10000})");
  assert(underflow && std::signbit(std::get<double>(underflow->field_offset)));
  for (const auto bad : {
      R"({"offset":1})",
      R"({"enabled":true,"offset":true})",
      R"({"enabled":true,"offset":1.5})",
      R"({"enabled":true,"offset":01})",
      R"({"enabled":true,"offset":1e3000})",
      R"({"enabled":true,"offset":1e})",
      R"({"enabled":true,"offset":1,})",
      R"({"enabled":true,"enabled":false,"offset":1})",
      R"({"enabled":true,"offset":1,"type":null})",
      R"({"enabled":true,"offset":1,"type":"\ud800"})",
      R"({"enabled":true,"offset":1,"type":"\uDd00"})",
      R"({"enabled":true,"offset":1,"type":"\q"})",
      R"({"enabled":true,"offset":1,"type":"\xc0\x80"})",
      R"({"enabled":true,"offset":1,"unknown":7})",
      R"({"enabled":true,"offset":1}[])"
  }) {
    assert(!Generated::decode_json(bad));
  }
  assert(!Generated::decode_json("{\"enabled\":true,\"offset\":1,\"type\":\"\xED\xA0\x80\"}"));
  assert(!Generated::decode_json("{\"enabled\":true,\"offset\":1,\"type\":\"\xC0\x80\"}"));
  auto oversized = R"({"enabled":true,"offset":1})" + std::string(80, ' ');
  assert(!Generated::decode_json(oversized));
  const auto envelope = "{\"run_id\":\"test\",\"port\":\"sample\",\"payload\":" +
                        readings.encode_json() + "}";
  const auto decoded = sample.decode(envelope);
  assert(decoded && decoded->encode_json() == readings.encode_json());
  assert(sample.decode(R"({"payload":{"samples":[]},"target_port":"sample"})"));
  for (const auto bad : {
      R"({"port":"other","payload":{"samples":[]}})",
      R"({"port":"sample","target_port":"other","payload":{"samples":[]}})",
      R"({"port":"sample","port":"sample","payload":{"samples":[]}})",
      R"({"port":"sample","payload":{"samples":[]},"payload":{"samples":[]}})",
      R"({"port":"sample","payload":{"samples":[{"value":1,"extra":true}]}})",
      R"({"port":"sample","payload":{"samples":[{"value":1},{"label":"missing"}]}})",
      R"({"port":"sample","payload":{"samples":[],"settings":{"flags":[1],"matrix":[]}}})",
      R"({"port":"sample","payload":{"samples":[],"settings":{"flags":[],"matrix":[[1.5]]}}})"
  }) {
    assert(!sample.decode(bad));
  }
  const auto deep_metadata = R"({"port":"sample","payload":{"samples":[]},"metadata":)" +
                             std::string(40, '[') + "null" + std::string(40, ']') + "}";
  assert(!sample.decode(deep_metadata));

  const auto missing = Nullable::decode_json(R"({"count":null,"levels":[null,2]})");
  assert(missing && !missing->field_count.value && !missing->field_note);
  assert(!missing->field_details && !missing->field_levels.at(0).value);
  assert(std::get<std::uint64_t>(*missing->field_levels.at(1).value) == 2);
  assert(missing->encode_json() == R"({"count":null,"levels":[null,2]})");
  const auto explicit_null = Nullable::decode_json(
      R"({"count":5,"details":null,"levels":[],"note":null})");
  assert(explicit_null && explicit_null->field_count.value &&
         explicit_null->field_note && !explicit_null->field_note->value);
  assert(explicit_null->field_details && !explicit_null->field_details->value);
  assert(explicit_null->encode_json() == R"({"count":5,"details":null,"levels":[],"note":null})");
  const auto present = Nullable::decode_json(
      R"({"count":0,"details":{"active":true},"levels":[0],"note":"known"})");
  assert(present && present->field_note && present->field_note->value == "known");
  assert(present->field_details && present->field_details->value->field_active);
  assert(present->encode_json() ==
         R"({"count":0,"details":{"active":true},"levels":[0],"note":"known"})");
  for (const auto invalid : {
      R"({"levels":[]})",
      R"({"count":true,"levels":[]})",
      R"({"count":1.5,"levels":[]})",
      R"({"count":null,"levels":[1.5]})",
      R"({"count":null,"levels":[],"note":9})",
      R"({"count":null,"levels":[],"details":{}})",
      R"({"count":null,"count":0,"levels":[]})",
      R"({"count":null,"levels":[],"note":null,"note":"known"})"
  }) {
    assert(!Nullable::decode_json(invalid));
  }

  const auto choice = Choices::decode_json(R"({"mode":"ready","nested":{"states":["busy",null]}})");
  using Mode = decltype(Choices::field_mode)::Value;
  assert(choice && choice->field_mode.value == Mode::ValueReady);
  assert(!choice->field_override && choice->field_nested.field_states.at(0).value);
  assert(!choice->field_nested.field_states.at(1).value);
  assert(choice->encode_json() == R"({"mode":"ready","nested":{"states":["busy",null]}})");
  for (const auto valid : {
      R"({"mode":"off: 高/低 \"😀\"\\","nested":{"states":["idle"]},"override":"auto"})",
      R"({"mode":"","nested":{"states":[]},"override":null,"restricted":"strict"})"
  }) {
    const auto decoded_choice = Choices::decode_json(valid);
    assert(decoded_choice && decoded_choice->encode_json() == valid);
  }
  for (const auto invalid : {
      R"({"nested":{"states":[]}})",
      R"({"mode":"Ready","nested":{"states":[]}})",
      R"({"mode":null,"nested":{"states":[]}})",
      R"({"mode":"ready","nested":{"states":["unknown"]}})",
      R"({"mode":"ready","nested":{"states":[]},"override":"manual"})",
      R"({"mode":"ready","nested":{"states":[]},"restricted":null})"
  }) {
    assert(!Choices::decode_json(invalid));
  }

  const auto mapping = Maps::decode_json(
      R"({"alpha":{"enabled":true,"labels":{"flags":[null,1]},"counters":{"left":2}}})");
  assert(mapping && mapping->fields.at("alpha").field_enabled);
  assert(mapping->encode_json() ==
         R"({"alpha":{"counters":{"left":2},"enabled":true,"labels":{"flags":[null,1]}}})");
  for (const auto invalid : {
      R"([])",
      R"({"alpha":{"enabled":true,"labels":[]} })",
      R"({"alpha":{"enabled":true,"labels":{},"counters":{"left":1.5}}})",
      R"({"x":{"enabled":true,"labels":{"same":1,"s\u0061me":2}}})",
      R"({"x":{"enabled":true,"labels":{}},"\u0078":{"enabled":true,"labels":{}}})"
  }) {
    assert(!Maps::decode_json(invalid));
  }
  assert(!Maps::decode_json(std::string(257, ' ')));

  std::cout << @NAMESPACE@::DESCRIPTOR_SHA256 << '\n' << @NAMESPACE@::DESCRIPTOR_JSON << '\n'
            << output.declaration().datatype.descriptor() << '\n' << payload.encode_json();
}
"#
    .replace("@NAMESPACE@", cpp_type.trim_end_matches("::Payload"))
    .replace("@PAYLOAD@", &cpp_type)
    .replace(
      "@MAPS@",
      &format!("isos::bindings::type_{}::Payload", hex::encode("vendor.test.maps@v0.1")),
    )
    .replace(
      "@CHOICES@",
      &format!(
        "isos::bindings::type_{}::Payload",
        hex::encode("vendor.test.choices@v0.1")
      ),
    )
    .replace(
      "@NULLABLE@",
      &format!(
        "isos::bindings::type_{}::Payload",
        hex::encode("vendor.test.nullable@v0.1")
      ),
    )
    .replace(
      "@STRUCTURED@",
      &format!(
        "isos::bindings::type_{}::Payload",
        hex::encode("vendor.test.readings@v0.1")
      ),
    ),
  )
  .unwrap();
  let sdk = repository.join("crates/eos-node-interface/include");
  let abi = repository.join("contract/node");
  let cxx = std::env::var_os("CXX").unwrap_or_else(|| "c++".into());
  let compile_cpp = |args: &[&str]| {
    Command::new(&cxx)
      .current_dir(root)
      .args(["-std=c++17", "-Wall", "-Wextra", "-Werror", "-I"])
      .arg(&sdk)
      .arg("-I")
      .arg(&abi)
      .args(args)
      .output()
      .unwrap()
  };
  success(compile_cpp(&["proof.cpp", "-o", "proof"]));
  let cpp = success(Command::new(root.join("proof")).output().unwrap());
  let mut lines = cpp.split(|byte| *byte == b'\n');
  assert_eq!(lines.next().unwrap(), expected_digest.as_bytes());
  assert_eq!(lines.next().unwrap(), bytes);
  assert_eq!(
    serde_json::from_slice::<Value>(lines.next().unwrap()).unwrap(),
    descriptor
  );
  assert_eq!(
    serde_json::from_slice::<Value>(lines.next().unwrap()).unwrap(),
    json!({"enabled":false,"offset":-2,"type":"标记","text__Z":"a\0\"\\"})
  );
  assert!(lines.next().is_none());

  fs::copy(generated.join("bindings.hpp"), root.join("copy.hpp")).unwrap();
  let mut other = descriptor.clone();
  other["purpose"] = json!("a second descriptor");
  for id in [
    json!("vendor.test-calibration@v0.1"),
    descriptor["id"].clone(),
  ] {
    other["id"] = id;
    fs::write(root.join("other.json"), serde_json::to_vec(&other).unwrap()).unwrap();
    let output = root.join("other");
    success(run_isos(
      root,
      &["pkg", "bindings", "other.json", "--output", "other"],
    ));
    fs::write(
      root.join("multiple.cpp"),
      "#include \"generated/bindings.hpp\"\n#include \"copy.hpp\"\n#include \"other/bindings.hpp\"\n",
    )
    .unwrap();
    assert_eq!(
      compile_cpp(&["-fsyntax-only", "multiple.cpp"])
        .status
        .success(),
      other["id"] != descriptor["id"],
    );
    fs::remove_dir_all(output).unwrap();
  }

  fs::write(generated.join("bindings.hpp"), "// locally edited\n").unwrap();
  let stale = run_isos(root, &check);
  assert!(!stale.status.success());
  assert!(String::from_utf8_lossy(&stale.stderr).contains("generated binding drift"));

  fs::copy(root.join("copy.hpp"), generated.join("bindings.hpp")).unwrap();
  success(run_isos(root, &check));
  let mut superseded = lock;
  superseded["format"] = json!("isos.package-bindings.v3");
  fs::write(
    generated.join("bindings.lock.json"),
    serde_json::to_vec_pretty(&superseded).unwrap(),
  )
  .unwrap();
  let stale = run_isos(root, &check);
  assert!(!stale.status.success());
  assert!(String::from_utf8_lossy(&stale.stderr).contains("generated binding drift"));
}

#[test]
fn generation_rejects_unsupported_shapes_without_publishing_output() {
  let temp = tempfile::tempdir().unwrap();
  let root = temp.path();
  let descriptor = root.join("type.json");
  let mut canonical = fixture();
  canonical["id"] = json!("text_message@v0.1");
  fs::write(&descriptor, serde_json::to_vec(&canonical).unwrap()).unwrap();
  let command = ["pkg", "bindings", "type.json", "--output", "generated"];
  let rejected = run_isos(root, &command);
  assert!(!rejected.status.success());
  assert!(String::from_utf8_lossy(&rejected.stderr).contains("canonical datatype"));
  assert!(!root.join("generated").exists());

  canonical["id"] = json!("ei.stage.endpoint@v0.1");
  fs::write(&descriptor, serde_json::to_vec(&canonical).unwrap()).unwrap();
  let retired = run_isos(root, &command);
  assert!(!retired.status.success());
  assert!(String::from_utf8_lossy(&retired.stderr).contains("invalid data type descriptor"));
  assert!(!root.join("generated").exists());

  let mut deep = json!({"type":"integer"});
  for _ in 0..16 {
    deep = json!({"type":"array","items":deep});
  }
  for unsupported in [
    json!({"type":"array"}),
    json!({"type":"array","items":[{"type":"integer"}]}),
    json!({"type":"array","prefixItems":[{"type":"string"}],"items":{"type":"integer"}}),
    json!({"type":"object","properties":{"fixed":{"type":"string"}}}),
    json!({"type":"object","patternProperties":{"^k":{"type":"number"}}}),
    json!({"type":"object","oneOf":[{"type":"object","additionalProperties":{"type":"boolean"}}]}),
    json!({"type":["integer","string"]}),
    json!({"type":["integer","string","null"]}),
    json!({"type":["null"]}),
    json!({"type":["null","null"]}),
    json!({"type":"array","items":{"type":["integer","boolean"]}}),
    deep,
  ] {
    let mut shape = fixture();
    shape["schema"]["properties"]["offset"] = unsupported;
    fs::write(&descriptor, serde_json::to_vec(&shape).unwrap()).unwrap();
    let result = run_isos(root, &command);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("binding field"));
    assert!(!root.join("generated").exists());
  }

  let mut mixed_enum = fixture();
  mixed_enum["schema"]["properties"]["type"]["enum"] = json!(["ready", 1]);
  fs::write(&descriptor, serde_json::to_vec(&mixed_enum).unwrap()).unwrap();
  success(run_isos(root, &command));
  let lock: Value =
    serde_json::from_slice(&fs::read(root.join("generated/bindings.lock.json")).unwrap()).unwrap();
  assert_eq!(lock["format"], "isos.package-bindings.v4");
  success(run_isos(root, &[command.as_slice(), &["--check"]].concat()));
}
