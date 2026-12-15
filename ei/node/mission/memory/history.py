"""Build durable EI context from current graph records."""

from __future__ import annotations

from typing import Any

from ei.core.mission.journal import MissionMemory, MissionMemoryError
from ei.lib.node import Node, Reject, Setup, node
from ei.node.mission.mission import (
  EVENT_BYTES,
  EVENT_CONTRACT,
  event,
  event_codec,
  fit_context,
)


@node("ei.mission.memory.history@v0.2", documentation="ei/mission/memory.md")
class Memory(Node):
  owner_dependencies = ("mission_memory_v1",)

  def setup(self, setup: Setup) -> None:
    setup.input("current", event_codec(), self.on_current, contract=EVENT_CONTRACT)
    self.context_output = setup.output(
      "context", event_codec(), contract=EVENT_CONTRACT
    )

  def _bind_owner(self, owner: Any, runtime: Any, instance: dict, path: str) -> None:
    if owner.mission_config is None or owner.mission_data is None:
      raise ValueError("EI owner did not bind Mission configuration and data.")
    self._memory = MissionMemory(owner.mission_config, owner.mission_data)

  def on_start(self) -> None:
    self._plan: dict = {}
    self._resume = None
    self._publish_context()

  def _publish_context(self) -> None:
    current = self._memory.read(history_bytes=EVENT_BYTES)
    view = {**current, "plan": self._plan, "resume": self._resume}
    self.context_output.publish(event("context", fit_context(view, EVENT_BYTES - 64)))

  def on_current(self, record: dict) -> None:
    kind, data = record["kind"], record["data"]
    try:
      if kind == "mission_replace":
        digest = self._memory.replace_mission(data["expected_digest"], data["text"])
        self._memory.append("mission", {"digest": digest, "text": data["text"]})
      else:
        self._memory.append(kind, data)
        if kind == "plan":
          self._plan = data["plan"]
          self._resume = data.get("resume")
    except MissionMemoryError as error:
      self._memory.append("error", {"message": str(error)})
      if kind == "mission_replace":
        self._publish_context()
        raise Reject(str(error)) from error
    self._publish_context()

  def on_stop(self) -> None:
    if getattr(self, "_memory", None) is not None:
      self._memory.close()
