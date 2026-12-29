"""Exercise the Skill feedback boundary with real SDK queues and fixed cell programs."""

import json
from contextlib import contextmanager
from pathlib import Path
from types import SimpleNamespace

import pytest
from ei.core.mission.memory import SkillLibraryError
from ei.core.system.api import NodeBindings
from ei.core.system.owner_service import _Handler, _OwnerServer
from ei.core.system.setup import _validate_ei_graph
from ei.lib.node import (
  NodeContext,
  Runtime,
  compile_node,
  input_sources,
)
from ei.lib.node.connections import Connection, Connections
from ei.node.cognition.context.environment import Environment
from ei.node.cognition.model.graph_input import bind_request
from ei.node.cognition.model.openai import OpenAISettings
from ei.node.mission.decision.cell import Notebook, _evaluate
from ei.node.mission.decision.mission import Mission
from ei.node.mission.memory.history import Memory
from ei.node.mission.memory.skill import Skill
from ei.node.mission.plan.plan import Plan
from tests.ei.ei.system2_fixtures import snapshot, wait_until
from tests.ei.ei.test_mission_cutover import _graph

ENV = "ei/cognition/context/environment"
SKILL = "ei/mission/memory/skill"
DEC = "ei/mission/decision/mission"
MEM = "ei/mission/memory/history"
PLAN = "ei/mission/plan/plan"
DEMO = Path(__file__).parents[3] / "data/graph-pool/demo-mujoco.nodes.json"


def _write(root):
  directory = root / "skills" / "inspect"
  directory.mkdir(parents=True)
  path = directory / "SKILL.md"
  path.write_text("---\nname: inspect\ndescription: 检查桌面\n---\n校验位置 {goal}")
  return path


def test_demo_validates_with_feedback_edges(monkeypatch):
  # Isolate route admission from the separately tested host namespace probe.
  monkeypatch.setattr("ei.node.mission.decision.runner.check_sandbox", lambda: None)
  _validate_ei_graph({"version": "0.2.1", **_graph(8000)})


def test_owner_binds_declared_memory_and_isolates_graph_inputs(tmp_path):
  graph = _graph(8000)
  layers = graph["cores"]["ei"]["layers"]
  groups = layers["mission"]["groups"]
  graph["cores"]["ei"]["layers"] = {
    "mission": {"groups": {"memory": groups["memory"], "decision": groups["decision"]}},
    "cognition": {"groups": {"context": layers["cognition"]["groups"]["context"]}},
  }
  context_nodes = layers["cognition"]["groups"]["context"]["nodes"]
  layers["cognition"]["groups"]["context"]["nodes"] = {
    "environment": context_nodes["environment"]
  }
  config = tmp_path / "mission.md"
  config.touch()
  data = tmp_path / "data"
  with _OwnerServer(str(tmp_path / "ei.sock"), _Handler) as owner:
    owner.mission_config, owner.mission_data = config, data
    owner.mission_profile = {"profile_raw": {"controls": []}}
    owner.start_nodes(graph, [], "run", "a" * 64)
    contexts = {path: host.node.context for path, host in owner.custom_nodes.items()}
    assert (
      contexts[MEM].resource_paths
      == contexts[SKILL].resource_paths
      == {"mission_memory_v1": {"config_file": config, "data_dir": data}}
    )
    assert "mission_memory_v1" not in contexts[ENV].resource_paths
    assert "mission_memory_v1" not in contexts[DEC].resource_paths
    skill_view = contexts[SKILL]
    assert skill_view.path == SKILL
    skill_view.inputs_for(MEM)["current"][0]["node"] = "changed"
    assert contexts[ENV].inputs_for(MEM)["current"][0]["node"] == ENV
    assert groups["memory"]["nodes"]["history"]["inputs"]["current"][0]["node"] == ENV


@contextmanager
def _graph_nodes(root, *, connected=True, drop=False, broken=False):
  instances = json.loads(DEMO.read_text())["nodes"]
  classes = {ENV: Environment, DEC: Mission, MEM: Memory, PLAN: Plan, SKILL: Skill}
  instances[PLAN]["inputs"].pop("execution")
  if not connected:
    del classes[SKILL]
    del instances[ENV]["inputs"]["skill_context"]
  nodes = {}
  log = []
  config = root / "mission.md"
  config.write_text("")
  owner = SimpleNamespace(
    mission_profile={"profile_raw": {"controls": []}},
    custom_nodes=nodes,
  )

  def emit(path, item):
    log.append((path, item["port"], item["payload"]))
    if not (drop and path == SKILL):
      links.deliver(path, item["port"], item["payload"])

  resources = {"mission_memory_v1": {"config_file": config, "data_dir": root / "data"}}
  edges = []
  for path, cls in classes.items():
    instance = instances[path]
    nodes[path] = Runtime(
      cls,
      compile_node(cls),
      NodeContext(
        instance,
        "run",
        "a" * 64,
        resource_paths=resources if path in {MEM, SKILL} else {},
        path=path,
        inputs_for=lambda source: instances[source]["inputs"],
      ),
      lambda item, src=path: emit(src, item),
    )
    for port, binding in instance["inputs"].items():
      for source in input_sources(binding):
        if source["node"] in classes:
          edges.append(Connection(source["node"], source["output"], path, port))
  links = Connections(nodes, edges)
  if broken:
    instances[ENV]["inputs"]["skill_context"]["node"] = "other"
  try:
    for path, runtime in nodes.items():
      if path not in {MEM, SKILL}:
        runtime.bind_owner(NodeBindings(owner, runtime, path))
      runtime.start()
    wait_until(lambda: nodes[ENV].node._memory is not None)
    yield nodes, log
  finally:
    links.close()
    for runtime in reversed(list(nodes.values())):
      runtime.stop()


def _values(log, path, port):
  return [value for src, name, value in log if src == path and name == port]


def _answer(nodes, key, source):
  wait_until(lambda: nodes[DEC].node._turn is not None)
  nodes[DEC].input(
    {
      "port": "result",
      "payload": {
        "model": "fixture",
        "run_id": "run",
        "revision": "a" * 64,
        "request_id": key,
        "status": "completed",
        "finish_reason": "stop",
        "text": f"```isos-python\n{source}\n```",
      },
    }
  )


def test_empty_missing_and_unwired_preserve_messages(tmp_path):
  def render(connected):
    with _graph_nodes(tmp_path, connected=connected) as (nodes, log):
      env = nodes[ENV].node
      env.on_hear_text("inspect")
      env.on_snapshot(snapshot())
      if connected:
        wait_until(lambda: env._references is not None)
        env.on_snapshot(snapshot())
      return _values(log, ENV, "request")[0]["messages"]

  original = render(False)
  assert original == render(True)
  (tmp_path / "skills").mkdir()
  assert original == render(True)


def test_invalid_catalog_or_wrong_feedback_rejected(tmp_path):
  _write(tmp_path).write_text("invalid")
  with pytest.raises(SkillLibraryError), _graph_nodes(tmp_path):
    pass
  with (
    pytest.raises(ValueError, match="matching Environment"),
    _graph_nodes(tmp_path, broken=True),
  ):
    pass


def test_query_timeout_does_not_repeat_or_accept_late_feedback(tmp_path):
  _write(tmp_path)
  with _graph_nodes(tmp_path, drop=True) as (nodes, log):
    env = nodes[ENV].node
    env.on_hear_text("inspect")
    for i in range(10):
      env.on_snapshot(snapshot(i))
    wait_until(lambda: bool(_values(log, SKILL, "context")))
    assert len(_values(log, ENV, "skill_query")) == 1
    assert not _values(log, ENV, "request")
    env._query = (*env._query[:2], 0)
    env.on_snapshot(snapshot(11))
    env.on_skill_context(_values(log, SKILL, "context")[0])
    env.on_snapshot(snapshot(12))
    requests = _values(log, ENV, "request")
    assert len(requests) == 1 and "load_skill" not in str(requests)


def test_feedback_rounds_stop_without_dispatch_or_repeated_queries(
  tmp_path, monkeypatch
):
  def evaluate(source, context, callables, stopped, **kwargs):
    notebook = Notebook(65536)
    error = _evaluate(
      {"source": source, "context": context, "callables": callables}, notebook
    )
    return {"error": error, "edits": notebook.edits if not error else [], "outputs": []}

  monkeypatch.setattr("ei.node.mission.decision.mission.run_cell", evaluate)
  path = _write(tmp_path)
  with _graph_nodes(tmp_path) as (nodes, log):
    path.unlink()
    env = nodes[ENV].node
    env.on_hear_text("unmatched")
    env.on_snapshot(snapshot())
    wait_until(lambda: env._references is not None)
    assert not _values(log, ENV, "request")
    env.on_snapshot(snapshot(1))
    for i, source in enumerate(
      [
        'search_skills("桌面")',
        'load_skill("inspect")\nset_task("bad","mixed")',
        'load_skill("inspect")',
      ],
      1,
    ):
      request = _values(log, ENV, "request")[-1]
      assert "load_skill" in str(request) and "校验位置" not in str(request)
      _answer(nodes, request["request_id"], source)
      wait_until(lambda: env._skill_resume)
      assert len(_values(log, ENV, "request")) == i
      assert not _values(log, DEC, "cell") and not _values(log, PLAN, "current")
      assert not nodes[PLAN].node._tasks
      reply = _values(log, SKILL, "context")[-1]
      env.on_snapshot(snapshot(i + 1))
      env.on_skill_context(reply)
      nodes[SKILL].node.on_request(_values(log, DEC, "skill_request")[-1])
      for j in range(10):
        env.on_snapshot(snapshot(j + 5))
      assert len(_values(log, ENV, "request")) == i + 1
      assert len(_values(log, SKILL, "context")) == i + 1
      prompt = str(_values(log, ENV, "request")[-1])
      assert "unmatched" in prompt
      if i == 1:
        assert "inspect: 检查桌面" in prompt
      if i == 2:
        assert "rejected" in prompt
    assert "limit reached" in prompt and "校验位置 {goal}" in prompt
    assert not _values(log, ENV, "turn")[-1]["data"]["context"].get("skill_tools")
    assert len(_values(log, ENV, "skill_query")) == 1
    key = _values(log, ENV, "request")[-1]["request_id"]
    _answer(nodes, key, 'set_task("real","unmatched")')
    wait_until(lambda: env._memory.get("resume") == key)
    env.on_snapshot(snapshot(20))
    wait_until(lambda: env._references is not None)
    env.on_snapshot(snapshot(21))
    assert "校验位置" in str(_values(log, ENV, "request")[-1])
    assert list(nodes[PLAN].node._tasks) == ["real"]
    assert "校验位置" not in str(_values(log, ENV, "turn"))
  assert nodes[SKILL].node._skills is None


def test_candidate_image_and_new_order_isolation(tmp_path):
  _write(tmp_path)
  with _graph_nodes(tmp_path) as (nodes, log):
    env = nodes[ENV].node
    env.on_hear_text("检查桌面")
    env.on_snapshot(snapshot())
    wait_until(lambda: env._references is not None)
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
    env.on_image(image)
    env.on_snapshot(snapshot(1))
    request = _values(log, ENV, "request")[0]
    key = request["request_id"]
    messages = bind_request(request, key, image, ENV, OpenAISettings(model="test"))[
      "messages"
    ]
    assert "inspect: 检查桌面" in str(messages) and "校验位置" not in str(messages)
    assert messages[-1]["content"][-1]["type"] == "image_url"
    env.on_skill_context(_values(log, SKILL, "context")[0])
    assert not env._skill_resume
    data = {
      "operator_order_id": key,
      "request_id": key,
      "operations": [{"op": "load_skill", "name": "inspect"}],
    }
    skill = nodes[SKILL].node
    skill.on_request({"kind": "cell", "data": {**data, "operator_order_id": "stale"}})
    assert len(_values(log, SKILL, "context")) == 1
    skill.on_request({"kind": "cell", "data": data})
    wait_until(lambda: env._skill_resume)
    env.on_hear_text("another")
    env.on_snapshot(snapshot(2))
    wait_until(lambda: env._references is not None)
    env.on_snapshot(snapshot(3))
    last = _values(log, ENV, "request")[-1]
    assert (
      last["request_id"] != key
      and "another" in str(last)
      and "校验位置" not in str(last)
    )
