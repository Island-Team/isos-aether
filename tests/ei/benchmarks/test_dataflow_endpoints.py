"""Real package fixture endpoints separate admission/render/compiler costs."""

from __future__ import annotations

import json
import time

import pytest
from tests.ei.benchmarks.context_fixture import (
  ContextOwner,
  add_context_consumers,
  iter_receipts,
)


@pytest.mark.parametrize("endpoint", ["admission", "part", "context"])
def test_package_endpoint_has_only_completed_stage_timestamps(tmp_path, endpoint):
  graph = {"nodes": {}}
  source = "eos/pool/custom/export0"
  packages = add_context_consumers(
    graph, [(source, "data")], tmp_path, endpoint=endpoint
  )
  owner = ContextOwner(tmp_path)
  owner.start()
  try:
    owner.start_run(graph, packages, "endpoint-test", "a" * 64)
    request = {
      "schema_version": 1,
      "core": "ei",
      "op": "input",
      "run_id": owner.run_id,
      "revision": owner.revision,
      "node": "ei/bridge/bench/input_0_0",
      "port": "sample",
      "source_node": source,
      "source_port": "data",
      "payload": {
        "sentinel": "isos-bench-v1",
        "sample": {
          "clock": "monotonic",
          "sequence": 1,
          "source_time_ns": time.monotonic_ns(),
          "frame_id": "source0",
        },
        "source_unix_ns": time.time_ns(),
        "workload": "joint",
        "data": {"position_rad": [0.25]},
        "padding": "",
      },
    }
    with owner.data_channel() as channel:
      assert owner.send_data(channel, request)[0] == 200
    owner.stop()
    rows = list(iter_receipts(tmp_path))
    assert len(rows) == 1
    row = rows[0]
    assert row["endpoint"] == endpoint
    assert "admitted_monotonic_ns" in row
    assert ("part_monotonic_ns" in row) == (endpoint in {"part", "context"})
    assert ("context_monotonic_ns" in row) == (endpoint == "context")
    summary = json.loads((tmp_path / "receipts-0-0.summary.json").read_text())
    assert summary["compiled"] == (1 if endpoint == "context" else 0)
    assert summary["errors"] == 0
  finally:
    owner.close()
