"""Declaration extension rejection is independent of worker implementation."""

import copy

import pytest
from ei.core.system.extensions import validate_extensions


def declaration():
  return {
    "settings": [{"name": "text", "data_type": "string", "default": "你好"}],
    "extensions": [
      {
        "id": "isos.node.string_constraints",
        "version": "1",
        "kind": "validation",
        "required": True,
        "config": {"settings": {"text": {"min_length": 2, "max_length": 2}}},
      }
    ],
  }


def test_unicode_default_and_effective_value_are_checked():
  node = declaration()
  validate_extensions(node, {"text": "🙂好"})
  with pytest.raises(ValueError):
    validate_extensions(node, {"text": "x"})
  node["settings"][0]["default"] = "long"
  with pytest.raises(ValueError):
    validate_extensions(node)


@pytest.mark.parametrize(
  "change",
  [{"version": "2"}, {"required": False}, {"kind": "presentation"}, {"extra": True}],
)
def test_known_extension_cannot_be_downgraded(change):
  node = declaration()
  node["extensions"][0].update(change)
  with pytest.raises(ValueError):
    validate_extensions(node)


def test_unknown_optional_metadata_is_preserved_and_required_rejected():
  node = declaration()
  node["extensions"][0] = {
    "id": "vendor.future",
    "version": "99",
    "kind": "presentation",
    "required": False,
    "config": {"future": [1, 2]},
  }
  original = copy.deepcopy(node)
  validate_extensions(node)
  assert node == original
  node["extensions"][0]["required"] = True
  with pytest.raises(ValueError):
    validate_extensions(node)
  validate_extensions({})


def test_presentation_rejects_choice_and_unknown_field_conflicts():
  node = declaration()
  node["extensions"][0] = {
    "id": "isos.node.presentation",
    "version": "1",
    "kind": "presentation",
    "required": False,
    "config": {"settings": {"text": {"widget": "multiline", "rows": 4}}},
  }
  validate_extensions(node)
  node["settings"][0]["choices"] = ["你好"]
  with pytest.raises(ValueError):
    validate_extensions(node)
  node["settings"][0].pop("choices")
  node["extensions"][0]["config"]["settings"]["text"]["extra"] = True
  with pytest.raises(ValueError):
    validate_extensions(node)


def test_shared_extension_vectors():
  import json
  from pathlib import Path

  cases = json.loads(
    (
      Path(__file__).resolve().parents[3] / "tests/fixtures/node_extensions/cases.json"
    ).read_text()
  )
  for case in cases:
    try:
      validate_extensions(case["definition"], case["values"])
      accepted = True
    except (ValueError, TypeError, KeyError):
      accepted = False
    assert accepted == case["valid"], case["name"]
