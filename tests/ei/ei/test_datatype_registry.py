"""SDK registry composition agrees for built-ins and package contributions."""

from __future__ import annotations

import copy

import pytest
from ei.lib.contracts import descriptor
from ei.lib.node.datatype import DataTypeRegistry, validate_descriptor
from jsonschema.exceptions import SchemaError


def _local() -> dict:
  return {**descriptor("text_message@v0.1"), "id": "vendor.text@v0.1"}


def test_registry_is_ordered_and_isolates_all_snapshots():
  local = _local()
  canonical = descriptor("text_message@v0.1")
  registry = DataTypeRegistry(
    [local, local], canonical=[canonical], references=[canonical]
  )
  assert list(registry) == ["text_message@v0.1", "vendor.text@v0.1"]
  assert len(registry) == 2
  assert registry.is_canonical("text_message@v0.1")
  assert not registry.is_canonical("vendor.text@v0.1")
  local["schema"].clear()
  registry["vendor.text@v0.1"]["schema"].clear()
  registry.descriptors()[0]["schema"].clear()
  assert registry["vendor.text@v0.1"]["schema"]
  assert registry["text_message@v0.1"] == canonical
  with pytest.raises(KeyError):
    _ = registry["missing.text@v0.1"]


@pytest.mark.parametrize("reverse", [False, True])
def test_conflicts_and_canonical_replacements_reject_in_any_order(reverse):
  first, second = _local(), _local()
  second["purpose"] = "Different meaning"
  values = [first, second]
  with pytest.raises(ValueError, match="conflicting"):
    DataTypeRegistry(reversed(values) if reverse else values)
  canonical = descriptor("text_message@v0.1")
  changed = copy.deepcopy(canonical)
  changed["max_payload_bytes"] += 1
  with pytest.raises(ValueError, match="canonical"):
    DataTypeRegistry([changed], canonical=[canonical])


@pytest.mark.parametrize(
  "updates",
  [
    {"id": "plain@v0.1"},
    {"id": "bad..name@v0.1"},
    {"id": "vendor.text@v1"},
    {"version": "0.2"},
    {"max_payload_bytes": 0},
    {"max_payload_bytes": True},
    {"max_payload_bytes": 2**64},
    {"schema": True},
    {"extra": "undeclared"},
    {"media_type": "text/plain"},
    {"purpose": ""},
    {"schema": {"type": "nonsense"}},
  ],
)
def test_invalid_descriptors_reject(updates):
  with pytest.raises((ValueError, TypeError, SchemaError)):
    validate_descriptor({**_local(), **updates})


def test_canonical_inventory_cannot_be_redefined_and_local_grammar_is_shared():
  canonical = descriptor("text_message@v0.1")
  changed = {**canonical, "purpose": "Conflict"}
  with pytest.raises(ValueError, match="conflicting"):
    DataTypeRegistry(canonical=[canonical, changed])
  assert validate_descriptor({**_local(), "id": "Vendor-name.text_2@v0.1"})


def test_shared_registry_conformance_fixture():
  import json
  from pathlib import Path

  from ei.lib.node.models import Codec, json_bytes

  fixture = json.loads(
    (
      Path(__file__).resolve().parents[3]
      / "contract/foundation/fixtures/datatype-registry-v1.fixture.json"
    ).read_text()
  )
  assert fixture["format_version"] == 1
  base = fixture["descriptors"][0]["descriptor"]
  for case in fixture["identities"]:
    value = {**base, "id": case["id"], "version": case["version"]}
    try:
      validate_descriptor(value, canonical=case["origin"] == "canonical")
      valid = True
    except (ValueError, TypeError, SchemaError):
      valid = False
    assert valid == case["valid"], case
  for case in fixture["descriptors"]:
    try:
      validate_descriptor(case["descriptor"], canonical=case["origin"] == "canonical")
      valid = True
    except (ValueError, TypeError, SchemaError):
      valid = False
    assert valid == case["valid"], case["name"]
  for case in fixture["registrations"]:
    for entries in (case["entries"], list(reversed(case["entries"]))):
      registry = None
      try:
        registry = DataTypeRegistry(
          (
            entry["descriptor"] for entry in entries if entry["origin"] == "contributed"
          ),
          canonical=(
            entry["descriptor"] for entry in entries if entry["origin"] == "canonical"
          ),
        )
        valid = True
      except (ValueError, TypeError, SchemaError):
        valid = False
      assert valid == case["valid"], case["name"]
      if valid:
        assert registry is not None
        assert list(registry) == case["ids"]
  for case in fixture["payloads"]:
    try:
      if len(json_bytes(case["payload"])) > case["limit"]:
        raise ValueError("boundary byte limit")
      Codec(case["descriptor"]).validate(case["payload"])
      valid = True
    except (ValueError, TypeError, SchemaError):
      valid = False
    assert valid == case["valid"], case["name"]


def test_registry_accepts_media_metadata_without_claiming_runtime_codec_support():
  from ei.lib.node.models import Codec

  media = {**_local(), "codec": "jpeg_v1", "media_type": "image/jpeg"}
  assert DataTypeRegistry([media])[media["id"]] == media
  with pytest.raises(ValueError, match="JSON payload codec"):
    Codec(media)


def test_schema_constants_preserve_json_boolean_and_number_identity():
  first = {**_local(), "schema": {"const": {"value": True}}}
  second = {**_local(), "schema": {"const": {"value": 1}}}
  with pytest.raises(ValueError, match="conflicting"):
    DataTypeRegistry([first, second])


def test_published_canonical_identity_compatibility_and_required_fields():
  canonical = {**_local(), "id": "published_record"}
  assert validate_descriptor(canonical, canonical=True) == canonical
  with pytest.raises(ValueError):
    validate_descriptor(canonical)
  for field in canonical:
    missing = {key: value for key, value in canonical.items() if key != field}
    with pytest.raises(ValueError):
      validate_descriptor(missing, canonical=True)


@pytest.mark.parametrize("identifier", ["published_record", "example.value@v1"])
def test_canonical_major_only_version_compatibility(identifier):
  value = {**_local(), "id": identifier, "version": "1"}
  assert validate_descriptor(value, canonical=True) == value
  with pytest.raises(ValueError):
    validate_descriptor(value)


def test_standard_format_checkers_are_declared_runtime_dependencies():
  from jsonschema import FormatChecker

  checker = FormatChecker()
  for name in ("date-time", "duration", "hostname", "uri", "uri-reference", "uuid"):
    assert name in checker.checkers, name


def test_explicit_draft4_reference_retains_nested_id_scope():
  from ei.lib.node.models import Codec

  schema = {
    "$schema": "http://json-schema.org/draft-04/schema#",
    "id": "https://example.invalid/root",
    "definitions": {
      "Scoped": {
        "id": "nested",
        "definitions": {"Value": {"id": "value", "type": "integer"}},
        "type": "object",
        "properties": {"value": {"$ref": "value"}},
        "required": ["value"],
      }
    },
    "$ref": "nested",
  }
  codec = Codec({**_local(), "schema": schema})
  assert codec.validate({"value": 1}) == {"value": 1}
  with pytest.raises(ValueError):
    codec.validate({"value": "one"})
