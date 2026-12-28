"""Explicit bounded result/info carrier for an IsOS model monitor."""

from __future__ import annotations

import copy
import threading
from typing import Any, ClassVar, cast

from ei.lib.node import Node, Setup, input_sources, node, shared_payload


def owner_snapshot(request: dict[str, Any], server: Any) -> tuple[int, dict[str, Any]]:
  """Concrete read policy; owner lifecycle lock fences this operation."""
  from ei.lib.node import Runtime

  trace_id = request.get("trace_request_id")
  required = {"schema_version", "core", "op", "run_id", "revision", "node"}
  if set(request) not in (required, required | {"trace_request_id"}) or (
    "trace_request_id" in request and not isinstance(trace_id, str)
  ):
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
  snapshot = node.snapshot()
  trace = None
  bindings = runtime.node.context.instance.get("inputs", {})
  if (
    trace_id is not None
    and snapshot.get("info", {}).get("request_id") == trace_id
    and {"info", "result"} <= bindings.keys()
  ):
    info, result = (input_sources(bindings[port]) for port in ("info", "result"))
    if len(info) == len(result) == 1 and info[0]["node"] == result[0]["node"]:
      source = server.custom_nodes.get(info[0]["node"])
      if isinstance(source, Runtime) and source.ready():
        read_trace = getattr(source.node, "model_request_snapshot", None)
        if callable(read_trace):
          trace = read_trace(trace_id)
  return 200, {
    "ok": True,
    "run_id": server.run_id,
    "revision": server.revision,
    **snapshot,
    **({"request": trace} if trace_id is not None else {}),
  }


@node("ei.system.transfer.model_monitor@v0.2", documentation="ei/system/transfer.mdx")
class ModelMonitor(Node):
  """Forward inference results and request information to the IsOS model monitor."""

  owner_handlers: ClassVar = {"model-monitor": owner_snapshot}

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
