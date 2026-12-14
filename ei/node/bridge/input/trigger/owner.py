"""Activation-path admission and EOS receipt fencing for the trigger node.

The System owner provides run state and transport callbacks. This helper neither
creates an owner process nor implements another transport.
"""

from __future__ import annotations

import re
import subprocess
from collections.abc import Callable
from typing import Any, Protocol

from ei.lib.node import NodeLifecycle

PostOwner = Callable[[str, str, dict[str, Any]], tuple[int, dict[str, Any]]]


class ActivationOwner(Protocol):
  """Owner state consumed while the caller holds its lifecycle fence."""

  run_id: str | None
  revision: str | None
  data_closed_run: tuple[str, str] | None
  worker: subprocess.Popen[bytes] | None
  activation_graph: dict[str, Any] | None
  eos_owner_path: str | None
  eos_owner_instance_id: str | None
  eos_activation_path: str | None
  custom_nodes: dict[str, NodeLifecycle]
  node_outputs: dict[str, list[dict[str, Any]]]

  def wait_output(self, path: str, port: str, payload: dict[str, Any]) -> bool: ...


def activate(
  request: dict[str, Any],
  server: ActivationOwner,
  *,
  post: PostOwner,
  log: Callable[..., None],
) -> tuple[int, dict[str, Any]]:
  """Pass one fenced activation through the declared EI stages to EOS."""
  run_id = request.get("run_id")
  revision = request.get("revision")
  event_id = request.get("event_id")
  source = request.get("source_node")
  if (
    set(request)
    != {
      "schema_version",
      "core",
      "op",
      "run_id",
      "revision",
      "source_node",
      "event_id",
      "kind",
    }
    or not isinstance(run_id, str)
    or re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}", run_id) is None
    or not isinstance(revision, str)
    or re.fullmatch(r"[0-9a-f]{64}", revision) is None
    or not isinstance(event_id, str)
    or re.fullmatch(r"[A-Za-z0-9_.-]{1,64}", event_id) is None
    or not isinstance(source, str)
    or re.fullmatch(r"[A-Za-z0-9_.-]{1,48}(?:/[A-Za-z0-9_.-]{1,48}){3}", source) is None
    or request.get("kind") != "activate"
  ):
    return 400, {"error": "invalid_activation"}
  if (
    run_id != server.run_id
    or revision != server.revision
    or (run_id, revision) == server.data_closed_run
  ):
    return 409, {"error": "run_identity_mismatch"}
  if server.worker is None or server.worker.poll() is not None:
    return 503, {"error": "owner_worker_unavailable"}
  route = _activation_nodes(server.activation_graph, source)
  if route is None:
    return 422, {"error": "activation_path_invalid"}
  eos_path = (
    server.eos_activation_path
    if server.eos_owner_instance_id is not None
    else server.eos_owner_path
  )
  if eos_path is None:
    return 503, {"error": "eos_owner_unavailable"}
  ingress, egress = route
  if ingress not in server.custom_nodes or egress not in server.custom_nodes:
    return 503, {"error": "activation_node_unavailable"}
  event = {"event_id": event_id, "kind": "activate"}
  server.node_outputs[egress].clear()
  try:
    server.custom_nodes[ingress].input({"port": "activation", "payload": event})
  except (OSError, TimeoutError, TypeError, ValueError):
    return 503, {"error": "activation_node_failed"}
  if not any(
    output.get("port") == "activation"
    and output.get("payload", output.get("data")) == event
    for output in server.node_outputs[egress]
  ):
    wait = getattr(server, "wait_output", None)
    if not callable(wait) or not wait(egress, "activation", event):
      return 503, {"error": "activation_node_output_missing"}
  forwarded = dict(request)
  forwarded["core"] = "eos"
  try:
    status, result = post(eos_path, "/v1/activate", forwarded)
  except (OSError, TimeoutError, ValueError, TypeError):
    log("error", "EOS activation outcome unknown", run_id=run_id, event_id=event_id)
    return 503, {"error": "eos_outcome_unknown"}
  if status != 200 or not isinstance(result, dict):
    return status, result if isinstance(result, dict) else {
      "error": "eos_invalid_result"
    }
  if (
    result.get("run_id") != run_id
    or result.get("revision") != revision
    or result.get("event_id") != event_id
    or result.get("status") != "accepted"
    or result.get("ok") is not True
    or not isinstance(result.get("command_id"), str)
  ):
    return 503, {"error": "eos_result_fence_mismatch"}
  log("info", "EI activation forwarded", run_id=run_id, event_id=event_id)
  return 200, {
    **result,
    "schema_version": 1,
    "core": "ei",
    "run_id": run_id,
    "revision": revision,
    "event_id": event_id,
  }


def result(
  request: dict[str, Any], server: ActivationOwner, *, post: PostOwner
) -> tuple[int, dict[str, Any]]:
  if set(request) != {
    "schema_version",
    "core",
    "op",
    "run_id",
    "revision",
    "event_id",
  }:
    return 400, {"error": "invalid_result_request"}
  run_id, revision, event_id = (
    request.get("run_id"),
    request.get("revision"),
    request.get("event_id"),
  )
  if (
    not isinstance(run_id, str)
    or re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}", run_id) is None
    or not isinstance(revision, str)
    or re.fullmatch(r"[0-9a-f]{64}", revision) is None
    or not isinstance(event_id, str)
    or re.fullmatch(r"[A-Za-z0-9_.-]{1,64}", event_id) is None
  ):
    return 400, {"error": "invalid_result_request"}
  if run_id != server.run_id or revision != server.revision:
    return 409, {"error": "run_identity_mismatch"}
  if server.worker is None or server.worker.poll() is not None:
    return 503, {"error": "owner_worker_unavailable"}
  eos_path = (
    server.eos_activation_path
    if server.eos_owner_instance_id is not None
    else server.eos_owner_path
  )
  if eos_path is None:
    return 503, {"error": "eos_owner_unavailable"}
  try:
    status, result = post(eos_path, "/v1/result", {**request, "core": "eos"})
  except (OSError, TimeoutError, ValueError, TypeError):
    return 503, {"error": "eos_result_unavailable"}
  if status != 200 or not isinstance(result, dict):
    return status, result if isinstance(result, dict) else {
      "error": "eos_invalid_result"
    }
  if (
    result.get("ok") is not True
    or result.get("run_id") != run_id
    or result.get("revision") != revision
    or result.get("event_id") != event_id
    or not isinstance(result.get("command_id"), str)
    or result.get("status")
    not in {
      "accepted",
      "running",
      "succeeded",
      "failed",
      "cancelled",
      "outcome_unknown",
    }
  ):
    return 503, {"error": "eos_result_fence_mismatch"}
  return 200, {**result, "core": "ei"}


def _node_paths(graph: dict[str, Any] | None, type_id: str) -> set[str]:
  if not isinstance(graph, dict):
    return set()
  paths = set()
  layers = graph.get("cores", {}).get("ei", {}).get("layers", {})
  for layer_id, layer in layers.items():
    for group_id, group in layer.get("groups", {}).items():
      for node_id, node in group.get("nodes", {}).items():
        if isinstance(node, dict) and node.get("node_type") == type_id:
          paths.add(f"ei/{layer_id}/{group_id}/{node_id}")
  return paths


def activation_path(graph: dict[str, Any] | None, source: str) -> bool:
  return _activation_nodes(graph, source) is not None


def _activation_nodes(
  graph: dict[str, Any] | None, source: str
) -> tuple[str, str] | None:
  """Resolve the unique ordered chain connected to this activation source."""
  from ei.core.system.setup import _input_sources

  if not isinstance(graph, dict):
    return None
  core = graph.get("cores", {}).get("ei", {})
  layers = core.get("layers", {}) if isinstance(core, dict) else {}
  stages = (
    ("bridge", "input", "trigger"),
    ("bridge", "output", "forwarder"),
  )
  previous = source
  selected = []
  for layer, group, name in stages:
    nodes = layers.get(layer, {}).get("groups", {}).get(group, {}).get("nodes", {})
    matching = []
    for node_id, node in nodes.items() if isinstance(nodes, dict) else []:
      if (
        not isinstance(node, dict)
        or node.get("node_type") != f"ei.{layer}.{group}.{name}@v0.2"
      ):
        continue
      try:
        sources = _input_sources(node.get("inputs", {}).get("activation"))
      except ValueError:
        continue
      if (
        len(sources) == 1
        and sources[0]["node"] == previous
        and sources[0]["output"] == "activation"
      ):
        matching.append(node_id)
    if len(matching) != 1:
      return None
    previous = f"ei/{layer}/{group}/{matching[0]}"
    selected.append(previous)
  return selected[0], selected[1]


def activation_eos_path(
  graph: dict[str, Any],
  endpoints: dict[str, Any],
  instance_id: str,
  eos_path: str,
) -> str | None:
  """Select the sole EOS owner reached by the intent forwarder."""
  forwarders = _node_paths(graph, "ei.bridge.output.forwarder@v0.2")
  edges = endpoints.get("ei_to_eos_edges")
  if not forwarders or not isinstance(edges, list):
    return None
  destinations: set[str] = set()
  for edge in edges:
    if (
      not isinstance(edge, dict)
      or not isinstance(edge.get("source"), str)
      or edge.get("source") not in forwarders
      or edge.get("output") != "activation"
      or edge.get("input") != "activation"
    ):
      continue
    target = edge.get("target")
    if not isinstance(target, str):
      continue
    parts = target.split("/")
    if len(parts) == 5 and parts[0] == "eos" and parts[2:4] == ["interface", "ingress"]:
      destinations.add(parts[1])
  return eos_path if destinations == {instance_id} else None
