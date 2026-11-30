"""Shipped Bridge/Mission nodes use SDK admission, ownership and Stop fences."""

from datetime import UTC, datetime, timedelta

import pytest
from ei.lib.node import Reject, compile_node, start
from ei.lib.node.models import json_bytes
from ei.node.bridge.input.arm_status import ArmStatusInput
from ei.node.bridge.input.trigger import Trigger
from ei.node.bridge.link.gateway import Gateway
from ei.node.bridge.monitor.arm_status import ArmStatusMonitor
from ei.node.bridge.monitor.health import HealthMonitor
from ei.node.bridge.output.forwarder import Forwarder
from ei.node.mission.queue.priority import PriorityQueue


@pytest.mark.parametrize("cls", [Trigger, Forwarder])
def test_activation_nodes_validate_forward_and_stop(cls):
  outputs = []
  value = {"event_id": "activation-1", "kind": "activate"}
  owner = start(cls, emit=outputs.append)
  with pytest.raises(ValueError):
    owner.input({"port": "activation", "payload": {**value, "kind": "move"}})
  assert owner.ready()
  owner.input({"port": "activation", "payload": value})
  assert outputs == [{"port": "activation", "payload": value}]
  owner.stop()
  with pytest.raises(Reject):
    owner.input({"port": "activation", "payload": value})


@pytest.mark.parametrize("cls", [ArmStatusInput, ArmStatusMonitor])
def test_arm_nodes_validate_forward_and_stop(cls):
  value = {
    "run_id": "arm-test",
    "revision": "a" * 64,
    "source_node": "eos/hardware/mock/arm",
    "sequence": 1,
    "sampled_at_monotonic_ns": 0,
    "joint_names": [f"joint{i}" for i in range(6)],
    "joint_positions_rad": [0.0] * 6,
    "state": "ready",
    "reason_code": None,
  }
  outputs = []
  owner = start(cls, emit=outputs.append)
  with pytest.raises(ValueError):
    owner.input(
      {"port": "observation", "payload": {**value, "joint_positions_rad": []}}
    )
  assert owner.ready()
  owner.input({"port": "observation", "payload": value})
  assert outputs == [{"port": "observation", "payload": value}]
  owner.stop()
  assert not owner.ready()


def test_gateway_owner_ingress_is_hidden_and_rejections_are_recoverable():
  spec = compile_node(Gateway).definition()
  assert spec.input_names() == set()
  assert [port["name"] for port in spec.catalog()["inputs"]] == ["proposal", "gateway"]
  outputs = []
  owner = start(Gateway, emit=outputs.append, run_id="gateway-test")
  record = {
    "owner": "eos",
    "run_id": "gateway-test",
    "source_time": datetime.now(UTC).isoformat(),
  }
  for invalid in (
    {**record, "owner": "ei"},
    {**record, "run_id": "old"},
    {**record, "source_time": datetime.now(UTC).replace(tzinfo=None).isoformat()},
    {**record, "source_time": (datetime.now(UTC) - timedelta(seconds=301)).isoformat()},
    {**record, "source_time": (datetime.now(UTC) + timedelta(seconds=3)).isoformat()},
    {**record, "source_time": "invalid"},
  ):
    with pytest.raises(Reject):
      owner.input({"port": "resource", "payload": invalid})
    assert owner.ready()
  for port in ("resource", "health", "result"):
    owner.input({"port": port, "payload": record})
  assert outputs == [
    {"port": port, "payload": record} for port in ("resource", "health", "result")
  ]
  owner.stop()
  with pytest.raises(Reject):
    owner.input({"port": "health", "payload": record})


def test_health_monitor_and_downstream_failure_use_sdk_lifecycle():
  outputs = []
  owner = start(HealthMonitor, emit=outputs.append)
  try:
    owner.input({"port": "health", "payload": {"state": "degraded"}})
    assert outputs == [
      {"port": "status", "payload": {"health": "ok", "detail": {"state": "degraded"}}}
    ]

  finally:
    owner.stop()

  def fail(_):
    raise OSError("downstream unavailable")

  owner = start(HealthMonitor, emit=fail)
  with pytest.raises(OSError):
    owner.input({"port": "health", "payload": {}})
  assert not owner.ready()
  owner.stop()


def test_health_monitor_can_wrap_maximum_admitted_health_payload():
  spec = compile_node(HealthMonitor)
  limit = spec.inputs["health"].codec.descriptor["max_payload_bytes"]
  value = {"padding": "x" * (limit - len(json_bytes({"padding": ""})))}
  assert len(json_bytes(value)) == limit
  outputs = []
  owner = start(HealthMonitor, emit=outputs.append)
  try:
    owner.input({"port": "health", "payload": value})
    assert owner.ready()
    assert outputs == [{"port": "status", "payload": {"health": "ok", "detail": value}}]
  finally:
    owner.stop()


def test_queue_priority_ties_capacity_results_and_stop():
  assert compile_node(PriorityQueue).definition().input_names() == {"result"}
  outputs = []
  owner = start(PriorityQueue, emit=outputs.append)
  for index in range(8):
    owner.input(
      {
        "port": "intent",
        "payload": {
          "mission_id": str(index),
          "text": "inspect",
          "priority": index // 2,
        },
      }
    )
  assert [item["payload"]["mission_id"] for item in outputs] == ["0", "2", "4", "6"]
  for invalid in (
    {"mission_id": "0", "text": "repeat"},
    {"mission_id": "overflow", "text": "overflow"},
    {"mission_id": "bad", "text": "bad", "priority": True},
  ):
    with pytest.raises(Reject):
      owner.input({"port": "intent", "payload": invalid})
    assert owner.ready()
  for invalid in (
    {"mission_id": "missing", "state": "completed"},
    {"mission_id": "6", "state": "pending"},
    {"mission_id": "6", "state": []},
  ):
    with pytest.raises(Reject):
      owner.input({"port": "result", "payload": invalid})
  owner.input({"port": "result", "payload": {"mission_id": "6", "state": "completed"}})
  assert outputs[-2:] == [
    {"port": "lifecycle", "payload": {"mission_id": "6", "state": "completed"}},
    {
      "port": "selected",
      "payload": {"mission_id": "7", "text": "inspect", "priority": 3},
    },
  ]
  owner.stop()
  assert not owner.ready()
  with pytest.raises(Reject):
    owner.input({"port": "intent", "payload": {"mission_id": "new", "text": "later"}})
