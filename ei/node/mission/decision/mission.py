"""Evaluate model Python and publish its current outputs and requested edits."""

from __future__ import annotations

import json
from typing import Any

from pydantic import Field

from ei.lib.clock import utc_timestamp
from ei.lib.node import Node, Reject, Settings, Setup, node, shared_payload
from ei.node.mission.decision.runner import MAX_INPUT_BYTES, run_cell
from ei.node.mission.mission import (
  EVENT_CONTRACT,
  encoded_size,
  event,
  event_codec,
  event_data,
  fit_context,
)

RESULT_CONTRACT = {"owner": "ei", "id": "result-local", "version": "1"}


class MissionSettings(Settings):
  python_timeout_seconds: float = Field(default=5, ge=0.1, le=30)
  stop_timeout_seconds: float = Field(default=3, ge=0.5, le=30)


@node(
  "ei.mission.decision.mission@v0.2",
  settings=MissionSettings,
  documentation="ei/mission/decision.md",
  stop_timeout="stop_timeout_seconds",
)
class Mission(Node[MissionSettings]):
  owner_dependencies = ("mission_python_v1", "applied_robot_profile_v1")

  def setup(self, setup: Setup) -> None:
    setup.input(
      "turn", event_codec(), self.on_turn, cardinality="one", contract=EVENT_CONTRACT
    )
    setup.input(
      "result",
      shared_payload("model_result@v0.2"),
      self.on_result,
      cardinality="one",
      contract=RESULT_CONTRACT,
    )
    self.cell = setup.output("cell", event_codec(), contract=EVENT_CONTRACT)
    self.speech = setup.output(
      "speech",
      shared_payload("text_message@v0.1"),
      transport="unix_socket",
      contract={"owner": "shared", "id": "speech-text", "version": "1"},
    )
    setup.route("speech", "eos.hardware.speech.speak@v0.2", "text", owner_delivery=True)

  def _bind_owner(self, owner: Any, runtime: Any, instance: dict, path: str) -> None:
    self._path = path
    self._callables = [
      entry["callable"] for entry in owner.mission_profile["profile_raw"]["controls"]
    ]

  def on_start(self) -> None:
    self._turn: dict | None = None

  def on_turn(self, record: dict) -> None:
    if self._turn is not None:
      raise Reject("Mission already has a model turn")
    self._turn = event_data(record, "turn")

  def on_result(self, result: dict) -> None:
    if (
      result["run_id"] != self.context.run_id
      or result["revision"] != self.context.revision
      or result["status"] == "running"
      or self._turn is None
      or result["request_id"] != self._turn["request_id"]
    ):
      return
    turn, self._turn = self._turn, None

    def evaluate(stopped: Any) -> None:
      if result["status"] == "completed" and result.get("finish_reason") == "stop":
        source = result.get("text", "")
        envelope = {"source": source, "context": {}, "callables": self._callables}
        budget = MAX_INPUT_BYTES - encoded_size(envelope) + 2
        cell = run_cell(
          source,
          fit_context(turn["context"], budget),
          self._callables,
          stopped,
          timeout_seconds=self.settings.python_timeout_seconds,
        )
      else:
        cell = {
          "edits": [],
          "outputs": [],
          "error": "Model inference did not complete.",
        }
      if stopped.is_set():
        return
      self.cell.publish(
        event(
          "cell",
          {
            **cell,
            "request_id": result["request_id"],
            "mission_digest": turn["context"]["mission_digest"],
          },
        )
      )
      if cell["outputs"] and turn.get("operator"):
        message = {
          "message_id": result["request_id"],
          "source_id": self._path,
          "source_time": utc_timestamp(),
          "sequence": 0,
          "text": "\n".join(
            value if isinstance(value, str) else json.dumps(value, ensure_ascii=False)
            for value in cell["outputs"]
          ),
        }
        try:
          self.speech.publish(message)
        except Reject:
          self.logger.warning("mission_display_unavailable")

    self.spawn(result["request_id"], evaluate)
