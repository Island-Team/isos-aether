"""Explicit robot context session; inference and command submission are graph edges."""

from __future__ import annotations

from pydantic import Field, model_validator

from ei.lib.node import Setup, node, shared_payload
from ei.node.bridge.command.dispatch_contract import RECEIPT_CONTRACT
from ei.node.cognition.context.context import TEXT_CONTRACT
from ei.node.cognition.context.robot_event.runtime import ContextRuntime
from ei.node.cognition.model.model import StrictValue


class ContextSettings(StrictValue):
  task_control: bool = False
  task_verify_effects: bool = False
  task_queue_capacity: int = Field(default=8, ge=1, le=64)
  task_queue_bytes: int = Field(default=65536, ge=16384, le=1048576)
  task_max_clarifications: int = Field(default=3, ge=1, le=8)
  task_clarification_seconds: float = Field(default=120, ge=1, le=600)
  task_verification_seconds: float = Field(default=5, ge=0.1, le=60)
  target_control: bool = False
  request_interval_seconds: float | None = Field(default=None, ge=0.05, le=60)
  derive_command_lease: bool = False
  max_iterations: int = Field(default=8, ge=1, le=100)
  max_sessions: int = Field(default=256, ge=1, le=4096)
  observation_timeout_seconds: float = Field(default=5.0, ge=0.1, le=60)
  max_snapshot_age_ms: int = Field(default=5000, ge=1, le=60000)
  stop_timeout_seconds: float = Field(default=3.0, ge=0.1, le=30)
  max_image_bytes: int = Field(default=2 * 1024 * 1024, ge=1, le=4 * 1024 * 1024)
  max_text_bytes: int = Field(default=16000, ge=1024, le=16000)
  feedback_timeout_seconds: float = Field(default=90.0, ge=0.1, le=600)
  poll_interval_seconds: float = Field(default=0.05, ge=0.01, le=1)

  @model_validator(mode="after")
  def task_mode(self) -> ContextSettings:
    if self.task_control and self.target_control:
      raise ValueError("task_control cannot use simulator target_control")
    return self


@node(
  "ei.cognition.context.robot_event@v0.2",
  settings=ContextSettings,
  documentation="ei/cognition/context/robot.md",
  stop_timeout="stop_timeout_seconds",
)
class RobotContext(ContextRuntime):
  """UI-compatible session controller that never constructs an inference service."""

  def setup(self, setup: Setup) -> None:
    for name, identifier, handler, contract, transport in (
      ("goal", "text_message@v0.1", self.on_goal, TEXT_CONTRACT, "unix_socket"),
      (
        "snapshot",
        "robot_snapshot@v0.1",
        self.on_snapshot,
        {"owner": "eos", "id": "robot_snapshot@v0.1", "version": "0.1"},
        "unix_socket",
      ),
      (
        "image",
        "image_frame@v0.2",
        self.on_image,
        {"owner": "eos", "id": "image_frame@v0.2", "version": "0.2"},
        "unix_socket",
      ),
      (
        "start",
        "model_control@v0.2",
        self.on_session_start,
        {"owner": "ei", "id": "start-local", "version": "1"},
        "in_process",
      ),
      (
        "stop",
        "model_control@v0.2",
        self.on_session_stop,
        {"owner": "ei", "id": "stop-local", "version": "1"},
        "in_process",
      ),
      (
        "receipt",
        RECEIPT_CONTRACT["id"],
        self.on_receipt,
        RECEIPT_CONTRACT,
        "unix_socket",
      ),
      ("feedback", "text_message@v0.1", self.on_feedback, TEXT_CONTRACT, "in_process"),
      ("answer", "text_message@v0.1", self.on_answer, TEXT_CONTRACT, "in_process"),
    ):
      setup.input(
        name,
        shared_payload(identifier),
        handler,
        required=False,
        feedback=name in {"feedback", "answer"},
        # A release can emit submitted evidence followed immediately by an
        # uncertain outcome; retain both in FIFO order even in a library host.
        capacity=2 if name == "feedback" else 1,
        data_class="image"
        if name == "image"
        else "observation"
        if name == "snapshot"
        else "event",
        contract=contract,
        transport=transport,
      )
    setup.ingress("goal", "isos.ui.text.input@v0.2", "text")
    setup.ingress("snapshot", "eos.interface.egress.status_snapshot@v0.2", "snapshot")
    setup.ingress("image", "eos.interface.egress.image_snapshot@v0.2", "frame")
    setup.ingress("receipt", "eos.dispatcher.parts.control_event@v0.2", "receipt")
    setup.input(
      "model_result",
      shared_payload("model_result@v0.2"),
      self.on_model_result,
      required=False,
      feedback=True,
      contract={"owner": "ei", "id": "result-local", "version": "1"},
    )
    self.cancel = setup.output(
      "cancel",
      shared_payload("model_control@v0.2"),
      contract={"owner": "ei", "id": "cancel-local", "version": "1"},
    )
    self.model_cancel = setup.output(
      "model_cancel",
      shared_payload("model_control@v0.2"),
      contract={"owner": "ei", "id": "cancel-local", "version": "1"},
    )
    self.intent = setup.output(
      "intent", shared_payload("text_message@v0.1"), contract=TEXT_CONTRACT
    )
    self.text = setup.output(
      "text", shared_payload("text_message@v0.1"), contract=TEXT_CONTRACT
    )
    self.request = setup.output(
      "request",
      shared_payload("model_input@v0.1"),
      contract={"owner": "ei", "id": "model-input", "version": "1"},
    )
    self.arm = setup.output(
      "arm", shared_payload("text_message@v0.1"), contract=TEXT_CONTRACT
    )
    self.decision = setup.output(
      "decision", shared_payload("text_message@v0.1"), contract=TEXT_CONTRACT
    )
    self.motion = setup.output(
      "motion", shared_payload("text_message@v0.1"), contract=TEXT_CONTRACT
    )
    self.model_image = setup.output(
      "image",
      shared_payload("image_frame@v0.2"),
      contract={"owner": "eos", "id": "image_frame@v0.2", "version": "0.2"},
    )
    self.model_snapshot = setup.output(
      "snapshot",
      shared_payload("robot_snapshot@v0.1"),
      contract={"owner": "eos", "id": "robot_snapshot@v0.1", "version": "0.1"},
    )
