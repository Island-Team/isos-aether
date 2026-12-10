"""Fault smoke through a real EI owner and its external package process.

EOS-shaped inputs use the production HTTP ingress. This does not qualify EOS
hardware routing or missing public package-to-built-in graph routes.
"""

from __future__ import annotations

import copy
import json
import os
import socket
import time
from pathlib import Path

import pytest
from ei.core.system.setup import MAX_SETUP_INPUT_BYTES
from isos_foundation.transport import Channel, Kind, ProtocolError
from isos_foundation.transport._contract import (
  CONTRACT_DIGEST,
  INPUT_LIMIT,
  SESSION_VERSION,
)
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
  assert control(owner.path, "input", _input(owner, 1))[0] == 200
  for sequence in [1, 0]:
    status, reply = control(owner.path, "input", _input(owner, sequence))
    assert status == 503 and reply["error"] == "node_input_failed"
  stale = _input(owner, 2)
  stale["payload"]["source_unix_ns"] -= 120_000_000_000
  assert control(owner.path, "input", stale)[0] == 503
  malformed = _input(owner, 2)
  malformed["payload"]["sentinel"] = "invalid"
  assert control(owner.path, "input", malformed)[0] == 503
  foreign_clock = _input(owner, 2)
  foreign_clock["payload"]["sample"]["clock"] = "simulation"
  assert control(owner.path, "input", foreign_clock)[0] == 503
  # A rejected input cannot advance the accepted sequence cursor.
  assert control(owner.path, "input", _input(owner, 2))[0] == 200
  owner.stop()
  rows = list(iter_receipts(owner.directory))
  assert [row["sequence"] for row in rows] == [1, 2]
  assert all("context_monotonic_ns" in row for row in rows[:1])


def test_owner_fences_identity_source_and_after_stop(live_owner):
  owner = live_owner
  good = _input(owner, 1)
  for field, value in [("run_id", "wrong-run"), ("revision", "b" * 64)]:
    request = {**good, field: value}
    status, reply = control(owner.path, "input", request)
    assert status == 409 and reply["error"] == "run_identity_mismatch"
  for field, value in [
    ("source_node", "eos/pool/custom/foreign"),
    ("source_port", "foreign"),
    ("port", "foreign"),
  ]:
    status, reply = control(owner.path, "input", {**good, field: value})
    assert status == 422 and reply["error"] == "node_input_route_unavailable"
  assert control(owner.path, "input", good)[0] == 200
  stopped = owner.stop()
  assert stopped["terminal"]["worker_exited"]
  before = list(iter_receipts(owner.directory))
  status, reply = control(owner.path, "input", _input(owner, 2))
  assert status == 409 and reply["error"] == "run_identity_mismatch"
  assert list(iter_receipts(owner.directory)) == before


def test_http_oversize_and_payload_shape_rejection(live_owner):
  owner = live_owner
  wrong_shape = copy.deepcopy(_input(owner, 1))
  wrong_shape["payload"] = []
  assert control(owner.path, "input", wrong_shape)[0] == 400
  # The production HTTP parser rejects the declared length before reading a body.
  with socket.socket(socket.AF_UNIX) as peer:
    peer.settimeout(5)
    peer.connect(str(owner.path))
    peer.sendall(
      f"POST /v1/input HTTP/1.1\r\nHost: owner\r\nContent-Length: {MAX_SETUP_INPUT_BYTES + 1}\r\n\r\n".encode()
    )
    response = bytearray()
    while block := peer.recv(4096):
      response.extend(block)
  header, body = response.split(b"\r\n\r\n", 1)
  assert header.split()[1] == b"413"
  assert json.loads(body)["error"] == "request_too_large"
  # Oversize and malformed submissions leave the valid route usable.
  assert control(owner.path, "input", _input(owner, 1))[0] == 200
  owner.stop()
  assert len(list(iter_receipts(owner.directory))) == 1


def _bridge(owner: ContextOwner) -> Channel:
  connection = socket.socket(socket.AF_UNIX)
  connection.settimeout(5)
  connection.connect(str(owner.path) + ".bridge")
  channel = Channel(connection, expected_uid=os.getuid(), frame_timeout=5)
  try:
    with channel.handshake(
      {
        "schema_version": SESSION_VERSION,
        "contract_digest": CONTRACT_DIGEST,
        "core": "eos",
        "receiver": "ei",
        "run_id": owner.run_id,
        "revision": owner.revision,
      }
    ) as response:
      assert response.kind == Kind.ACK
  except BaseException:
    channel.close()
    raise
  return channel


def test_negotiated_bridge_rejects_oversize_and_fences_stop(live_owner):
  owner = live_owner
  channel = _bridge(owner)
  identity = {"run_id": owner.run_id, "revision": owner.revision}
  try:
    with channel.request(identity, json.dumps(_input(owner, 1)).encode()) as response:
      assert response.kind == Kind.ACK
      assert response.metadata_object()["status"] == 200
    # The negotiated lane's receiver quota includes the owner-input envelope.
    with (
      pytest.raises((EOFError, OSError, ProtocolError)),
      channel.request(identity, b"x" * (INPUT_LIMIT + 1)),
    ):
      pytest.fail("oversized bridge request was accepted")
  finally:
    channel.close()
  # Receiver isolates the failed connection; a new session still works.
  channel = _bridge(owner)
  channel.close()
  owner.stop()
  with pytest.raises((EOFError, OSError, ProtocolError)):
    _bridge(owner)
  assert len(list(iter_receipts(owner.directory))) == 1
