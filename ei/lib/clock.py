"""EI compatibility surface for the shared native IsOS clocks.

UTC identifies persisted events; host monotonic time measures local durations.
Source timestamps retain their original clock domains across Bridge admission.
"""

from isos_foundation.clock import (
  SYSTEM_CLOCK,
  Clock,
  SystemClock,
  parse_timestamp,
  utc_timestamp,
)

__all__ = ["SYSTEM_CLOCK", "Clock", "SystemClock", "parse_timestamp", "utc_timestamp"]
