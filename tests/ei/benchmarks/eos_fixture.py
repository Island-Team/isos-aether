"""Real EOS owner/native hardware fixture for JSON pool export benchmarks.

Workloads use a contributed JSON envelope. Image/cloud/tensor cases exercise JSON
payload shape and size; they do not qualify the separate raw media ABI or Vision
route. The fixture is linked like the existing Rust pool smoke package fixtures.
"""

from __future__ import annotations

import hashlib
import json
import os
import signal
import socket
import subprocess
import time
from pathlib import Path
from typing import Any

REPO = Path(__file__).resolve().parents[3]
TYPE_ID = "eos.bench.sample@v0.2"
PACKAGE = {"id": "vendor/eos-ei-bench", "version": "0.2.0"}
WORKLOADS = (
  "joint",
  "health",
  "text",
  "detections",
  "pose",
  "image",
  "cloud",
  "tensor",
)


def digest(path: Path) -> str:
  return hashlib.sha256(path.read_bytes()).hexdigest()


def write_json(path: Path, value: Any) -> None:
  path.write_text(json.dumps(value, separators=(",", ":")), encoding="utf-8")


def control(
  path: Path, op: str, body: dict[str, Any], timeout: float = 30
) -> dict[str, Any]:
  payload = json.dumps(body, separators=(",", ":")).encode()
  with socket.socket(socket.AF_UNIX) as stream:
    stream.settimeout(timeout)
    stream.connect(str(path))
    stream.sendall(
      f"POST /v1/{op} HTTP/1.1\r\nHost: owner\r\nContent-Length: {len(payload)}\r\nConnection: close\r\n\r\n".encode()
      + payload
    )
    response = bytearray()
    while chunk := stream.recv(65536):
      response.extend(chunk)
  _, separator, content = bytes(response).partition(b"\r\n\r\n")
  if not separator:
    raise RuntimeError(f"invalid owner response: {response[:200]!r}")
  return json.loads(content)


def sample_descriptor() -> dict[str, Any]:
  return {
    "id": TYPE_ID,
    "version": "0.2",
    "purpose": "Timestamped bounded benchmark JSON payload; no actuator authority",
    "media_type": "application/json",
    "codec": "json_v1",
    "max_payload_bytes": 32768,
    "schema": {
      "type": "object",
      "additionalProperties": False,
      "required": [
        "sample",
        "source_unix_ns",
        "workload",
        "data",
        "sentinel",
        "padding",
      ],
      "properties": {
        "sample": {
          "type": "object",
          "additionalProperties": False,
          "required": ["source_time_ns", "clock", "sequence", "frame_id"],
          "properties": {
            "source_time_ns": {"type": "integer", "minimum": 0},
            "sequence": {"type": "integer", "minimum": 0},
            "clock": {"const": "monotonic"},
            "frame_id": {"type": "string", "minLength": 1},
          },
        },
        "source_unix_ns": {"type": "integer", "minimum": 0},
        "workload": {"enum": list(WORKLOADS)},
        "data": {"type": "object"},
        "sentinel": {"const": "isos-bench-v1"},
        "padding": {"type": "string"},
      },
    },
  }


def port(name: str) -> dict[str, Any]:
  return {
    "name": name,
    "data_type": TYPE_ID,
    "required": False,
    "description": "Bounded benchmark JSON",
    "transport": "in_process",
    "delivery_mode": "event",
    "data_class": "observation",
    "contract": {"owner": "eos", "id": TYPE_ID, "version": "0.2"},
  }


def json_decoded_bound(encoded: bytes) -> int:
  """Mirror pool_runtime::decoded_bound for a fixture's complete JSON payload.

  Count structural tokens outside strings, including escaped quotes correctly;
  using byte size alone underestimates dense arrays and object metadata.
  """
  quoted = escaped = False
  tokens = 1
  for byte in encoded:
    if quoted:
      if escaped:
        escaped = False
      elif byte == 92:
        escaped = True
      elif byte == 34:
        quoted = False
    elif byte == 34:
      quoted = True
    elif byte in b"{}[],:":
      tokens += 1
  return tokens * 128 + len(encoded) + 8192


def _data(workload: str) -> dict[str, Any]:
  return {
    "joint": {
      "joint_names": ["joint0"],
      "position_rad": [0.25],
      "velocity_rad_s": [0.0],
    },
    "health": {"state": "ready", "temperature_c": 30, "faults": []},
    "text": {"text": "fixture observation", "source": "sensor"},
    "detections": {
      "detections": [{"label": "fixture", "score": 0.9, "box": [0, 0, 20, 20]}]
    },
    "pose": {"position_m": [0, 0, 1], "orientation_xyzw": [0, 0, 0, 1]},
    "image": {"width_px": 8, "height_px": 8, "encoding": "rgb8", "data": "A" * 256},
    "cloud": {"points_xyz_m": [[0.1, 0.2, 0.3]] * 8},
    "tensor": {"shape": [8], "dtype": "float32", "values": [0.5] * 8},
  }[workload]


class EosFixture:
  """Prepare outside measurement, then start a real EOS owner/worker pair."""

  def __init__(
    self,
    root: Path,
    binary_dir: Path,
    *,
    sources: int = 1,
    hz: float = 100,
    workload: str = "joint",
    payload_bytes: int = 1024,
    max_sample_bytes: int | None = None,
    budget_bytes: int | None = None,
  ) -> None:
    if (
      not 1 <= sources <= 4
      or not 1 <= hz <= 1000
      or workload not in (*WORKLOADS, "mixed")
    ):
      raise ValueError("requires 1..4 sources, 1..1000 Hz and a known JSON workload")
    if not 512 <= payload_bytes <= 32768:
      raise ValueError(
        "payload_bytes is the target encoded JSON payload size, 512..32768"
      )
    self.root = root.resolve()
    self.root.mkdir(parents=True, exist_ok=True)
    self.binary_dir = binary_dir.resolve()
    self.sources, self.hz, self.workload = sources, hz, workload
    self.payload_bytes = payload_bytes
    self.max_sample_bytes = (
      max_sample_bytes if max_sample_bytes is not None else payload_bytes
    )
    self.budget_bytes = budget_bytes
    self.copy_plans: list[dict[str, int]] = []
    self.socket = self.root / "eos.sock"
    self.owner_socket = self.socket
    self.child: subprocess.Popen[bytes] | None = None
    self.run_id, self.revision = "", ""
    self.log: Any = None
    self.library = self.root / "lib/source.so"
    self.library.parent.mkdir(exist_ok=True)
    self.store = self.root / "store"
    self.store.mkdir(exist_ok=True)
    self._prepare()

  @property
  def outputs(self) -> list[tuple[str, str]]:
    return [(f"eos/pool/custom/export{index}", "data") for index in range(self.sources)]

  @property
  def packages(self) -> list[dict[str, Any]]:
    return [{**PACKAGE, "path": str(self.store), "payload_root": str(self.root)}]

  def _prepare(self) -> None:
    source = Path(__file__).with_name("fixtures") / "eos_source.c"
    subprocess.run(
      [
        "cc",
        "-shared",
        "-fPIC",
        "-O2",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-I",
        str(REPO / "contract/node"),
        f"-DFIXTURE_ROOT={json.dumps(str(self.root))}",
        str(source),
        "-o",
        str(self.library),
      ],
      check=True,
      capture_output=True,
    )
    for index in range(self.sources):
      actual_workload = (
        ("joint", "text", "detections", "cloud")[index % 4]
        if self.workload == "mixed"
        else self.workload
      )
      payload = {
        "sample": {
          "source_time_ns": 10**19,
          "clock": "monotonic",
          "sequence": 10**19,
          "frame_id": f"source{index}",
        },
        "source_unix_ns": 10**19,
        "workload": actual_workload,
        "data": _data(actual_workload),
        "sentinel": "isos-bench-v1",
        "padding": "",
      }
      # Scale semantic data too, so context serialization exercises the heavy case.
      spare = max(
        0, self.payload_bytes - len(json.dumps(payload, separators=(",", ":"))) - 64
      )
      data = payload["data"]
      if actual_workload == "text":
        data["text"] += " semantic observation" * (spare // 21)
      elif actual_workload == "detections":
        data["detections"] *= max(1, spare // 80)
      elif actual_workload == "cloud":
        data["points_xyz_m"] *= max(1, spare // 128)
      elif actual_workload == "tensor":
        data["values"] *= max(1, spare // 32)
        data["shape"] = [len(data["values"])]
      elif actual_workload == "image":
        data["data"] += "A" * (spare // 4 * 4)
        data["width_px"] = 1
        data["height_px"] = len(data["data"]) // 4
      encoded = json.dumps(payload, separators=(",", ":"))
      if len(encoded) > self.payload_bytes:
        raise ValueError(
          f"{self.workload} minimum payload {len(encoded)} exceeds requested size"
        )
      payload["padding"] = "x" * (self.payload_bytes - len(encoded))
      encoded_payload = json.dumps(payload, separators=(",", ":")).encode()
      decoded = json_decoded_bound(encoded_payload)
      # One encoded copy and three decoded DOM/response reservations are
      # charged simultaneously by the production JSON resource-read boundary.
      self.copy_plans.append(
        {
          "encoded_bytes": len(encoded_payload),
          "decoded_bound_bytes": decoded,
          "max_copy_bytes": len(encoded_payload) + decoded * 3,
        }
      )
      write_json(
        self.root / f"source{index}.frame.json", {"port": "data", "payload": payload}
      )
    script = self.root / "mock-process"
    script.write_text(
      "#!/usr/bin/python3\nimport socket,sys,time\ns=socket.socket(socket.AF_UNIX)\ns.bind(sys.argv[2])\ns.listen(1)\nwhile True: time.sleep(1)\n"
    )
    script.chmod(0o700)
    scene = self.root / "scene.xml"
    scene.write_text("<scene/>")
    common = {
      "core": "eos",
      "settings": [],
      "inputs": [],
      "description": "Native benchmark fixture",
    }
    process = {
      **common,
      "id": "eos.process.mock.service@v0.2",
      "layer": "process",
      "group": "mock",
      "kind": "software",
      "lifecycle": "process",
      "capabilities": ["process"],
      "outputs": [],
      "implementation": {
        "kind": "managed_process",
        "interface": "mock-v1",
        "version": "1",
        "lifecycle_adapter": "mock-v1",
      },
    }
    hardware = {
      **common,
      "id": "eos.hardware.bench.source@v0.2",
      "layer": "hardware",
      "group": "bench",
      "kind": "camera",
      "lifecycle": "adapter",
      "capabilities": ["rgb8"],
      "outputs": [port("data")],
      "implementation": {
        "kind": "native_plugin",
        "abi": "isos_node_v1",
        "library": "lib/source.so",
      },
    }
    export = {
      **common,
      "id": "eos.pool.custom.benchmark@v0.2",
      "layer": "pool",
      "group": "custom",
      "kind": "software",
      "lifecycle": "internal",
      "capabilities": ["pool", "export"],
      "outputs": [port("data")],
      "implementation": {
        "kind": "host_pool",
        "interface": "pool_export",
        "version": "1",
      },
    }
    self.sidecar = self.store / "node-types.json"
    write_json(
      self.sidecar,
      {
        "package": PACKAGE,
        "data_types": [sample_descriptor()],
        "libraries": [{"path": "lib/source.so", "sha256": digest(self.library)}],
        "adapters": [
          {
            "family": "mock-v1",
            "library": "lib/source.so",
            "sha256": digest(self.library),
          }
        ],
        "adapter_families": [
          {
            "id": "mock-v1",
            "device_kinds": ["camera"],
            "transport": "unix_socket",
            "description": "Fixture service",
          }
        ],
        "node_types": [process, hardware, export],
      },
    )
    write_json(
      self.store / "receipt.json",
      {
        "local_link": str(self.root),
        "payload_sha256": "b" * 64,
        "sidecar_sha256": digest(self.sidecar),
      },
    )
    release = self.store / "release.json"
    write_json(
      release,
      {
        "contract": "isos.package@v1",
        "schema_version": "0.1.0",
        **PACKAGE,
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
    self.handoff = self.root / "handoff.json"
    write_json(
      self.handoff,
      {
        "schema_version": 1,
        "node_path": "eos/process/mock/sim",
        "node_type": process["id"],
        "package": PACKAGE,
        "entrypoint": str(script),
        "entrypoint_sha256": digest(script),
        "args": ["--socket", "${socket}", "--scene", "${resource.scene.path}"],
        "resources": {
          "scene": {
            "kind": "scene",
            "id": "one",
            "path": str(scene),
            "sha256": digest(scene),
            "metadata": None,
          }
        },
        "lifecycle_adapter": "mock-v1",
        "release_sha256": digest(release),
        "payload_sha256": "b" * 64,
      },
    )

  def add_to_graph(self, graph: dict[str, Any]) -> None:
    """Mutate an ephemeral owner-projected copy of the existing demo graph."""
    bound = self.max_sample_bytes
    core: dict[str, Any] = {"pools": {}, "layers": {}}

    def add(layer: str, group: str, name: str, node: dict[str, Any]) -> None:
      core["layers"].setdefault(layer, {"groups": {}})["groups"].setdefault(
        group, {"nodes": {}}
      )["nodes"][name] = {
        "id": name,
        "label": name,
        "description": "Benchmark fixture",
        **node,
      }

    add(
      "process",
      "mock",
      "sim",
      {
        "node_type": "eos.process.mock.service@v0.2",
        "package": PACKAGE,
        "capabilities": ["process"],
        "observation": None,
        "movement": None,
      },
    )
    for index in range(self.sources):
      name = f"source{index}"
      add(
        "hardware",
        "bench",
        name,
        {
          "node_type": "eos.hardware.bench.source@v0.2",
          "package": PACKAGE,
          "frame_id": name,
          "capabilities": ["rgb8"],
          "adapter": {
            "type": "mock-v1",
            "package": PACKAGE,
            "settings": {
              "socket_path": "${socket}",
              "device_id": name,
              "frequency_hz": self.hz,
            },
          },
          "health_timing": {"poll_interval_ms": 100, "stale_after_ms": 5000},
          "observation": {
            "max_rate_hz": self.hz,
            "max_payload_bytes": max(bound, self.payload_bytes),
          },
          "movement": None,
        },
      )
      add(
        "pool",
        "ingest",
        name,
        {
          "node_type": "eos.pool.ingest.writer@v0.2",
          "inputs": {"data": {"node": f"eos/hardware/bench/{name}", "output": "data"}},
        },
      )
      core["pools"][name] = {
        "kind": "custom",
        "source_node": f"eos/pool/ingest/{name}",
        "source_port": "data",
        "type_id": TYPE_ID,
        "max_sample_bytes": bound,
        "capacity_bytes": bound * 3,
        "max_age_ms": 5000,
      }
      add(
        "pool",
        "custom",
        f"export{index}",
        {
          "node_type": "eos.pool.custom.benchmark@v0.2",
          "package": PACKAGE,
          "resources": {
            "data": {
              "pool": name,
              "access": "copy",
              "selection": "newer",
              "lease_ms": 60000,
              "max_age_ms": 5000,
              "max_borrowed_bytes": bound,
              "max_copy_bytes": self.copy_plans[index]["max_copy_bytes"],
            }
          },
        },
      )
    if self.budget_bytes is not None:
      core["pool_budget_bytes"] = self.budget_bytes
    graph.setdefault("cores", {})["eos"] = core

  def start(
    self,
    graph: dict[str, Any],
    run_id: str,
    revision: str,
    ei_endpoint: Path,
    edges: list[dict[str, str]],
  ) -> dict[str, Any]:
    self.run_id, self.revision = run_id, revision
    self.log = (self.root / "eos.log").open("wb")
    env = {**os.environ, "ISOS_LOG_DIR": str(self.root)}
    self.child = subprocess.Popen(
      [
        str(self.binary_dir / "aether-profile"),
        "owner",
        "--socket",
        str(self.socket),
        "--node-types",
        str(self.sidecar),
        "--adapter-library",
        f"mock-v1={self.library}@{digest(self.library)}",
        "--package-process",
        str(self.handoff),
      ],
      env=env,
      stdout=self.log,
      stderr=subprocess.STDOUT,
      start_new_session=True,
    )
    deadline = time.monotonic() + 10
    while not self.socket.exists():
      if self.child.poll() is not None or time.monotonic() > deadline:
        raise RuntimeError((self.root / "eos.log").read_text())
      time.sleep(0.01)
    return control(
      self.socket,
      "run",
      {
        "schema_version": 1,
        "core": "eos",
        "op": "run",
        "run_id": run_id,
        "revision": revision,
        "graph": graph,
        "packages": self.packages,
        "endpoints": {
          "ei_owner_socket": {"path": str(ei_endpoint)},
          "eos_to_ei_edges": edges,
        },
        "launch": {
          "sha256": digest(self.binary_dir / "aether-runtime"),
          "args": [],
          "env": {},
        },
      },
    )

  def enable(self) -> None:
    (self.root / "enable").touch()

  def disable(self) -> None:
    (self.root / "enable").unlink(missing_ok=True)

  def fail(self) -> None:
    (self.root / "fail").touch()

  def request(self, op: str) -> dict[str, Any]:
    return control(
      self.socket,
      op,
      {
        "schema_version": 1,
        "core": "eos",
        "op": op,
        "run_id": self.run_id,
        "revision": self.revision,
      },
    )

  def status(self) -> dict[str, Any]:
    return self.request("status")

  def export_probe(self, node: str, port: str = "data") -> dict[str, Any]:
    """Inspect the same private worker export read used by the owner pump.

    This is a diagnostic outside timing, not a replacement delivery route.
    The owner's public latest-output operation is restricted to Vision.
    """
    with socket.socket(socket.AF_UNIX) as stream:
      stream.settimeout(5)
      stream.connect(str(self.root / "eos-run.sock"))
      stream.sendall(
        json.dumps(
          {
            "op": "latest_output",
            "run_id": self.run_id,
            "revision": self.revision,
            "node": node,
            "port": port,
            "after_sequence": 0,
          },
          separators=(",", ":"),
        ).encode()
      )
      stream.shutdown(socket.SHUT_WR)
      response = bytearray()
      while chunk := stream.recv(65536):
        response.extend(chunk)
        if len(response) > 8_388_608:
          raise ValueError("export diagnostic reply exceeds bound")
      return json.loads(response)

  def metrics(self) -> dict[str, Any]:
    return self.request("pool_metrics")

  def stop(self) -> dict[str, Any]:
    return self.request("stop")

  def reports(self) -> dict[str, Any]:
    return {
      path.name.removesuffix(".report.json"): json.loads(path.read_text())
      for path in self.root.glob("*.report.json")
    }

  def metadata(self) -> dict[str, Any]:
    return {
      "owner_sha256": digest(self.binary_dir / "aether-profile"),
      "worker_sha256": digest(self.binary_dir / "aether-runtime"),
      "fixture_sha256": digest(self.library),
      "sidecar_sha256": digest(self.sidecar),
      "sources": self.sources,
      "configured_hz": self.hz,
      "workload": self.workload,
      "payload_bytes": self.payload_bytes,
      "max_sample_bytes": self.max_sample_bytes,
      "json_resource_copy_plans": self.copy_plans,
      "source_clock": "CLOCK_MONOTONIC",
      "freshness_clock": "CLOCK_REALTIME",
      "payload_type": TYPE_ID,
      "route": "native hardware JSON ABI -> writer -> custom pool -> typed export -> EI owner bridge",
    }

  def close(self) -> None:
    if self.child is not None:
      try:
        if self.child.poll() is None and self.socket.exists():
          self.stop()
      finally:
        try:
          os.killpg(self.child.pid, signal.SIGTERM)
        except ProcessLookupError:
          pass
        try:
          self.child.wait(timeout=5)
        except subprocess.TimeoutExpired:
          os.killpg(self.child.pid, signal.SIGKILL)
          self.child.wait(timeout=5)
        self.child = None
    if self.log is not None:
      self.log.close()
      self.log = None
