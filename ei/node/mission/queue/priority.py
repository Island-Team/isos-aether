"""Mission graph declarations and bounded selection behavior."""

from __future__ import annotations

from typing import Any

from ei.lib.node import Node, Reject, Setup, node, shared_payload


def _contract(name: str) -> dict[str, str]:
  return {"owner": "ei", "id": name + "-local", "version": "1"}


@node("ei.mission.queue.priority@v0.2", documentation="ei/mission/queue.md")
class PriorityQueue(Node):
  """Owns mission admission, selection, revisions, and durable lifecycle."""

  def setup(self, setup: Setup) -> None:
    setup.input(
      "intent",
      shared_payload("mission_intent@v0.2"),
      self.on_intent,
      description="Mission intent (owner-internal, not wired in graph).",
      data_class="mission",
      required=False,
      owner_only=True,
      contract=_contract("intent"),
    )
    setup.input(
      "result",
      shared_payload("operation_result@v0.2"),
      self.on_result,
      description="Previous operation result.",
      data_class="feedback",
      required=False,
      contract=_contract("result"),
    )
    self.selected = setup.output(
      "selected",
      shared_payload("selected_mission@v0.2"),
      description="Selected mission for planner.",
      data_class="mission",
      contract=_contract("selected"),
    )
    self.lifecycle = setup.output(
      "lifecycle",
      shared_payload("mission_lifecycle@v0.2"),
      description="Mission lifecycle event.",
      data_class="mission",
      contract=_contract("lifecycle"),
    )
    setup.route("selected", "ei.mission.decision.planner@v0.2", "selected")

  def on_start(self) -> None:
    self._missions: dict[str, dict[str, Any]] = {}
    self._latest_selected: dict[str, Any] | None = None

  def on_intent(self, data: dict[str, Any]) -> None:
    mission_id, text, priority = (
      data.get("mission_id"),
      data.get("text"),
      data.get("priority", 0),
    )
    if (
      not isinstance(mission_id, str)
      or not 1 <= len(mission_id) <= 128
      or not isinstance(text, str)
      or not 1 <= len(text) <= 4096
      or type(priority) is not int
      or not -100 <= priority <= 100
    ):
      raise Reject("Mission intent ID, text or priority is invalid")
    if mission_id in self._missions or len(self._missions) >= 8:
      raise Reject("Duplicate mission ID or queue capacity exhausted")
    self._missions[mission_id] = {
      "mission_id": mission_id,
      "text": text,
      "priority": priority,
    }
    self._select()

  def _select(self) -> None:
    selected = max(self._missions.values(), key=lambda item: item["priority"])
    if selected != self._latest_selected:
      self._latest_selected = selected.copy()
      self.selected.publish(selected.copy())

  def on_result(self, data: dict[str, Any]) -> None:
    mission_id, state = data.get("mission_id"), data.get("state")
    if (
      not isinstance(mission_id, str)
      or mission_id not in self._missions
      or not isinstance(state, str)
      or state not in {"completed", "failed", "cancelled"}
    ):
      raise Reject("Mission result does not match a queued mission")
    del self._missions[mission_id]
    self._latest_selected = None
    self.lifecycle.publish(data)
    if self._missions:
      self._select()

  def on_stop(self) -> None:
    self._missions.clear()
    self._latest_selected = None
