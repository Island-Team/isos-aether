"""Optional installed-package MuJoCo joint-to-context qualification.

Run separately from timed matrices. Explicit package/config paths are required;
no package installation or user configuration changes occur. Native simulation
source time is preserved; only EI receive-to-context latency is reported.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import tomllib
from pathlib import Path
from typing import Any

from tests.ei.benchmarks.context_fixture import (
  ContextOwner,
  add_context_consumers,
  iter_receipts,
)
from tests.ei.benchmarks.dataflow_report import latency_summary
from tests.ei.benchmarks.dataflow_resources import process_tree
from tests.ei.benchmarks.eos_fixture import REPO, control, digest, write_json

EXPORT_TYPE = "eos.pool.custom.mujoco_joint@v0.2"
EXPORT_PACKAGE = {"id": "benchmark/mujoco-export", "version": "0.2.0"}
SOURCE = "eos/pool/custom/joints"
TARGET = "ei/bridge/bench/input_0_0"


def audit(package: Path, config_path: Path) -> dict[str, Any]:
  receipt = json.loads((package / "receipt.json").read_text())
  for name, field in [
    ("release.json", "release_sha256"),
    ("node-types.json", "sidecar_sha256"),
  ]:
    if digest(package / name) != receipt[field]:
      raise ValueError(f"installed {name} digest does not match receipt")
  release = json.loads((package / "release.json").read_text())
  config = tomllib.loads(config_path.read_text())
  if config["package"]["id"] != release["id"]:
    raise ValueError("package configuration identity mismatch")
  service = next(
    item
    for item in release["node_contributions"]["runtime_services"]
    if item["id"] == "native"
  )
  resources = json.loads((package / "package-resources.json").read_text())["resources"]
  scene = next(
    item
    for item in resources
    if item["kind"] == "scene" and item["id"] == config["services"]["native"]["scene"]
  )
  scene_path = package / scene["path"]
  if digest(scene_path) != scene["sha256"]:
    raise ValueError("installed scene digest mismatch")
  mujoco_root = Path(config["host"]["mujoco_root"])
  if not (mujoco_root / "lib/libmujoco.so.3.3.1").is_file():
    raise ValueError("configured MuJoCo runtime library is absent")
  sidecar = json.loads((package / "node-types.json").read_text())
  library = next(item for item in sidecar["adapters"] if item["family"] == "mujoco-v2")
  if digest(package / library["library"]) != library["sha256"]:
    raise ValueError("installed native adapter digest mismatch")
  return {
    "package": {"id": release["id"], "version": release["version"]},
    "service": service,
    "scene": str(scene_path),
    "mujoco_root": str(mujoco_root),
    "library": library,
    "release_sha256": digest(package / "release.json"),
    "sidecar_sha256": digest(package / "node-types.json"),
    "entrypoint_sha256": digest(package / service["entrypoint"]),
    "config_sha256": digest(config_path),
  }


def prepare_graph(
  root: Path, package: Path, details: dict[str, Any], hz: int
) -> tuple[dict[str, Any], Path, list[dict[str, Any]]]:
  pin = details["package"]
  export_port = {
    "name": "data",
    "data_type": "joint_state@v0.2",
    "required": False,
    "description": "Observed native MuJoCo joints",
    "transport": "in_process",
    "delivery_mode": "event",
    "data_class": "observation",
    "contract": {"owner": "eos", "id": "joint_state@v0.2", "version": "0.2"},
  }
  store = root / "export-package"
  store.mkdir()
  sidecar = store / "node-types.json"
  write_json(
    sidecar,
    {
      "package": EXPORT_PACKAGE,
      "libraries": [],
      "node_types": [
        {
          "id": EXPORT_TYPE,
          "core": "eos",
          "layer": "pool",
          "group": "custom",
          "kind": "software",
          "lifecycle": "internal",
          "description": "Test-only native joint export",
          "capabilities": ["pool", "export"],
          "inputs": [],
          "outputs": [export_port],
          "settings": [],
          "implementation": {
            "kind": "host_pool",
            "interface": "pool_export",
            "version": "1",
          },
        }
      ],
    },
  )
  write_json(
    store / "receipt.json",
    {
      "local_link": str(store),
      "payload_sha256": "b" * 64,
      "sidecar_sha256": digest(sidecar),
    },
  )
  write_json(
    store / "release.json",
    {
      "contract": "isos.package@v1",
      "schema_version": "0.2.0",
      **EXPORT_PACKAGE,
      "kind": "backend",
      "source_commit": "a" * 40,
      "assets": [
        {
          "name": "fixture.tar.gz",
          "url": "https://github.com/vendor/fixture/releases/download/v0.2.0/fixture.tar.gz",
          "sha256": "d" * 64,
          "size_bytes": 1,
          "os": "linux",
          "arch": "x86_64",
        }
      ],
    },
  )
  arm = {
    "id": "arm",
    "node_type": "eos.hardware.manipulator.device@v0.2",
    "package": pin,
    "label": "MuJoCo arm observation",
    "description": "Installed native hardware interface",
    "frame_id": "robot_base",
    "joint_names": [
      "shoulder_pan_joint",
      "shoulder_lift_joint",
      "elbow_joint",
      "wrist_1_joint",
      "wrist_2_joint",
      "wrist_3_joint",
    ],
    "capabilities": ["joint_positions"],
    "adapter": {
      "type": "mujoco-v2",
      "package": pin,
      "settings": {
        "device_id": "arm-0",
        "service_instance": "native",
        "frequency_hz": hz,
      },
    },
    "health_timing": {"poll_interval_ms": 100, "stale_after_ms": 5000},
    "observation": {"max_rate_hz": hz, "max_payload_bytes": 4096},
    "movement": {
      "modes": ["joint_positions"],
      "limits": {"max_joint_position_rad": 3.14},
    },
  }
  graph = {
    "version": "0.2.1",
    "robot": {"id": "mujoco-bench", "name": "Native package qualification"},
    "cores": {
      "eos": {
        "pools": {
          "joints": {
            "kind": "status",
            "source_node": "eos/pool/ingest/joints",
            "source_port": "data",
            "type_id": "joint_state@v0.2",
            "max_sample_bytes": 4096,
            "capacity_bytes": 12288,
            "max_age_ms": 5000,
          }
        },
        "layers": {
          "hardware": {"groups": {"manipulator": {"nodes": {"arm": arm}}}},
          "pool": {
            "groups": {
              "ingest": {
                "nodes": {
                  "joints": {
                    "id": "joints",
                    "label": "Joint writer",
                    "description": "Native observation writer",
                    "node_type": "eos.pool.ingest.writer@v0.2",
                    "inputs": {
                      "data": {
                        "node": "eos/hardware/manipulator/arm",
                        "output": "observation",
                      }
                    },
                  }
                }
              },
              "custom": {
                "nodes": {
                  "joints": {
                    "id": "joints",
                    "label": "Joint export",
                    "description": "Typed joint export",
                    "node_type": EXPORT_TYPE,
                    "package": EXPORT_PACKAGE,
                    "resources": {
                      "data": {
                        "pool": "joints",
                        "access": "copy",
                        "selection": "newer",
                        "max_age_ms": 5000,
                        "lease_ms": 60000,
                        "max_borrowed_bytes": 4096,
                        "max_copy_bytes": 262144,
                      }
                    },
                  }
                }
              },
            }
          },
        },
      }
    },
  }
  packages = [
    {**pin, "path": str(package), "payload_root": str(package)},
    {**EXPORT_PACKAGE, "path": str(store), "payload_root": str(store)},
  ]
  return graph, sidecar, packages


def prepare_consumer(root: Path) -> tuple[dict[str, Any], list[dict[str, Any]]]:
  # Derive the temporary workload from the single existing authored demo.
  graph = json.loads(
    (REPO / "tests/fixtures/graph/mock-control.nodes.json").read_text()
  )
  packages = add_context_consumers(graph, [(SOURCE, "data")], root)
  package = Path(packages[0]["path"])
  release_path = package / "release.json"
  release = json.loads(release_path.read_text())
  port = release["node_contributions"]["node_types"][0]["inputs"][0]
  port["data_type"] = port["contract"]["id"] = "joint_state@v0.2"
  write_json(release_path, release)
  worker = Path(__file__).with_name("fixtures") / "mujoco_worker.py"
  (package / "context-worker").write_text(
    f"#!/bin/sh\nexec {shlex.quote(sys.executable)} {shlex.quote(str(worker))}\n"
  )
  return graph, packages


def terminate(child: subprocess.Popen[bytes] | None) -> None:
  if child is None:
    return
  try:
    os.killpg(child.pid, signal.SIGTERM)
  except ProcessLookupError:
    pass
  try:
    child.wait(timeout=5)
  except subprocess.TimeoutExpired:
    os.killpg(child.pid, signal.SIGKILL)
    child.wait(timeout=5)


def run(
  package: Path,
  config_path: Path,
  binary_dir: Path,
  output: Path,
  seconds: float,
  hz: int,
) -> dict[str, Any]:
  output.mkdir(parents=True, exist_ok=False)
  report: dict[str, Any] = {
    "qualified": False,
    "configured_hz": hz,
    "requested_seconds": seconds,
    "source_clock": "simulation",
    "source_to_ei_ns": None,
    "source_to_context_ns": None,
    "scope": "installed native hardware -> writer -> pool -> typed joint export -> real EI owner -> test adapter composing actual context classes",
    "context_freshness": "EI receive UTC; source simulation freshness unavailable",
  }
  tracked: dict[int, int] = {}
  native = eos = None
  ei = None
  temporary = None
  owner_socket = None
  run_id, revision = "mujoco-qualification", "a" * 64
  try:
    details = audit(package, config_path)
    report["package"] = {
      key: value
      for key, value in details.items()
      if key.endswith("sha256") or key == "package"
    }
    report["demo_sha256"] = digest(
      REPO / "tests/fixtures/graph/mock-control.nodes.json"
    )
    report["owner_sha256"] = digest(binary_dir / "aether-profile")
    report["runtime_sha256"] = digest(binary_dir / "aether-runtime")
    temporary = tempfile.TemporaryDirectory(prefix="mujoco-ei-")
    root = Path(temporary.name)
    run_id, revision = "mujoco-qualification", "a" * 64
    pin = details["package"]
    generation = hashlib.sha256(
      f"{run_id}:{revision}:{pin['id']}@{pin['version']}/native".encode()
    ).hexdigest()
    socket_path = root / "native.sock"
    service = details["service"]
    args = [
      arg.replace("${socket}", str(socket_path)).replace(
        "${resource.scene.path}", details["scene"]
      )
      for arg in service["args"]
    ]
    env = {
      **os.environ,
      "LD_LIBRARY_PATH": str(Path(details["mujoco_root"]) / "lib"),
      "ISOS_PACKAGE_GENERATION": generation,
      "MUJOCO_GUI": "0",
    }
    with (
      (output / "native.log").open("wb") as native_log,
      (output / "eos.log").open("wb") as eos_log,
    ):
      native = subprocess.Popen(
        [str(package / service["entrypoint"]), *args],
        env=env,
        stdout=native_log,
        stderr=subprocess.STDOUT,
        start_new_session=True,
      )
      deadline = time.monotonic() + 30
      while not socket_path.exists():
        if native.poll() is not None or time.monotonic() >= deadline:
          raise RuntimeError(
            "native headless service unavailable; see native.log (including EGL readiness)"
          )
        time.sleep(0.02)
      eos_graph, sidecar, packages = prepare_graph(root, package, details, hz)
      ei_graph, ei_packages = prepare_consumer(root)
      ei = ContextOwner(root)
      ei.start()
      owner_socket = root / "eos.sock"
      library = package / details["library"]["library"]
      eos = subprocess.Popen(
        [
          str(binary_dir / "aether-profile"),
          "owner",
          "--socket",
          str(owner_socket),
          "--node-types",
          str(package / "node-types.json"),
          "--node-types",
          str(sidecar),
          "--adapter-library",
          f"mujoco-v2={library}@{digest(library)}",
        ],
        env={**os.environ, "ISOS_LOG_DIR": str(root)},
        stdout=eos_log,
        stderr=subprocess.STDOUT,
        start_new_session=True,
      )
      deadline = time.monotonic() + 10
      while not owner_socket.exists():
        if eos.poll() is not None or time.monotonic() >= deadline:
          raise RuntimeError("EOS owner startup failed; see eos.log")
        time.sleep(0.01)
      ei.start_run(ei_graph, ei_packages, run_id, revision, owner_socket)
      handoff = {
        "package": pin,
        "service_instance": "native",
        "socket_path": str(socket_path),
        "service_generation": generation,
        "config_digest": details["config_sha256"],
      }
      reply = control(
        owner_socket,
        "run",
        {
          "schema_version": 1,
          "core": "eos",
          "op": "run",
          "run_id": run_id,
          "revision": revision,
          "graph": eos_graph,
          "packages": packages,
          "endpoints": {
            "ei_owner_socket": {"path": str(ei.path)},
            "eos_to_ei_edges": [
              {
                "source": SOURCE,
                "output": "data",
                "target": TARGET,
                "input": "sample",
              }
            ],
            "package_services": {"eos/hardware/manipulator/arm": handoff},
          },
          "launch": {
            "sha256": digest(binary_dir / "aether-runtime"),
            "args": [],
            "env": {},
          },
        },
      )
      report["run"] = reply
      if reply.get("ok") is not True:
        raise RuntimeError(f"EOS Run rejected: {reply}")
      assert ei.process is not None
      tracked.update(
        {
          item["pid"]: item["start_ticks"]
          for item in process_tree([native.pid, eos.pid, ei.process.pid])
        }
      )
      started = time.monotonic_ns()
      time.sleep(seconds)
      ended = time.monotonic_ns()
      report["stop"] = control(
        owner_socket,
        "stop",
        {
          "schema_version": 1,
          "core": "eos",
          "op": "stop",
          "run_id": run_id,
          "revision": revision,
        },
      )
      report["ei_stop"] = ei.stop()
      shutil.copyfile(root / "ei-owner.log", output / "ei-owner.log")
      rows = [
        row
        for row in iter_receipts(root)
        if started <= row["received_monotonic_ns"] <= ended
      ]
      report["window"] = {
        "start_monotonic_ns": started,
        "end_monotonic_ns": ended,
        "duration_ns": ended - started,
      }
      write_json(output / "receipts.json", rows)
      report["deliveries"] = len(rows)
      report["delivery_hz"] = len(rows) * 1e9 / (ended - started)
      latencies = sorted(
        row["context_monotonic_ns"] - row["received_monotonic_ns"]
        for row in rows
        if "context_monotonic_ns" in row
      )
      report["receive_to_context_ns"] = latency_summary(latencies)
      report["receipt_summaries"] = [
        json.loads(path.read_text()) for path in root.glob("*.summary.json")
      ]
      report["qualified"] = bool(
        rows
        and latencies
        and report["stop"].get("state") == "stopped"
        and report["ei_stop"].get("terminal", {}).get("worker_exited") is True
        and report["receipt_summaries"]
        and all(summary["errors"] == 0 for summary in report["receipt_summaries"])
      )
      if not report["qualified"]:
        raise RuntimeError(
          "no complete hardware-to-context delivery or Stop unconfirmed"
        )
  except Exception as exc:  # noqa: BLE001 -- qualification records exact unavailable boundary
    report["blockage"] = f"{type(exc).__name__}: {exc}"
  finally:
    cleanup_errors: list[str] = []
    roots = [
      child.pid
      for child in (native, eos, ei.process if ei is not None else None)
      if child is not None
    ]
    tracked.update({item["pid"]: item["start_ticks"] for item in process_tree(roots)})

    def attempt(label: str, operation: Any) -> None:
      try:
        operation()
      except Exception as exc:  # noqa: BLE001 -- attempt every cleanup independently
        cleanup_errors.append(f"{label}: {type(exc).__name__}: {exc}")

    if (
      eos is not None
      and eos.poll() is None
      and owner_socket is not None
      and owner_socket.exists()
      and report.get("stop", {}).get("state") != "stopped"
    ):
      attempt(
        "EOS Stop",
        lambda: control(
          owner_socket,
          "stop",
          {
            "schema_version": 1,
            "core": "eos",
            "op": "stop",
            "run_id": run_id,
            "revision": revision,
          },
          timeout=5,
        ),
      )
    if ei is not None:
      if (
        ei.run_id
        and ei.process is not None
        and ei.process.poll() is None
        and report.get("ei_stop", {}).get("terminal", {}).get("worker_exited")
        is not True
      ):
        attempt("EI Stop", ei.stop)
      attempt("EI close", ei.close)
      attempt("EI process termination", lambda: terminate(ei.process))
    attempt("EOS process termination", lambda: terminate(eos))
    attempt("native process termination", lambda: terminate(native))
    remaining = [
      item
      for item in process_tree(list(tracked))
      if tracked.get(item["pid"]) == item["start_ticks"]
    ]
    report["tracked_processes"] = [
      {"pid": pid, "start_ticks": ticks} for pid, ticks in tracked.items()
    ]
    report["remaining_processes"] = remaining
    if temporary is not None:

      def preserve() -> None:
        runtime = output / "runtime-evidence"
        runtime.mkdir(exist_ok=True)
        for source in Path(temporary.name).rglob("*"):
          if source.is_file():
            target = runtime / source.relative_to(temporary.name)
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, target)

      attempt("runtime evidence", preserve)
      attempt("temporary directory removal", temporary.cleanup)
    report["cleanup_errors"] = cleanup_errors
    if cleanup_errors or remaining:
      report["qualified"] = False
    write_json(output / "report.json", report)
  return report


def main() -> None:
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("--package-root", type=Path, required=True)
  parser.add_argument("--config", type=Path, required=True)
  parser.add_argument("--bin-dir", type=Path, default=REPO / "target/release")
  parser.add_argument("--output", type=Path, required=True)
  parser.add_argument("--seconds", type=float, default=5)
  parser.add_argument("--hz", type=int, default=30)
  args = parser.parse_args()
  if not 1 <= args.seconds <= 30 or not 1 <= args.hz <= 1000:
    parser.error("seconds must be1..30 and hz1..1000")
  result = run(
    args.package_root.resolve(),
    args.config.resolve(),
    args.bin_dir.resolve(),
    args.output.resolve(),
    args.seconds,
    args.hz,
  )
  write_json(
    args.output.resolve() / "invocation.json",
    {"argv": sys.argv, "python": sys.executable},
  )
  print(json.dumps(result, indent=2))
  raise SystemExit(0 if result["qualified"] else 2)


if __name__ == "__main__":
  main()
