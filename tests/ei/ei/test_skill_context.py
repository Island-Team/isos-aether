"""Order-scoped catalog and byte admission checks."""

import json
from unittest.mock import Mock

from ei.core.mission.memory import SkillContext, SkillSelection


def test_catalog_selection_and_atomic_utf8_budget():
  text = '[["b","观察"]]'
  search = Mock(return_value=("a",))
  read = Mock(side_effect={"a": "观察。", "b": "观察", "c": "x"}.__getitem__)
  context = SkillContext(
    {"a": "first", "b": "second", "c": "third"},
    search,
    read,
    candidate_limit=3,
    max_loaded=1,
    max_bytes=len(text.encode()),
    metadata_bytes=29,
    max_rounds=12,
  )
  context.begin("one", " 桌面 ")
  context.begin("one", "桌面")
  search.assert_called_once_with("桌面", 3)
  read.assert_not_called()
  context.apply([{"op": "list_skills"}])
  assert context.selection.candidates == ("a", "b", "c")
  assert (
    len(json.dumps(context.selection.metadata, separators=(",", ":")).encode()) <= 29
  )
  assert "omitted" in context.selection.feedback
  context.apply([{"op": "load_skill", "name": "a"}])
  assert not context.selection.active
  assert "budget" in context.selection.feedback
  load = {"op": "load_skill", "name": "b"}
  context.apply([load, load])
  assert context.selection.instructions == (("b", "观察"),)
  for invalid in [
    [{"op": "load_skill", "name": "c"}],
    [{"op": "unload_skill", "name": "b"}, {"op": "load_skill", "name": "../unknown"}],
    [{"op": "unload_skill", "name": "b"}, {"op": "append_step"}],
    [{"op": "search_skills", "query": ""}],
  ]:
    context.apply(invalid)
    assert "rejected" in context.selection.feedback
    assert context.selection.active == ("b",)
  context.apply([{"op": "unload_skill", "name": "b"}])
  assert not context.selection.instructions
  context.begin(None, "桌面")
  assert context.selection == SkillSelection()
