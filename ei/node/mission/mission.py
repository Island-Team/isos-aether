"""EI-local records published by the Mission graph."""

from __future__ import annotations

import json
from typing import Any

from ei.lib.node import Reject, shared_payload

EVENT_ID = "mission_event@v0.1"
EVENT_CONTRACT = {"owner": "ei", "id": "mission-current", "version": "1"}
SKILL_QUERY = {"owner": "ei", "id": "skill-query", "version": "1"}
SKILL_REQUEST = {"owner": "ei", "id": "skill-request", "version": "1"}
SKILL_CONTEXT = {"owner": "ei", "id": "skill-context", "version": "1"}
EVENT_BYTES = 262144


def event(kind: str, data: dict[str, Any]) -> dict[str, Any]:
  return {"kind": kind, "data": data}


def event_data(value: dict[str, Any], kind: str) -> dict[str, Any]:
  if value["kind"] != kind:
    raise Reject(f"expected Mission {kind} record")
  return value["data"]


def event_codec():
  return shared_payload(EVENT_ID)


def encoded_size(value: Any) -> int:
  return len(
    json.dumps(
      value, ensure_ascii=False, allow_nan=False, separators=(",", ":")
    ).encode()
  )


def fit_context(context: dict[str, Any], budget: int) -> dict[str, Any]:
  """Project context to the available transport bytes without changing the journal."""
  view = dict(context)
  if encoded_size(view) <= budget:
    return view
  history = view.pop("history", [])
  view["omitted_history"] = len(history)
  if encoded_size(view) > budget:
    plan = view.get("plan", {})
    view["plan"] = {"current_task": plan.get("current_task"), "omitted": True}
    if "operator_order_id" in plan:
      view["plan"]["operator_order_id"] = plan["operator_order_id"]
  if encoded_size(view) > budget:
    view["mission"] = ""
    view["mission_omitted"] = True
  if encoded_size(view) > budget:
    view["observations"] = {"omitted": True}
  while history:
    view["history"] = history
    if encoded_size(view) <= budget:
      break
    history = history[len(history) // 2 + 1 :]
    view.pop("history")
    view["omitted_history"] = len(context["history"]) - len(history)
  return view
