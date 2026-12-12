"""Translate model text into typed commands using only the current robot snapshot."""

from __future__ import annotations

from pydantic import Field

from ei.lib.node import Settings, Setup, node, shared_payload
from ei.node.bridge.command.dispatch_contract import COMMAND_CONTRACT
from ei.node.bridge.command.dispatch_event.runtime import DispatchRuntime
from ei.node.cognition.context.context import TEXT_CONTRACT


class DispatchSettings(Settings):
  target_control: bool = False
  derive_command_lease: bool = False
  allow_wait: bool = False
  max_snapshot_age_ms: int = Field(default=60000, ge=1, le=60000)
  max_lease_ms: int = Field(default=1000, ge=1, le=60000)
  max_feedback_bytes: int = Field(default=8192, ge=512, le=16000)
  retained_commands: int = Field(default=256, ge=1, le=4096)


@node(
  "ei.bridge.command.dispatch_event@v0.2",
  settings=DispatchSettings,
  documentation="ei/bridge/command.md",
)
class CommandDispatch(DispatchRuntime):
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
      shared_payload(COMMAND_CONTRACT["id"]),
      contract=COMMAND_CONTRACT,
      transport="unix_socket",
    )
    self.feedback = setup.output(
      "feedback",
      shared_payload("text_message@v0.1"),
      contract=TEXT_CONTRACT,
    )
    setup.route(
      "command",
      "eos.interface.ingress.command_event@v0.2",
      "command",
      owner_delivery=True,
    )
