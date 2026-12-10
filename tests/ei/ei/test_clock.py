"""Clock-domain behavior at logging and observation boundaries."""

from __future__ import annotations

import io
import json
import logging
from datetime import UTC, datetime, timedelta, timezone

import pytest
from ei.core.bridge.observations.admission import Admission
from ei.lib.clock import utc_timestamp
from ei.lib.observability import logging as diagnostics
from ei.lib.observability.events import EventSink
from tests.ei.support.clock import FakeClock


def test_timestamp_normalizes_aware_clock_and_rejects_naive() -> None:
  clock = FakeClock(datetime(2026, 11, 21, 8, tzinfo=timezone(timedelta(hours=8))))
  assert utc_timestamp(clock) == "2026-11-21T00:00:00.000Z"
  clock.wall = datetime(2026, 11, 21)  # noqa: DTZ001 - deliberately invalid clock
  with pytest.raises(ValueError, match="timezone-aware"):
    utc_timestamp(clock)


def test_lifecycle_suppression_uses_monotonic_despite_wall_clock_jump() -> None:
  clock = FakeClock()
  stream = io.StringIO()
  sink = EventSink("r-clock", stream, clock=clock)
  fields = {"reason_code": "invalid_request"}
  assert sink.emit("ei_execution_rejected", fields=fields, correlation_id="request-1")
  clock.wall -= timedelta(days=1)
  clock.elapsed += 1
  assert sink.emit("ei_execution_rejected", fields=fields, correlation_id="request-1")
  assert len(stream.getvalue().splitlines()) == 1
  clock.elapsed += 60
  assert sink.emit("ei_execution_rejected", fields=fields, correlation_id="request-1")
  records = [json.loads(line) for line in stream.getvalue().splitlines()]
  assert [r["event_code"] for r in records] == [
    "ei_execution_rejected",
    "ei_events_suppressed",
    "ei_execution_rejected",
  ]
  assert records[-1]["timestamp"] == utc_timestamp(clock)


def test_diagnostic_suppression_uses_monotonic(monkeypatch) -> None:
  clock = FakeClock()
  monkeypatch.setattr(diagnostics, "_clock", clock)
  suppressor = diagnostics._RepeatSuppressor(10)

  def record():
    return logging.LogRecord(
      "ei.test", logging.WARNING, __file__, 1, {"event": "busy"}, (), None
    )

  assert suppressor.filter(record())
  clock.wall += timedelta(days=1)
  clock.elapsed += 1
  assert not suppressor.filter(record())
  clock.wall -= timedelta(days=2)
  clock.elapsed += 10
  assert suppressor.filter(record())
  assert diagnostics._timestamp(None, "info", {})["timestamp"] == utc_timestamp(clock)


@pytest.mark.asyncio
async def test_admission_preserves_source_clock_metadata() -> None:
  clock = FakeClock()
  queue = Admission(4, clock=clock)
  metadata = {
    "clock": "simulation",
    "source_time_ns": "7",
    "sequence": "2",
    "frame_id": "camera",
  }
  await queue.enqueue(kind="vision", source="eos", text="sample", metadata=metadata)
  record = queue.records()[0]
  assert record.timestamp == datetime(2026, 11, 21, tzinfo=UTC)
  assert record.metadata == metadata


@pytest.mark.asyncio
async def test_stall_window_ignores_wall_clock_jumps() -> None:
  from ei.core.bridge.monitor import _check_stall
  from ei.lib.config import MonitorConfig

  clock = FakeClock()
  queue = Admission(8, clock=clock)
  config = MonitorConfig(stall_timeout_s=10)
  logger = diagnostics.get_logger("ei.test.clock")
  await queue.enqueue(kind="result", source="eos", text="done")
  started = clock.monotonic()

  async def check(stalled=False):
    return await _check_stall(
      queue,
      config,
      lambda: "mission-1",
      lambda *_: None,
      lambda *_: None,
      lambda: started,
      stalled,
      logger,
      clock=clock,
    )

  clock.wall += timedelta(days=2)
  clock.elapsed += 5
  assert not await check()
  clock.wall -= timedelta(days=4)
  clock.elapsed += 6
  assert await check()
  assert await check(True)
  assert len(queue.records_by_kind("fault")) == 1
  await queue.enqueue(kind="result", source="eos", text="next")
  assert not await check(True)


def test_log_context_restores_after_failure() -> None:
  from ei.lib.observability.context import (
    bind_correlation_id,
    bind_log_context,
    current_context,
  )

  before = current_context()
  with (
    pytest.raises(RuntimeError),
    bind_log_context(mission_id="mission-clock"),
    bind_correlation_id("request-clock"),
  ):
    assert current_context()["mission_id"] == "mission-clock"
    assert current_context()["correlation_id"] == "request-clock"
    raise RuntimeError("request failed")
  assert current_context() == before
