"""EI operator model evolution is fenced by the reviewed schema digests."""

from __future__ import annotations

import json

import pytest
from scripts.ei import check_northbound_schemas as northbound


def test_locked_operator_models_and_generated_output_match(tmp_path, monkeypatch):
  documents = northbound.schemas()
  assert documents.keys() == json.loads(northbound.LOCK.read_text()).keys()
  monkeypatch.setattr(
    "sys.argv", ["check_northbound_schemas.py", "--output", str(tmp_path)]
  )
  northbound.main()
  assert {path.name for path in tmp_path.glob("*.json")} == documents.keys()
  for name, schema in documents.items():
    assert json.loads((tmp_path / name).read_text()) == schema


def test_rejects_drift_in_a_published_operator_model():
  documents = northbound.schemas()
  lock = json.loads(northbound.LOCK.read_text())
  name = "chat_ChatAck.v1.json"
  documents[name]["properties"]["ok"]["const"] = False
  with pytest.raises(ValueError, match=name):
    northbound.verify(documents, lock)
