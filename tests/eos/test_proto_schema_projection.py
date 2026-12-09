"""Typed source changes propagate; contradictory declarations fail at Build."""

import json
import sys
from pathlib import Path

import pytest
from google.protobuf import descriptor_pb2
from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))

from contract_manifest import ContractError
from generate_eos_contracts import load_descriptors, schema_entries
from proto_schema import Projection
from shared_contracts import fingerprint


def fixture(tmp_path, fields):
    (tmp_path / "actions").mkdir()
    # Import shared options through an exact source copy; no installed resource
    # or runtime service participates in these Build-only tests.
    import shutil

    shutil.copytree(ROOT / "contract/proto/options", tmp_path / "options")
    (tmp_path / "actions/example.v1.proto").write_text(
        """syntax = "proto3";
package fixture;
import "options/schema.proto";
message Command {
 option (island.eos.v1.json_schema_path) = "actions/example.v1.json";
 option (island.eos.v1.object_rules) = {
  id:"fixture.command.v1" dialect:"https://json-schema.org/draft/2020-12/schema"
  required:"distance_m" additional_properties:false
 };
"""
        + fields
        + "\n}\n"
    )


def test_only_typed_source_drives_new_fields_and_constraints(tmp_path):
    fixture(
        tmp_path,
        """
 double distance_m = 1 [json_name="distance_m", (island.eos.v1.field_rules) = {
  minimum:0 maximum:2
 }];
 repeated bool flags = 2;
""",
    )
    first = schema_entries(tmp_path)
    assert first == schema_entries(tmp_path)
    schema = json.loads(first[Path("actions/example.v1.json")])
    validator = Draft202012Validator(schema)
    assert validator.is_valid({"distance_m": 1, "flags": [False]})
    for value in (
        {},
        {"distance_m": 3},
        {"distance_m": "1"},
        {"distance_m": 1, "flags": [0]},
        {"distance_m": 1, "extra": 1},
    ):
        assert not validator.is_valid(value)
    source = tmp_path / "actions/example.v1.proto"
    source.write_text(source.read_text().replace("maximum:2", "maximum:4"))
    updated = json.loads(schema_entries(tmp_path)[Path("actions/example.v1.json")])
    assert Draft202012Validator(updated).is_valid({"distance_m": 3})


def test_conflicting_json_type_cannot_override_proto_type(tmp_path):
    fixture(
        tmp_path, "double distance_m = 1 [(island.eos.v1.field_rules)={types:STRING}];"
    )
    with pytest.raises(ContractError, match="conflicts"):
        schema_entries(tmp_path)


def test_required_key_must_have_a_real_field(tmp_path):
    fixture(tmp_path, "bool other = 1;")
    with pytest.raises(ContractError, match="required key"):
        schema_entries(tmp_path)


def test_existing_eos_schemas_preserve_conditions_nulls_and_integer_bounds():
    entries = schema_entries(ROOT / "contract/proto")
    assert len(entries) == 40
    pins = {
        item["id"]: item["sha256"]
        for item in json.loads((ROOT / "contract/manifest.lock.json").read_text())[
            "schemas"
        ]
    }
    for relative, raw in entries.items():
        schema = json.loads(raw)
        Draft202012Validator.check_schema(schema)
        assert fingerprint(schema) == pins[schema["$id"]], relative
    nav = Draft202012Validator(
        json.loads(entries[Path("actions/base_navigate.v1_2.json")])
    )
    target = {"reference": "absolute", "x_m": 1, "y_m": 0, "yaw_rad": 0}
    assert not nav.is_valid(target)
    assert nav.is_valid({**target, "frame_id": "map", "command_id": None})
    assert not nav.is_valid({**target, "reference": "relative", "frame_id": "map"})
    vad = json.loads(entries[Path("world/vad.v1.json")])
    assert vad["properties"]["source_timestamp_ns"]["maximum"] == 2**63 - 1
    assert isinstance(vad["properties"]["source_timestamp_ns"]["maximum"], int)


def test_missing_imports_and_recursive_records_reject(tmp_path):
    files = descriptor_pb2.FileDescriptorSet()
    files.file.add(name="missing.proto", dependency=["absent.proto"])
    with pytest.raises(ContractError, match="imports"):
        Projection(files)
    fixture(tmp_path, "Command distance_m = 1;")
    with pytest.raises(ContractError, match="recursive"):
        schema_entries(tmp_path)


def test_no_embedded_schema_option_remains():
    projection = Projection(load_descriptors(ROOT / "contract/proto"))
    with pytest.raises(KeyError):
        projection.pool.FindExtensionByName("island.eos.v1.json_schema")


@pytest.mark.parametrize(
    "field",
    [
        "bool distance_m = 1 [(island.eos.v1.field_rules)={minimum:0}];",
        "double distance_m = 1 [(island.eos.v1.field_rules)={omit_type:true}];",
    ],
)
def test_constraints_cannot_erase_the_declared_type(tmp_path, field):
    fixture(tmp_path, field)
    with pytest.raises(ContractError):
        schema_entries(tmp_path)


@pytest.mark.parametrize(
    "field",
    [
        "string distance_m = 1 [(island.eos.v1.field_rules)={omit_type:true choices:{boolean:true}}];",
        'double distance_m = 1 [(island.eos.v1.field_rules)={constant:{text:"bad"}}];',
        "double distance_m = 1 [(island.eos.v1.field_rules)={minimum:0 integer_minimum:1}];",
    ],
)
def test_literal_and_duplicate_rules_cannot_override_proto_type(tmp_path, field):
    fixture(tmp_path, field)
    with pytest.raises(ContractError):
        schema_entries(tmp_path)


def test_compiler_failure_never_falls_back_to_another_toolchain(tmp_path, monkeypatch):
    import subprocess

    import generate_eos_contracts

    fixture(tmp_path, "double distance_m = 1;")
    monkeypatch.setattr(
        generate_eos_contracts.shutil, "which", lambda _: "/selected/protoc"
    )

    def reject(*args, **kwargs):
        raise subprocess.CalledProcessError(1, args[0], stderr="invalid reviewed input")

    monkeypatch.setattr(generate_eos_contracts.subprocess, "run", reject)
    with pytest.raises(ContractError, match="invalid reviewed input"):
        schema_entries(tmp_path)
