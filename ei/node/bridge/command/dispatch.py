"""Translate model text into typed commands using only the current robot snapshot."""

from __future__ import annotations

import copy
import hashlib
import time
from typing import Any

from jsonschema.exceptions import ValidationError as SchemaValidationError
from pydantic import Field

from ei.lib.node import Node, Reject, Settings, Setup, node, shared_payload
from ei.node.bridge.command.dispatch_contract import COMMAND_CONTRACT
from ei.node.bridge.command.motion import MotionPlan
from ei.node.bridge.command.robot_context import (
  action_object,
  canonical,
  direct_command_lease,
  validate_control,
)
from ei.node.bridge.command.robot_identity import motion_id, stop_command_id
from ei.node.cognition.context.context import TEXT_CONTRACT


class DispatchSettings(Settings):
  target_control: bool = False
  derive_command_lease: bool = False
  allow_wait: bool = False
  max_snapshot_age_ms: int = Field(default=60000, ge=1, le=60000)
  max_lease_ms: int = Field(default=1000, ge=1, le=60000)
  max_feedback_bytes: int = Field(default=8192, ge=512, le=16000)
  retained_commands: int = Field(default=256, ge=1, le=4096)


@node("ei.bridge.command.dispatch@v0.2", documentation="ei/bridge/command.md")
class CommandDispatch(Node[DispatchSettings]):
  wire_contract = COMMAND_CONTRACT
  ingress_type = "eos.interface.ingress.command@v0.2"
  identity_field = "command_id"

  def setup(self, setup: Setup) -> None:
    setup.input(
      "intent",
      shared_payload("text_message@v0.1"),
      self.on_intent,
      required=False,
      contract=TEXT_CONTRACT,
    )
    setup.input(
      "text",
      shared_payload("text_message@v0.1"),
      self.on_text,
      required=False,
      contract=TEXT_CONTRACT,
    )
    setup.input(
      "context",
      shared_payload("text_message@v0.1"),
      self.on_context,
      required=False,
      contract=TEXT_CONTRACT,
    )
    setup.input(
      "motion",
      shared_payload("text_message@v0.1"),
      self.on_motion,
      required=False,
      contract=TEXT_CONTRACT,
    )
    setup.input(
      "snapshot",
      shared_payload("robot_snapshot@v0.1"),
      self.on_snapshot,
      required=False,
      contract={"owner": "eos", "id": "robot_snapshot@v0.1", "version": "0.1"},
    )
    setup.input(
      "stop",
      shared_payload("model_control@v0.2"),
      self.on_operator_stop,
      required=False,
      contract={"owner": "ei", "id": "cancel-local", "version": "1"},
    )
    self.command = setup.output(
      "command",
      shared_payload(self.wire_contract["id"]),
      contract=self.wire_contract,
      transport="unix_socket",
    )
    self.feedback = setup.output(
      "feedback",
      shared_payload("text_message@v0.1"),
      contract=TEXT_CONTRACT,
    )
    setup.route("command", self.ingress_type, "command", owner_delivery=True)

  def on_start(self) -> None:
    self._context: dict[str, Any] | None = None
    self._snapshot: dict[str, Any] | None = None
    self._snapshot_time = 0.0
    self._used: set[str] = set()
    self._settled_decision: str | None = None
    self._dispatchers: set[str] = set()
    self._closed = False
    self._intent: dict[str, Any] | None = None
    self._target: tuple[str, MotionPlan] | None = None
    self._target_step = 0

  def on_intent(self, value: dict[str, Any]) -> None:
    if value != self._intent:
      self._context = None
      self._target = None
      self._intent = copy.deepcopy(value)

  def on_context(self, value: dict[str, Any]) -> None:
    self._context = copy.deepcopy(value)
    self._target = None

  def on_snapshot(self, value: dict[str, Any]) -> None:
    if (
      value["run_id"] != self.context.run_id
      or value["revision"] != self.context.revision
    ):
      raise Reject("command snapshot run identity mismatch")
    self._snapshot = copy.deepcopy(value)
    self._snapshot_time = time.monotonic()
    self._dispatchers.update(
      control["dispatcher"]
      for control in value.get("capabilities", {}).get("controls", [])
    )

  def on_operator_stop(self, value: dict[str, Any]) -> None:
    self._closed = True
    self._target = None
    for index, dispatcher in enumerate(sorted(self._dispatchers)):
      self.command.publish(
        {
          "op": "stop",
          self.identity_field: stop_command_id(value["request_id"], index),
          "dispatcher": dispatcher,
        }
      )

  def on_text(self, value: dict[str, Any]) -> None:
    self._dispatch(value, motion=False)

  def on_motion(self, value: dict[str, Any]) -> None:
    self._dispatch(value, motion=True)

  def _dispatch(self, value: dict[str, Any], *, motion: bool) -> None:
    key = value["message_id"]
    submitted = False
    try:
      if self._closed:
        raise Reject("operator Stop is final for this Run")
      if self._context is None or self._snapshot is None:
        raise Reject("model answer has no matching armed context")
      if motion:
        if (
          not self.settings.target_control
          or self._target is None
          or self._target_step >= 400
          or key != motion_id(self._target[0], self._target_step)
        ):
          raise Reject("motion step has no matching active target")
      elif key != self._context["message_id"]:
        raise Reject("model answer has no matching armed context")
      if key in self._used or key == self._settled_decision:
        raise Reject("model answer already consumed; no replay")
      if (
        time.monotonic() - self._snapshot_time
      ) * 1000 > self.settings.max_snapshot_age_ms:
        raise Reject("command snapshot expired")
      action = action_object(value["text"])
      if self.settings.allow_wait and not self.settings.target_control and not motion:
        context = (
          action_object(self._context["text"])
          if self._context["text"].lstrip().startswith("{")
          else {}
        )
        snapshot_id = context.get("snapshot_id")
        if context.get("request_id") == key and isinstance(snapshot_id, str):
          # The graph binds this prompt to the inference envelope. The model
          # only chooses an action, and cannot override the runtime identity.
          action.setdefault("request_id", key)
          action.setdefault("snapshot_id", snapshot_id)
      if action.get("request_id") != key:
        self.logger.warning(
          "robot_request_id_mismatch",
          request_id=key,
          message="Model answer request ID did not match the armed request",
        )
        raise Reject("model action request_id mismatch")
      if action.get("snapshot_id") != self._snapshot["snapshot_id"]:
        self.logger.warning(
          "robot_snapshot_id_mismatch",
          request_id=key,
          message="Model answer snapshot ID did not match the armed snapshot",
        )
        raise Reject("model action snapshot_id mismatch")
      if not motion:
        decision_fields = set(action) - {"request_id", "snapshot_id"}
        done = decision_fields == {"done"} and action["done"] is True
        wait = (
          self.settings.allow_wait
          and decision_fields == {"wait"}
          and action["wait"] is True
        )
        if done or wait:
          self._settled_decision = key
          self.feedback.publish({**value, "text": canonical(action)})
          return
      if len(self._used) >= self.settings.retained_commands:
        raise Reject("command identity capacity exceeded; start a new Run")
      if set(action) != {"request_id", "snapshot_id", "control_id", "payload"}:
        raise Reject("invalid model action fields")
      matches = [
        control
        for control in self._snapshot["capabilities"].get("controls", [])
        if control["id"] == action["control_id"]
      ]
      if len(matches) != 1:
        raise Reject("unknown or ambiguous control")
      control = matches[0]
      if motion and self._target is not None and control != self._target[1].control:
        raise Reject("motion step cannot change target control or capability")
      present = {
        member["id"]
        for member in self._snapshot["members"]
        if member["received_age_ms"] + (time.monotonic() - self._snapshot_time) * 1000
        <= self.settings.max_snapshot_age_ms
      }
      if not all(member in present for member in control.get("prerequisites", [])):
        raise Reject("control prerequisites unavailable")
      if self.settings.target_control and not motion:
        plan = MotionPlan(control, action["payload"], self._snapshot)
        self._used.add(key)
        self._target = (key, plan)
        self._target_step = 0
        self.feedback.publish(
          {**value, "text": canonical({**action, "kind": "target"})}
        )
        return
      payload = action["payload"]
      if motion:
        if payload != {} or self._target is None:
          raise Reject("motion step requests must have an empty payload")
        payload, _ = self._target[1].update(self._snapshot)
        if payload is None:
          payload = control.get("stop_payload")
          if not isinstance(payload, dict):
            raise Reject("motion target already reached")
      elif self.settings.derive_command_lease:
        lease = direct_command_lease(control)
        if lease is not None and isinstance(payload, dict):
          if "lease_ms" in payload:
            raise Reject("model must omit the runtime-derived lease")
          payload = {**payload, "lease_ms": lease}
      validate_control(
        control["schema"], payload, max_payload_bytes=control.get("max_payload_bytes")
      )
      if (
        "lease_ms" in payload
        and not 1 <= payload["lease_ms"] <= self.settings.max_lease_ms
      ):
        raise Reject("command movement lease exceeds configured bound")
      self._used.add(key)
      if motion:
        self._target_step += 1
      evidence = {
        "kind": "submitted",
        "request_id": key,
        "control_id": control["id"],
        "payload": copy.deepcopy(payload),
      }
      if len(canonical(evidence).encode()) > self.settings.max_feedback_bytes:
        evidence.pop("payload")
        evidence["payload_omitted"] = (
          "submitted action exceeds configured feedback budget"
        )
        evidence["payload_sha256"] = hashlib.sha256(
          canonical(payload).encode()
        ).hexdigest()
      if len(canonical(evidence).encode()) > self.settings.max_feedback_bytes:
        evidence.pop("control_id")
        evidence["control_id_omitted"] = (
          "submitted action exceeds configured feedback budget"
        )
        evidence["control_id_sha256"] = hashlib.sha256(
          control["id"].encode()
        ).hexdigest()
      self.feedback.publish({**value, "text": canonical(evidence)})
      submitted = True
      self.command.publish(
        {
          "op": "command",
          self.identity_field: key,
          "dispatcher": control["dispatcher"],
          "part_port": control["part_port"],
          "node": control["node"],
          "port": control["port"],
          "payload": payload,
        }
      )
    except (OSError, ValueError, TypeError, KeyError, SchemaValidationError) as error:
      self.feedback.publish(
        {
          **value,
          "text": canonical(
            {
              "request_id": key,
              "ok": False,
              "outcome": "unknown" if submitted else "rejected",
              "error": str(error)[:512],
            }
          ),
        }
      )
