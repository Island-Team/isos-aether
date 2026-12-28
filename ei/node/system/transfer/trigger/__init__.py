"""EI System activation transfer."""

from __future__ import annotations

from typing import Any, ClassVar

from ei.lib.node import Node, Setup, node, shared_payload
from ei.node.system.transfer.trigger.owner import activate, activation_eos_path, result


@node("ei.system.transfer.trigger@v0.2", documentation="ei/system/transfer/trigger.mdx")
class Trigger(Node):
  """Forward one admitted activation to the EOS demo skill."""

  owner_handlers: ClassVar = {
    "activate": activate,
    "result": result,
    "activation_eos_path": activation_eos_path,
  }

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
