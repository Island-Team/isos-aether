"""Order-scoped catalog and byte admission checks."""

import json
from unittest.mock import Mock

from ei.core.mission.memory import Skill, SkillInfo, SkillLibrary
from ei.node.mission.memory.skill import SkillContext, SkillSelection, SkillSettings


def test_catalog_selection_and_atomic_utf8_budget():
  text = '[["b","观察"]]'
  items = (SkillInfo("a", "first"), SkillInfo("b", "second"), SkillInfo("c", "third"))
  bodies = {
    item.name: Skill(item, body)
    for item, body in zip(items, ("观察。", "观察", "x"), strict=True)
  }
  library = Mock(spec=SkillLibrary)
  library.list_skills.return_value = items
  library.search.return_value = items[:1]
  library.get_skill.side_effect = bodies.__getitem__
  context = SkillContext(
    library,
    SkillSettings(
      candidate_limit=3,
      max_loaded=1,
      context_max_bytes=len(text.encode()),
      metadata_max_bytes=29,
      max_rounds=12,
    ),
  )
  context.begin("one", " 桌面 ")
  context.begin("one", "桌面")
  library.search.assert_called_once_with("桌面", 3)
  library.get_skill.assert_not_called()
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
