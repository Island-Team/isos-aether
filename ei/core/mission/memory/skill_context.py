"""Order-scoped catalog discovery and explicit, bounded procedure loading."""

import json
from collections.abc import Callable, Mapping
from dataclasses import dataclass, replace
from typing import Any


@dataclass(frozen=True)
class SkillSelection:
  candidates: tuple[str, ...] = ()
  active: tuple[str, ...] = ()
  metadata: tuple[tuple[str, str], ...] = ()
  instructions: tuple[tuple[str, str], ...] = ()
  feedback: str = ""


def _size(name: str, text: str) -> int:
  # Include JSON escaping and the separator between entries on the event carrier.
  return (
    len(json.dumps([name, text], ensure_ascii=False, separators=(",", ":")).encode())
    + 1
  )


class SkillContext:
  """Keep discovery and loaded procedures isolated to the current order."""

  def __init__(
    self,
    descriptions: Mapping[str, str],
    search: Callable[[str, int], tuple[str, ...]],
    read: Callable[[str], str],
    *,
    candidate_limit: int,
    max_loaded: int,
    max_bytes: int,
    metadata_bytes: int,
    max_rounds: int,
  ) -> None:
    self._descriptions = descriptions
    self._search = search
    self._read = read
    self._candidate_limit = candidate_limit
    self._max_loaded = max_loaded
    self._max_bytes = max_bytes
    self._metadata_bytes = metadata_bytes
    self._max_rounds = max_rounds
    self.clear()

  def clear(self) -> None:
    self._order_id: str | None = None
    self._rounds = 0
    self.selection = SkillSelection()

  @property
  def available(self) -> bool:
    return bool(
      self._order_id and self._descriptions and self._rounds < self._max_rounds
    )

  def begin(self, order_id: str | None, order: str) -> None:
    """Recall once per order. A normal Plan resume restores the tool allowance."""
    self._rounds = 0
    if not order_id or not order.strip() or not self._descriptions:
      self.clear()
    elif order_id != self._order_id:
      self.clear()
      self._order_id = order_id
      self.selection = self._render(
        self._search(order.strip(), self._candidate_limit), ()
      )
    else:
      self.selection = replace(self.selection, feedback="")

  def _render(
    self, candidates: tuple[str, ...], active: tuple[str, ...]
  ) -> SkillSelection:
    metadata = []
    omitted = 0
    remaining = self._metadata_bytes - 1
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
    remaining = self._max_bytes - 1
    for name in active:
      body = self._read(name)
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
          candidates = self._search(query.strip(), self._candidate_limit)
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
      if len(active) > self._max_loaded:
        raise ValueError(f"At most {self._max_loaded} skills can be active.")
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
