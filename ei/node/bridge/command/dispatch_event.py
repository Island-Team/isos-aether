"""Versioned EOS event command publisher."""

from ei.lib.node import node
from ei.node.bridge.command.dispatch import CommandDispatch, DispatchSettings
from ei.node.bridge.command.dispatch_contract import EVENT_COMMAND_CONTRACT


@node(
  "ei.bridge.command.dispatch_event@v0.2",
  settings=DispatchSettings,
  documentation="ei/bridge/command.md",
)
class EventCommandDispatch(CommandDispatch):
  wire_contract = EVENT_COMMAND_CONTRACT
  ingress_type = "eos.interface.ingress.command_event@v0.2"
  identity_field = "event_id"
