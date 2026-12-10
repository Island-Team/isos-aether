"""Reporting must expose coalescing, timing exclusions and bounded sampling."""

import hashlib

import pytest
from tests.ei.benchmarks.dataflow_report import (
  environment_metadata,
  latency_summary,
  summarize_case,
)


def receipt(sequence, **extra):
  return {
    "source_id": "arm",
    "consumer_id": "context",
    "sequence": sequence,
    "source_clock": "monotonic",
    "source_monotonic_ns": 10,
    "received_monotonic_ns": 20,
    "admitted_monotonic_ns": 25,
    "part_monotonic_ns": 30,
    "context_monotonic_ns": 40,
    **extra,
  }


def test_nearest_rank_and_sequence_accounting():
  assert latency_summary(list(range(1, 101))) == {
    "sample_count": 100,
    "unit": "ns",
    "p50": 50,
    "p95": 95,
    "p99": 99,
    "max": 100,
  }
  report = summarize_case(
    [receipt(n) for n in [2, 4, 4, 3, 8]], offered_counts={"arm": 10}
  )
  stream = report["streams"][0]
  assert stream["duplicate_count"] == 1
  assert stream["adjacent_duplicate_count"] == 1
  assert stream["reorder_count"] == 1
  assert stream["unobserved_sequences_between_extrema"] == 3
  assert stream["offered_count"] == 10
  assert stream["latency"]["source_to_context"]["p99"] == 30
  assert "drop_count" not in stream


def test_finite_prefix_truncation_and_independent_consumers():
  report = summarize_case(
    (receipt(n, consumer_id=str(n % 2)) for n in range(20)), latency_sample_limit=4
  )
  assert report["receipt_count"] == 20
  assert report["summarized_receipts"] == 4
  assert report["truncated"]
  assert len(report["streams"]) == 2
  assert all(row["received_count"] == 2 for row in report["streams"])


def test_simulation_clock_and_negative_timings_are_excluded():
  report = summarize_case(
    [
      receipt(1, source_clock="simulation"),
      receipt(2, part_monotonic_ns=15),
    ]
  )
  stages = report["streams"][0]["latency"]
  assert stages["source_to_context"]["sample_count"] == 1
  assert stages["source_to_context"]["excluded_count"] == 1
  assert stages["admission_to_part"]["excluded_count"] == 1
  assert stages["receive_to_admission"]["sample_count"] == 2


def test_empty_and_invalid_inputs():
  assert summarize_case([])["streams"] == []
  with pytest.raises(ValueError):
    summarize_case([], latency_sample_limit=0)
  with pytest.raises(ValueError):
    summarize_case([receipt(True)])
  with pytest.raises(ValueError):
    summarize_case([], offered_counts={"arm": -1})


def test_executable_metadata_hashes_bytes(tmp_path):
  path = tmp_path / "fixture"
  path.write_bytes(b"fixture")
  metadata = environment_metadata({"fixture": path}, repo_root=tmp_path)
  assert metadata["git_commit"] is None
  assert (
    metadata["executables"]["fixture"]["sha256"]
    == hashlib.sha256(b"fixture").hexdigest()
  )
