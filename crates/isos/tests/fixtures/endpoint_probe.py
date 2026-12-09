"""Test-only EI owner-hosted service and cancellable goal."""
from ei.lib.node import Cancelled, EndpointContext, Node, Setup, node, shared_payload


@node("ei.bridge.input.endpoint_probe@v0.2")
class EndpointProbe(Node):
  def setup(self, setup: Setup):
    codec = shared_payload("button_activation@v0.2")
    setup.input("activation", codec, self.receive, required=False)
    self.output = setup.output("activation", codec)
    setup.endpoint("reply", "service", "activation", "activation", self.reply)
    setup.endpoint("hold", "action", "activation", "activation", self.hold)

  def receive(self, value):
    self.output.publish(value)

  def reply(self, value, context: EndpointContext):
    return value

  def hold(self, value, context: EndpointContext):
    if context.cancel.wait(5):
      raise Cancelled
    return value
