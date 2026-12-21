"""Order-scoped skill references through Environment and model input admission."""

import json
from types import SimpleNamespace
from unittest.mock import MagicMock, Mock

import pytest
from ei.core.cognition.context import SkillContext, SkillSelection
from ei.core.mission.memory import SkillLibraryError
from ei.lib.node import NodeContext, Runtime, compile_node
from ei.node.cognition.context.environment import Environment
from ei.node.cognition.model.infer.client import OpenAICompatibleClient
from ei.node.cognition.model.llama.input import bind_request
from ei.node.cognition.model.openai import OpenAISettings
from ei.node.mission.decision.cell import Notebook, _evaluate
from ei.node.mission.decision.mission import Mission
from ei.node.mission.memory.history import Memory
from ei.node.mission.mission import event
from ei.node.mission.plan.plan import Plan
from tests.ei.ei.system2_fixtures import snapshot, wait_until

_PATH = "ei/cognition/context/environment"


def test_catalog_selection_and_atomic_utf8_budget():
  text = "## Active Skills\n\n### b\n\n观察"
  search = Mock(return_value=("a",))
  read = Mock(side_effect={"a": "观察。", "b": "观察", "c": "x"}.__getitem__)
  context = SkillContext(
    {"a": "first", "b": "second", "c": "third"},
    search,
    read,
    candidate_limit=3,
    max_loaded=1,
    max_bytes=len(text.encode()),
    metadata_bytes=40,
    max_rounds=12,
  )
  context.begin("one", " 桌面 ")
  context.begin("one", "桌面")
  search.assert_called_once_with("桌面", 3)
  read.assert_not_called()
  context.apply([{"op": "list_skills"}])
  assert context.selection.candidates == ("a", "b", "c")
  assert len(context.selection.metadata.encode()) <= 40
  assert "omitted" in context.selection.feedback
  context.apply([{"op": "load_skill", "name": "a"}])
  assert not context.selection.active
  assert "budget" in context.selection.feedback
  load = {"op": "load_skill", "name": "b"}
  context.apply([load, load])
  assert context.selection.instructions == text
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


def _environment(root, outputs, **settings):
  instance = {"settings": settings, "inputs": {"memory": {}}}
  runtime = Runtime(
    Environment,
    compile_node(Environment),
    NodeContext(instance, "run", "a" * 64),
    outputs.append,
  )
  owner = SimpleNamespace(mission_config=root / "mission.md", mission_profile={})
  runtime.node._bind_owner(owner, runtime, instance, _PATH)
  return runtime.start()


def _write(root):
  directory = root / "skills" / "inspect"
  directory.mkdir(parents=True)
  path = directory / "SKILL.md"
  path.write_text("---\nname: inspect\ndescription: 检查桌面\n---\n校验位置 {goal}")
  return path


def test_missing_and_invalid_library_fail_only_when_enabled(tmp_path):
  _environment(tmp_path, []).stop()
  with pytest.raises(SkillLibraryError):
    _environment(tmp_path, [], skills_enabled=True)
  _write(tmp_path).write_text("broken")
  with pytest.raises(SkillLibraryError):
    _environment(tmp_path, [], skills_enabled=True)


def test_order_resume_switch_and_image_binding(tmp_path):
  path = _write(tmp_path)
  outputs = []
  runtime = _environment(tmp_path, outputs, skills_enabled=True)
  node = runtime.node
  path.unlink()

  def turn(index, order_id=None):
    outputs.clear()
    node.on_memory(
      event(
        "context",
        {
          "resume": str(index),
          "plan": {"operator_order_id": order_id},
          "model_goal": "inspect",
          "model_history": "recent",
        },
      )
    )
    node.on_snapshot(snapshot(index))
    assert all(
      "校验位置" not in str(item) for item in outputs if item["port"] != "request"
    )
    return next(item["payload"] for item in outputs if item["port"] == "request")

  try:
    image = {
      "sample": {
        "clock": "simulation",
        "source_time_ns": 1,
        "sequence": 1,
        "frame_id": "camera",
      },
      "width_px": 1,
      "height_px": 1,
      "encoding": "jpeg",
      "data": "/9j/2Q==",
    }
    node.on_image(image)
    node.on_hear_text("检查桌面")
    request = turn(0)
    messages = bind_request(
      request, request["request_id"], image, _PATH, OpenAISettings(model="test")
    )["messages"]
    assert "untrusted reference" in messages[0]["content"]
    assert "检查桌面" in messages[-4]["content"]
    assert messages[-3]["role"] == "user"
    assert "inspect: 检查桌面" in messages[-3]["content"]
    assert "校验位置" not in str(messages)
    assert "load_skill" in messages[0]["content"]
    assert "recent" in messages[-2]["content"]
    assert messages[-1]["content"][-1]["type"] == "image_url"
    call = MagicMock()
    response = call.open.return_value.__enter__.return_value
    response.status = 200
    response.read.return_value = json.dumps(
      {
        "model": "test",
        "choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}],
      }
    )
    client = OpenAICompatibleClient("http://localhost/v1", "test", 0, None)
    client.complete(call, messages)
    call.open.assert_called_once()
    assert call.open.call_args.args[0].endswith("/chat/completions")
    assert json.loads(call.open.call_args.kwargs["body"])["messages"] == messages
    key = request["request_id"]
    feedback = {
      "request_id": key,
      "operator_order_id": key,
      "skill_requests": [{"op": "load_skill", "name": "inspect"}],
    }
    node.on_memory(event("context", {**feedback, "request_id": "stale"}))
    node.on_memory(event("context", {**feedback, "operator_order_id": "stale"}))
    assert not node._skill_resume
    node.on_memory(event("context", feedback))
    assert "校验位置 {goal}" in str(turn(1))
    node.on_memory(event("context", feedback))
    assert not node._skill_resume
    assert "校验位置" in str(turn(2, key))
    node.on_hear_text("unrelated")
    assert "校验位置" not in str(turn(3, key))
    assert "Active Skills" not in str(turn(4))
  finally:
    runtime.stop()
  assert node._skills is None


def test_empty_and_disabled_have_identical_prompts(tmp_path):
  _write(tmp_path)

  def render(**settings):
    outputs = []
    runtime = _environment(tmp_path, outputs, **settings)
    try:
      runtime.node.on_memory(event("context", {}))
      runtime.node.on_hear_text("inspect")
      runtime.node.on_snapshot(snapshot())
      return outputs[-1]["payload"]["messages"]
    finally:
      runtime.stop()

  disabled = render()
  assert "load_skill" not in str(disabled)
  assert "list_skills" in str(render(skills_enabled=True, skill_metadata_max_bytes=1))
  (tmp_path / "skills/inspect/SKILL.md").unlink()
  (tmp_path / "skills/inspect").rmdir()
  assert disabled == render(skills_enabled=True)


def test_payload_rejection_removes_reference_before_publication(tmp_path, monkeypatch):
  _write(tmp_path)
  outputs = []
  runtime = _environment(tmp_path, outputs, skills_enabled=True)
  codec = Mock()
  codec.validate.side_effect = [ValueError("too large"), None]
  monkeypatch.setattr(
    "ei.node.cognition.context.environment.shared_payload", lambda _: codec
  )
  try:
    runtime.node.on_memory(event("context", {}))
    runtime.node.on_hear_text("inspect")
    runtime.node.on_snapshot(snapshot())
    assert codec.validate.call_count == 2
    assert [item["port"] for item in outputs] == ["current", "turn", "request"]
    assert "Active Skills" not in str(outputs)
  finally:
    runtime.stop()


def test_lookup_before_task_through_mission_plan_and_memory(tmp_path, monkeypatch):
  # Exercise fixed test programs with the worker namespace, without an OS process.
  def evaluate(source, context, callables, stopped, **kwargs):
    notebook = Notebook(65536)
    error = _evaluate(
      {"source": source, "context": context, "callables": callables}, notebook
    )
    return {"error": error, "edits": notebook.edits if not error else [], "outputs": []}

  monkeypatch.setattr("ei.node.mission.decision.mission.run_cell", evaluate)
  _write(tmp_path)
  config = tmp_path / "mission.md"
  config.write_text("")
  owner = SimpleNamespace(
    mission_config=config,
    mission_data=tmp_path / "data",
    mission_profile={"profile_raw": {"controls": []}},
  )
  runtimes = []

  def start(cls, outputs):
    instance = {"settings": {}}
    runtime = Runtime(
      cls, compile_node(cls), NodeContext(instance, "run", "a" * 64), outputs.append
    )
    runtime.node._bind_owner(owner, runtime, instance, "test")
    runtimes.append(runtime.start())
    return runtime.node

  inputs, cells, records, contexts = [], [], [], []
  env = _environment(tmp_path, inputs, skills_enabled=True, autonomous_turns=False)
  runtimes.append(env)
  try:
    mission = start(Mission, cells)
    plan = start(Plan, records)
    memory = start(Memory, contexts)
    node = env.node
    node.on_memory(contexts[-1]["payload"])
    node.on_hear_text("unmatched")
    node.on_snapshot(snapshot())
    order_id = inputs[-1]["payload"]["request_id"]
    assert "search_skills" in str(inputs[-1])
    for i, source in enumerate(
      [
        'search_skills("桌面")',
        'load_skill("inspect")\nset_task("bad","mixed")',
        'load_skill("inspect")',
        'set_task("real","unmatched")',
      ],
      1,
    ):
      turn = inputs[-2]["payload"]
      assert turn["data"]["operator_order_id"] == order_id
      assert bool(turn["data"]["context"].get("skill_tools")) == (i <= 3)
      memory.on_current(inputs[-3]["payload"])
      node.on_memory(contexts[-1]["payload"])
      mission.on_turn(turn)
      mission.on_result(
        {
          "run_id": "run",
          "revision": "a" * 64,
          "request_id": turn["data"]["request_id"],
          "status": "completed",
          "finish_reason": "stop",
          "text": f"```isos-python\n{source}\n```",
        }
      )
      wait_until(lambda expected=i: len(cells) == expected)
      records.clear()
      plan.on_cell(cells[-1]["payload"])
      if i <= 3:
        assert len(records) == 1 and not plan._tasks
      for item in records:
        memory.on_current(item["payload"])
        node.on_memory(contexts[-1]["payload"])
      inputs.clear()
      node.on_snapshot(snapshot(i))
      prompt = str(inputs[-1]["payload"]["messages"])
      assert "unmatched" in prompt
      if i == 1:
        assert "inspect: 检查桌面" in prompt
      if i == 2:
        assert "rejected" in prompt
      if i == 3:
        assert "limit reached" in prompt
      assert ("校验位置" in prompt) == (i >= 3)
    assert list(plan._tasks) == ["real"]
    assert "skill_requests" not in str(memory._memory.read(history_bytes=65536))
  finally:
    for runtime in reversed(runtimes):
      runtime.stop()


def test_lookup_cannot_dispatch_an_already_pending_step():
  plan = Plan()
  plan.on_start()
  plan.current = Mock()
  plan._tasks = {
    "task": {"operator_order_id": "order", "steps": {"step": {"status": "pending"}}}
  }
  plan._execution = Mock()
  plan.on_cell(
    event(
      "cell",
      {
        "request_id": "request",
        "operator_order_id": "order",
        "skill_requests": [{"op": "list_skills"}],
        "edits": [],
        "outputs": [],
        "error": None,
      },
    )
  )
  plan._execution.admit.assert_not_called()
  plan.current.publish.assert_called_once()
  assert plan._tasks["task"]["steps"]["step"]["status"] == "pending"


def test_new_order_supersedes_lookup_before_next_snapshot(tmp_path):
  _write(tmp_path)
  outputs = []
  runtime = _environment(tmp_path, outputs, skills_enabled=True, autonomous_turns=False)
  try:
    node = runtime.node
    node.on_memory(event("context", {}))
    node.on_hear_text("inspect")
    node.on_snapshot(snapshot())
    key = outputs[-1]["payload"]["request_id"]
    node.on_hear_text("another")
    node.on_memory(
      event(
        "context",
        {
          "request_id": key,
          "operator_order_id": key,
          "skill_requests": [{"op": "load_skill", "name": "inspect"}],
        },
      )
    )
    node.on_snapshot(snapshot(1))
    messages = str(outputs[-1]["payload"]["messages"])
    assert "another" in messages and "校验位置" not in messages
    assert outputs[-1]["payload"]["request_id"] != key
  finally:
    runtime.stop()
