"""Task turns over the existing observation and graph command/receipt lanes."""

from __future__ import annotations

import base64
import copy
import hashlib
import threading
import time
from typing import Any, cast

from jsonschema.exceptions import ValidationError as SchemaError

from ei.core.mission.records import MissionSession, MissionTurnOutcome
from ei.lib.clock import utc_timestamp
from ei.node.bridge.command.dispatch_contract import receipt_identity
from ei.node.bridge.command.robot_context import (
  action_feedback,
  action_object,
  build_request,
  canonical,
  validate_control,
)
from ei.node.bridge.command.robot_identity import motion_id
from ei.node.bridge.command.robot_identity import request_id as control_request_id
from ei.node.cognition.context.robot_event.task import (
  COMMAND_TASK_RULES,
  TASK_RULES,
  TaskAction,
  admit_input,
  changed_evidence,
  checks_match,
  declared_checks,
  evidence_value,
  parse_decision,
  same_measurements,
)
from ei.node.cognition.model.compact import render as compact_text


class TaskPreparationError(ValueError):
  """No command for this turn was released; allow a later explicit task."""


def status(host: Any) -> dict[str, Any]:
  with host._guard:
    return {
      **copy.deepcopy(host._state),
      "session_active": host._session is not None,
      "task_control": True,
      "task_verify_effects": host.settings.task_verify_effects,
      "task_blocked": host._task_blocked,
      "queued_tasks": [
        {"message_id": v["message_id"], "text": v["text"][:256]}
        for v in host._task_queue
      ],
      "task_history": copy.deepcopy(host._task_history),
    }


def on_goal(host: Any, value: dict[str, Any]) -> None:
  with host._guard:
    admit_input(host, value)


def _envelope(host: Any, key: str, text: str, sequence: int) -> dict[str, Any]:
  return {
    "message_id": key,
    "source_id": getattr(host, "_owner_node_path", "ei/cognition/context/robot"),
    "source_time": utc_timestamp(),
    "sequence": sequence,
    "text": text,
  }


def _check_running(host: Any, stopped: threading.Event) -> None:
  if stopped.is_set() or host._cancel.is_set():
    raise InterruptedError("task stopped")


def _wait_result(host: Any, key: str, stopped: threading.Event) -> dict[str, Any]:
  deadline = time.monotonic() + host.settings.feedback_timeout_seconds
  while True:
    _check_running(host, stopped)
    with host._guard:
      result = copy.deepcopy(host._result)
    if receipt_identity(result) == key or result.get("request_id") == key:
      return result
    read = getattr(host, "_read_receipt", None)
    if callable(read):
      receipt = cast(dict[str, Any] | None, read())
      if receipt and receipt_identity(receipt) == key:
        return receipt
    if time.monotonic() >= deadline:
      raise TimeoutError("task command result timed out; no replay")
    host._cancel.wait(host.settings.poll_interval_seconds)


def _execute(
  host: Any,
  action: TaskAction,
  snapshot: dict[str, Any],
  key: str,
  stopped: threading.Event,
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
  # Re-arm the existing Bridge for this one task action; no direct hardware I/O.
  envelope = _envelope(host, key, "", 0)
  with host._guard:
    _check_running(host, stopped)
    host._active_request_id = key
    host._result = {}
    host._pending_action = None
    host._state.update(
      state="executing",
      current_action=action.control_id,
      command_outcome="awaiting_receipt",
    )
  host.model_snapshot.publish(snapshot)
  host.arm.publish({**envelope, "text": canonical({"request_id": key})})
  _check_running(host, stopped)
  try:
    host.decision.publish(
      {
        **envelope,
        "text": canonical(
          {
            "request_id": key,
            "snapshot_id": snapshot["snapshot_id"],
            "control_id": action.control_id,
            "payload": action.payload,
          }
        ),
      }
    )
    result = _wait_result(host, key, stopped)
  except (OSError, ValueError, TypeError, KeyError, IndexError, SchemaError):
    # A lost receipt or cancellation cannot prove non-delivery or physical Stop.
    with host._guard:
      host._state["command_outcome"] = "unknown"
    raise
  actual = receipt_identity(result) == key
  with host._guard:
    host._state["last_command" if actual else "last_feedback"] = copy.deepcopy(result)
    if actual:
      host._state["last_action"] = action_feedback(
        host._goal,
        host._state["mission_id"],
        host._state["iteration"],
        key,
        action.control_id,
        action.payload,
        result,
      )
  if not actual or result.get("ok") is not True or result.get("outcome") != "completed":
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


def _one_task(host: Any, goal: dict[str, Any], stopped: threading.Event) -> None:
  mission = MissionSession.create(
    goal["text"], run_id=host.context.run_id, max_turns=host.settings.max_iterations
  )
  mission.begin()
  dialogue: list[dict[str, str]] = []
  started = time.monotonic()
  baseline = host._fresh_snapshot(None, stopped)
  snapshot = baseline
  for iteration in range(host.settings.max_iterations):
    _check_running(host, stopped)
    turn = mission.open_turn()
    key = turn.request_id
    request = build_request(
      key,
      goal,
      snapshot,
      last_action=copy.deepcopy(host._state.get("last_action")),
      session={
        "id": mission.mission_id,
        "iteration": iteration + 1,
        "max_iterations": host.settings.max_iterations,
        "elapsed_seconds": time.monotonic() - started,
        "accepted_actions": host._state.get("accepted_actions", 0),
      },
      media_limits={"max_request_bytes": 4 * 1024 * 1024, "max_text_chars": 1048576},
    )
    request["messages"][0]["content"] = (
      TASK_RULES if host.settings.task_verify_effects else COMMAND_TASK_RULES
    )
    request["messages"].insert(
      -1,
      {
        "role": "user",
        "content": canonical(
          {
            "purpose": "continue_goal",
            "task_baseline": baseline["members"],
            "clarification_dialogue": dialogue,
          }
        ),
      },
    )
    image = host._image_for_request(stopped)
    image_ref = None
    if image is not None:
      image_ref = {
        **image["sample"],
        "source_node": getattr(host, "_owner_node_path", "ei/cognition/context/robot"),
        "data_sha256": hashlib.sha256(
          base64.b64decode(image["data"], validate=True)
        ).hexdigest(),
      }
    for message in request["messages"][1:]:
      message["content"] = compact_text(action_object(message["content"]))
    model_request = {
      "protocol": "model_input/1",
      "image_ref": image_ref,
      "messages": request["messages"],
      "request_id": key,
    }
    request_bytes = len(canonical(model_request).encode())
    with host._guard:
      host._task_answer = None
      host._task_error = None
      host._active_request_id = key
      host._state.update(
        state="planning",
        mission_id=mission.mission_id,
        goal_text=goal["text"],
        iteration=iteration + 1,
        request_bytes=request_bytes,
        verified_success=False,
      )
    host.intent.publish(goal)
    host.model_snapshot.publish(snapshot)
    if image is not None:
      host.model_image.publish(image)
    host.request.publish(model_request)
    deadline = time.monotonic() + host.settings.feedback_timeout_seconds
    while True:
      _check_running(host, stopped)
      with host._guard:
        answer = host._task_answer
        error = host._task_error
      if error is not None:
        if error == "request_too_large":
          raise TaskPreparationError(
            "model input exceeds configured token or transport budget"
          )
        raise ValueError("task inference failed: " + error)
      if answer is not None:
        break
      if time.monotonic() >= deadline:
        raise TimeoutError("task model answer timed out")
      host._cancel.wait(host.settings.poll_interval_seconds)
    decision = parse_decision(answer["text"], key, snapshot["snapshot_id"])
    mission.record_plan(turn, answer["text"])
    with host._guard:
      host._state.update(
        observation=decision.observation,
        message=decision.message,
        plan=[a.model_dump() for a in decision.actions],
      )
    if decision.kind == "unsupported":
      mission.settle_turn(turn, outcome=MissionTurnOutcome.REJECTED)
      mission.fail(decision.message)
      with host._guard:
        host._state.update(state="unsupported", message=decision.message)
      return
    if decision.kind == "done":
      mission.settle_turn(turn, observation_refs=(snapshot["snapshot_id"],))
      mission.complete()
      with host._guard:
        host._state.update(state="model_done", verified_success=False)
      return
    if decision.kind == "wait":
      assert decision.wait_seconds is not None
      mission.wait(decision.message)
      with host._guard:
        host._state.update(state="waiting", wait_seconds=decision.wait_seconds)
      deadline = time.monotonic() + decision.wait_seconds
      while time.monotonic() < deadline:
        _check_running(host, stopped)
        host._cancel.wait(
          min(host.settings.poll_interval_seconds, max(0, deadline - time.monotonic()))
        )
      snapshot = host._fresh_snapshot(snapshot["snapshot_id"], stopped)
      mission.resume()
      mission.settle_turn(turn, observation_refs=(snapshot["snapshot_id"],))
      continue
    if decision.kind == "clarify":
      if len(dialogue) >= host.settings.task_max_clarifications:
        raise ValueError("task clarification budget exhausted")
      mission.wait(decision.message)
      with host._guard:
        host._task_reply = None
        host._state.update(
          state="awaiting_clarification",
          clarification_request_id=key,
          question=decision.message,
        )
      deadline = time.monotonic() + host.settings.task_clarification_seconds
      while True:
        _check_running(host, stopped)
        with host._guard:
          reply = host._task_reply
        if reply is not None:
          break
        if time.monotonic() >= deadline:
          raise TimeoutError("task clarification timed out")
        host._cancel.wait(host.settings.poll_interval_seconds)
      dialogue.append({"question": decision.message, "answer": reply})
      mission.resume()
      mission.settle_turn(turn)
      with host._guard:
        host._state.pop("clarification_request_id", None)
        host._state.pop("question", None)
      snapshot = host._fresh_snapshot(None, stopped)
      continue
    if not host.settings.task_verify_effects and len(decision.actions) != 1:
      raise ValueError("command mode requires one action per model turn")
    # Preflight the entire plan before the first action. Task answers cannot be
    # forwarded to Bridge, which accepts only the established action protocol.
    controls = {c["id"]: c for c in snapshot["capabilities"]["controls"]}
    for action in decision.actions:
      if action.control_id not in controls:
        raise ValueError("task selected an unavailable control")
      validate_control(
        controls[action.control_id]["schema"],
        action.payload,
        max_payload_bytes=controls[action.control_id].get("max_payload_bytes"),
      )
      if not host.settings.task_verify_effects:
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
    for index, action in enumerate(decision.actions):
      current = host._fresh_snapshot(None, stopped)
      selected = next(
        (
          c for c in current["capabilities"]["controls"] if c["id"] == action.control_id
        ),
        None,
      )
      if selected != controls[action.control_id]:
        raise ValueError("task capability changed before execution")
      # A model can run while reality changes. The initial decision may only
      # use the relevant measurements it actually saw.
      if index == 0 and not same_measurements(snapshot, current, action.checks):
        raise ValueError("task decision prerequisites changed during inference")
      action_id = motion_id(
        control_request_id(host._operation_scope, host._task_index, iteration), index
      )
      snapshot = _execute(host, action, current, action_id, stopped)
      with host._guard:
        counter = (
          "completed_actions"
          if host.settings.task_verify_effects
          else "accepted_actions"
        )
        host._state[counter] = host._state.get(counter, 0) + 1
        if not host.settings.task_verify_effects:
          host._state["last_action"]["settled_elapsed_seconds"] = (
            time.monotonic() - started
          )
    mission.settle_turn(turn, observation_refs=(snapshot["snapshot_id"],))
    if not host.settings.task_verify_effects:
      # A receipt settles this command, not the retained user goal. As in the
      # original finite session, establish a post-receipt baseline then require
      # a later publication before the next model decision. This is freshness,
      # not a generic physical-effect predicate or synchronized sensor barrier.
      with host._guard:
        host._state.update(state="observing")
      previous = host._fresh_snapshot(None, stopped)["snapshot_id"]
      snapshot = host._fresh_snapshot(previous, stopped)
      continue
    mission.complete()
    with host._guard:
      # Checks prove the model's declared effects, not general natural-language
      # goal correctness or hardware standstill. Preserve Core's honest flag.
      host._state.update(
        state="task_completed",
        effect_verified=True,
        verified_success=mission.verified_success,
      )
    return
  raise ValueError("task model turn budget exhausted")


def run_tasks(host: Any, stopped: threading.Event) -> None:
  if host.settings.target_control:
    raise ValueError(
      "task_control requires direct device commands, not simulator target_control"
    )
  while True:
    _check_running(host, stopped)
    with host._guard:
      if not host._task_queue:
        # Close the session with the empty-queue observation. A concurrent
        # goal will either join this session or see that it needs a new one.
        host._session = None
        return
      goal = host._task_queue.pop(0)
      host._task_index += 1
      host._goal = copy.deepcopy(goal)
      host._state = {
        "state": "planning",
        "goal_text": goal["text"],
        "verified_success": False,
        "effect_verified": False,
        "accepted_actions": 0,
      }
    try:
      _one_task(host, goal, stopped)
    except (OSError, ValueError, TypeError, KeyError, IndexError, SchemaError) as error:
      pending_model = (
        host._active_request_id
        if host._state.get("state") == "planning"
        and host._task_answer is None
        and host._task_error is None
        else None
      )
      with host._guard:
        host._task_blocked = not isinstance(error, TaskPreparationError)
        host._state.update(
          state="cancelled" if host._cancel.is_set() else "failed",
          error=str(error)[:512],
        )
      if pending_model is not None:
        try:
          host.model_cancel.publish({"request_id": pending_model})
        except (OSError, ValueError):
          host.logger.warning("task_model_cancel_unavailable")
      raise ValueError(str(error)[:512]) from error
    finally:
      with host._guard:
        host._task_history.append(
          {
            "message_id": goal["message_id"],
            "text": goal["text"][:256],
            "state": host._state["state"],
            "recorded_at": host.clock.utc_now().isoformat(),
            "effect_verified": host._state.get("effect_verified", False),
            "command_outcome": host._state.get("command_outcome"),
          }
        )
        host._task_history[:] = host._task_history[-8:]
    with host._guard:
      # A normal completion or pre-motion unsupported goal may release the next
      # queued goal. Failure/unknown never enters this path.
      host._goal = None
