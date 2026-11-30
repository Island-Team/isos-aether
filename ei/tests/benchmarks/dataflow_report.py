"""Bounded summaries for persisted real-process dataflow receipts.

Source CLOCK_MONOTONIC timestamps are comparable only on the same host/boot.
Source simulation timestamps remain metadata, never local latency endpoints.
"""

from __future__ import annotations

import hashlib
import math
import os
import platform
import subprocess
import sys
from collections.abc import Iterable, Mapping
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

_STAGES = (
  ("source_to_receive", "source_monotonic_ns", "received_monotonic_ns"),
  ("source_to_admission", "source_monotonic_ns", "admitted_monotonic_ns"),
  ("receive_to_admission", "received_monotonic_ns", "admitted_monotonic_ns"),
  ("admission_to_part", "admitted_monotonic_ns", "part_monotonic_ns"),
  ("part_to_context", "part_monotonic_ns", "context_monotonic_ns"),
  ("source_to_part", "source_monotonic_ns", "part_monotonic_ns"),
  ("source_to_context", "source_monotonic_ns", "context_monotonic_ns"),
)


def latency_summary(samples: list[int]) -> dict[str, Any]:
  """Nearest-rank percentiles over a finite nanosecond sample."""
  if not samples:
    return {"sample_count": 0}
  ordered = sorted(samples)
  result: dict[str, Any] = {"sample_count": len(ordered), "unit": "ns"}
  for name, rank in (("p50", 0.5), ("p95", 0.95), ("p99", 0.99), ("max", 1)):
    result[name] = ordered[math.ceil(rank * len(ordered)) - 1]
  return result


def summarize_case(
  receipts: Iterable[dict[str, Any]],
  *,
  offered_counts: Mapping[str, int] | None = None,
  metrics: dict[str, Any] | None = None,
  latency_sample_limit: int = 100_000,
) -> dict[str, Any]:
  """Summarize first N receipts, consuming the rest only to count truncation.

  Sequence sets and latency arrays share the finite receipt cap. Counters in
  each stream describe that prefix exactly; unseen leading/trailing sequences
  and warmup-window mismatches cannot establish dropped-sample counts.
  """
  if (
    type(latency_sample_limit) is not int or not 1 <= latency_sample_limit <= 1_000_000
  ):
    raise ValueError("receipt sample limit must be between 1 and 1000000")
  if offered_counts is not None and any(
    not isinstance(key, str) or type(count) is not int or count < 0
    for key, count in offered_counts.items()
  ):
    raise ValueError("offered counts require source IDs and nonnegative integers")
  streams: dict[tuple[str, str], dict[str, Any]] = {}
  total = 0
  for receipt in receipts:
    total += 1
    if total > latency_sample_limit:
      continue
    source, consumer = receipt.get("source_id"), receipt.get("consumer_id")
    sequence = receipt.get("source_sequence", receipt.get("sequence"))
    if (
      not isinstance(source, str)
      or not source
      or not isinstance(consumer, str)
      or not consumer
      or type(sequence) is not int
      or sequence < 0
    ):
      raise ValueError("receipt requires source_id, consumer_id and source sequence")
    key = source, consumer
    stream = streams.setdefault(
      key,
      {
        "receipts": 0,
        "duplicates": 0,
        "reordered": 0,
        "adjacent_duplicates": 0,
        "last": None,
        "seen": set(),
        "latencies": {name: [] for name, _, _ in _STAGES},
        "excluded": {name: 0 for name, _, _ in _STAGES},
      },
    )
    stream["receipts"] += 1
    last = stream["last"]
    if sequence in stream["seen"]:
      stream["duplicates"] += 1
    if last is not None:
      stream["reordered"] += int(sequence < last)
      stream["adjacent_duplicates"] += int(sequence == last)
    stream["seen"].add(sequence)
    stream["last"] = sequence
    for name, start, end in _STAGES:
      left, right = receipt.get(start), receipt.get(end)
      # The native benchmark fixture must explicitly attest a shared host clock.
      same_clock = start != "source_monotonic_ns" or receipt.get(
        "source_clock", ""
      ) in {"monotonic", "CLOCK_MONOTONIC", "host_monotonic"}
      if type(left) is int and type(right) is int and 0 <= left <= right and same_clock:
        stream["latencies"][name].append(right - left)
      else:
        stream["excluded"][name] += 1
  rows = []
  for (source, consumer), stream in sorted(streams.items()):
    seen = stream["seen"]
    first, last = min(seen), max(seen)
    rows.append(
      {
        "source_id": source,
        "consumer_id": consumer,
        "received_count": stream["receipts"],
        "unique_sequences": len(seen),
        "duplicate_count": stream["duplicates"],
        "adjacent_duplicate_count": stream["adjacent_duplicates"],
        "reorder_count": stream["reordered"],
        "first_sequence": first,
        "last_sequence": last,
        "unobserved_sequences_between_extrema": last - first + 1 - len(seen),
        "offered_count": None if offered_counts is None else offered_counts.get(source),
        "latency": {
          name: {**latency_summary(values), "excluded_count": stream["excluded"][name]}
          for name, values in stream["latencies"].items()
        },
      }
    )
  return {
    "receipt_count": total,
    "summarized_receipts": min(total, latency_sample_limit),
    "receipt_limit": latency_sample_limit,
    "truncated": total > latency_sample_limit,
    "sampling": "first N receipts in persisted input order",
    "sequence_note": "Gaps are unobserved IDs inside the received interval, not proven losses; offered counts may use a different window.",
    "clock_note": "Source latency requires explicit host CLOCK_MONOTONIC attribution; simulation/source clock values are not subtracted from host time.",
    "offered_counts": None if offered_counts is None else dict(offered_counts),
    "metrics": metrics or {},
    "streams": rows,
  }


def environment_metadata(
  executables: Mapping[str, str | Path], *, repo_root: str | Path
) -> dict[str, Any]:
  """Record reproducibility inputs without invoking or changing executables."""
  root = Path(repo_root)

  def git(*args: str) -> str | None:
    result = subprocess.run(
      ["git", "-C", str(root), *args], capture_output=True, text=True, check=False
    )
    return result.stdout.strip() if result.returncode == 0 else None

  binaries = {}
  for name, value in executables.items():
    path = Path(value).resolve()
    digest = hashlib.sha256()
    with path.open("rb") as handle:
      for block in iter(lambda: handle.read(1024 * 1024), b""):
        digest.update(block)
    binaries[name] = {"path": str(path), "sha256": digest.hexdigest()}
  boot_id = Path("/proc/sys/kernel/random/boot_id")
  cpu_info = Path("/proc/cpuinfo")
  cpu_model = (
    next(
      (
        line.split(":", 1)[1].strip()
        for line in cpu_info.read_text().splitlines()
        if line.startswith("model name")
      ),
      None,
    )
    if cpu_info.exists()
    else None
  )
  return {
    "recorded_at": datetime.now(UTC).isoformat(),
    "platform": platform.platform(),
    "machine": platform.machine(),
    "cpu_model": cpu_model,
    "logical_cpus": os.cpu_count(),
    "affinity": sorted(os.sched_getaffinity(0))
    if hasattr(os, "sched_getaffinity")
    else None,
    "initial_load_average": os.getloadavg(),
    "python": sys.version,
    "git_commit": git("rev-parse", "HEAD"),
    "git_status": git("status", "--porcelain"),
    "boot_id": boot_id.read_text().strip() if boot_id.exists() else None,
    "executables": binaries,
  }
