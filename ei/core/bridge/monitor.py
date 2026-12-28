"""Execution monitoring — heartbeat escalation plus plan stall detection.

Every ``heartbeat_interval_s`` the monitor probes the gateway through
``core/link``. ``failure_threshold`` consecutive failures escalate: a
``kind="fault"`` observation enters through the state queue (invariant 4 —
monitor findings reach the pipeline like any other state) and an
``escalation`` event is logged. The first success after an escalation logs
recovery and enqueues a matching fault observation carrying
``recovered="true"`` so downstream consumers (the audit loop) can see the
fault cleared.

While a mission runs (reported through the injected ``active_mission``
provider) the monitor also watches for plan stalls: no fresh ``kind="result"``
observation within ``stall_timeout_s`` is a deviation (``docs/specs/core/ei/bridge.mdx``
§3.6), enqueued as a ``step_stall`` fault and annotated onto the live plan
through the injected ``annotate`` callable. A stall fires once per episode
and re-arms when a fresh primitive result appears.
"""

from __future__ import annotations

import asyncio
from collections.abc import Callable

from ei.core.bridge.eos import BackendStatusTracker, EosClient
from ei.core.bridge.observations.admission import Admission
from ei.lib.clock import SYSTEM_CLOCK, Clock
from ei.lib.config import MonitorConfig
from ei.lib.observability import events as shared_events
from ei.lib.observability.logging import get_logger

FAULT_KIND = "fault"
MONITOR_SOURCE = "monitor"

__all__ = ["FAULT_KIND", "monitor_entry"]


def _no_active_mission() -> str | None:
  return None


def _no_started_at() -> float | None:
  return None


def _drop_annotation(source: str, event: str, detail: str = "") -> None:
  pass


def _drop_interrupt(source: str, detail: str) -> None:
  pass


async def monitor_entry(
  client: EosClient,
  queue: Admission,
  config: MonitorConfig,
  ready: asyncio.Event,
  stop: asyncio.Event,
  *,
  active_mission: Callable[[], str | None] = _no_active_mission,
  annotate: Callable[[str, str, str], None] = _drop_annotation,
  interrupt: Callable[[str, str], None] = _drop_interrupt,
  mission_started_monotonic: Callable[[], float | None] = _no_started_at,
  backend: BackendStatusTracker | None = None,
  availability_changed: Callable[[bool], None] | None = None,
  clock: Clock = SYSTEM_CLOCK,
) -> None:
  """Probe the configured endpoint and report connectivity and plan stalls."""
  log = get_logger("ei.core.bridge.monitor")
  backend_id = getattr(client, "backend", None) or "default"
  failures = 0
  escalated = False
  stalled = False
  ready.set()
  log.info(
    "monitor_ready",
    interval_s=config.heartbeat_interval_s,
    failure_threshold=config.failure_threshold,
    backend=backend_id,
  )
  while not stop.is_set():
    try:
      await asyncio.wait_for(stop.wait(), timeout=config.heartbeat_interval_s)
      break
    except TimeoutError:
      pass
    if await client.health_check():
      rediscovery_failed = False
      if escalated or failures > 0:
        initialize = getattr(client, "initialize", None)
        if initialize is not None:
          try:
            discovery = await initialize(force=True)
          except Exception as exc:  # noqa: BLE001 - heartbeat state handles retry
            log.warning("eos_rediscovery_failed", backend=backend_id, reason=str(exc))
            rediscovery_failed = True
          else:
            if backend is not None:
              backend.update_runtime(discovery)
      get_status = getattr(client, "refresh_status", None) or getattr(
        client, "get_status", None
      )
      if not rediscovery_failed and get_status is not None:
        try:
          runtime_status = await get_status()
        except Exception as exc:  # noqa: BLE001 - status is part of heartbeat
          log.warning("eos_status_failed", backend=backend_id, reason=str(exc))
          rediscovery_failed = True
        else:
          if backend is not None:
            backend.update_status(runtime_status)
      if rediscovery_failed:
        failures += 1
        if backend is not None:
          backend.record_failure()
      else:
        if backend is not None:
          backend.record_success()
        if escalated:
          escalated = False
          log.info("heartbeat_recovered", backend=backend_id, failures=failures)
          shared_events.emit("ei_monitor_episode", fields={"outcome": "recovered"})
          await queue.enqueue(
            kind=FAULT_KIND,
            source=MONITOR_SOURCE,
            text="backend heartbeat recovered",
            metadata={
              "reason": "heartbeat_lost",
              "recovered": "true",
              "backend": backend_id,
            },
          )
        failures = 0
    else:
      failures += 1
      if backend is not None:
        backend.record_failure()
      if failures == 1:
        log.warning("heartbeat_failed", backend=backend_id, consecutive_failures=1)
      if failures >= config.failure_threshold and not escalated:
        escalated = True
        log.error(
          "escalation",
          reason="heartbeat_lost",
          backend=backend_id,
          consecutive_failures=failures,
        )
        shared_events.emit("ei_monitor_episode", fields={"outcome": "fault"})
        await queue.enqueue(
          kind=FAULT_KIND,
          source=MONITOR_SOURCE,
          text=(
            f"backend {backend_id} heartbeat lost ({failures} consecutive failures)"
          ),
          metadata={
            "reason": "heartbeat_lost",
            "backend": backend_id,
            "consecutive_failures": str(failures),
          },
        )
    if availability_changed is not None:
      availability_changed(failures == 0)
    stalled = await _check_stall(
      queue,
      config,
      active_mission,
      annotate,
      interrupt,
      mission_started_monotonic,
      stalled,
      log,
      clock=clock,
    )
  log.info("monitor_stopped")


async def _check_stall(
  queue: Admission,
  config: MonitorConfig,
  active_mission: Callable[[], str | None],
  annotate: Callable[[str, str, str], None],
  interrupt: Callable[[str, str], None],
  mission_started_monotonic: Callable[[], float | None],
  stalled: bool,
  log,
  *,
  clock: Clock = SYSTEM_CLOCK,
) -> bool:
  """One stall-detection tick; returns the episode state for the next tick.

  Fires at most one ``step_stall`` fault per stall episode; a fresh result
  observation re-arms the detector. The window is floored at the mission's
  start time: a mission whose first model call is still in flight has no
  result observation by definition, and inference latency is not a stall.
  """
  mission_id = active_mission()
  if mission_id is None:
    return False
  age = queue.result_age()
  since_activity = config.stall_timeout_s + 1.0 if age is None else age
  started = mission_started_monotonic()
  since_start = (
    config.stall_timeout_s + 1.0 if started is None else clock.monotonic() - started
  )
  if min(since_activity, since_start) < config.stall_timeout_s:
    return False
  if stalled:
    return True
  log.warning(
    "step_stall", mission_id=mission_id, stall_timeout_s=config.stall_timeout_s
  )
  await queue.enqueue(
    kind=FAULT_KIND,
    source=MONITOR_SOURCE,
    text=f"mission {mission_id} stalled: no primitive result for "
    f"{config.stall_timeout_s}s",
    metadata={"reason": "step_stall", "mission_id": mission_id},
  )
  annotate(
    MONITOR_SOURCE,
    "step_stall",
    f"no primitive result for {config.stall_timeout_s}s",
  )
  # Priority re-entry (§3.8): the deviation must reach the model at the next
  # step boundary, cooldown or not.
  interrupt(
    MONITOR_SOURCE, f"step stall: no primitive result for {config.stall_timeout_s}s"
  )
  return True
