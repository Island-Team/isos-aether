"""Explicit bounded result/info carrier for an IsOS model monitor."""

from __future__ import annotations

import copy
import threading
from typing import Any, cast

from ei.lib.node import Node, Setup, node, shared_payload


@node("ei.bridge.output.model_monitor@v0.2", documentation="ei/bridge/output.md")
class ModelMonitor(Node):
  def setup(self, setup: Setup) -> None:
    codec = shared_payload("model_result@v0.2")
    for name in ("result", "info"):
      setup.input(
        name,
        codec,
        getattr(self, "on_" + name),
        contract={"owner": "ei", "id": name + "-local", "version": "1"},
      )
      setattr(
        self,
        name,
        setup.output(
          name,
          codec,
          transport="unix_socket",
          contract={"owner": "ei", "id": "model-" + name + "-to-isos", "version": "1"},
        ),
      )
      setup.route(name, "isos.ui.model.monitor@v0.2", name)

  def on_start(self) -> None:
    self._lock = threading.Lock()
    self._latest: dict[str, dict[str, Any]] = {}

  def _accept(self, port: str, value: dict[str, Any]) -> None:
    with self._lock:
      self._latest[port] = copy.deepcopy(value)
    getattr(self, port).publish(value)

  def on_result(self, value: dict[str, Any]) -> None:
    self._accept("result", value)

  def on_info(self, value: dict[str, Any]) -> None:
    self._accept("info", value)

  def snapshot(self) -> dict[str, Any]:
    with self._lock:
      values = copy.deepcopy(self._latest)
      result, info = values.get("result"), values.get("info")
      if (
        result is None
        or info is None
        or any(
          result.get(key) != info.get(key)
          for key in ("request_id", "run_id", "revision", "status")
        )
      ):
        return {}
      return values


def owner_snapshot(request: dict[str, Any], server: Any) -> tuple[int, dict[str, Any]]:
  """Concrete read policy; owner lifecycle lock fences this operation."""
  from ei.lib.node.runtime import Runtime

  if set(request) != {"schema_version", "core", "op", "run_id", "revision", "node"}:
    return 400, {"error": "invalid_model_monitor_request"}
  if (request["run_id"], request["revision"]) != (
    server.run_id,
    server.revision,
  ) or server.data_closed_run == (server.run_id, server.revision):
    return 409, {"error": "run_identity_mismatch"}
  runtime = server.custom_nodes.get(request["node"])
  if (
    not isinstance(runtime, Runtime)
    or not isinstance(runtime.node, ModelMonitor)
    or not runtime.ready()
  ):
    return 422, {"error": "model_monitor_unavailable"}
  node = cast(ModelMonitor, runtime.node)
  return 200, {
    "ok": True,
    "run_id": server.run_id,
    "revision": server.revision,
    **node.snapshot(),
  }
