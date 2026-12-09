"""Bounded passive output snapshots and explicitly admitted debug input delivery."""

from __future__ import annotations

import copy
import threading
import time
from collections.abc import Callable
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
    self._endpoints: set[tuple[str, str]] = set()
    self._invalid: set[tuple[str, str]] = set()

  def register(self, path: str, instance: dict[str, Any], spec: dict[str, Any]) -> None:
    if (
      spec.get("kind") == "software"
      and spec.get("layer") != "dispatcher"
      and not spec.get("safety_adapter_type")
    ):
      for descriptor in spec.get("endpoints", []):
        if descriptor["name"] in instance.get("debug_endpoints", []):
          self._endpoints.add((path, descriptor["name"]))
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
    result = self.admit(server, request)
    return result() if callable(result) else result

  def admit(
    self, server: Any, request: dict[str, Any]
  ) -> tuple[int, dict[str, Any]] | Callable[[], tuple[int, dict[str, Any]]]:
    keys = {
      "schema_version",
      "core",
      "op",
      "run_id",
      "revision",
      "node",
      "port",
      "after_sequence",
      "payload",
    }
    endpoint = request.get("op") == "debug-endpoint"
    if endpoint:
      keys.remove("after_sequence")
      keys.update(("operation", "id", "deadline_ms", "deadline_monotonic_ns"))
    capabilities = request.get("op") == "debug-capabilities"
    if capabilities:
      keys -= {"port", "after_sequence", "payload"}
    if keys != set(request) or request.get("op") not in {
      "debug-capabilities",
      "debug-endpoint",
      "debug-read",
      "debug-pub",
    }:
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
    path, port = request["node"], request.get("port", "")
    after = request.get("after_sequence", 0)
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
    if capabilities:
      operations = []
      node = server.custom_nodes.get(path)
      if node is not None and node.ready():
        operations.extend(
          {"op": "echo", "port": p} for n, p in self._types if n == path
        )
        if isinstance(node, Runtime):
          operations.extend(
            {"op": "pub", "port": p} for n, p in self._inputs if n == path
          )
          for n, p in self._endpoints:
            spec = node.compiled.signature["endpoints"].get(p)
            if n == path and spec:
              ops = (
                ["call"]
                if spec["role"] == "service"
                else ["action_send", "action_status", "action_cancel"]
              )
              operations.extend({"op": op, "port": p} for op in ops)
      return 200, {
        **reply,
        "operations": sorted(operations, key=lambda op: (op["port"], op["op"])),
      }
    if endpoint:
      if (path, port) not in self._endpoints:
        return 422, {"ok": False, "error": "debug_endpoint_not_admitted"}
      node = server.custom_nodes.get(path)
      if not isinstance(node, Runtime) or (
        node.context.run_id,
        node.context.revision,
      ) != (request["run_id"], request["revision"]):
        return 422, {"ok": False, "error": "endpoint_host_unavailable"}
      try:
        if len(json_bytes(request["payload"])) > 65536:
          raise ValueError("endpoint payload exceeds 64 KiB")
        complete = node.endpoints.admit(
          request["operation"],
          port,
          request["id"],
          request["payload"],
          request["deadline_ms"],
          request["deadline_monotonic_ns"],
        )
      except (TypeError, RuntimeError, ValueError) as exc:
        return 422, {"ok": False, "error": str(exc)}
      return lambda: (200, {**reply, **complete()})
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
