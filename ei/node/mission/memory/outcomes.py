"""Summarize Mission outcomes for the model from retained journal records."""

from __future__ import annotations

import json
from typing import Any

from ei.node.mission.mission import encoded_size

OUTCOME_KINDS = ("cell", "error", "step_result", "task_finished")
_FINDING_FIELDS = ("summary", "finding", "message", "outcome", "status", "error")


def _text(value: Any) -> str:
  return " ".join(value.split()) if isinstance(value, str) else ""


def _label(value: Any) -> str:
  if not isinstance(value, str) or not value.strip():
    return ""
  return (
    value if value == " ".join(value.split()) else json.dumps(value, ensure_ascii=False)
  )


def _finding(value: Any) -> str:
  if isinstance(value, dict):
    return next(
      (text for key in _FINDING_FIELDS if (text := _text(value.get(key)))), ""
    )
  if isinstance(value, (int, float)) and not isinstance(value, bool):
    return str(value)
  if isinstance(value, str) and (text := value.strip()):
    first_line = text.splitlines()[0]
    if not first_line.startswith(("{", "[", "(")):
      return _text(first_line)
  return ""


def _step_result(record: dict[str, Any]) -> str:
  label = " / ".join(
    value for key in ("task_id", "step_id") if (value := _label(record.get(key)))
  )
  status = _text(record.get("status"))
  if not label or not status:
    return ""
  outcome = (
    "Dispatcher completed" if status == "completed" else status.replace("_", " ")
  )
  recorded_actions = record.get("actions")
  actions = (
    [action for action in recorded_actions if isinstance(action, dict)]
    if isinstance(recorded_actions, list)
    else []
  )
  controls = []
  for action in actions:
    control = _label(action.get("control_id"))
    if not control:
      continue
    action_status = _text(action.get("command_outcome"))
    if action_status and action_status != status:
      control += f" {action_status.replace('_', ' ')}"
    controls.append(control)
  if controls:
    outcome += f" ({', '.join(controls)})"
  if record.get("effect_verified") is True:
    outcome += ". Effect verified"
  elif record.get("effect_verified") is False and (
    status == "completed"
    or any(action.get("command_outcome") == "completed" for action in actions)
  ):
    outcome += ". Effect unverified"
  if error := _text(record.get("error")):
    outcome += f". {error}"
  return f"{label} — {outcome}"


def _outcome(kind: str, record: dict[str, Any]) -> str:
  if kind == "step_result":
    return _step_result(record)
  if kind == "task_finished":
    task_id = _label(record.get("task_id"))
    if not task_id:
      return ""
    description = _text(record.get("description"))
    task = f"Finished task {task_id}"
    if description and description != task_id:
      task += f" ({description})"
    if result := _finding(record.get("result")):
      task += f" — {result}"
    return task
  if kind == "cell":
    if error := _text(record.get("error")):
      return f"Turn error — {error}"
    outputs = record.get("outputs")
    if isinstance(outputs, list):
      findings = dict.fromkeys(
        finding for value in outputs if (finding := _finding(value))
      )
      if findings:
        return f"Python finding — {_text('. '.join(findings))}"
  if kind == "error" and (message := _text(record.get("message"))):
    return f"Memory error — {message}"
  return ""


def render_history(history: list[dict[str, Any]], available: int) -> str:
  """Keep recent meaningful outcomes within the remaining encoded event space."""
  if available <= 0:
    return ""
  rows: list[tuple[str, int]] = []
  seen_dispatches: set[str] = set()
  for item in reversed(history):
    kind = item["kind"]
    record = item.get("record", {})
    outcome = _outcome(kind, record)
    if not outcome:
      continue
    dispatch_id = record.get("dispatch_id")
    if kind == "step_result" and isinstance(dispatch_id, str) and dispatch_id:
      if dispatch_id in seen_dispatches:
        continue
      seen_dispatches.add(dispatch_id)
    if kind in ("cell", "error") and rows and rows[-1][0] == outcome:
      rows[-1] = (outcome, rows[-1][1] + 1)
    else:
      rows.append((outcome, 1))

  lines: list[str] = []
  for outcome, repeats in rows:
    line = f"- {outcome}"
    if repeats > 1:
      line += f" (×{repeats})"
    # Quotes are already budgeted. Newlines between bullets escape as two bytes.
    cost = encoded_size(line) - 2 + (2 if lines else 0)
    if cost > available:
      continue
    available -= cost
    lines.append(line)
  return "\n".join(reversed(lines))
