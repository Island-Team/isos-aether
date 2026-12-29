"""Activation-path admission and EOS receipt fencing for the trigger node.

The System owner provides run state and transport callbacks. This helper neither
creates an owner process nor implements another transport.
"""

from __future__ import annotations

import re
from collections.abc import Callable
from typing import Any

from ei.core.system.api import OwnerCallback, single_input_target


def activate(
  request: dict[str, Any],
  server: OwnerCallback,
  *,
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
  if not server.matches(run_id, revision):
    return 409, {"error": "run_identity_mismatch"}
  if not server.worker_available:
    return 503, {"error": "owner_worker_unavailable"}
  route = server.input_target("activation", source, "activation")
  if route is None:
    return 422, {"error": "activation_path_invalid"}
  if not server.eos_available:
    return 503, {"error": "eos_owner_unavailable"}
  if server.runtime(route) is None:
    return 503, {"error": "activation_node_unavailable"}
  event = {"event_id": event_id, "kind": "activate"}
  try:
    received = server.input_receipt(route, "activation", event)
  except (OSError, TimeoutError, TypeError, ValueError):
    return 503, {"error": "activation_node_failed"}
  if not received:
    return 503, {"error": "activation_node_output_missing"}
  forwarded = dict(request)
  forwarded["core"] = "eos"
  try:
    status, result = server.post_eos(forwarded)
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
  request: dict[str, Any], server: OwnerCallback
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
  if not server.matches(run_id, revision, require_open=False):
    return 409, {"error": "run_identity_mismatch"}
  if not server.worker_available:
    return 503, {"error": "owner_worker_unavailable"}
  if not server.eos_available:
    return 503, {"error": "eos_owner_unavailable"}
  try:
    status, result = server.post_eos({**request, "core": "eos"})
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
  return (
    single_input_target(
      graph, "ei.system.transfer.trigger@v0.2", "activation", source, "activation"
    )
    is not None
  )


def activation_eos_path(
  graph: dict[str, Any],
  endpoints: dict[str, Any],
  instance_id: str,
  eos_path: str,
) -> str | None:
  """Select the sole EOS owner reached by Trigger."""
  triggers = _node_paths(graph, "ei.system.transfer.trigger@v0.2")
  edges = endpoints.get("ei_to_eos_edges")
  if not triggers or not isinstance(edges, list):
    return None
  destinations: set[str] = set()
  for edge in edges:
    if (
      not isinstance(edge, dict)
      or not isinstance(edge.get("source"), str)
      or edge.get("source") not in triggers
      or edge.get("output") != "activation"
      or edge.get("input") != "activation"
    ):
      continue
    target = edge.get("target")
    if not isinstance(target, str):
      continue
    parts = target.split("/")
    if len(parts) == 5 and parts[0] == "eos" and parts[2:4] == ["skill", "demo"]:
      destinations.add(parts[1])
  return eos_path if destinations == {instance_id} else None
