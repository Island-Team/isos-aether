"""Explicit simulator-to-host time mapping; never changes a clock or deadline."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import asdict, dataclass

from ._binding import call


@dataclass(frozen=True)
class AlignmentConfig:
  max_sample_age_ns: int
  min_rate: float
  max_rate: float
  max_uncertainty_ns: int


@dataclass(frozen=True)
class ClockSample:
  clock_id: str
  host_clock_id: str
  epoch: int
  step: int
  simulation_ns: int
  host_monotonic_ns: int
  paused: bool
  uncertainty_ns: int


def align_clock(
  samples: Sequence[ClockSample], config: AlignmentConfig, *, now_ns: int
) -> dict[str, object]:
  """Map bounded authoritative samples, rejecting stale or incompatible domains."""
  return call(
    {
      "op": "align_clock",
      "samples": [asdict(sample) for sample in samples],
      "config": asdict(config),
      "now_ns": now_ns,
    }
  )
