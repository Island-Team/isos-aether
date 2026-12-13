"""Canonical node payload identity, offline resolution, and consumer parity."""

from __future__ import annotations

import copy
from typing import Any

import pytest
from ei.core.system.builtins import claims
from ei.lib.contracts import (
  MANIFEST,
  descriptor,
  descriptors,
  load_json,
  resolve_catalog,
  source_paths,
)
from ei.lib.node import shared_payload
from ei.node.cognition.model.model import (
  MAX_REQUEST_BYTES,
  MAX_RESULT_BYTES,
  InferenceControl,
  InferenceRequest,
  InferenceResult,
)
from ei.node.node import DATA_TYPES
from jsonschema import Draft202012Validator


def _fixture() -> tuple[dict[str, Any], dict[str, dict[str, Any]]]:
  manifest = load_json(MANIFEST)
  return manifest, {path: load_json(path) for path in source_paths(manifest)}


@pytest.mark.parametrize("conflicting", [False, True])
def test_payload_catalog_rejects_duplicate_or_conflicting_ids(
  conflicting: bool,
) -> None:
  manifest, documents = _fixture()
  duplicate = copy.deepcopy(manifest["payloads"][0])
  if conflicting:
    duplicate["descriptor"]["purpose"] = "Conflicting meaning"
  manifest["payloads"].append(duplicate)
  with pytest.raises(ValueError, match="duplicate or conflicting"):
    resolve_catalog(manifest, documents)


def test_payload_catalog_rejects_schema_id_collisions_and_wrong_binding() -> None:
  manifest, documents = _fixture()
  paths = source_paths(manifest)
  documents[paths[1]]["$id"] = documents[paths[0]]["$id"]
  with pytest.raises(ValueError, match="duplicate payload schema identity"):
    resolve_catalog(manifest, documents)
  manifest, documents = _fixture()
  manifest["payloads"][0]["descriptor"]["schema"] = manifest["payloads"][1][
    "descriptor"
  ]["schema"]
  with pytest.raises(ValueError, match="schema identity mismatch"):
    resolve_catalog(manifest, documents)


def test_payload_catalog_rejects_namespace_takeover() -> None:
  manifest, documents = _fixture()
  entry = next(entry for entry in manifest["payloads"] if entry["group"] == "inference")
  entry["owner"] = "ei"
  with pytest.raises(ValueError, match="namespace ownership"):
    resolve_catalog(manifest, documents)


@pytest.mark.parametrize(
  "reference",
  [
    "https://example.invalid/schema.json",
    "../../../../outside.json",
    "../models/not-declared.json",
    "arm_monitor_state.v0.2.schema.json",
  ],
)
def test_payload_refs_are_offline_declared_and_acyclic(reference: str) -> None:
  manifest, documents = _fixture()
  documents["foundation/schemas/node/arm_monitor_state.v0.2.schema.json"]["properties"][
    "loop"
  ] = {"$ref": reference}
  with pytest.raises(ValueError):
    resolve_catalog(manifest, documents)


def test_payload_refs_reject_excessive_depth_and_missing_local_definition() -> None:
  manifest, documents = _fixture()
  nested: dict[str, Any] = {"type": "number"}
  for _ in range(70):
    nested = {"items": nested}
  documents["foundation/schemas/node/arm_monitor_state.v0.2.schema.json"]["properties"][
    "deep"
  ] = nested
  with pytest.raises(ValueError, match="depth exceeded"):
    resolve_catalog(manifest, documents)
  manifest, documents = _fixture()
  documents["foundation/schemas/node/model_request.v0.2.schema.json"]["properties"][
    "missing"
  ] = {"$ref": "#/$defs/Missing"}
  with pytest.raises(ValueError, match="unresolved schema fragment"):
    resolve_catalog(manifest, documents)


def test_ei_consumers_use_exact_canonical_payload_descriptors() -> None:
  assert DATA_TYPES == descriptors("isolated")
  expected = descriptors("ei") + descriptors("isolated") + descriptors("model")
  expected += [
    descriptor("button_activation@v0.2"),
    descriptor("arm_monitor_state@v0.2"),
    descriptor("image_frame@v0.2"),
    descriptor("robot_snapshot@v0.1"),
    descriptor("robot_command@v0.2"),
  ]
  # Generated node declarations can discover shared types in a different order.
  # Their identities and complete canonical descriptors must remain exact.
  assert sorted(claims()[1], key=lambda item: item["id"]) == sorted(
    expected, key=lambda item: item["id"]
  )
  snapshot = descriptors("isolated")
  snapshot[0]["schema"]["required"].clear()
  assert descriptors("isolated")[0]["schema"]["required"]


@pytest.mark.parametrize(
  "identifier,model",
  [
    ("model_request@v0.2", InferenceRequest),
    ("model_control@v0.2", InferenceControl),
    ("model_result@v0.2", InferenceResult),
  ],
)
def test_model_runtime_dtos_match_the_canonical_public_schema(
  identifier, model
) -> None:
  assert descriptor(identifier)["schema"] == model.model_json_schema()


def test_canonical_payload_rejects_malformed_data_and_all_schemas_validate() -> None:
  schema = descriptor("normalized_axes_command@v0.2")["schema"]
  validator = Draft202012Validator(schema)
  assert validator.is_valid({"axes": {"steer": 0.5}, "lease_ms": 100})
  for invalid in (
    {"axes": {"steer": 2}, "lease_ms": 100},
    {"axes": {"steer": 0.5}, "lease_ms": 1001},
    {"axes": [], "lease_ms": 100},
  ):
    assert not validator.is_valid(invalid)
  manifest, documents = _fixture()
  for entry in resolve_catalog(manifest, documents):
    Draft202012Validator.check_schema(entry["descriptor"]["schema"])


def test_model_runtime_byte_limits_come_from_canonical_descriptors() -> None:
  assert MAX_REQUEST_BYTES == descriptor("model_request@v0.2")["max_payload_bytes"]
  assert MAX_RESULT_BYTES == descriptor("model_result@v0.2")["max_payload_bytes"]


def test_generic_descriptor_constructor_retains_custom_identity_compatibility() -> None:
  from ei.core.system.node_catalog import data_type

  value = data_type("custom_payload@v0.2", "Custom purpose")
  assert value == {
    "id": "custom_payload@v0.2",
    "version": "0.2",
    "codec": "json_v1",
    "media_type": "application/json",
    "max_payload_bytes": 65536,
    "purpose": "Custom purpose",
    "schema": {"type": "object"},
  }


@pytest.mark.parametrize("keyword", ["$dynamicRef", "$recursiveRef"])
def test_payload_loader_rejects_unsupported_dynamic_reference_forms(
  keyword: str,
) -> None:
  manifest, documents = _fixture()
  documents["foundation/schemas/node/arm_monitor_state.v0.2.schema.json"]["properties"][
    "escape"
  ] = {
    keyword: "https://example.invalid/remote",
  }
  with pytest.raises(ValueError, match="references are unsupported"):
    resolve_catalog(manifest, documents)


def test_schema_literals_remain_opaque_even_when_they_contain_reference_keywords() -> (
  None
):
  manifest, documents = _fixture()
  literal = {
    "$id": "payload-value",
    "$schema": "literal-schema",
    "$defs": {"x": 1},
    "$ref": "https://example.invalid/literal",
    "$dynamicRef": "literal",
  }
  literal_schema = {
    "const": literal,
    "default": literal,
    "examples": [literal],
    "enum": [literal],
  }
  documents["foundation/schemas/node/arm_monitor_state.v0.2.schema.json"]["properties"][
    "literal"
  ] = literal_schema
  result = resolve_catalog(manifest, documents)
  arm = next(
    entry for entry in result if entry["descriptor"]["id"] == "arm_monitor_state@v0.2"
  )
  assert arm["descriptor"]["schema"]["properties"]["literal"] == literal_schema


@pytest.mark.parametrize("target", ["not-a-schema", [True, False]])
def test_schema_reference_targets_must_be_schema_objects_or_booleans(target) -> None:
  manifest, documents = _fixture()
  document = documents["foundation/schemas/node/arm_monitor_state.v0.2.schema.json"]
  document["literal_target"] = target
  document["properties"]["escape"] = {"$ref": "#/literal_target"}
  with pytest.raises(TypeError, match="object or boolean"):
    resolve_catalog(manifest, documents)


@pytest.mark.parametrize("levels,description_size", [(18, 0), (7, 80_000)])
def test_reference_dag_expansion_is_bounded_by_nodes_and_bytes(
  levels, description_size
) -> None:
  manifest, documents = _fixture()
  document = documents["foundation/schemas/node/arm_monitor_state.v0.2.schema.json"]
  definitions = {"n0": {"type": "string", "description": "x" * description_size}}
  for index in range(1, levels + 1):
    reference = {"$ref": f"#/$defs/n{index - 1}"}
    definitions[f"n{index}"] = {"anyOf": [reference, reference]}
  document["$defs"] = definitions
  document["properties"]["escape"] = {"$ref": f"#/$defs/n{levels}"}
  with pytest.raises(ValueError, match="expansion budget exceeded"):
    resolve_catalog(manifest, documents)


def test_string_payload_is_a_bounded_json_scalar():
  codec = shared_payload("string@v0.1")
  assert codec.encode("  你好！\n") == "  你好！\n"
  assert codec.validate("x" * 16384) == "x" * 16384
  for invalid in ({"text": "message"}, None, 42, "", "x" * 16385, "🦾" * 16384):
    with pytest.raises(ValueError):
      codec.validate(invalid)
  with pytest.raises(TypeError):
    shared_payload("text_message@v0.1").validate("hello")
