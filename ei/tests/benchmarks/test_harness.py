"""Benchmark correctness gates; no host-sensitive timing assertions."""

import time

import pytest

from tests.benchmarks.harness import Lane, Sample, distribution, measure
from tests.benchmarks.probes import Codec, SharedProbe, SocketProbe, local_handler


def test_accounting_failure_and_stop() -> None:
  def handler(sequence: int) -> None:
    if sequence == 2:
      raise ValueError("injected failure")

  lane = Lane(handler, None)
  result = measure(lane, items=5, rate_hz=0, deadline_us=10000, raw=True)
  assert result["completed"] == 4
  assert result["failed"] == 1
  assert result["pending_after_stop"] == 0
  with pytest.raises(RuntimeError, match="after stop"):
    lane.offer(Sample(6, 0, 0))


def test_overload_is_counted_and_drained() -> None:
  lane = Lane(lambda _: time.sleep(0.001), capacity=1)
  result = measure(lane, items=100, rate_hz=0, deadline_us=10000)
  assert result["rejected_full"] > 0
  assert result["completed"] + result["rejected_full"] == 100
  assert result["pending_after_stop"] == 0
  assert result["queue_high_water"] <= 1


@pytest.mark.parametrize("kind", ["json", "packed"])
def test_codec_detects_corruption(kind: str) -> None:
  codec = Codec(kind, 16)
  assert codec.decode(codec.encode(32)) == 32
  with pytest.raises((ValueError, KeyError)):
    codec.decode(codec.encode(32).replace(b"x", b"y"))


@pytest.mark.parametrize("transport", ["stream", "packet", "shared"])
def test_peer_identity_and_clean_exit(transport: str) -> None:
  codec = Codec("packed", 16)
  peer = (
    SharedProbe(codec)
    if transport == "shared"
    else SocketProbe(codec, packet=transport == "packet")
  )
  try:
    result = measure(Lane(peer), items=20, rate_hz=1000, deadline_us=100000)
    assert result["completed"] == 20
    assert result["failed"] == 0
  finally:
    peer.close()


def test_metrics_and_validation() -> None:
  assert distribution([1000, 2000, 3000])["p50_us"] == 2
  assert distribution([])["p99_us"] is None
  with pytest.raises(ValueError):
    measure(Lane(local_handler(Codec("json", 0))), items=0, rate_hz=1, deadline_us=1)


def test_async_node_adapter() -> None:
  import asyncio

  from tests.benchmarks.harness import AsyncHandler

  seen = []

  async def node(sequence: int) -> None:
    await asyncio.sleep(0)
    seen.append(sequence)

  adapter = AsyncHandler(node)
  try:
    result = measure(Lane(adapter), items=10, rate_hz=1000, deadline_us=100000)
    assert result["completed"] == 10
    assert seen == list(range(10))
  finally:
    adapter.close()


def test_real_stage_flow_adapter() -> None:
  from tests.benchmarks.node_flow import StageFlow

  case = StageFlow()
  try:
    result = measure(Lane(case, None), items=10, rate_hz=0, deadline_us=100000)
    assert result["completed"] == 10
    assert not result["errors"]
  finally:
    case.close()


def test_latest_replacement_accounts_for_every_offer() -> None:
  lane = Lane(lambda _: time.sleep(0.001), capacity=1, policy="latest")
  result = measure(lane, items=100, rate_hz=0, deadline_us=10000)
  assert result["replaced_latest"] > 0
  assert result["completed"] + result["replaced_latest"] == 100
  assert result["rejected_full"] == 0
  assert result["pending_after_stop"] == 0
  assert lane.receipts[-1].sequence == 99
