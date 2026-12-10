"""Correctness smoke for native EOS writer/pool boundaries, without timing gates.

The owner and worker must already be built. Setting EOS_EI_BENCH_BIN_DIR makes
missing binaries an error; an ordinary Python-only test run may skip this suite.
"""

from __future__ import annotations

import os
import shutil
import tempfile
import time
from collections.abc import Callable, Iterator
from pathlib import Path
from typing import Any

import pytest
from tests.ei.benchmarks.eos_fixture import REPO, EosFixture, control, digest


@pytest.fixture
def eos_factory() -> Iterator[Callable[..., EosFixture]]:
  configured = os.environ.get("EOS_EI_BENCH_BIN_DIR")
  binary_dir = Path(configured).resolve() if configured else REPO / "target/debug"
  missing = [
    name
    for name in ("aether-profile", "aether-runtime")
    if not (binary_dir / name).is_file()
  ]
  if missing:
    message = f"build EOS owner/worker first; missing in {binary_dir}: {missing}"
    if configured:
      pytest.fail(message)
    pytest.skip(message)
  if shutil.which("cc") is None:
    if configured:
      pytest.fail("EOS_EI_BENCH_BIN_DIR qualification requires a C compiler")
    pytest.skip("native hardware fixture requires cc")
  fixtures: list[EosFixture] = []
  with tempfile.TemporaryDirectory(prefix="eos-ei-fault-") as directory:

    def make(**kwargs: Any) -> EosFixture:
      fixture = EosFixture(Path(directory) / str(len(fixtures)), binary_dir, **kwargs)
      fixtures.append(fixture)
      return fixture

    try:
      yield make
    finally:
      for fixture in fixtures:
        fixture.close()


def _graph(fixture: EosFixture) -> dict[str, Any]:
  graph: dict[str, Any] = {
    "version": "0.2.1",
    "robot": {"id": "bench", "name": "Benchmark fault fixture"},
  }
  fixture.add_to_graph(graph)
  return graph


def _start(fixture: EosFixture, graph: dict[str, Any]) -> dict[str, Any]:
  return fixture.start(
    graph, "fault-run-1", "a" * 64, fixture.root / "unused-ei.sock", []
  )


def _read_request(fixture: EosFixture) -> dict[str, Any]:
  return {
    "schema_version": 1,
    "core": "eos",
    "op": "pool_read",
    "run_id": fixture.run_id,
    "revision": fixture.revision,
    "node": "eos/pool/custom/export0",
    "resource": "data",
    "method": "latest",
  }


def _read(fixture: EosFixture) -> dict[str, Any]:
  return control(fixture.socket, "pool_read", _read_request(fixture))


def _eventually(
  check: Callable[[], dict[str, Any]], predicate: Callable[[dict[str, Any]], bool]
) -> dict[str, Any]:
  deadline = time.monotonic() + 10
  while True:
    reply = check()
    if predicate(reply):
      return reply
    assert time.monotonic() < deadline, reply
    time.sleep(0.01)


def _observe(fixture: EosFixture) -> dict[str, Any]:
  return control(
    fixture.socket,
    "observe",
    {
      "schema_version": 1,
      "core": "eos",
      "op": "observe",
      "run_id": fixture.run_id,
      "revision": fixture.revision,
      "node": "eos/hardware/bench/source0",
    },
  )


def test_eos_run_rejects_insufficient_pool_budget(eos_factory):
  fixture = eos_factory(budget_bytes=1)
  reply = _start(fixture, _graph(fixture))
  assert reply["ok"] is False, reply
  assert reply["error"] == "invalid_eos_graph", reply
  assert _read(fixture)["ok"] is False


def test_eos_pool_rejects_oversize_publication_without_readable_sample(eos_factory):
  fixture = eos_factory(payload_bytes=4096, max_sample_bytes=512)
  assert _start(fixture, _graph(fixture))["ok"] is True
  fixture.enable()
  observed = _observe(fixture)
  assert observed["ok"] is False, observed
  assert _read(fixture)["ok"] is False
  metrics = fixture.metrics()
  assert metrics["ok"] is True
  # The upstream hardware pool can publish before the writer rejects its own
  # smaller output bound. The exported resource must remain unreadable.
  assert metrics["metrics"]["rejected"] > 0, metrics
  assert fixture.stop()["state"] == "stopped"
  assert _read(fixture)["ok"] is False


def test_eos_source_failure_invalidates_sample_and_stop_fences_read(eos_factory):
  fixture = eos_factory()
  assert _start(fixture, _graph(fixture))["ok"] is True
  fixture.enable()
  good = _eventually(lambda: _read(fixture), lambda reply: reply.get("ok") is True)
  assert good["sample"]["payload"]["sentinel"] == "isos-bench-v1"
  assert good["sample"]["type_id"] == "eos.bench.sample@v0.2"
  fixture.fail()
  assert _observe(fixture)["ok"] is False
  assert _read(fixture)["ok"] is False
  assert fixture.stop()["state"] == "stopped"
  assert _read(fixture)["ok"] is False
  reports = fixture.reports()
  assert reports["source0"]["successful"] > 0
  assert _observe(fixture)["ok"] is False
  assert fixture.reports() == reports


def test_eos_same_owner_restart_recovers_and_fences_run_and_cursor(eos_factory):
  fixture = eos_factory()
  graph = _graph(fixture)
  assert _start(fixture, graph)["ok"] is True
  fixture.enable()
  first = _eventually(lambda: _read(fixture), lambda reply: reply.get("ok") is True)
  old_request = _read_request(fixture)
  for patch in ({"run_id": "wrong-run"}, {"revision": "b" * 64}):
    assert control(fixture.socket, "pool_read", {**old_request, **patch})["ok"] is False
  assert fixture.stop()["state"] == "stopped"
  assert control(fixture.socket, "pool_read", old_request)["ok"] is False
  fixture.run_id = "fault-run-2"
  request = {
    "schema_version": 1,
    "core": "eos",
    "op": "run",
    "run_id": fixture.run_id,
    "revision": fixture.revision,
    "graph": graph,
    "packages": fixture.packages,
    "endpoints": {},
    "launch": {
      "sha256": digest(fixture.binary_dir / "aether-runtime"),
      "args": [],
      "env": {},
    },
  }
  restarted = control(fixture.socket, "run", request)
  assert restarted["ok"] is True, restarted
  fresh = _eventually(lambda: _read(fixture), lambda reply: reply.get("ok") is True)
  assert fresh["sample"]["payload"]["sentinel"] == "isos-bench-v1"
  assert control(fixture.socket, "pool_read", old_request)["ok"] is False
  stale_cursor = {
    **_read_request(fixture),
    "method": "newer",
    "after": first["sample"]["cursor"],
  }
  assert control(fixture.socket, "pool_read", stale_cursor)["ok"] is False
  assert fixture.stop()["state"] == "stopped"


def test_dense_json_pool_reads_reserve_decoded_array_metadata(eos_factory):
  """Dense arrays need DOM reservations beyond their encoded sample bytes."""
  fixture = eos_factory(sources=4, workload="mixed", payload_bytes=4096)
  graph = _graph(fixture)
  assert fixture.copy_plans[2]["max_copy_bytes"] > 262144
  assert fixture.copy_plans[3]["max_copy_bytes"] > 262144
  assert _start(fixture, graph)["ok"] is True
  fixture.enable()
  for index, expected in enumerate(("joint", "text", "detections", "cloud")):
    request = {**_read_request(fixture), "node": f"eos/pool/custom/export{index}"}
    result = _eventually(
      lambda request=request: control(fixture.socket, "pool_read", request),
      lambda reply: reply.get("ok") is True,
    )
    assert result["sample"]["payload"]["workload"] == expected
    assert result["sample"]["payload"]["data"]
  assert fixture.stop()["state"] == "stopped"


class _DenseCanonicalExportBlocked(AssertionError):
  """Only missing intended delivery qualifies the known expected failure."""


@pytest.mark.xfail(
  strict=True,
  raises=_DenseCanonicalExportBlocked,
  reason=(
    "Dense JSON automatic export is blocked by canonical @host copy grant: "
    "max_sample_bytes*6+65536 is smaller than encoded_bytes+3*decoded_bound. "
    "Authored resource grants do not enlarge the canonical latest-output grant."
  ),
)
def test_dense_json_automatic_export_reaches_ei_admission(eos_factory):
  """Intended delivery regression; preserve the current production limitation."""
  from tests.ei.benchmarks.context_fixture import (
    ContextOwner,
    add_context_consumers,
    iter_receipts,
  )

  fixture = eos_factory(workload="cloud", payload_bytes=4096)
  graph = _graph(fixture)
  ei_graph = {"nodes": {}}
  ei_directory = fixture.root / "ei"
  packages = add_context_consumers(
    ei_graph, fixture.outputs, ei_directory, endpoint="admission"
  )
  owner = ContextOwner(ei_directory)
  owner.start()
  try:
    owner.start_run(ei_graph, packages, "dense-export", "a" * 64, fixture.socket)
    edge = {
      "source": fixture.outputs[0][0],
      "output": "data",
      "target": "ei/bridge/bench/input_0_0",
      "input": "sample",
    }
    assert (
      fixture.start(graph, "dense-export", "a" * 64, owner.path, [edge])["ok"] is True
    )
    fixture.enable()
    # Establish the source and authored resource route are healthy before
    # checking intended delivery over the separate canonical output path.
    assert (
      _eventually(lambda: _read(fixture), lambda reply: reply.get("ok") is True)[
        "sample"
      ]["payload"]["workload"]
      == "cloud"
    )
    time.sleep(0.5)
    export_probe = fixture.export_probe(fixture.outputs[0][0])
    fixture.disable()
    assert fixture.stop()["state"] == "stopped"
    owner.stop()
    if not list(iter_receipts(ei_directory)):
      # latest_output currently suppresses the failed canonical acquisition into
      # an absent sample. Do not mistake a public Vision-route rejection for it.
      assert export_probe.get("ok") is True and export_probe["sample"] is None, (
        export_probe
      )
      assert (
        fixture.copy_plans[0]["max_copy_bytes"] > fixture.max_sample_bytes * 6 + 65536
      )
      raise _DenseCanonicalExportBlocked("healthy dense JSON must reach EI admission")
  finally:
    owner.close()
