"""Build durable EI context from current graph records."""

from __future__ import annotations

from typing import Any

from pydantic import Field

from ei.core.mission.journal import MissionMemory, MissionMemoryError
from ei.lib.node import Node, Reject, Settings, Setup, node
from ei.node.mission.mission import (
  EVENT_BYTES,
  EVENT_CONTRACT,
  event,
  event_codec,
  fit_context,
)


class MemorySettings(Settings):
  start_fresh: bool = Field(
    default=False,
    description="Start fresh on Launch and keep previous history for inspection.",
  )
  record_observations: bool = Field(
    default=True,
    description="Save observation values and image references in the journal.",
  )
  model_history_bytes: int = Field(
    default=EVENT_BYTES,
    ge=0,
    le=EVENT_BYTES,
    description="Maximum bytes of recent journal history projected to the model.",
  )


@node(
  "ei.mission.memory.history@v0.2",
  settings=MemorySettings,
  documentation="ei/mission/memory.md",
)
class Memory(Node[MemorySettings]):
  owner_dependencies = ("mission_memory_v1",)

  def setup(self, setup: Setup) -> None:
    setup.input("current", event_codec(), self.on_current, contract=EVENT_CONTRACT)
    setup.timer("mission_file", hz=1, callback=self.on_mission_file)
    self.context_output = setup.output(
      "context", event_codec(), contract=EVENT_CONTRACT
    )

  def _bind_owner(self, owner: Any, runtime: Any, instance: dict, path: str) -> None:
    if owner.mission_config is None or owner.mission_data is None:
      raise ValueError("EI owner did not bind Mission configuration and data.")
    self._config_file = owner.mission_config
    self._data_dir = owner.mission_data

  def on_start(self) -> None:
    self._plan: dict = {}
    self._resume = None
    self._poll_failed = False
    self._memory = MissionMemory(self._config_file, self._data_dir, clock=self.clock)
    self._memory.start_run(
      self.context.run_id,
      self.context.revision,
      start_fresh=self.settings.start_fresh,
    )
    self._started = True
    self._publish_context()

  def _publish_context(self) -> None:
    current = self._memory.read(history_bytes=self.settings.model_history_bytes)
    view = {**current, "plan": self._plan, "resume": self._resume}
    self.context_output.publish(event("context", fit_context(view, EVENT_BYTES - 64)))

  def on_mission_file(self) -> None:
    try:
      if self._memory.observe_mission() or self._poll_failed:
        self._publish_context()
    except (MissionMemoryError, Reject):
      if not self._poll_failed:
        self.logger.warning("mission_file_refresh_failed")
      self._poll_failed = True
    else:
      self._poll_failed = False

  def on_current(self, record: dict) -> None:
    kind, data = record["kind"], record["data"]
    try:
      if kind == "mission_replace":
        self._memory.replace_mission(data["expected_digest"], data["text"])
      elif kind == "context" and not self.settings.record_observations:
        if data.get("goal"):
          self._memory.append(
            "context", {"request_id": data["request_id"], "goal": data["goal"]}
          )
      elif kind == "observation" and not self.settings.record_observations:
        return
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
      self._memory.close(record_stop=getattr(self, "_started", False))
