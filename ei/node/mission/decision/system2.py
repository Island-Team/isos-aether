"""Project each completed model reply into a single Mission record."""

from typing import Any

from ei.lib.clock import utc_timestamp
from ei.lib.node import Node, Settings, Setup, node, shared_payload
from ei.node.cognition.context.context import TEXT_CONTRACT
from ei.node.cognition.model.compact import canonical
from ei.node.cognition.model.model import completed_reply


@node("ei.mission.decision.system2@v0.2", documentation="ei/mission/decision.md")
class System2(Node[Settings]):
  system2_parent = "result"

  def setup(self, setup: Setup) -> None:
    setup.input(
      "result",
      shared_payload("model_result@v0.2"),
      self.on_result,
      cardinality="one",
      contract={"owner": "ei", "id": "result-local", "version": "1"},
    )
    self.state = setup.output(
      "state", shared_payload("text_message@v0.1"), contract=TEXT_CONTRACT
    )

  def on_start(self) -> None:
    self._sequence = 0

  def on_result(self, value: dict[str, Any]) -> None:
    reply = completed_reply(value, self.context.run_id, self.context.revision)
    if reply is None:
      return
    message, commands = reply
    key = value["request_id"]
    entry = {"request_id": key, "message": message[:512]}
    text = canonical({"history": [entry], "current_commands": commands})
    if len(text) > 16384:
      text = canonical(
        {
          "history": [entry],
          "current_commands": [{"control_id": a["control_id"]} for a in commands],
        }
      )
    self._sequence += 1
    self.state.publish(
      {
        "source_id": getattr(self, "_path", "ei/mission/decision/system2"),
        "message_id": key,
        "source_time": utc_timestamp(),
        "sequence": self._sequence,
        "text": text,
      }
    )

  def _bind_owner(
    self, owner: Any, runtime: Any, instance: dict[str, Any], node_path: str
  ) -> None:
    self._path = node_path
