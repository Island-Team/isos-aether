"""Serve read-only procedure references for a single Environment and Decision."""

from __future__ import annotations

from dataclasses import dataclass, replace
from typing import Any

from isos_foundation.identity import new_id
from pydantic import Field

from ei.core.mission.memory import SkillLibrary
from ei.lib.node import Node, Reject, Settings, Setup, input_sources, node
from ei.node.mission.mission import (
  SKILL_CONTEXT,
  SKILL_QUERY,
  SKILL_REQUEST,
  encoded_size,
  event,
  event_codec,
  event_data,
)


@dataclass(frozen=True)
class SkillSelection:
  candidates: tuple[str, ...] = ()
  active: tuple[str, ...] = ()
  metadata: tuple[tuple[str, str], ...] = ()
  instructions: tuple[tuple[str, str], ...] = ()
  feedback: str = ""


def _size(name: str, text: str) -> int:
  # Include JSON escaping and the separator between entries on the event carrier.
  return encoded_size([name, text]) + 1


class SkillContext:
  """Keep discovery and loaded procedures isolated to the current order."""

  def __init__(self, library: SkillLibrary, settings: SkillSettings) -> None:
    self._library = library
    self._settings = settings
    self._descriptions = {item.name: item.description for item in library.list_skills()}
    self.clear()

  def _search(self, query: str) -> tuple[str, ...]:
    return tuple(
      item.name for item in self._library.search(query, self._settings.candidate_limit)
    )

  def clear(self) -> None:
    self._order_id: str | None = None
    self._rounds = 0
    self.selection = SkillSelection()

  @property
  def available(self) -> bool:
    return bool(
      self._order_id and self._descriptions and self._rounds < self._settings.max_rounds
    )

  def begin(self, order_id: str | None, order: str) -> None:
    """Recall once per order. A normal Plan resume restores the tool allowance."""
    self._rounds = 0
    if not order_id or not order.strip() or not self._descriptions:
      self.clear()
    elif order_id != self._order_id:
      self.clear()
      self._order_id = order_id
      self.selection = self._render(self._search(order.strip()), ())
    else:
      self.selection = replace(self.selection, feedback="")

  def _render(
    self, candidates: tuple[str, ...], active: tuple[str, ...]
  ) -> SkillSelection:
    metadata = []
    omitted = 0
    remaining = self._settings.metadata_max_bytes - 1
    for name in candidates:
      if name in active:
        continue
      description = self._descriptions[name]
      size = _size(name, description)
      if size <= remaining:
        metadata.append((name, description))
        remaining -= size
      else:
        omitted += 1
    instructions = []
    remaining = self._settings.context_max_bytes - 1
    for name in active:
      body = self._library.get_skill(name).content
      remaining -= _size(name, body)
      if remaining < 0:
        raise ValueError("Skill text exceeds the active byte budget.")
      instructions.append((name, body))
    feedback = (
      f"{omitted} descriptions omitted for space. Narrow the search." if omitted else ""
    )
    return SkillSelection(
      candidates, active, tuple(metadata), tuple(instructions), feedback
    )

  def apply(self, edits: list[dict[str, Any]]) -> None:
    """Validate the isolated worker's entire batch before changing active skills."""
    if not self.available:
      return
    self._rounds += 1
    previous = self.selection
    candidates = previous.candidates
    active = list(previous.active)
    try:
      if not 1 <= len(edits) <= 16:
        raise ValueError("Use 1 to 16 skill calls per cell.")
      for edit in edits:
        op = edit.get("op")
        if op == "list_skills" and set(edit) == {"op"}:
          candidates = tuple(self._descriptions)
        elif op == "search_skills" and set(edit) == {"op", "query"}:
          query = edit["query"]
          if not isinstance(query, str) or not query.strip() or len(query) > 512:
            raise ValueError("Supply a nonempty search query up to 512 characters.")
          candidates = self._search(query.strip())
        elif op in ("load_skill", "unload_skill") and set(edit) == {"op", "name"}:
          name = edit["name"]
          if not isinstance(name, str) or name not in self._descriptions:
            raise ValueError("Unknown skill. Search or list the catalog.")
          if op == "load_skill" and name not in active:
            active.append(name)
          elif op == "unload_skill" and name in active:
            active.remove(name)
        else:
          raise ValueError("Use skill calls alone without task or action edits.")
      if len(active) > self._settings.max_loaded:
        raise ValueError(f"At most {self._settings.max_loaded} skills can be active.")
      selected = self._render(candidates, tuple(active))
      status = "Skill requests applied."
      if not candidates:
        status += " No candidates found."
      if selected.feedback:
        status += " " + selected.feedback
    except ValueError as error:
      selected = previous
      status = f"Skill requests rejected. {error}"
    self.selection = replace(selected, feedback=status)


class SkillSettings(Settings):
  candidate_limit: int = Field(default=5, ge=1, le=32)
  max_loaded: int = Field(default=3, ge=1, le=8)
  max_rounds: int = Field(default=3, ge=1, le=16)
  metadata_max_bytes: int = Field(default=8192, ge=1, le=65536)
  context_max_bytes: int = Field(default=16384, ge=1, le=65536)


@node(
  "ei.mission.memory.skill@v0.2",
  settings=SkillSettings,
  documentation="ei/mission/memory.mdx",
)
class Skill(Node[SkillSettings]):
  """Look up procedures and supply the selected skill references to Environment."""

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

  def on_start(self) -> None:
    binding = self.context.resource_paths.get("mission_memory_v1", {})
    inputs_for = self.context.inputs_for
    if "config_file" not in binding:
      raise ValueError("Skill requires Mission configuration")
    if inputs_for is None or self.context.path is None:
      raise ValueError("Skill requires graph wiring")
    instance = self.context.instance
    root = binding["config_file"].parent / "skills"
    # Never advertise calls if feedback and decisions belong to different turns.
    (query,) = input_sources(instance["inputs"]["query"])
    (request,) = input_sources(instance["inputs"]["request"])
    environment = inputs_for(query["node"])
    decision = inputs_for(request["node"])
    feedback = input_sources(environment.get("skill_context", []))
    turns = input_sources(decision.get("turn", []))
    if (
      len(feedback) != 1
      or feedback[0]["node"] != self.context.path
      or len(turns) != 1
      or turns[0]["node"] != query["node"]
      or turns[0]["output"] != "turn"
      or "memory" not in environment
    ):
      raise ValueError("Skill requires one matching Environment and Decision loop")

    self._order: str | None = None
    self._expected: str | None = None
    self._skills: SkillContext | None = None
    try:
      root.lstat()
    except FileNotFoundError:
      return
    library = SkillLibrary.load(root)
    if library.list_skills():
      self._skills = SkillContext(library, self.settings)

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
