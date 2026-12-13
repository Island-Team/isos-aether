"""Session-owned target loop; every translated step still crosses EOS admission."""

from __future__ import annotations

import copy
import json
import threading
import time
from typing import Any, cast

from ei.lib.clock import utc_timestamp
from ei.node.bridge.command.dispatch_contract import receipt_identity
from ei.node.bridge.command.motion import MotionFeedbackUnavailable, MotionPlan
from ei.node.bridge.command.robot_context import action_feedback, canonical
from ei.node.bridge.command.robot_identity import motion_id


def execute_target(
  host: Any,
  goal: dict[str, Any],
  snapshot: dict[str, Any],
  action: dict[str, Any],
  session: dict[str, Any],
  stopped: threading.Event,
) -> None:
  """Execute one relative target without another model call or direct hardware I/O."""
  matches = [
    control
    for control in snapshot["capabilities"]["controls"]
    if control["id"] == action["control_id"]
  ]
  if len(matches) != 1:
    raise ValueError("target control unavailable")
  control = matches[0]
  plan = MotionPlan(control, action["payload"], snapshot)
  deadline = time.monotonic() + plan.timeout_seconds
  evidence: dict[str, Any] = {
    "request_id": action["request_id"],
    "control_id": action["control_id"],
    "target": copy.deepcopy(action["payload"]),
    "steps_completed": 0,
    "outcome": "running",
  }
  neutral_sent = False
  feedback_waits = 0
  feedback_state = "not_requested"
  step_request_id = None
  phase = "progress"

  def check() -> bool:
    if stopped.is_set() or host._cancel.is_set():
      raise InterruptedError("robot target stopped")
    with host._guard:
      return host._goal == goal

  def report(outcome: str, **fields: Any) -> None:
    evidence.update(outcome=outcome, **fields)
    with host._guard:
      if host._goal == goal:
        host._state["motion"] = copy.deepcopy(evidence)

  try:
    for index in range(400):
      phase = "progress"
      if not check():
        return
      if time.monotonic() >= deadline:
        raise TimeoutError("motion target deadline exceeded")
      progress = plan.progress(snapshot)
      report("running", progress=progress)
      if progress["reached"]:
        # Clear a final nonzero input before the next model call. A binary
        # gripper has no neutral command and retains its explicit latch.
        neutral = control.get("stop_payload")
        if neutral_sent or index == 0 or not isinstance(neutral, dict):
          report("reached", progress=progress)
          return
        neutral_sent = True
      else:
        neutral_sent = False
      cycle_started = time.monotonic()
      key = motion_id(action["request_id"], index)
      step_request_id = key
      with host._guard:
        if host._goal != goal:
          return
        host._active_request_id = key
        host._pending_action = None
        host._result = {}
      # Snapshot publication refreshes bridge prerequisites before each step;
      # the model's armed target is retained on its independent context input.
      host.model_snapshot.publish(snapshot)
      if not check():
        return
      host.motion.publish(
        {
          "message_id": key,
          "source_id": getattr(host, "_owner_node_path", "ei/cognition/context/robot"),
          "source_time": utc_timestamp(),
          "sequence": index,
          "text": canonical(
            {
              "request_id": key,
              "snapshot_id": snapshot["snapshot_id"],
              "control_id": control["id"],
              "payload": {},
            }
          ),
        }
      )
      result: dict[str, Any] = {}
      phase = "receipt"
      while True:
        # Replacement closes unsent admission, but the released step must
        # settle before the next goal can begin issuing work.
        check()
        with host._guard:
          result = copy.deepcopy(host._result)
        if receipt_identity(result) == key or result.get("request_id") == key:
          break
        read = getattr(host, "_read_receipt", None)
        if callable(read):
          observed = cast(dict[str, Any] | None, read())
          if observed and receipt_identity(observed) == key:
            result = observed
            break
        if time.monotonic() >= deadline:
          report("unknown", error="target step settlement timed out; no replay")
          raise TimeoutError("target step settlement timed out; no replay")
        host._cancel.wait(host.settings.poll_interval_seconds)
      actual = receipt_identity(result) == key
      completed = (
        actual and result.get("ok") is True and result.get("outcome") == "completed"
      )
      with host._guard:
        if host._goal != goal:
          return
        pending = copy.deepcopy(host._pending_action)
        attempted = actual or (
          pending is not None
          and pending.get("request_id") == key
          and result.get("outcome") == "unknown"
        )
        if attempted:
          host._goal_submitted_commands += 1
          if completed:
            host._goal_completed_commands += 1
          submitted = pending if pending and pending.get("request_id") == key else {}
          payload = submitted.get("payload")
          host._last_action = action_feedback(
            goal,
            session["id"],
            session["iteration"],
            key,
            control["id"],
            payload if isinstance(payload, dict) else {},
            result,
          )
          if not isinstance(payload, dict):
            host._last_action.pop("payload", None)
            host._last_action["payload_omitted"] = submitted.get(
              "payload_omitted", "bridge command feedback unavailable"
            )
            if "payload_sha256" in submitted:
              host._last_action["payload_sha256"] = submitted["payload_sha256"]
          host._state["last_action"] = copy.deepcopy(host._last_action)
          host._state["last_command" if actual else "last_feedback"] = copy.deepcopy(
            result
          )
        else:
          host._state["last_feedback"] = copy.deepcopy(result)
      if not completed:
        report(
          "unknown"
          if result.get("outcome") == "unknown"
          else "failed"
          if actual
          else "rejected",
          receipt=result,
        )
        raise ValueError(
          str(result.get("error") or "target step failed or uncertain; no replay")
        )
      evidence["steps_completed"] += 1
      evidence["last_receipt"] = copy.deepcopy(result)
      phase = "observation"
      feedback_state = "waiting"
      previous_measurement = json.loads(plan.measurement_id(snapshot))
      observation_deadline = min(
        deadline, time.monotonic() + host.settings.observation_timeout_seconds
      )
      while True:
        if not check():
          return
        newer = host._fresh_snapshot(None, stopped, deadline=observation_deadline)
        current = [
          c for c in newer["capabilities"]["controls"] if c["id"] == control["id"]
        ]
        if current != [control]:
          raise ValueError("motion control metadata changed during target")
        try:
          measurement = json.loads(plan.measurement_id(newer))
        except MotionFeedbackUnavailable:
          feedback_state = "unavailable"
        else:
          if measurement["clock"] != previous_measurement["clock"]:
            feedback_state = "clock_changed"
            raise ValueError("motion measurement clock changed during target")
          if measurement["source_time_ns"] > previous_measurement["source_time_ns"]:
            feedback_state = "advanced"
            snapshot = newer
            break
          feedback_state = "non_advancing"
        feedback_waits += 1
        if time.monotonic() >= observation_deadline:
          raise TimeoutError("motion requires a new physical measurement after step")
        host._cancel.wait(host.settings.poll_interval_seconds)
      # Do not queue commands faster than the qualified control step. Slow
      # dispatch is never compensated by a burst of catch-up commands.
      host._cancel.wait(max(0.0, cycle_started + plan.step_seconds - time.monotonic()))
    phase = "step_budget"
    raise TimeoutError("motion target step budget exhausted")
  except (OSError, ValueError, TypeError, KeyError) as error:
    if evidence["outcome"] not in {"unknown", "failed", "rejected"}:
      report(
        "cancelled"
        if host._cancel.is_set() or stopped.is_set()
        else "timed_out"
        if isinstance(error, TimeoutError)
        else "failed",
        error=str(error)[:512],
      )
    if evidence["outcome"] != "cancelled":
      host.logger.warning(
        "motion_target_interrupted",
        message="EI motion target could not advance",
        request_id=evidence["request_id"],
        step_request_id=step_request_id,
        control_id=evidence["control_id"],
        phase=phase,
        outcome=evidence["outcome"],
        steps_completed=evidence["steps_completed"],
        feedback_waits=feedback_waits,
        feedback_state=feedback_state,
        timeout_seconds=plan.timeout_seconds,
        observation_timeout_seconds=host.settings.observation_timeout_seconds,
        error_type=type(error).__name__,
      )
    raise
  finally:
    with host._guard:
      host._active_request_id = None
      host._pending_action = None
