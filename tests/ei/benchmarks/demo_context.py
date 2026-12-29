"""Measure the demo's unchanged built-in part→compiler binding in a real owner.

This is a bounded HTTP control roundtrip benchmark, excluding EOS and inference.
"""

from __future__ import annotations

import argparse
import copy
import hashlib
import json
import shutil
import tempfile
import time
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from tests.ei.benchmarks.context_fixture import ROOT, ContextOwner, control
from tests.ei.benchmarks.dataflow_report import environment_metadata, latency_summary

PART = "ei/cognition/context/part"
COMPILER = "ei/cognition/context/compiler"
DEMO = ROOT / "tests/fixtures/graph/mock-control.nodes.json"


def demo_projection() -> tuple[dict[str, Any], dict[str, Any]]:
  """Select the two authored nodes without changing settings or their binding."""
  raw = DEMO.read_bytes()
  graph = json.loads(raw)
  selected = {path: copy.deepcopy(graph["nodes"][path]) for path in (PART, COMPILER)}
  assert selected[COMPILER]["inputs"]["section"] == {"node": PART, "output": "section"}
  projection: dict[str, Any] = {
    "version": "0.2.1",
    "robot": {},
    "cores": {
      "ei": {
        "layers": {
          "cognition": {
            "groups": {
              "context": {
                "nodes": {
                  path.rsplit("/", 1)[1]: node for path, node in selected.items()
                }
              }
            }
          }
        }
      }
    },
  }
  proof = {
    "source": str(DEMO),
    "sha256": hashlib.sha256(raw).hexdigest(),
    "authored_version": graph["version"],
    "selected_nodes": selected,
    "projection": "Two unchanged demo nodes; compiler section binding preserved. Owner projection format0.2.1; no alternate saved graph.",
    "excluded": "EOS transport, observation admission, model inference and actuators",
  }
  return projection, proof


def run(output: Path, *, items: int = 12, interval_ms: int = 20) -> dict[str, Any]:
  """Validate semantic output while reporting finite caller-observed HTTP times."""
  if not 1 <= items <= 16 or not 0 <= interval_ms <= 1000:
    raise ValueError("items must be 1..16; interval_ms must be 0..1000")
  output.mkdir(parents=True, exist_ok=False)
  projection, proof = demo_projection()
  report: dict[str, Any] = {
    "proof": proof,
    "items": items,
    "interval_ms": interval_ms,
    "clock": "same-host CLOCK_MONOTONIC",
    "measurement": "HTTP request construction, Unix socket roundtrip, node input and synchronous local graph delivery; compile reply also includes JSON decode/output verification. No one-way/internal stage latency claim.",
    "environment": environment_metadata(
      {
        "benchmark_source": Path(__file__),
        "owner_source": ROOT / "ei/core/system/owner_service.py",
      },
      repo_root=ROOT,
    ),
  }
  (output / "demo-projection.json").write_text(json.dumps(projection, indent=2) + "\n")
  with tempfile.TemporaryDirectory(prefix="dc-") as temporary:
    owner = ContextOwner(Path(temporary))
    try:
      owner.start()
      owner.run_id, owner.revision = "demo-context", "a" * 64
      status, reply = control(
        owner.path,
        "run",
        {
          "schema_version": 1,
          "core": "ei",
          "op": "run",
          "run_id": owner.run_id,
          "revision": owner.revision,
          "graph": projection,
          "packages": [],
          "endpoints": {
            "eos_gateway": {"transport": "tcp", "host": "127.0.0.1", "port": 17002}
          },
          "launch": {
            "sha256": hashlib.sha256((ROOT / "ei/bin/ei").read_bytes()).hexdigest(),
            "args": [],
            "env": {},
          },
        },
      )
      assert status == 200, reply
      report["run"] = reply
      receipts = []

      def node_input(node: str, port: str, payload: dict[str, Any]):
        return control(
          owner.path,
          "node-input",
          {
            "schema_version": 1,
            "core": "ei",
            "op": "node-input",
            "run_id": owner.run_id,
            "revision": owner.revision,
            "node": node,
            "data": {"port": port, "payload": payload},
          },
        )

      for sequence in range(1, items + 1):
        stamp = datetime.now(UTC).isoformat()
        base = {
          "message_id": f"status-{sequence}",
          "source_id": "sim",
          "source_time": stamp,
          "sequence": sequence,
        }
        expected = {"position_rad": [sequence / 100], "fixture_sequence": sequence}
        started = time.monotonic_ns()
        status, rendered = node_input(
          PART, "status", {**base, "part_id": "arm", "status": expected}
        )
        part_done = time.monotonic_ns()
        assert status == 200 and len(rendered["outputs"]) == 1, rendered
        assert json.loads(rendered["outputs"][0]["payload"]["text"]) == expected
        status, goal = node_input(
          COMPILER,
          "goal",
          {
            **base,
            "message_id": f"goal-{sequence}",
            "source_id": "operator",
            "text": "Describe the current demo arm state.",
          },
        )
        assert status == 200, goal
        compile_started = time.monotonic_ns()
        status, compiled = node_input(
          COMPILER, "compile", {"request_id": f"demo-{sequence}"}
        )
        assert status == 200, compiled
        outputs = compiled["outputs"]
        assert sorted(item["port"] for item in outputs) == ["model_input", "request"]
        ports = {item["port"]: item["payload"] for item in outputs}
        request = ports["request"]
        assert request["request_id"] == f"demo-{sequence}"
        assert ports["model_input"] == {
          **request,
          "protocol": "model_input/1",
          "image_ref": None,
        }
        context = json.loads(request["messages"][-1]["content"])
        assert context["context_id"] == f"demo-{sequence}"
        assert len(context["sections"]) == 1
        section = context["sections"][0]
        assert section["sequence"] == sequence and section["source_time"] == stamp
        assert json.loads(section["text"]) == expected
        completed = time.monotonic_ns()
        receipts.append(
          {
            "sequence": sequence,
            "part_http_roundtrip_ns": part_done - started,
            "compile_http_roundtrip_and_verify_ns": completed - compile_started,
            "status_to_verified_context_http_ns": completed - started,
            "request": request,
          }
        )
        if interval_ms:
          time.sleep(interval_ms / 1000)
      report["receipts"] = receipts
      report["summary"] = {
        key: latency_summary([row[key] for row in receipts])
        for key in (
          "part_http_roundtrip_ns",
          "compile_http_roundtrip_and_verify_ns",
          "status_to_verified_context_http_ns",
        )
      }
      report["stop"] = owner.stop()
      status, reply = node_input(COMPILER, "compile", {"request_id": "after-stop"})
      assert status == 409 and reply["error"] == "run_identity_mismatch", reply
      report["after_stop"] = {"status": status, "reply": reply}
      assert hashlib.sha256(DEMO.read_bytes()).hexdigest() == proof["sha256"]
      report["source_unchanged"] = True
      report["passed"] = True
    except BaseException as exc:
      report["passed"] = False
      report["error"] = f"{type(exc).__name__}: {exc}"
      raise
    finally:
      try:
        owner.close()
      except Exception as exc:  # noqa: BLE001 -- persist cleanup failures independently
        report["passed"] = False
        report["cleanup_error"] = f"{type(exc).__name__}: {exc}"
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
      (output / "report.json").write_text(
        json.dumps(report, indent=2, allow_nan=False) + "\n"
      )
  if not report["passed"]:
    raise RuntimeError(
      "demo owner cleanup or evidence persistence failed; inspect report.json"
    )
  return report


def main() -> None:
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("--output", type=Path, required=True)
  parser.add_argument("--items", type=int, default=12)
  parser.add_argument("--interval-ms", type=int, default=20)
  args = parser.parse_args()
  result = run(args.output, items=args.items, interval_ms=args.interval_ms)
  print(
    json.dumps(
      {"passed": result["passed"], "items": result["items"], "output": str(args.output)}
    )
  )


if __name__ == "__main__":
  main()
