"""Streaming correctness and bounded-lifetime smoke gates."""

import pytest
from tests.ei.benchmarks.streaming import run_stream, workload


@pytest.mark.parametrize(
  "name,size",
  [("control", 48), ("tensor", 4194304), ("cloud", 1600000), ("image", 6220800)],
)
def test_workload_layout(name: str, size: int) -> None:
  payload, rate, _ = workload(name)
  assert len(payload) == size
  assert rate > 0


@pytest.mark.parametrize("method", ["socket", "shared"])
def test_pipelined_stream_identity_and_shutdown(method: str) -> None:
  result = run_stream("tensor", method, 0.1, rate=30)
  assert result["receiver_completed"] == 3
  assert result["sender"]["failed"] == 0
  assert result["max_inflight"] <= 3


@pytest.mark.parametrize("method", ["socket", "shared"])
@pytest.mark.parametrize("slots", [1, 3])
def test_slow_receiver_bounds_and_latest_replacement(method: str, slots: int) -> None:
  result = run_stream("control", method, 0.1, rate=1000, delay_s=0.005, slots=slots)
  assert result["sender"]["replaced_latest"] > 0
  assert result["receiver_completed"] + result["sender"]["replaced_latest"] == 100
  assert result["max_inflight"] <= slots
  assert result["sender"]["pending_after_stop"] == 0
