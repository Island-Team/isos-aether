"""Model decision admission, evidence checks and graph wiring."""

from __future__ import annotations

import copy
import json

import pytest
from ei.node.cognition.model.compact import render
from ei.node.cognition.model.decision import (
  EvidenceCheck,
  changed_evidence,
  checks_match,
  parse_decision,
  same_measurements,
)
from pydantic import ValidationError
from tests.ei.ei.system2_fixtures import decision, snapshot


def test_strict_task_answer_rejects_stale_identity_extra_keys_and_mixed_clarification():
  value = decision("r", "s")
  assert parse_decision(render(value), "r", "s").kind == "plan"
  for changed in (
    {**value, "request_id": "old"},
    {**value, "protocol": "robot_task/1"},
    {**value, "extra": True},
    {**value, "kind": "clarify"},
    {**value, "kind": "wait", "actions": [], "wait_seconds": 1},
    {**value, "wait_seconds": 1},
  ):
    with pytest.raises(ValueError):
      parse_decision(render(changed), "r", "s")
  with pytest.raises(ValueError):
    parse_decision('{"request_id":"r","request_id":"r"}', "r", "s")
  with pytest.raises(ValidationError):
    EvidenceCheck(member_id="lift", pointer="/position_m", operation="near", value=True)


def test_new_aggregate_snapshot_is_not_fresh_source_evidence():
  old = snapshot()
  new = copy.deepcopy(old)
  new["snapshot_id"] = "new-aggregate"
  checks = [
    EvidenceCheck(member_id="lift", pointer="/position_m", operation="near", value=0.0)
  ]
  assert checks_match(new, checks)
  assert not changed_evidence(old, new, checks)
  new["members"][0]["cursor"]["sequence"] = 1
  assert changed_evidence(old, new, checks)
  new["members"][0]["source_node"] = "other"
  assert not changed_evidence(old, new, checks)


def test_system2_demo_uses_admitted_forward_only_routes():
  from pathlib import Path

  from ei.core.system.setup import _validate_ei_graph

  root = Path(__file__).resolve().parents[3]
  saved = json.loads((root / "config/graph-pool/demo-mujoco.nodes.json").read_text())
  nodes = saved["nodes"]
  context = "ei/cognition/context/environment"
  assert set(nodes[context]["inputs"]) == {"snapshot", "image", "hear_text"}
  assert nodes["ei/mission/decision/system2"]["inputs"]["result"] == {
    "node": "ei/cognition/model/llama",
    "output": "result",
  }
  assert nodes["ei/mission/command/execute"]["inputs"]["result"] == {
    "node": "ei/cognition/model/llama",
    "output": "decision",
  }
  layers = {}
  for path, node in nodes.items():
    if not path.startswith("ei/"):
      continue
    _, layer, group, name = path.split("/")
    layers.setdefault(layer, {"groups": {}})["groups"].setdefault(group, {"nodes": {}})[
      "nodes"
    ][name] = node
  _validate_ei_graph({"version": "0.2.1", "cores": {"ei": {"layers": layers}}})


@pytest.mark.parametrize("operation", ["at_least", "at_most"])
def test_threshold_baseline_allows_roundoff_but_fences_motion_and_crossings(operation):
  def measured(value):
    return {"members": [{"id": "hand", "payload": {"value": value}}]}

  check = EvidenceCheck(
    member_id="hand", pointer="/value", operation=operation, value=88
  )
  initial = measured(0.3666876773804)
  assert same_measurements(initial, measured(0.36668767738042), [check])
  assert not same_measurements(initial, measured(0.367), [check])
  assert not same_measurements(
    measured(87.99999999999999), measured(88.00000000000001), [check]
  )
  assert not checks_match(
    measured(87.99999999999999),
    [check.model_copy(update={"operation": "at_least"})],
  )
