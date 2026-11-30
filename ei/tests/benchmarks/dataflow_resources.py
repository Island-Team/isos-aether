"""Sample Linux process trees without adding a monitoring dependency."""

from __future__ import annotations

import os
import time
from pathlib import Path
from typing import Any


def process_tree(roots: list[int]) -> list[dict[str, Any]]:
  """Return a best-effort snapshot; exited processes are absent, never zeroed."""
  entries: dict[int, tuple[int, dict[str, Any]]] = {}
  for path in Path("/proc").iterdir():
    if not path.name.isdecimal():
      continue
    try:
      # comm may contain spaces and parentheses; fields after its last ')' do not.
      fields = (path / "stat").read_text().rsplit(")", 1)[1].split()
      status = dict(
        line.split(":", 1)
        for line in (path / "status").read_text().splitlines()
        if ":" in line
      )
      pid = int(path.name)
      entries[pid] = (
        int(fields[1]),
        {
          "pid": pid,
          "start_ticks": int(fields[19]),
          "cpu_ticks": int(fields[11]) + int(fields[12]),
          "rss_kib": int(status["VmRSS"].split()[0]) if "VmRSS" in status else None,
          "fds": len(list((path / "fd").iterdir())),
        },
      )
    except (OSError, ValueError, IndexError):
      continue
  selected = set(roots)
  while True:
    children = {pid for pid, (parent, _) in entries.items() if parent in selected}
    if children <= selected:
      break
    selected |= children
  return [entries[pid][1] for pid in sorted(selected) if pid in entries]


class ResourceSamples:
  """Finite snapshots and sampled CPU deltas, including separately keyed restarts."""

  def __init__(self, roots: list[int], limit: int = 4096) -> None:
    self.roots = roots
    self.limit = limit
    self.samples: list[dict[str, Any]] = []
    self.omitted = 0

  def sample(self) -> None:
    if len(self.samples) >= self.limit:
      self.omitted += 1
      return
    self.samples.append(
      {"monotonic_ns": time.monotonic_ns(), "processes": process_tree(self.roots)}
    )

  def report(self) -> dict[str, Any]:
    bounds: dict[tuple[int, int], list[int]] = {}
    for snapshot in self.samples:
      for process in snapshot["processes"]:
        key = (process["pid"], process["start_ticks"])
        ticks = process["cpu_ticks"]
        if key not in bounds:
          bounds[key] = [ticks, ticks]
        bounds[key][1] = ticks
    return {
      "samples": self.samples,
      "omitted_samples": self.omitted,
      "sampled_cpu_seconds": sum(max(0, hi - lo) for lo, hi in bounds.values())
      / os.sysconf("SC_CLK_TCK"),
      "peak_sampled_tree_rss_kib": max(
        (
          sum(p["rss_kib"] or 0 for p in sample["processes"]) for sample in self.samples
        ),
        default=0,
      ),
      "peak_sampled_tree_fds": max(
        (sum(p["fds"] for p in sample["processes"]) for sample in self.samples),
        default=0,
      ),
      "limitations": (
        "RSS sums shared pages across processes; CPU excludes work before first/after "
        "last sample and processes that start and exit between snapshots. No allocation "
        "or internal-copy instrumentation. Sampling itself is included in host load."
      ),
    }
