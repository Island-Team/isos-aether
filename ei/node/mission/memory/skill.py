"""Serve read-only procedure references for a single Environment and Decision."""

from __future__ import annotations

from typing import Any

from isos_foundation.identity import new_id
from pydantic import Field

from ei.core.mission.memory import SkillContext, SkillLibrary, SkillSelection
from ei.lib.node import Node, Reject, Settings, Setup, input_sources, node
from ei.node.mission.mission import (
  SKILL_CONTEXT,
  SKILL_QUERY,
  SKILL_REQUEST,
  event,
  event_codec,
  event_data,
)


class SkillSettings(Settings):
  candidate_limit: int = Field(default=5, ge=1, le=32)
  max_loaded: int = Field(default=3, ge=1, le=8)
  max_rounds: int = Field(default=3, ge=1, le=16)
  metadata_max_bytes: int = Field(default=8192, ge=1, le=65536)
  context_max_bytes: int = Field(default=16384, ge=1, le=65536)


@node(
  "ei.mission.memory.skill@v0.2",
  settings=SkillSettings,
  documentation="ei/mission/memory.md",
)
class Skill(Node[SkillSettings]):
  owner_dependencies = ("mission_memory_v1",)

  def setup(self, setup: Setup) -> None:
    setup.input(
      "query", event_codec(), self.on_query, cardinality="one", contract=SKILL_QUERY
    )
    setup.input(
      "request",
      event_codec(),
      self.on_request,
      cardinality="one",
      contract=SKILL_REQUEST,
    )
    self.context_output = setup.output("context", event_codec(), contract=SKILL_CONTEXT)

  def _bind_owner(self, owner: Any, runtime: Any, instance: dict, path: str) -> None:
    if owner.mission_config is None:
      raise ValueError("Skill requires Mission configuration")
    self._root = owner.mission_config.parent / "skills"
    # Never advertise calls if feedback and decisions belong to different turns.
    (query,) = input_sources(instance["inputs"]["query"])
    (request,) = input_sources(instance["inputs"]["request"])
    environment = owner.custom_nodes[query["node"]].node.context.instance["inputs"]
    decision = owner.custom_nodes[request["node"]].node.context.instance["inputs"]
    feedback = input_sources(environment.get("skill_context", []))
    turns = input_sources(decision.get("turn", []))
    if (
      len(feedback) != 1
      or feedback[0]["node"] != path
      or len(turns) != 1
      or turns[0]["node"] != query["node"]
      or turns[0]["output"] != "turn"
      or "memory" not in environment
    ):
      raise ValueError("Skill requires one matching Environment and Decision loop")

  def on_start(self) -> None:
    self._order: str | None = None
    self._expected: str | None = None
    self._skills: SkillContext | None = None
    try:
      self._root.lstat()
    except FileNotFoundError:
      return
    library = SkillLibrary.load(self._root)
    if library.list_skills():
      self._skills = SkillContext(
        {info.name: info.description for info in library.list_skills()},
        lambda query, limit: tuple(info.name for info in library.search(query, limit)),
        lambda name: library.get_skill(name).content,
        candidate_limit=self.settings.candidate_limit,
        max_loaded=self.settings.max_loaded,
        max_bytes=self.settings.context_max_bytes,
        metadata_bytes=self.settings.metadata_max_bytes,
        max_rounds=self.settings.max_rounds,
      )

  def on_query(self, record: dict) -> None:
    data = event_data(record, "context")
    order = data.get("operator_order_id")
    if order is None:
      if self._skills:
        self._skills.clear()
      self._order = self._expected = None
      return
    key, text = data.get("request_id"), data.get("text")
    if not (
      isinstance(order, str)
      and order.strip()
      and isinstance(key, str)
      and key.strip()
      and isinstance(text, str)
      and text.strip()
    ):
      raise Reject("Invalid skill query")
    if self._skills:
      self._skills.begin(order, text)
    self._order = order
    self._reply(key, key)

  def on_request(self, record: dict) -> None:
    data = event_data(record, "cell")
    if (
      not self._expected
      or data.get("request_id") != self._expected
      or self._order != data.get("operator_order_id")
      or not self._skills
    ):
      return
    edits = data.get("operations")
    self._skills.apply(
      edits
      if isinstance(edits, list) and all(isinstance(item, dict) for item in edits)
      else []
    )
    self._reply(self._expected, new_id())

  def _reply(self, key: str, next_key: str) -> None:
    selection = self._skills.selection if self._skills else SkillSelection()
    tools = bool(self._skills and self._skills.available)
    self._expected = next_key if tools else None
    self.context_output.publish(
      event(
        "context",
        {
          "operator_order_id": self._order,
          "request_id": key,
          "next_request_id": next_key,
          "candidates": selection.metadata,
          "active": selection.instructions,
          "feedback": selection.feedback,
          "tools": tools,
        },
      )
    )

  def on_stop(self) -> None:
    self._skills = None
    self._order = self._expected = None
