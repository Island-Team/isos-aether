"""Actual EI owner and package-process fixtures for EOS dataflow measurements.

Package ingress composes the actual private Admission, PartContextNode and
ContextCompilerNode classes internally: package-to-built-in graph routes are
currently unavailable. No result from this fixture claims that missing route.
"""

from __future__ import annotations

import hashlib
import json
import os
import shlex
import socket
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

from isos_foundation.transport import Channel, Kind, ProtocolError, session

ROOT = Path(__file__).resolve().parents[3]
NODE_TYPE = "ei.bridge.bench.consumer@v0.2"
GRAPH_GAP = (
  "Owner-protocol benchmark bypasses IsOS Apply: pool exports require in_process "
  "while EI cross-owner route claims require unix_socket; package-to-built-in "
  "graph routes are unavailable. Production context classes are composed inside "
  "the package fixture, with a separate compiler per source/consumer."
)


def control(path: Path, op: str, body: dict[str, Any]) -> tuple[int, dict[str, Any]]:
  """Send one bounded owner control request over its real HTTP Unix socket."""
  encoded = json.dumps(body, separators=(",", ":")).encode()
  with socket.socket(socket.AF_UNIX) as connection:
    connection.settimeout(30)
    connection.connect(str(path))
    connection.sendall(
      f"POST /v1/{op} HTTP/1.1\r\nHost: owner\r\nContent-Length: {len(encoded)}\r\nConnection: close\r\n\r\n".encode()
      + encoded
    )
    response = bytearray()
    while chunk := connection.recv(65536):
      response.extend(chunk)
      if len(response) > 8_388_608:
        raise ValueError("owner response exceeded fixture bound")
  head, raw = response.split(b"\r\n\r\n", 1)
  return int(head.split()[1]), json.loads(raw)


def add_context_consumers(
  graph: dict[str, Any],
  sources: list[tuple[str, str]],
  directory: Path,
  *,
  consumers: int = 1,
  slow_ms: float = 0,
  compile_interval_ms: int = 1000,
  max_receipts: int = 200000,
  endpoint: str = "context",
  expected_payloads: list[dict[str, Any]] | None = None,
) -> list[dict[str, Any]]:
  """Add test nodes to a derived flat demo graph; return package references.

  Consumers are independent package processes, each with its own observation
  history and sequence cursor. Slow injection affects the last consumer only.
  """
  if consumers not in {1, 2, 4, 8} or not 1 <= len(sources) <= 4:
    raise ValueError("fixture supports 1/2/4/8 consumers and 1–4 sources")
  if endpoint not in {"admission", "part", "context"}:
    raise ValueError("unknown context fixture endpoint")
  directory = directory.resolve()
  directory.mkdir(parents=True, exist_ok=True)
  package = directory / "ei-package"
  package.mkdir(exist_ok=True)
  worker = package / "context-worker"
  source = Path(__file__).with_name("fixtures") / "context_worker.py"
  worker.write_text(
    f"#!/bin/sh\nexec {shlex.quote(sys.executable)} {shlex.quote(str(source))}\n"
  )
  worker.chmod(0o700)
  contract = {"owner": "eos", "id": "eos.bench.sample@v0.2", "version": "0.2"}
  node = {
    "id": NODE_TYPE,
    "core": "ei",
    "layer": "bridge",
    "group": "bench",
    "implementation": {
      "kind": "external",
      "interface": "benchmark_context",
      "version": "1",
      "lifecycle_adapter": "external_node_v1",
    },
    "inputs": [
      {
        "name": "sample",
        "data_type": "eos.bench.sample@v0.2",
        "transport": "unix_socket",
        "delivery_mode": "event",
        "contract": contract,
      }
    ],
    "outputs": [],
    "settings": [
      {"name": name, "data_type": kind, "required": True}
      for name, kind in {
        "consumer_id": "string",
        "source_id": "string",
        "slow_ms": "number",
        "compile_interval_ms": "integer",
        "max_receipts": "integer",
        "receipt_path": "absolute_path",
        "endpoint": "string",
        "expected_data_sha256": "string",
      }.items()
    ],
  }
  release = {
    "id": "benchmark/ei-context",
    "version": "1.0.0",
    "node_contributions": {
      "node_types": [node],
      "port_routes": [],
      "processes": [
        {
          "node_type": NODE_TYPE,
          "entrypoint": worker.name,
          "lifecycle_adapter": "external_node_v1",
        }
      ],
    },
  }
  (package / "release.json").write_text(json.dumps(release))
  for consumer in range(consumers):
    for index, (path, output) in enumerate(sources):
      name = f"input_{consumer}_{index}"
      graph["nodes"][f"ei/bridge/bench/{name}"] = {
        "node_type": NODE_TYPE,
        "package": {"id": release["id"], "version": release["version"]},
        "inputs": {"sample": {"node": path, "output": output}},
        "settings": {
          "source_id": f"source{index}",
          "consumer_id": f"consumer{consumer}",
          "endpoint": endpoint,
          "slow_ms": slow_ms if consumer == consumers - 1 else 0,
          "compile_interval_ms": compile_interval_ms,
          "max_receipts": max_receipts,
          "receipt_path": str(directory / f"receipts-{consumer}-{index}.jsonl"),
          "expected_data_sha256": hashlib.sha256(
            json.dumps(
              {
                key: expected_payloads[index][key]
                for key in ("workload", "data", "padding", "sentinel")
              },
              sort_keys=True,
              separators=(",", ":"),
            ).encode()
          ).hexdigest()
          if expected_payloads is not None
          else "",
        },
      }
  return [{"id": release["id"], "version": release["version"], "path": str(package)}]


def owner_projection(graph: dict[str, Any]) -> dict[str, Any]:
  """Project only measured EI fixture nodes from the derived demo workload."""
  result: dict[str, Any] = {
    "version": "0.2.1",
    "robot": {},
    "cores": {"ei": {"layers": {}}},
  }
  layers = result["cores"]["ei"]["layers"]
  for path, instance in graph["nodes"].items():
    if instance["node_type"] != NODE_TYPE:
      continue
    _, layer, group, node = path.split("/")
    layers.setdefault(layer, {"groups": {}})["groups"].setdefault(group, {"nodes": {}})[
      "nodes"
    ][node] = instance
  return result


def iter_receipts(directory: Path):
  """Yield one delivery record per consumer/source/sequence after clean Stop."""
  for path in sorted(directory.glob("receipts-*.jsonl")):
    with path.open() as stream:
      for line in stream:
        yield json.loads(line)


class ContextOwner:
  """Launch the production EI owner in its own subprocess and fence its run."""

  def __init__(self, directory: Path) -> None:
    self.directory = directory.resolve()
    self.directory.mkdir(parents=True, exist_ok=True)
    self.path = self.directory / "ei.sock"
    self.process: subprocess.Popen[bytes] | None = None
    self.run_id = self.revision = ""
    self.log = (self.directory / "ei-owner.log").open("wb")

  def start(self) -> None:
    env = {
      **os.environ,
      "PYTHONPATH": str(ROOT),
      "ISOS_LOG_DIR": str(self.directory / "ei-logs"),
      "ISOS_EI_BIN_DIR": str(ROOT / "ei/bin"),
      "EI_PYTHON": sys.executable,
    }
    self.process = subprocess.Popen(
      [
        sys.executable,
        "-c",
        "import sys; from ei.core.system.owner_service import serve; sys.exit(serve(sys.argv[1]))",
        str(self.path),
      ],
      env=env,
      stdout=self.log,
      stderr=self.log,
      start_new_session=True,
    )
    deadline = time.monotonic() + 10
    while not self.path.is_socket():
      if self.process.poll() is not None or time.monotonic() >= deadline:
        raise RuntimeError("EI owner startup failed; inspect ei-owner.log")
      time.sleep(0.01)

  def start_run(
    self,
    graph: dict[str, Any],
    packages: list[dict[str, Any]],
    run_id: str,
    revision: str,
    eos_endpoint: Path | None = None,
  ) -> dict[str, Any]:
    self.run_id, self.revision = run_id, revision
    endpoints: dict[str, Any] = {
      "eos_gateway": {"transport": "tcp", "host": "127.0.0.1", "port": 17002}
    }
    if eos_endpoint:
      endpoints["eos_owner"] = {"transport": "uds", "path": str(eos_endpoint)}
    request = {
      "schema_version": 1,
      "core": "ei",
      "op": "run",
      "run_id": run_id,
      "revision": revision,
      "graph": owner_projection(graph),
      "endpoints": endpoints,
      "packages": packages,
      "launch": {
        "sha256": hashlib.sha256((ROOT / "ei/bin/ei").read_bytes()).hexdigest(),
        "args": [],
        "env": {"EI_PYTHON": sys.executable},
      },
    }
    status, reply = control(self.path, "run", request)
    if status != 200:
      raise RuntimeError(f"EI run rejected: {status} {reply}")
    return reply

  def data_channel(self) -> Channel:
    """Open the production data lane as a sessionless test peer."""
    connection = socket.socket(socket.AF_UNIX)
    connection.settimeout(5)
    channel = Channel(connection, expected_uid=os.getuid(), frame_timeout=5)
    try:
      connection.connect(str(self.path) + ".bridge")
      with channel.handshake(
        session.hello("eos", "ei", self.run_id, self.revision)
      ) as reply:
        if reply.kind != Kind.ACK:
          raise ProtocolError("EI bridge handshake rejected")
    except BaseException:
      channel.close()
      raise
    return channel

  def send_data(
    self, channel: Channel, request: dict[str, Any]
  ) -> tuple[int, dict[str, Any]]:
    identity = {"run_id": self.run_id, "revision": self.revision}
    with channel.request(identity, json.dumps(request).encode()) as reply:
      assert reply.kind == Kind.ACK
      return reply.metadata_object()["status"], json.loads(bytes(reply.payload))

  def stop(self) -> dict[str, Any]:
    if not self.run_id:
      return {}
    status, reply = control(
      self.path,
      "stop",
      {
        "schema_version": 1,
        "core": "ei",
        "op": "stop",
        "run_id": self.run_id,
        "revision": self.revision,
      },
    )
    if status != 200:
      raise RuntimeError(f"EI Stop failed: {status} {reply}")
    return reply

  def close(self) -> None:
    if self.process is not None and self.process.poll() is None:
      self.process.terminate()
      try:
        self.process.wait(timeout=10)
      except subprocess.TimeoutExpired:
        self.process.kill()
        self.process.wait(timeout=5)
    self.log.close()
