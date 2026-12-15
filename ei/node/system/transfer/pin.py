"""Transfer current EI context records to Memory across graph planes."""

from ei.lib.node import Node, Setup, node
from ei.node.mission.mission import EVENT_CONTRACT, event_codec


@node("ei.system.transfer.pin@v0.2", documentation="ei/system/transfer.md")
class Pin(Node):
  def setup(self, setup: Setup) -> None:
    setup.input("current", event_codec(), self.on_current, contract=EVENT_CONTRACT)
    self.current = setup.output("current", event_codec(), contract=EVENT_CONTRACT)

  def on_current(self, record: dict) -> None:
    self.current.publish(record)
