"""Real EOS-to-EI process benchmark; run correctness before timed suites.

The package fixture composes existing EI admission/context classes. It does not
qualify a built-in cross-owner graph route or arbitrary bulk binary transport.
"""

from __future__ import annotations

import argparse
import json
import shutil
import sys
import tempfile
import time
import traceback
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any

from tests.ei.benchmarks.context_fixture import (
  GRAPH_GAP,
  ContextOwner,
  add_context_consumers,
  iter_receipts,
)
from tests.ei.benchmarks.dataflow_report import environment_metadata, summarize_case
from tests.ei.benchmarks.dataflow_resources import ResourceSamples, process_tree
from tests.ei.benchmarks.eos_fixture import EosFixture
from tests.ei.benchmarks.eos_fixture import control as eos_control

ROOT = Path(__file__).resolve().parents[3]


@dataclass(frozen=True)
class Case:
  label: str
  workload: str = "joint"
  hz: int = 100
  payload_bytes: int = 1024
  sources: int = 1
  consumers: int = 1
  slow_ms: int = 0
  fail_after: float = 0
  endpoint: str = "context"


def cases(suite: str) -> list[Case]:
  """Select orthogonal sweeps rather than an impractical Cartesian product."""
  if suite == "smoke":
    return [
      Case("small"),
      Case("fanout", consumers=2),
      Case("source-loss", fail_after=1),
    ]
  if suite == "baseline":
    return [
      Case("admission-1000hz", hz=1000, endpoint="admission"),
      Case("control-1000hz", hz=1000),
      Case("heavy-json", workload="text", payload_bytes=12000),
      Case("fanout-four", sources=2, consumers=4),
    ]
  if suite == "soak":
    return [
      Case(
        "mixed-soak",
        workload="mixed",
        hz=1000,
        payload_bytes=1024,
        sources=4,
        consumers=4,
      )
    ]
  if suite != "matrix":
    raise ValueError("unknown dataflow suite")
  result = [Case(f"rate-{hz}", hz=hz) for hz in (10, 30, 60, 100, 500, 1000)]
  result += [
    Case(f"type-{name}", workload=name)
    for name in ("health", "text", "detections", "pose", "image", "cloud", "tensor")
  ]
  result += [
    Case(f"size-{size}", payload_bytes=size) for size in (512, 4096, 12000, 32768)
  ]
  result += [Case(f"fanout-{count}", consumers=count) for count in (2, 4, 8)]
  result += [Case(f"sources-{count}", sources=count) for count in (2, 4)]
  result += [
    Case("admission-only", hz=1000, endpoint="admission"),
    Case("admission-fanout", sources=4, consumers=4, hz=1000, endpoint="admission"),
    Case("part-only", hz=1000, endpoint="part"),
    Case("slow-consumer", consumers=4, slow_ms=50),
    Case("mixed", workload="mixed", sources=4, consumers=2, hz=500, payload_bytes=1024),
    Case(
      "mixed-heavy",
      workload="mixed",
      sources=4,
      consumers=2,
      hz=500,
      payload_bytes=4096,
    ),
    Case("source-loss", sources=2, fail_after=2),
  ]
  return result


def write_json(path: Path, value: Any) -> None:
  path.write_text(json.dumps(value, indent=2, allow_nan=False) + "\n")


def run_case(
  case: Case, output: Path, binaries: Path, seconds: float, warmup: float
) -> dict[str, Any]:
  """Exercise the production owners with no per-sample control-plane polling."""
  output.mkdir(parents=True, exist_ok=False)
  # sockaddr_un limits include the private .bridge suffix. Keep runtime paths
  # short and retain their contents through an ignored evidence symlink.
  temporary = Path(tempfile.mkdtemp(prefix="ef-"))
  (output / "fixture").symlink_to(temporary, target_is_directory=True)
  graph = json.loads(
    (ROOT / "tests/fixtures/graph/mock-control.nodes.json").read_text()
  )
  eos_graph: dict[str, Any] = {
    "version": "0.2.1",
    "robot": {"id": "default", "name": "Demo dataflow workload"},
    "cores": {},
  }
  eos = EosFixture(
    temporary / "eos",
    binaries,
    sources=case.sources,
    hz=case.hz,
    workload=case.workload,
    payload_bytes=case.payload_bytes,
  )
  eos.add_to_graph(eos_graph)
  expected = [
    json.loads((eos.root / f"source{i}.frame.json").read_text())["payload"]
    for i in range(case.sources)
  ]
  packages = add_context_consumers(
    graph,
    eos.outputs,
    temporary / "ei",
    consumers=case.consumers,
    slow_ms=case.slow_ms,
    compile_interval_ms=max(10, round((seconds + warmup + 5) * 1000 / 250)),
    expected_payloads=expected,
    endpoint=case.endpoint,
  )
  edges = [
    {
      "source": source,
      "output": port,
      "target": f"ei/bridge/bench/input_{consumer}_{index}",
      "input": "sample",
    }
    for index, (source, port) in enumerate(eos.outputs)
    for consumer in range(case.consumers)
  ]
  write_json(output / "demo-derived-ei-fixture.json", graph)
  write_json(output / "eos-projection.json", eos_graph)
  ei = ContextOwner(temporary / "ei")
  report: dict[str, Any] = {
    "case": asdict(case),
    "graph_gap": GRAPH_GAP,
    "fixture": str(temporary),
    "seconds": seconds,
    "warmup_seconds": warmup,
  }
  roots: list[int] = []
  resources: ResourceSamples | None = None
  try:
    run_id, revision = "dataflow_run", "a" * 64
    ei.start()
    report["ei_run"] = ei.start_run(graph, packages, run_id, revision, eos.socket)
    report["eos_run"] = eos.start(eos_graph, run_id, revision, ei.path, edges)
    if report["eos_run"].get("ok") is not True:
      raise RuntimeError(f"EOS run rejected: {report['eos_run']}")
    assert ei.process is not None and eos.child is not None
    roots = [ei.process.pid, eos.child.pid]
    resources = ResourceSamples(roots)
    report["metrics_before_warmup"] = eos.metrics()
    report["metadata"] = eos.metadata()
    eos.enable()
    warmup_end = time.monotonic() + warmup
    while time.monotonic() < warmup_end:
      time.sleep(min(0.1, max(0, warmup_end - time.monotonic())))
    report["metrics_before"] = eos.metrics()
    start_ns = time.monotonic_ns()
    deadline = time.monotonic() + seconds
    next_sample = 0.0
    failed = False
    while time.monotonic() < deadline:
      now = time.monotonic()
      if now >= next_sample:
        resources.sample()
        next_sample = now + 1
      if (
        case.fail_after
        and not failed
        and time.monotonic_ns() - start_ns >= min(case.fail_after, seconds / 3) * 1e9
      ):
        eos.fail()
        failed = True
        report["source_failure_monotonic_ns"] = time.monotonic_ns()
      if ei.process.poll() is not None or eos.child.poll() is not None:
        raise RuntimeError("owner exited during measurement")
      time.sleep(min(0.05, max(0, deadline - time.monotonic())))
    end_ns = time.monotonic_ns()
    resources.sample()
    eos.disable()
    report["metrics_after"] = eos.metrics()
    report["eos_status"] = eos.status()
    if case.label == "mixed-heavy":
      report["export_probes"] = [
        eos.export_probe(path, port) for path, port in eos.outputs
      ]
    if case.fail_after:
      if not failed:
        raise AssertionError("source failure was not injected")
      probes = [
        eos_control(
          eos.socket,
          "pool_read",
          {
            "schema_version": 1,
            "core": "eos",
            "op": "pool_read",
            "run_id": run_id,
            "revision": revision,
            "node": path,
            "resource": "data",
            "method": "latest",
          },
        )
        for path, _ in eos.outputs
      ]
      report["source_failure_pool_reads"] = probes
      if any(probe.get("ok") is not False for probe in probes):
        raise AssertionError("failed source retained readable pool data")
    report["eos_stop_started_ns"] = time.monotonic_ns()
    report["eos_stop"] = eos.stop()
    report["eos_stop_ms"] = (time.monotonic_ns() - report["eos_stop_started_ns"]) / 1e6
    if report["eos_stop"].get("state") != "stopped":
      raise RuntimeError(f"EOS Stop unproven: {report['eos_stop']}")
    report["ei_stop_started_ns"] = time.monotonic_ns()
    report["ei_stop"] = ei.stop()
    report["ei_stop_ms"] = (time.monotonic_ns() - report["ei_stop_started_ns"]) / 1e6
    report["measurement_start_ns"], report["measurement_end_ns"] = start_ns, end_ns
    report["source_reports_whole_run_including_warmup"] = eos.reports()
    report["observed_source_callback_hz_whole_run"] = {
      key: (value["count"] - 1) * 1e9 / (value["last_ns"] - value["first_ns"])
      if value["last_ns"] > value["first_ns"]
      else None
      for key, value in eos.reports().items()
    }
    report["resources"] = resources.report()

    def measured():
      for row in iter_receipts(temporary / "ei"):
        if start_ns <= row["received_monotonic_ns"] <= end_ns:
          yield row

    report["summary"] = summarize_case(measured())
    report["all_receipts"] = summarize_case(
      iter_receipts(temporary / "ei"),
      offered_counts={key: value["successful"] for key, value in eos.reports().items()},
    )
    report["receipt_summaries"] = [
      json.loads(path.read_text()) for path in (temporary / "ei").glob("*.summary.json")
    ]
    if any(summary["errors"] for summary in report["receipt_summaries"]):
      raise AssertionError(
        "package rejected samples during a valid workload; inspect bounded error receipts"
      )
    expected_streams = case.sources * case.consumers
    rows = report["summary"]["streams"]
    report["unserved_streams"] = sorted(
      {
        (f"source{source}", f"consumer{consumer}")
        for source in range(case.sources)
        for consumer in range(case.consumers)
      }
      - {(row["source_id"], row["consumer_id"]) for row in rows}
    )
    if len(rows) != expected_streams or any(
      row["duplicate_count"] or row["reorder_count"] for row in rows
    ):
      raise AssertionError(f"missing consumer or invalid identity: {rows}")
    completion = {
      "admission": "source_to_admission",
      "part": "source_to_part",
      "context": "source_to_context",
    }[case.endpoint]
    if any(row["latency"][completion]["sample_count"] == 0 for row in rows):
      raise AssertionError(
        f"no completed {case.endpoint} endpoint for a measured stream"
      )
    if any(
      row["received_monotonic_ns"] > report["ei_stop_started_ns"]
      for row in iter_receipts(temporary / "ei")
    ):
      raise AssertionError("receipt entered after EI Stop began")
    if case.fail_after and any(
      row["received_monotonic_ns"]
      > report["source_failure_monotonic_ns"] + 1_000_000_000
      for row in iter_receipts(temporary / "ei")
    ):
      raise AssertionError(
        "failed source kept forwarding after bounded in-flight drainage"
      )
    rates = [row["received_count"] / ((end_ns - start_ns) / 1e9) for row in rows]
    report["delivered_hz_per_stream"] = rates
    report["fairness_min_max_rate_ratio"] = (
      min(rates) / max(rates) if max(rates) else None
    )
    report["measurement_note"] = (
      "Receive-window latencies/counts; source offered counts cover complete run including warmup and drainage. Pool metrics snapshots bracket warmup separately; measurement endpoint control calls add a small final sampling interval."
    )
    report["passed"] = True
  except BaseException as exc:
    report["passed"] = False
    report["error"] = f"{type(exc).__name__}: {exc}"
    raise
  finally:
    roots = list(
      set(roots) | {child.pid for child in (ei.process, eos.child) if child is not None}
    )
    tracked = {p["pid"]: p["start_ticks"] for p in process_tree(roots)} if roots else {}
    if resources is not None:
      for sample in resources.samples:
        tracked.update({p["pid"]: p["start_ticks"] for p in sample["processes"]})
    cleanup_errors = []
    for owner in (eos, ei):
      try:
        owner.close()
      except Exception as exc:  # noqa: BLE001 -- always attempt every independent cleanup and persist failures
        cleanup_errors.append(f"{type(exc).__name__}: {exc}")
    report["remaining_processes"] = [
      p
      for p in process_tree(list(tracked))
      if tracked.get(p["pid"]) == p["start_ticks"]
    ]
    if cleanup_errors or report["remaining_processes"]:
      report["passed"] = False
      report["cleanup_errors"] = cleanup_errors
    try:
      shutil.copytree(
        temporary,
        output / "runtime",
        ignore=lambda path, names: [
          name for name in names if (Path(path) / name).is_socket()
        ],
      )
    except (OSError, shutil.Error) as exc:
      report["passed"] = False
      report["evidence_error"] = str(exc)
    write_json(output / "report.json", report)
  if report["remaining_processes"]:
    raise AssertionError("owner process tree survived cleanup")
  if not report["passed"]:
    raise AssertionError("cleanup or evidence persistence failed; inspect report.json")
  return report


def main() -> None:
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument(
    "--output", type=Path, required=True, help="Ignored evidence directory"
  )
  parser.add_argument("--bin-dir", type=Path, default=Path("target/release"))
  parser.add_argument(
    "--suite", choices=("smoke", "matrix", "baseline", "soak"), default="smoke"
  )
  parser.add_argument("--seconds", type=float, default=5)
  parser.add_argument("--warmup", type=float, default=1)
  parser.add_argument("--runs", type=int, default=1)
  parser.add_argument("--labels", nargs="+", help="Only selected case labels")
  arguments = parser.parse_args()
  if (
    not 0.1 <= arguments.seconds <= 600
    or not 0 <= arguments.warmup <= 30
    or not 1 <= arguments.runs <= 10
  ):
    parser.error("seconds must be 0.1..600, warmup 0..30, runs 1..10")
  selected = cases(arguments.suite)
  if arguments.labels:
    labels = set(arguments.labels)
    if labels - {case.label for case in selected}:
      parser.error("unknown label for selected suite")
    selected = [case for case in selected if case.label in labels]
  if any(case.fail_after for case in selected) and arguments.seconds < 2:
    parser.error("source-failure cases require at least two measured seconds")
  arguments.output.mkdir(parents=True, exist_ok=False)
  write_json(
    arguments.output / "invocation.json",
    {
      "argv": sys.argv,
      "cases": [asdict(case) for case in selected],
      "seconds": arguments.seconds,
      "warmup": arguments.warmup,
      "runs": arguments.runs,
    },
  )
  binaries = arguments.bin_dir.resolve()
  write_json(
    arguments.output / "environment.json",
    environment_metadata(
      {
        "eos_owner": binaries / "aether-profile",
        "eos_worker": binaries / "aether-runtime",
        "python": sys.executable,
        "runner_source": Path(__file__),
        "ei_fixture_source": Path(__file__).with_name("fixtures") / "context_worker.py",
        "eos_fixture_source": Path(__file__).with_name("fixtures") / "eos_source.c",
        "ei_setup_source": Path(__file__).with_name("context_fixture.py"),
        "eos_setup_source": Path(__file__).with_name("eos_fixture.py"),
      },
      repo_root=ROOT,
    ),
  )
  completed = []
  for run in range(arguments.runs):
    for case in selected:
      label = f"{case.label}-{run + 1}"
      print(json.dumps({"event": "start", "case": label}), flush=True)
      try:
        report = run_case(
          case, arguments.output / label, binaries, arguments.seconds, arguments.warmup
        )
        completed.append(
          {
            "label": label,
            "passed": report["passed"],
            "receipt_count": report["summary"]["receipt_count"],
          }
        )
      except Exception as exc:  # noqa: BLE001 -- finish independent cases, retain failures, and exit nonzero
        (arguments.output / label).mkdir(exist_ok=True)
        (arguments.output / label / "failure.log").write_text(traceback.format_exc())
        completed.append(
          {
            "label": label,
            "passed": False,
            "error": f"{type(exc).__name__}: {exc}"[:1024],
          }
        )
      write_json(arguments.output / "index.json", completed)
      print(json.dumps({"event": "done", **completed[-1]}), flush=True)
  if any(not case["passed"] for case in completed):
    raise SystemExit(1)


if __name__ == "__main__":
  main()
