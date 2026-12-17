"""Shared host clocks; source simulation timestamps keep their own domains."""

from __future__ import annotations

import ctypes
from datetime import datetime, timezone
from typing import Protocol

from ._binding import ClockSnapshot, FoundationError, call, native_library


class Clock(Protocol):
  def utc_now(self) -> datetime: ...
  def monotonic(self) -> float: ...
  def monotonic_ns(self) -> int: ...


class SystemClock:
  """Read the same native host clock used by the Rust owners."""

  @staticmethod
  def _read() -> ClockSnapshot:
    snapshot = ClockSnapshot()
    if native_library().isos_foundation_clock_read(ctypes.byref(snapshot)) != 0:
      raise FoundationError("native host clock is unavailable")
    return snapshot

  def utc_now(self) -> datetime:
    snapshot = self._read()
    if not snapshot.unix_available:
      raise FoundationError("native UTC clock is unavailable")
    seconds, nanos = divmod(snapshot.unix_timestamp_ns, 1_000_000_000)
    return datetime.fromtimestamp(seconds, timezone.utc).replace(
      microsecond=nanos // 1000
    )

  def monotonic(self) -> float:
    return self.monotonic_ns() / 1_000_000_000

  def monotonic_ns(self) -> int:
    return int(self._read().monotonic_ns)


SYSTEM_CLOCK: Clock = SystemClock()


def utc_timestamp(clock: Clock = SYSTEM_CLOCK) -> str:
  value = clock.utc_now()
  if value.tzinfo is None or value.utcoffset() is None:
    raise ValueError("clock must return a timezone-aware datetime")
  return (
    value.astimezone(timezone.utc)
    .isoformat(timespec="milliseconds")
    .replace("+00:00", "Z")
  )


def parse_timestamp(value: str) -> datetime:
  """Parse an ISO timestamp with support for UTC's Z suffix on CPython 3.10."""
  if isinstance(value, str) and value.endswith("Z"):
    value = value[:-1] + "+00:00"
  return datetime.fromisoformat(value)


def clock_info() -> dict[str, object]:
  return call({"op": "clock_info"})
