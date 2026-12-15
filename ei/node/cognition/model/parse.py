"""Separate displayable inference results from explicit command proposals."""

from typing import Any

from ei.lib.node import Node, Settings, Setup, node, shared_payload
from ei.node.cognition.model.model import completed_reply


@node("ei.cognition.model.parse@v0.2", documentation="ei/cognition/model.md")
class Parse(Node[Settings]):
  """Forward current model events for display and extract completed plans for execution."""

  system2_parent = "result"

  def setup(self, setup: Setup) -> None:
    result = shared_payload("model_result@v0.2")
    contract = {"owner": "ei", "id": "result-local", "version": "1"}
    setup.input("result", result, self.on_result, contract=contract, cardinality="one")
    self.result = setup.output("result", result, contract=contract)
    self.decision = setup.output("decision", result, contract=contract)

  def on_result(self, value: dict[str, Any]) -> None:
    run_id, revision = self.context.run_id, self.context.revision
    if value["run_id"] != run_id or value["revision"] != revision:
      return
    self.result.publish(value)
    reply = completed_reply(value, run_id, revision)
    if reply and reply[1]:
      # Preserve the original decision for independent preflight against frozen evidence.
      self.decision.publish(value)
