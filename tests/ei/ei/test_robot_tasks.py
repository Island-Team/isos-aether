"""Mission motion evidence checks."""

from __future__ import annotations

import copy

import pytest
from ei.node.cognition.model.decision import (
  EvidenceCheck,
  changed_evidence,
  checks_match,
  same_measurements,
)
from pydantic import ValidationError
from tests.ei.ei.system2_fixtures import snapshot


def test_numeric_evidence_does_not_accept_boolean_values():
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
