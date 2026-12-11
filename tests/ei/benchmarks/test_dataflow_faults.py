"""Fault smoke through a real EI owner and its external package process.

EOS-shaped inputs use the production framed data lane. The fixture covers EI
admission and external package delivery.
"""

from __future__ import annotations

import time
from pathlib import Path

import pytest
from isos_foundation.transport import ProtocolError
from isos_foundation.transport._contract import INPUT_LIMIT
from tests.ei.benchmarks.context_fixture import (
  ContextOwner,
  add_context_consumers,
  control,
  iter_receipts,
)

SOURCE = "eos/pool/custom/source0"
TARGET = "ei/bridge/bench/input_0_0"


@pytest.fixture
def live_owner(tmp_path: Path):
  graph = {"nodes": {}}
  packages = add_context_consumers(graph, [(SOURCE, "data")], tmp_path)
  owner = ContextOwner(tmp_path)
  owner.start()
  try:
    owner.start_run(graph, packages, "fault-smoke", "a" * 64)
    yield owner
  finally:
    owner.close()


def _input(owner: ContextOwner, sequence: int) -> dict:
  return {
    "schema_version": 1,
    "core": "ei",
    "op": "input",
    "run_id": owner.run_id,
    "revision": owner.revision,
    "node": TARGET,
    "port": "sample",
    "source_node": SOURCE,
    "source_port": "data",
    "payload": {
      "sentinel": "isos-bench-v1",
      "sample": {
        "clock": "monotonic",
        "sequence": sequence,
        "source_time_ns": time.monotonic_ns(),
        "frame_id": "source0",
      },
      "source_unix_ns": time.time_ns(),
      "workload": "fault-smoke",
      "data": {"joint": 0.1},
      "padding": "",
    },
  }


def test_package_rejects_stale_replayed_and_malformed_evidence(live_owner):
  owner = live_owner
  with owner.data_channel() as channel:
    assert owner.send_data(channel, _input(owner, 1))[0] == 200
    for sequence in [1, 0]:
      status, reply = owner.send_data(channel, _input(owner, sequence))
      assert status == 503 and reply["error"] == "node_input_failed"
    stale = _input(owner, 2)
    stale["payload"]["source_unix_ns"] -= 120_000_000_000
    assert owner.send_data(channel, stale)[0] == 503
    malformed = _input(owner, 2)
    malformed["payload"]["sentinel"] = "invalid"
    assert owner.send_data(channel, malformed)[0] == 503
    foreign_clock = _input(owner, 2)
    foreign_clock["payload"]["sample"]["clock"] = "simulation"
    assert owner.send_data(channel, foreign_clock)[0] == 503
    # A rejected input cannot advance the accepted sequence cursor.
    assert owner.send_data(channel, _input(owner, 2))[0] == 200
  owner.stop()
  rows = list(iter_receipts(owner.directory))
  assert [row["sequence"] for row in rows] == [1, 2]
  assert all("context_monotonic_ns" in row for row in rows[:1])


def test_owner_fences_identity_source_and_after_stop(live_owner):
  owner = live_owner
  good = _input(owner, 1)
  with owner.data_channel() as channel:
    for field, value in [("run_id", "wrong-run"), ("revision", "b" * 64)]:
      request = {**good, field: value}
      status, reply = owner.send_data(channel, request)
      assert status == 400 and reply["error"] == "invalid_envelope"
    for field, value in [
      ("source_node", "eos/pool/custom/foreign"),
      ("source_port", "foreign"),
      ("port", "foreign"),
    ]:
      status, reply = owner.send_data(channel, {**good, field: value})
      assert status == 422 and reply["error"] == "node_input_route_unavailable"
    assert owner.send_data(channel, good)[0] == 200
  stopped = owner.stop()
  assert stopped["terminal"]["worker_exited"]
  before = list(iter_receipts(owner.directory))
  with pytest.raises((EOFError, OSError, ProtocolError)):
    owner.data_channel()
  assert list(iter_receipts(owner.directory)) == before


def test_retired_http_input_and_payload_shape_rejection(live_owner):
  owner = live_owner
  request = _input(owner, 1)
  assert control(owner.path, "input", request) == (404, {"error": "not_found"})
  with owner.data_channel() as channel:
    status, reply = owner.send_data(channel, {**request, "payload": []})
    assert status == 400 and reply["error"] == "invalid_node_input"
    assert owner.send_data(channel, request)[0] == 200
  owner.stop()
  assert len(list(iter_receipts(owner.directory))) == 1


def test_negotiated_bridge_rejects_oversize_and_fences_stop(live_owner):
  owner = live_owner
  channel = owner.data_channel()
  identity = {"run_id": owner.run_id, "revision": owner.revision}
  try:
    assert owner.send_data(channel, _input(owner, 1))[0] == 200
    # The negotiated lane's receiver quota includes the owner-input envelope.
    with (
      pytest.raises((EOFError, OSError, ProtocolError)),
      channel.request(identity, b"x" * (INPUT_LIMIT + 1)),
    ):
      pytest.fail("oversized bridge request was accepted")
  finally:
    channel.close()
  # Receiver isolates the failed connection; a new session still works.
  channel = owner.data_channel()
  channel.close()
  owner.stop()
  with pytest.raises((EOFError, OSError, ProtocolError)):
    owner.data_channel()
  assert len(list(iter_receipts(owner.directory))) == 1
