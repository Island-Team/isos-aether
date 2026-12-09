"""EI Bridge output forwarder node."""

from __future__ import annotations

from typing import Any

from ei.lib.node import Node, Setup, node, shared_payload


@node("ei.bridge.output.forwarder@v0.2", documentation="ei/bridge/output.md")
class Forwarder(Node):
  """Forward the admitted activation event to EOS."""

  def setup(self, setup: Setup) -> None:
    codec = shared_payload("button_activation@v0.2")
    setup.input(
      "activation",
      codec,
      self.on_activation,
      description="General button activation event.",
      contract={"owner": "ei", "id": "activation-local", "version": "1"},
    )
    self.activation = setup.output(
      "activation",
      codec,
      description="General button activation event.",
      transport="unix_socket",
      contract={"owner": "ei", "id": "activation-to-eos", "version": "1"},
    )
    setup.route("activation", "eos.interface.ingress.trigger@v0.2", "activation")

  def on_activation(self, value: dict[str, Any]) -> None:
    self.activation.publish(value)
