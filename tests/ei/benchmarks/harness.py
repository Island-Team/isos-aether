"""Reusable open-loop node/dataflow measurement; no runtime dependencies."""

from __future__ import annotations

import asyncio
import math
import os
import platform
import queue
import threading
import time
from collections.abc import Awaitable, Callable
from dataclasses import asdict, dataclass


@dataclass(frozen=True)
class Sample:
  sequence: int
  scheduled_ns: int
  offered_ns: int


@dataclass(frozen=True)
class Receipt:
  sequence: int
  started_ns: int
  completed_ns: int
  error: str | None


class Lane:
  """Bounded single-consumer adapter for any synchronous node/flow handler.

  A handler returns only at the case's documented acceptance boundary. None
  capacity executes inline; otherwise offer never blocks on queue capacity.
  """

  def __init__(
    self,
    handler: Callable[[int], None],
    capacity: int | None = 64,
    *,
    policy: str = "fifo",
  ):
    if capacity is not None and capacity < 1:
      raise ValueError("capacity must be positive")
    if policy not in {"fifo", "latest"} or (policy == "latest" and capacity != 1):
      raise ValueError("latest policy requires exactly one pending slot")
    self.policy = policy
    self.replaced: list[int] = []
    self.handler = handler
    self.pending: queue.Queue[Sample | None] | None = (
      queue.Queue(capacity) if capacity is not None else None
    )
    self.receipts: list[Receipt] = []
    self.closed = False
    self.high_water = 0
    self.thread: threading.Thread | None = None

  def start(self) -> None:
    if self.thread is not None or self.closed:
      raise RuntimeError("lane cannot be restarted")
    if self.pending is not None:
      self.thread = threading.Thread(target=self._consume, daemon=True)
      self.thread.start()

  def _call(self, sample: Sample) -> None:
    started = time.monotonic_ns()
    error = None
    try:
      self.handler(sample.sequence)
    except Exception as exc:  # noqa: BLE001 -- benchmark records arbitrary handler failures
      error = f"{type(exc).__name__}: {exc}"
    self.receipts.append(Receipt(sample.sequence, started, time.monotonic_ns(), error))

  def _consume(self) -> None:
    assert self.pending is not None
    while True:
      sample = self.pending.get()
      try:
        if sample is None:
          return
        self._call(sample)
      finally:
        self.pending.task_done()

  def offer(self, sample: Sample) -> bool:
    if self.closed:
      raise RuntimeError("offer after stop")
    if self.pending is None:
      self._call(sample)
      return True
    try:
      self.pending.put_nowait(sample)
    except queue.Full:
      if self.policy == "fifo":
        return False
      try:
        previous = self.pending.get_nowait()
      except queue.Empty:
        pass  # The consumer already took it; the slot is now available.
      else:
        assert previous is not None
        self.replaced.append(previous.sequence)
        self.pending.task_done()
      self.pending.put_nowait(sample)
    self.high_water = max(self.high_water, self.pending.qsize())
    return True

  def stop(self, timeout_s: float = 10) -> None:
    """Drain accepted work and prove the consumer exited, or fail visibly."""
    if self.closed:
      return
    self.closed = True
    if self.pending is not None and self.thread is not None:
      self.pending.put(None, timeout=timeout_s)
      self.thread.join(timeout_s)
      if self.thread.is_alive():
        raise TimeoutError("consumer did not stop")


def distribution(values: list[int]) -> dict:
  ordered = sorted(values)
  if not ordered:
    return {name: None for name in ("p50_us", "p95_us", "p99_us", "max_us")}
  return {
    **{
      f"p{int(rank * 100)}_us": ordered[math.ceil(len(ordered) * rank) - 1] / 1000
      for rank in (0.5, 0.95, 0.99)
    },
    "max_us": ordered[-1] / 1000,
  }


def measure(
  lane: Lane,
  *,
  items: int,
  rate_hz: float,
  deadline_us: float,
  raw: bool = False,
) -> dict:
  """Fixed schedule: lateness is recorded, never hidden by shifting the clock.

  rate_hz=0 is a saturation probe. Raw receipts retain error and identity;
  percentiles include successful deliveries only, with errors reported apart.
  """
  if items < 1 or not math.isfinite(rate_hz) or rate_hz < 0:
    raise ValueError("positive items and finite nonnegative rate required")
  if not math.isfinite(deadline_us) or deadline_us <= 0:
    raise ValueError("finite positive deadline required")
  lane.start()
  offered: list[Sample] = []
  accepted: set[int] = set()
  start = time.monotonic_ns()
  cpu_start = time.process_time_ns()
  try:
    for sequence in range(items):
      scheduled = start + int(sequence * 1e9 / rate_hz) if rate_hz else start
      delay = scheduled - time.monotonic_ns()
      if delay > 0:
        time.sleep(delay / 1e9)
      sample = Sample(sequence, scheduled, time.monotonic_ns())
      offered.append(sample)
      if lane.offer(sample):
        accepted.add(sequence)
  finally:
    lane.stop()
  end = time.monotonic_ns()
  cpu_ns = time.process_time_ns() - cpu_start
  receipts = lane.receipts
  ids = [row.sequence for row in receipts]
  if (
    len(ids) != len(set(ids))
    or set(ids) & set(lane.replaced)
    or set(ids) | set(lane.replaced) != accepted
    or ids != sorted(ids)
  ):
    raise RuntimeError("lost, duplicate, reordered, or foreign receipt")
  successes = [row for row in receipts if row.error is None]
  latency = [row.completed_ns - offered[row.sequence].offered_ns for row in successes]
  age = [row.completed_ns - offered[row.sequence].scheduled_ns for row in successes]
  failed = len(receipts) - len(successes)
  result = {
    "offered": items,
    "accepted": len(accepted),
    "completed": len(successes),
    "failed": failed,
    "rejected_full": items - len(accepted),
    "replaced_latest": len(lane.replaced),
    "pending_after_stop": len(accepted) - len(receipts) - len(lane.replaced),
    "queue_high_water": lane.high_water,
    "elapsed_s": (end - start) / 1e9,
    "delivered_per_s": len(successes) / ((end - start) / 1e9),
    "parent_cpu_s": cpu_ns / 1e9,
    "completion_from_offer": distribution(latency),
    "completion_from_schedule": distribution(age),
    "handler": distribution([row.completed_ns - row.started_ns for row in successes]),
    "generator_lateness": distribution(
      [s.offered_ns - s.scheduled_ns for s in offered]
    ),
    "deadline_misses_completed": sum(value > deadline_us * 1000 for value in age),
    "unsatisfied": items
    - len(successes)
    + sum(value > deadline_us * 1000 for value in age),
    "errors": [asdict(row) for row in receipts if row.error],
  }
  if raw:
    result["offers"] = [asdict(row) for row in offered]
    result["receipts"] = [asdict(row) for row in receipts]
  return result


def environment() -> dict:
  return {
    "platform": platform.platform(),
    "python": platform.python_version(),
    "cpu_count": os.cpu_count(),
    "affinity": sorted(os.sched_getaffinity(0)),
    "clock": vars(time.get_clock_info("monotonic")),
    "timing_boundary": "parent offer to handler completion; IPC includes acknowledgement",
  }


class AsyncHandler:
  """Sequential async node adapter with one persistent loop per case.

  Construct before measurement, run in one lane, and close after lane Stop.
  This measures awaited completion, not concurrent async throughput.
  """

  def __init__(self, handler: Callable[[int], Awaitable[None]]):
    self.handler = handler
    self.runner = asyncio.Runner()

  def __call__(self, sequence: int) -> None:
    async def invoke() -> None:
      await self.handler(sequence)

    self.runner.run(invoke())

  def close(self) -> None:
    self.runner.close()
