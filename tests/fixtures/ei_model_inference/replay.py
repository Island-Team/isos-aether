#!/usr/bin/env python3
"""Exercise the real EI owner socket against an existing llama.cpp service."""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import struct
import sys
import tempfile
import threading
import time
import zlib
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT))

from ei.core.system.owner_service import (
  _Handler,
  _OwnerServer,
  _post_owner,
)
from ei.lib.node import Runtime
from ei.node.cognition.model.infer import ModelInference
from ei.node.cognition.model.infer_types import NODE_TYPE


def red_image() -> str:
  """Construct a small deterministic red PNG without imaging dependencies."""

  def chunk(kind: bytes, data: bytes) -> bytes:
    return (
      struct.pack(">I", len(data))
      + kind
      + data
      + struct.pack(">I", zlib.crc32(kind + data))
    )

  raw = b"\x89PNG\r\n\x1a\n"
  raw += chunk(b"IHDR", struct.pack(">IIBBBBB", 128, 128, 8, 2, 0, 0, 0))
  raw += chunk(b"IDAT", zlib.compress((b"\0" + b"\xff\0\0" * 128) * 128))
  raw += chunk(b"IEND", b"")
  return "data:image/png;base64," + base64.b64encode(raw).decode()


def redact_model(value: Any) -> Any:
  if isinstance(value, dict):
    return {
      key: "<configured-model>" if key == "model" else redact_model(item)
      for key, item in value.items()
    }
  if isinstance(value, list):
    return [redact_model(item) for item in value]
  return value


def main() -> None:
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("--address", default="127.0.0.1")
  parser.add_argument("--port", type=int, default=8080)
  parser.add_argument(
    "--model", help="Optional exact alias; otherwise discover one loaded model"
  )
  parser.add_argument("--output-dir", type=Path, required=True)
  args = parser.parse_args()
  output = args.output_dir.resolve()
  output.mkdir(parents=True, exist_ok=True)
  os.environ["EI_LOG_DIR"] = str(output / "logs")
  graph = {
    "version": "0.2.1",
    "robot": {},
    "cores": {
      "ei": {
        "layers": {
          "cognition": {
            "groups": {
              "model": {
                "nodes": {
                  "infer": {
                    "node_type": NODE_TYPE,
                    "settings": {
                      "address": args.address,
                      "port": args.port,
                      "model": args.model,
                      "enable_thinking": True,
                      "max_tokens": 1024,
                      "timeout_seconds": 60.0,
                    },
                  }
                }
              }
            }
          },
        }
      }
    },
  }
  revision = hashlib.sha256(json.dumps(graph, sort_keys=True).encode()).hexdigest()
  identity = {
    "schema_version": 1,
    "core": "ei",
    "run_id": "inference-replay",
    "revision": revision,
  }
  evidence: dict[str, Any] = {"model": args.model, "cases": {}}
  with tempfile.TemporaryDirectory(prefix="ei-infer-") as temporary:
    path = str(Path(temporary) / "owner.sock")
    server = _OwnerServer(path, _Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()

    def post(op: str, **fields: Any) -> dict[str, Any]:
      status, reply = _post_owner(path, "/v1/" + op, {**identity, "op": op, **fields})
      assert status == 200 and reply.get("ok") is True, (status, redact_model(reply))
      return reply

    def node_input(port: str, payload: dict[str, Any]) -> dict[str, Any]:
      reply = post(
        "node-input",
        node="ei/cognition/model/infer",
        data={"port": port, "payload": payload},
      )
      for item in reversed(reply["outputs"]):
        value = item["payload"]
        if item["port"] == "result" and value["request_id"] == payload["request_id"]:
          assert value["run_id"] == identity["run_id"]
          assert value["revision"] == identity["revision"]
          return value
      raise AssertionError(f"{port}: no result for {payload['request_id']}")

    def wait(key: str) -> dict[str, Any]:
      deadline = time.monotonic() + 65
      while time.monotonic() < deadline:
        result = node_input("poll", {"request_id": key})
        if result["status"] != "running":
          return result
        time.sleep(0.05)
      raise AssertionError("model request did not finish")

    try:
      post(
        "run",
        graph=graph,
        endpoints={},
        packages=[],
        launch={
          "sha256": hashlib.sha256((ROOT / "ei/bin/ei").read_bytes()).hexdigest(),
          "args": [],
          "env": {},
        },
      )
      for key, content in (
        (
          "arithmetic",
          "A box has 17 bolts. Add 8, then remove 6. How many remain? Reply with only the number.",
        ),
        (
          "image",
          [
            {
              "type": "text",
              "text": "What is the dominant color of this image? Answer with one color word.",
            },
            {"type": "image_url", "image_url": {"url": red_image()}},
          ],
        ),
      ):
        payload = {
          "request_id": key,
          "messages": [{"role": "user", "content": content}],
        }
        node_input("request", payload)
        started = time.monotonic()
        post("status")
        assert time.monotonic() - started < 1
        result = wait(key)
        evidence["cases"][key] = result
        assert result["status"] == "completed", result
        assert (
          "19" in result["text"]
          if key == "arithmetic"
          else "red" in result["text"].lower()
        ), redact_model(result)
        assert node_input("request", payload) == result
      stale_status, _ = _post_owner(
        path,
        "/v1/node-input",
        {
          **identity,
          "revision": "0" * 64,
          "op": "node-input",
          "node": "ei/cognition/model/infer",
          "data": {"port": "poll", "payload": {"request_id": "image"}},
        },
      )
      assert stale_status == 409
      evidence["cases"]["stale_revision"] = {"http_status": stale_status}
      node_input(
        "request",
        {
          "request_id": "cancel",
          "messages": [
            {
              "role": "user",
              "content": "Write a long essay about prime numbers.",
            }
          ],
        },
      )
      assert node_input("cancel", {"request_id": "cancel"})["status"] == "cancelled"
      evidence["cases"]["cancel"] = wait("cancel")
      # Wait for local socket cleanup before submitting the Stop case.
      deadline = time.monotonic() + 3
      node = server.custom_nodes["ei/cognition/model/infer"]
      assert isinstance(node, Runtime) and isinstance(node.node, ModelInference)
      service = node.node._service
      while (
        service._thread is not None
        and service._thread.is_alive()
        and time.monotonic() < deadline
      ):
        time.sleep(0.01)
      node_input(
        "request",
        {
          "request_id": "stop",
          "messages": [{"role": "user", "content": "Write a long essay about stars."}],
        },
      )
      started = time.monotonic()
      evidence["cases"]["stop"] = post("stop")
      evidence["cases"]["stop"]["elapsed_ms"] = round(
        (time.monotonic() - started) * 1000, 3
      )
      assert service._thread is None or not service._thread.is_alive()
    finally:
      server.shutdown()
      server.server_close()
      thread.join()
      evidence = redact_model(evidence)
      (output / "live.json").write_text(
        json.dumps(evidence, ensure_ascii=False, indent=2) + "\n"
      )
  print(json.dumps(evidence, ensure_ascii=False, indent=2))


if __name__ == "__main__":
  main()
