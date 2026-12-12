"""Compact, run-owned System-1 robot session: observe, infer, admit, observe."""

from __future__ import annotations

from pydantic import Field

from ei.lib.node import Setup, node, shared_payload
from ei.node.bridge.command.robot.runtime import RobotRuntime
from ei.node.cognition.model.infer import DirectMediaSettings


class RobotSettings(DirectMediaSettings):
  enable_thinking: bool = Field(
    default=False,
    description="Direct mode (false, default) disables thinking; Thinking mode (true) enables provider reasoning.",
  )
  max_sessions: int = Field(default=256, ge=1, le=4096)
  max_iterations: int = Field(default=8, ge=1, le=100)
  observation_timeout_seconds: float = Field(default=5.0, ge=0.1, le=60)
  max_snapshot_age_ms: int = Field(default=5000, ge=1, le=60000)


def _contract(name: str) -> dict[str, str]:
  return {"owner": "ei", "id": name + "-local", "version": "1"}


@node(
  "ei.bridge.command.robot@v0.2",
  settings=RobotSettings,
  documentation="ei/bridge/command.md",
  stop_timeout="stop_timeout_seconds",
)
class RobotControl(RobotRuntime):
  """One finite session; EOS remains the authority for every actuator command."""

  def setup(self, setup: Setup) -> None:
    for name, identifier, handler in (
      ("goal", "text_message@v0.1", self.on_goal),
      ("snapshot", "robot_snapshot@v0.1", self.on_snapshot),
      ("image", "image_frame@v0.2", self.on_image),
      ("start", "model_control@v0.2", self.on_session_start),
      ("stop", "model_control@v0.2", self.on_session_stop),
    ):
      contract = _contract(name)
      data_class = "event"
      if name == "snapshot":
        contract = {"owner": "eos", "id": identifier, "version": "0.1"}
        data_class = "observation"
      elif name == "image":
        contract = {"owner": "eos", "id": identifier, "version": "0.2"}
        data_class = "image"
      elif name == "goal":
        contract = {"owner": "shared", "id": "text_message", "version": "0.1"}
      setup.input(
        name,
        shared_payload(identifier),
        handler,
        required=False,
        cardinality="one",
        data_class=data_class,
        transport="unix_socket"
        if name in {"goal", "snapshot", "image"}
        else "in_process",
        contract=contract,
      )
    setup.ingress("goal", "isos.ui.text.input@v0.2", "text")
    setup.ingress("snapshot", "eos.interface.egress.status_snapshot@v0.2", "snapshot")
    setup.ingress("image", "eos.interface.egress.image_snapshot@v0.2", "frame")
    self.result = setup.output(
      "result", shared_payload("model_result@v0.2"), contract=_contract("result")
    )
