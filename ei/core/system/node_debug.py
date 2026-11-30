"""Bounded passive output snapshots and explicitly admitted debug input delivery."""

from __future__ import annotations

import copy
import threading
import time
from typing import Any

from ei.lib.node.models import json_bytes
from ei.lib.node.runtime import Runtime


class NodeDebug:
  """Retain one immutable snapshot per declared output, independently of routing."""

  def __init__(self) -> None:
    self._lock = threading.Lock()
    self._latest: dict[tuple[str, str], dict[str, Any]] = {}
    self._types: dict[tuple[str, str], str] = {}
    self._inputs: dict[tuple[str, str], str] = {}
    self._invalid: set[tuple[str, str]] = set()

  def register(self, path: str, instance: dict[str, Any], spec: dict[str, Any]) -> None:
    for port in spec.get("outputs", []):
      if isinstance(port.get("name"), str) and isinstance(port.get("data_type"), str):
        self._types[path, port["name"]] = port["data_type"]
    for port in spec.get("inputs", []):
      if isinstance(port.get("data_type"), str) and port.get("name") in instance.get(
        "debug_inputs", []
      ):
        self._inputs[path, port["name"]] = port["data_type"]

  def publish(self, path: str, output: dict[str, Any]) -> None:
    port = output.get("port")
    if not isinstance(port, str) or (path, port) not in self._types:
      return
    payload = output.get("payload", output.get("data"))
    try:
      size = len(json_bytes(payload))
    except (TypeError, ValueError):
      # Observers cannot turn an otherwise admitted publication into a failure.
      with self._lock:
        self._invalid.add((path, port))
      return
    # Never retain encoded media or an unbounded diagnostic value.
    summary = size > 65536 or any(
      word in self._types[path, port] for word in ("image", "audio", "video")
    )
    value = (
      {"summary": True, "encoded_bytes": size} if summary else copy.deepcopy(payload)
    )
    with self._lock:
      self._invalid.discard((path, port))
      previous = self._latest.get((path, port))
      self._latest[path, port] = {
        "sequence": 1 if previous is None else previous["sequence"] + 1,
        "published_monotonic_ns": time.monotonic_ns(),
        "output": {"port": port, "payload": value},
      }

  def request(self, server: Any, request: dict[str, Any]) -> tuple[int, dict[str, Any]]:
    if set(request) != {
      "schema_version",
      "core",
      "op",
      "run_id",
      "revision",
      "node",
      "port",
      "after_sequence",
      "payload",
    } or request.get("op") not in {"debug-read", "debug-pub"}:
      return 400, {"ok": False, "error": "invalid_debug_request"}
    if (
      server.run_id is None
      or request["run_id"] != server.run_id
      or request["revision"] != server.revision
      or (server.run_id, server.revision) == server.data_closed_run
      or server.worker is None
      or server.worker.poll() is not None
    ):
      return 409, {"ok": False, "error": "stale_debug_run"}
    path, port = request["node"], request["port"]
    after = request["after_sequence"]
    if (
      not isinstance(path, str)
      or not isinstance(port, str)
      or type(after) is not int
      or not 0 <= after < 2**64
    ):
      return 400, {"ok": False, "error": "invalid_debug_selection"}
    reply = {
      "schema_version": 1,
      "core": "ei",
      "ok": True,
      "run_id": server.run_id,
      "revision": server.revision,
    }
    if request["op"] == "debug-read":
      if request["payload"] is not None or (path, port) not in self._types:
        return 422, {"ok": False, "error": "debug_output_unavailable"}
      node = server.custom_nodes.get(path)
      if node is None or not node.ready():
        return 503, {"ok": False, "error": "debug_node_unready"}
      with self._lock:
        if (path, port) in self._invalid:
          return 503, {"ok": False, "error": "debug_output_invalid"}
        sample = copy.deepcopy(self._latest.get((path, port)))
      if sample is not None and sample["sequence"] <= after:
        sample = None
      return 200, {
        **reply,
        "sample": sample,
        "dropped": max(0, sample["sequence"] - after - 1)
        if sample is not None and after
        else 0,
      }
    if (path, port) not in self._inputs:
      return 422, {"ok": False, "error": "debug_input_not_admitted"}
    node = server.custom_nodes.get(path)
    if node is None or not node.ready():
      return 503, {"ok": False, "error": "debug_node_unready"}
    if not isinstance(node, Runtime):
      return 422, {"ok": False, "error": "debug_input_runtime_unsupported"}
    try:
      if len(json_bytes(request["payload"])) > 65536:
        raise ValueError("debug payload exceeds 64 KiB")
      node.input({"port": port, "payload": request["payload"]})
    except (OSError, TimeoutError, TypeError, ValueError):
      return 422, {"ok": False, "error": "debug_input_rejected"}
    return 200, {**reply, "status": "accepted", "origin": "debug"}
