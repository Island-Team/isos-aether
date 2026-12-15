"""Validate the entire plan, then correlate each command with a receipt and evidence."""

from __future__ import annotations

import copy
import threading
import time
from collections.abc import Callable
from typing import Any

from jsonschema import Draft202012Validator
from jsonschema.exceptions import SchemaError as ControlSchemaError
from jsonschema.exceptions import ValidationError as SchemaError

from ei.node.mission.command.dispatch_contract import receipt_identity
from ei.node.cognition.model.compact import canonical
from ei.node.cognition.model.decision import (
  TaskAction,
  changed_evidence,
  checks_match,
  declared_checks,
  evidence_value,
  same_measurements,
)


def validate_control(
  schema: dict[str, Any],
  payload: dict[str, Any],
  *,
  max_payload_bytes: int | None = None,
) -> None:
  """Keep schema resolution local and bounded by the admitted snapshot size."""
  encoded = canonical(payload).encode()
  if max_payload_bytes is not None and (
    type(max_payload_bytes) is not int
    or max_payload_bytes <= 0
    or len(encoded) > max_payload_bytes
  ):
    raise ValueError("control payload exceeds its registered byte bound")

  def local(value: Any) -> None:
    if isinstance(value, dict):
      for key, child in value.items():
        if key == "$ref" and (not isinstance(child, str) or not child.startswith("#")):
          raise ValueError("robot control schemas must use local references")
        local(child)
    elif isinstance(value, list):
      for child in value:
        local(child)

  local(schema)
  try:
    Draft202012Validator.check_schema(schema)
  except ControlSchemaError as error:
    raise ValueError("invalid admitted control schema") from error
  Draft202012Validator(schema).validate(payload)


def command_event(
  control: dict[str, Any], key: str, payload: dict[str, Any]
) -> dict[str, Any]:
  """Translate a validated action using only the selected capability's route."""
  return {
    "op": "command",
    "event_id": key,
    "dispatcher": control["dispatcher"],
    "part_port": control["part_port"],
    "node": control["node"],
    "port": control["port"],
    "payload": payload,
  }


def fresh_snapshot(
  self: Any,
  previous: str | None,
  stopped: threading.Event,
  *,
  deadline: float | None = None,
) -> dict[str, Any]:
  expires: float = min(
    time.monotonic() + self.settings.observation_timeout_seconds,
    deadline if deadline is not None else float("inf"),
  )
  while not stopped.is_set() and not self._cancel.is_set():
    try:
      value = self._read()
    except BlockingIOError:
      if time.monotonic() >= expires:
        raise TimeoutError("robot snapshot warm-up timed out") from None
      self._cancel.wait(0.05)
      continue
    self.on_snapshot(value)
    if value["snapshot_id"] != previous:
      value = copy.deepcopy(value)
      fresh = []
      for member in value["members"]:
        if member["received_age_ms"] <= self.settings.max_snapshot_age_ms:
          fresh.append(member)
        else:
          value["diagnostics"].append({"id": member["id"], "reason": "stale"})
      value["members"] = fresh
      return value
    if time.monotonic() >= expires:
      raise TimeoutError("robot requires a new observation after command")
    self._cancel.wait(0.05)
  raise InterruptedError("robot session stopped")


def _check_running(host: Any, stopped: threading.Event) -> None:
  if stopped.is_set() or host._cancel.is_set():
    raise InterruptedError("task stopped")


def _wait_result(host: Any, key: str, stopped: threading.Event) -> dict[str, Any]:
  deadline = time.monotonic() + host.settings.feedback_timeout_seconds
  while True:
    _check_running(host, stopped)
    receipt = host._read_receipt()
    if receipt and receipt_identity(receipt) == key:
      return receipt
    if time.monotonic() >= deadline:
      raise TimeoutError("task command result timed out; no replay")
    host._cancel.wait(host.settings.poll_interval_seconds)


def preflight_plan(
  snapshot: dict[str, Any], actions: list[TaskAction], verify_effects: bool
) -> dict[str, Any]:
  """Check every action before any command leaves Bridge."""
  if not verify_effects and len(actions) != 1:
    raise ValueError("command mode requires one action per model turn")
  controls = {c["id"]: c for c in snapshot["capabilities"]["controls"]}
  for action in actions:
    if action.control_id not in controls:
      raise ValueError("task selected an unavailable control")
    validate_control(
      controls[action.control_id]["schema"],
      action.payload,
      max_payload_bytes=controls[action.control_id].get("max_payload_bytes"),
    )
    if not verify_effects:
      action.checks = []
      continue
    if checks := declared_checks(controls[action.control_id], action.payload):
      # Model predicates cannot weaken adapter-owned completion evidence.
      action.checks = checks
    if not action.checks:
      raise ValueError("task action requires qualified completion evidence")
    for check in action.checks:
      if check.pointer.split("/")[1] in {"sample", "sequence", "timestamp"}:
        raise ValueError("metadata cannot verify a physical effect")
      evidence_value(snapshot, check)
  return controls


def verify_current(
  snapshot: dict[str, Any],
  current: dict[str, Any],
  control: dict[str, Any],
  action: TaskAction,
  *,
  initial: bool,
) -> None:
  selected = next(
    (c for c in current["capabilities"]["controls"] if c["id"] == action.control_id),
    None,
  )
  if selected != control:
    raise ValueError("task capability changed before execution")
  # A model can run while reality changes. The initial decision may only
  # use the relevant measurements it actually saw.
  if initial and not same_measurements(snapshot, current, action.checks):
    raise ValueError("task decision prerequisites changed during inference")


def execute_action(
  host: Any,
  action: TaskAction,
  snapshot: dict[str, Any],
  key: str,
  stopped: threading.Event,
  submit: Callable[[dict[str, Any], str, dict[str, Any]], None],
) -> dict[str, Any]:
  _check_running(host, stopped)
  control = next(
    c for c in snapshot["capabilities"]["controls"] if c["id"] == action.control_id
  )
  available = {m["id"] for m in snapshot["members"]}
  if not all(p in available for p in control.get("prerequisites", [])):
    raise ValueError("task action prerequisites unavailable")
  validate_control(
    control["schema"],
    action.payload,
    max_payload_bytes=control.get("max_payload_bytes"),
  )
  with host._guard:
    _check_running(host, stopped)
    host._state.update(
      state="executing",
      current_action=action.control_id,
      command_outcome="awaiting_receipt",
    )
  try:
    _check_running(host, stopped)
    submit(control, key, action.payload)
    result = _wait_result(host, key, stopped)
  except (OSError, ValueError, TypeError, KeyError, IndexError, SchemaError):
    # A lost receipt or cancellation cannot prove non-delivery or physical Stop.
    with host._guard:
      host._state["command_outcome"] = "unknown"
    raise
  if result.get("ok") is not True or result.get("outcome") != "completed":
    with host._guard:
      host._state["command_outcome"] = (
        "rejected" if result.get("outcome") == "rejected" else "unknown"
      )
    raise ValueError("task command failed, rejected or uncertain; no replay")
  with host._guard:
    host._state["command_outcome"] = "accepted"
  if not host.settings.task_verify_effects:
    with host._guard:
      host._state.setdefault("action_history", []).append(
        {
          "action_id": key,
          "control_id": action.control_id,
          "receipt_id": receipt_identity(result),
          "effect_verified": False,
          "command_outcome": "accepted",
        }
      )
    return snapshot
  deadline = time.monotonic() + host.settings.task_verification_seconds
  with host._guard:
    host._state.update(state="verifying")
  previous = snapshot["snapshot_id"]
  while True:
    fresh = host._fresh_snapshot(previous, stopped, deadline=deadline)
    if changed_evidence(snapshot, fresh, action.checks) and checks_match(
      fresh, action.checks
    ):
      with host._guard:
        host._state["last_verification"] = {
          "action_id": key,
          "control_id": action.control_id,
          "receipt_id": receipt_identity(result),
          "snapshot_id": fresh["snapshot_id"],
          "checks": [c.model_dump() for c in action.checks],
          "effect_verified": True,
        }
        host._state.setdefault("action_history", []).append(
          copy.deepcopy(host._state["last_verification"])
        )
      return fresh
    if time.monotonic() >= deadline:
      raise TimeoutError("task effect was not verified; no replay")
    previous = fresh["snapshot_id"]
    host._cancel.wait(host.settings.poll_interval_seconds)
