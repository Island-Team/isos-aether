"""Robot context consuming event-ID Dispatcher receipts."""

from ei.lib.node import node
from ei.node.bridge.command.dispatch_contract import EVENT_RECEIPT_CONTRACT
from ei.node.cognition.context.robot import ContextSettings, RobotContext


@node(
  "ei.cognition.context.robot_event@v0.2",
  settings=ContextSettings,
  documentation="ei/cognition/context/robot.md",
  stop_timeout="stop_timeout_seconds",
)
class EventRobotContext(RobotContext):
  wire_contract = EVENT_RECEIPT_CONTRACT
  dispatcher_type = "eos.dispatcher.parts.control_event@v0.2"
