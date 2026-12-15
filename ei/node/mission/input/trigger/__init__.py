"""EI Mission input trigger node."""

from __future__ import annotations

from typing import Any

from ei.lib.node import Node, Setup, node, shared_payload


@node("ei.mission.input.trigger@v0.2", documentation="ei/mission/input.md")
class Trigger(Node):
  """Pass one activation through the EI input and intent path."""

  def setup(self, setup: Setup) -> None:
    codec = shared_payload("button_activation@v0.2")
    setup.input(
      "activation",
      codec,
      self.on_activation,
      description="General button activation event.",
      transport="unix_socket",
      contract={"owner": "isos", "id": "button-activation", "version": "1"},
    )
    self.activation = setup.output(
      "activation",
      codec,
      description="General button activation event.",
      transport="unix_socket",
      contract={"owner": "ei", "id": "activation-to-eos", "version": "1"},
    )
    setup.ingress("activation", "isos.ui.button.trigger@v0.2", "activation")
    setup.route("activation", "eos.skill.demo.joint_position@v0.2", "activation")

  def on_activation(self, value: dict[str, Any]) -> None:
    self.activation.publish(value)
