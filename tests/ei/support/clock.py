"""Independently adjustable wall and monotonic clocks for boundary tests."""

from dataclasses import dataclass
from datetime import UTC, datetime


@dataclass
class FakeClock:
  wall: datetime = datetime(2026, 11, 21, tzinfo=UTC)
  elapsed: float = 1.0

  def utc_now(self) -> datetime:
    return self.wall

  def monotonic(self) -> float:
    return self.elapsed

  def monotonic_ns(self) -> int:
    return int(self.elapsed * 1_000_000_000)
