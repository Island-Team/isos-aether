"""Python EI and Rust EOS production owners exchange inline and sealed CPU data."""

from __future__ import annotations

import base64
import hashlib
import json
import os
import socket
import subprocess
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from typing import Any

import pytest
from ei.core.system import owner_service
from ei.core.system.owner_service import _Handler, _OwnerServer
from isos_foundation.transport import Channel, ProtocolError
from isos_foundation.transport import session as bridge_session


def _control(path: Path, op: str, body: dict[str, Any]) -> tuple[int, dict[str, Any]]:
  encoded = json.dumps(body).encode()
  with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as client:
    client.settimeout(4)
    client.connect(str(path))
    client.sendall(
      f"POST /v1/{op} HTTP/1.1\r\nHost: owner\r\nContent-Length: {len(encoded)}\r\n\r\n".encode()
      + encoded
    )
    raw = bytearray()
    while chunk := client.recv(8192):
      raw.extend(chunk)
      assert len(raw) < 4 * 1024 * 1024
  head, payload = raw.split(b"\r\n\r\n", 1)
  return int(head.split()[1]), json.loads(payload)


def test_python_owner_to_rust_owner_inline_shm_rejection_and_stop(monkeypatch) -> None:
  root = Path(__file__).resolve().parents[3]
  explicit = os.environ.get("ISOS_AETHER_PROFILE_BIN")
  binary = Path(explicit) if explicit else root / "target/debug/aether-profile"
  runtime = binary.with_name("aether-runtime")
  if not binary.is_file() or not runtime.is_file():
    if explicit:
      pytest.fail(f"explicit owner and adjacent runtime binaries must exist: {binary}")
    pytest.skip("build aether-profile and aether-runtime to exercise real owner IPC")

  requests: list[dict[str, Any]] = []

  class Provider(BaseHTTPRequestHandler):
    def setup(self) -> None:
      super().setup()
      self.connection.settimeout(2)

    def do_POST(self) -> None:
      assert self.path == "/call"
      length = int(self.headers["Content-Length"])
      assert 0 < length < 2 * 1024 * 1024
      requests.append(json.loads(self.rfile.read(length)))
      body = b'{"text":"hello"}'
      self.send_response(200)
      self.send_header("Content-Length", str(len(body)))
      self.send_header("Connection", "close")
      self.end_headers()
      self.wfile.write(body)

    def log_message(self, _format: str, *args: object) -> None:
      pass

  provider = HTTPServer(("127.0.0.1", 0), Provider)
  provider_thread = threading.Thread(
    target=lambda: provider.serve_forever(poll_interval=0.05), daemon=True
  )
  provider_thread.start()
  # Short paths keep both Unix socket names below the Linux sockaddr_un limit.
  with tempfile.TemporaryDirectory(prefix="ei-eos-cpu-") as directory:
    path = Path(directory)
    providers = path / "providers.json"
    providers.write_text(
      json.dumps(
        {
          "providers": {
            "local": {
              "transport": "http",
              "endpoint": f"http://127.0.0.1:{provider.server_port}/call",
              "capabilities": ["audio.asr"],
            }
          }
        }
      )
    )
    environment = {
      **os.environ,
      "EOS_PROVIDERS_CONFIG": str(providers),
      "ISOS_LOG_DIR": directory,
    }
    monkeypatch.setenv("ISOS_LOG_DIR", str(path / "ei-logs"))
    eos_path = path / "eos.sock"
    bridge_path = Path(str(eos_path) + ".bridge")
    graph = {
      "version": "0.2.1",
      "robot": {"id": "robot", "name": "Robot"},
      "cores": {
        "eos": {
          "layers": {
            "inference": {
              "groups": {
                "audio": {
                  "nodes": {
                    "speech": {
                      "id": "speech",
                      "node_type": "eos.inference.audio.asr@v0.2",
                      "label": "Speech",
                      "description": "Transcription",
                      "settings": {"provider_id": "local", "timeout_ms": 1000},
                      "inputs": {
                        "request": {
                          "node": "ei/interface/operator/request",
                          "output": "request",
                        }
                      },
                    },
                  }
                }
              }
            }
          }
        }
      },
    }
    run = {"run_id": "cpu_bridge_integration", "revision": "a" * 64}
    ei = _OwnerServer(str(path / "ei.sock"), _Handler)
    ei.run_id, ei.revision = run["run_id"], run["revision"]
    owner: subprocess.Popen[bytes] | None = None
    with (path / "process.log").open("wb") as log:
      try:
        owner = subprocess.Popen(
          [str(binary), "owner", "--socket", str(eos_path)],
          env=environment,
          stdout=log,
          stderr=subprocess.STDOUT,
        )
        deadline = time.monotonic() + 5
        while not eos_path.exists():
          assert owner.poll() is None, (path / "process.log").read_text()
          assert time.monotonic() < deadline, "EOS owner socket startup timed out"
          time.sleep(0.01)
        status, result = _control(
          eos_path,
          "run",
          {
            "schema_version": 1,
            "core": "eos",
            "op": "run",
            **run,
            "graph": graph,
            "packages": [],
            "endpoints": {},
            "launch": {
              "sha256": hashlib.sha256(runtime.read_bytes()).hexdigest(),
              "args": [],
              "env": {},
            },
          },
        )
        assert status == 200 and result.get("ok") is True, result
        # Run admission creates the data socket after the control socket.
        assert bridge_path.exists()

        # Python-generated incompatible session metadata is rejected by the real Rust owner
        # before any provider request or DATA exchange, including Python's bool/int edge case.
        for field, value in [
          ("schema_version", 1),
          ("schema_version", True),
          ("schema_version", 2.0),
          ("contract_digest", "0" * 64),
          ("extra", True),
        ]:
          hello = bridge_session.hello("ei", "eos", run["run_id"], run["revision"])
          hello[field] = value
          connection = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
          connection.settimeout(2)
          connection.connect(str(bridge_path))
          with (
            Channel(connection, expected_uid=os.geteuid(), frame_timeout=2) as channel,
            pytest.raises((EOFError, OSError, ProtocolError)),
          ):
            channel.handshake(hello)
        assert requests == []

        def input_request(sequence: int, audio: str = "AAAA") -> dict[str, Any]:
          return {
            "schema_version": 1,
            "core": "eos",
            "op": "input",
            **run,
            "source_node": "ei/interface/operator/request",
            "source_port": "request",
            "node": "eos/inference/audio/speech",
            "port": "request",
            "payload": {
              "sample": {
                "source_time_ns": sequence,
                "clock": "simulation",
                "sequence": sequence,
                "frame_id": "microphone",
              },
              "request_id": f"request-{sequence}",
              "request": {"input": {"data_b64": audio}},
            },
          }

        def forbid_fallback(*args: object) -> None:
          pytest.fail("production bridge must not replay through legacy HTTP")

        monkeypatch.setattr(owner_service, "_post_owner", forbid_fallback)
        status, result = ei.post_input(str(eos_path), input_request(1))
        assert status == 200 and result.get("ok") is True, result
        assert (
          result["run_id"] == run["run_id"] and result["revision"] == run["revision"]
        )
        assert result["outputs"][0]["output"]["payload"]["result"]["text"] == "hello"
        cached = next(iter(ei.bridge_channels.values()))

        # A partial second data connection must leave the real EOS control actor responsive.
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as partial:
          partial.connect(str(bridge_path))
          partial.sendall(b"AIB")
          status, health = _control(
            eos_path,
            "status",
            {
              "schema_version": 1,
              "core": "eos",
              "op": "status",
              **run,
            },
          )
          assert status == 200 and health.get("ok") is True, health

        large_audio = base64.b64encode(bytes(70_000)).decode()
        status, result = ei.post_input(str(eos_path), input_request(2, large_audio))
        assert status == 200 and result.get("ok") is True, result
        assert result["outputs"][0]["output"]["payload"]["result"]["text"] == "hello"
        assert len(ei.bridge_channels) == 1
        assert next(iter(ei.bridge_channels.values())) is cached
        assert len(requests) == 2

        wrong_route = input_request(3)
        wrong_route["port"] = "not-admitted"
        status, result = ei.post_input(str(eos_path), wrong_route)
        assert status != 200 or result.get("ok") is not True
        assert len(requests) == 2

        wrong_revision = input_request(3)
        wrong_revision["revision"] = "b" * 64
        with pytest.raises((EOFError, OSError, ProtocolError)):
          ei.post_input(str(eos_path), wrong_revision)
        assert not ei.bridge_channels
        assert len(requests) == 2

        status, result = ei.post_input(str(eos_path), input_request(4))
        assert status == 200 and result.get("ok") is True, result
        status, stopped = _control(
          eos_path,
          "stop",
          {
            "schema_version": 1,
            "core": "eos",
            "op": "stop",
            **run,
          },
        )
        assert status == 200 and stopped.get("ok") is True, stopped
        with pytest.raises((EOFError, OSError, ProtocolError)):
          ei.post_input(str(eos_path), input_request(5))
        assert len(requests) == 3
        assert not ei.bridge_channels
        owner.terminate()
        assert owner.wait(timeout=5) == 0
        assert not bridge_path.exists()
      finally:
        ei.server_close()
        if owner is not None and owner.poll() is None:
          owner.terminate()
          try:
            owner.wait(timeout=5)
          except subprocess.TimeoutExpired:
            owner.kill()
            owner.wait(timeout=5)
        provider.shutdown()
        provider.server_close()
        provider_thread.join(timeout=2)
