"""Run a notebook mission through the EI owner and the EOS step carrier."""

import json
import sqlite3
import zlib
from pathlib import Path

import pytest

from ei.core.system.owner_service import _Handler, _OwnerServer
from ei.node.mission.decision.runner import check_sandbox
from tests.ei.ei import system2_fixtures
from tests.ei.ei.system2_fixtures import snapshot, wait_until

model = system2_fixtures.model
ROOT = Path(__file__).resolve().parents[3]
REVISION = "a" * 64
EXECUTE = "ei/mission/command/execute"
DISPATCHER = "eos/primary/dispatcher/parts/control"
SNAPSHOT = "eos/primary/pool/status/status"


def _graph(port):
  template = json.loads((ROOT / "config/graph-pool/demo-mujoco.nodes.json").read_text())
  nodes = template["nodes"]
  nodes["ei/cognition/model/openai_1"]["settings"] = {
    "base_url": f"http://127.0.0.1:{port}/v1",
    "model": "test",
  }
  nodes["ei/cognition/context/environment"]["settings"]["autonomous_turns"] = True
  nodes["ei/cognition/context/observations"]["settings"] = {
    "poll_interval_seconds": 0.06
  }
  layers = {}
  for path, node in nodes.items():
    if path.startswith("ei/"):
      _, layer, group, name = path.split("/")
      layers.setdefault(layer, {"groups": {}})["groups"].setdefault(
        group, {"nodes": {}}
      )["nodes"][name] = node
  return {"cores": {"ei": {"layers": layers}}}


def _profile():
  live = snapshot()["capabilities"]["controls"][0]
  schema = live["schema"]
  return {
    "profile_markdown": "Robot reference. def control_primary__lift(arguments) -> Action",
    "profile_raw": {
      "robot": {"id": "robot"},
      "controls": [
        {
          **live,
          "callable": "control_primary__lift",
          "data_type": "lift@v0.1",
          "dispatcher": DISPATCHER,
          "node": "eos/primary/hardware/torso/lift",
          "snapshot_node": SNAPSHOT,
          "max_payload_bytes": 4096,
        }
      ],
      "data_types": [{"id": "lift@v0.1", "schema": schema}],
    },
    "legacy_control_policies": {"control_primary__lift": {"argument_schema": schema}},
  }


@pytest.mark.parametrize("outcome", ["completed", "rejected"])
def test_running_mission_retries_python_and_records_dispatcher_result(
  tmp_path, model, outcome
):
  try:
    check_sandbox()
  except ValueError as error:
    pytest.skip(str(error))
  port, state, _, _ = model
  mission_text = "# Inspect the lift\n"
  sources = iter(
    [
      """
assert context["observations"]["observations"][0]["payload"] == {"position_m": 0.0}
assert "model_history" not in context and "model_goal" not in context
replace_mission("discarded")
raise RuntimeError("try again")
""".strip(),
      (
        'set_task("lift", "Inspect the lift"); '
        'append_step("lift", "bad", control_primary__lift({"lift": 2, "lease_ms": 50}))'
      ),
      "\n".join(
        [
          f"replace_mission({mission_text!r})",
          'set_task("lift", "Inspect the lift")',
          "def main():",
          '    action = control_primary__lift({"lift": 0.5, "lease_ms": 50})',
          '    append_step("lift", "first", action)',
          '    append_step("lift", "pending", action)',
          '    return "First step prepared."',
        ]
      ),
      'append_step("lift", "say", speak("Lift checked.")); remove_step("lift", "pending")',
      'finish_task("lift", {"message": "lift delivered"})',
    ]
  )
  state["reply"] = lambda data: next(sources, "pass")
  commands = []
  spoken = []

  def submit(path, message):
    assert path == "mock"
    if message["port"] == "text":
      assert message["node"] == "eos/hardware/speech/speak"
      assert message["source_node"] == EXECUTE
      spoken.append(message["payload"]["text"])
      if outcome == "rejected":
        raise EOFError("peer closed")
      return 200, {"ok": True, "run_id": "run", "revision": REVISION}
    assert message["node"] == "eos/dispatcher/parts/control"
    commands.append(message["payload"])
    return 200, {"ok": True, "run_id": "run", "revision": REVISION}

  def pool(path, route, payload, *, timeout):
    if route == "/v1/vision_subscribe":
      return 503, {}
    assert route == "/v1/observe"
    if payload["node"].startswith("eos/dispatcher"):
      step = commands[-1]
      output = {
        "port": "step_receipt",
        "payload": {
          "protocol": "robot_step_receipt/1",
          "step_id": step["step_id"],
          "ok": outcome == "completed",
          "outcome": outcome,
          "dispatcher": step["dispatcher"],
          "error": None,
          "actions": [
            {
              "event_id": action["event_id"],
              "dispatcher": step["dispatcher"],
              "ok": outcome == "completed",
              "outcome": outcome,
              "error": None,
            }
            for action in step["actions"]
          ],
        },
      }
    else:
      value = snapshot(len(commands))
      value["capabilities"]["controls"][0]["dispatcher"] = (
        "eos/dispatcher/parts/control"
      )
      output = {"port": "snapshot", "payload": value}
    return 200, {
      "ok": True,
      "run_id": "run",
      "revision": REVISION,
      "outputs": [{"node": payload["node"], "output": output}],
    }

  mission_file = tmp_path / "mission.md"
  mission_file.touch()
  database = tmp_path / "data" / "context.sqlite3"

  def journal_committed():
    with sqlite3.connect(database) as journal:
      return any(
        any(edit["op"] == "finish_task" for edit in json.loads(body).get("edits", []))
        for (body,) in journal.execute("SELECT body FROM events WHERE kind = 'cell'")
      )

  with _OwnerServer(str(tmp_path / "ei.sock"), _Handler) as owner:
    owner.run_id, owner.revision = "run", REVISION
    owner.eos_owner_instance_id, owner.eos_owner_path = "primary", "mock"
    owner.mission_config, owner.mission_data = mission_file, tmp_path / "data"
    owner.mission_profile = _profile()
    owner.post_eos_owner, owner.post_input = pool, submit
    try:
      owner.start_nodes(
        _graph(port),
        [],
        "run",
        REVISION,
        cross_edges=[
          {
            "source": EXECUTE,
            "output": "step",
            "target": DISPATCHER,
            "input": "step",
          },
          {
            "source": EXECUTE,
            "output": "speech",
            "target": "eos/primary/hardware/speech/speak",
            "input": "text",
          },
        ],
        config_root=ROOT / "config",
      )
      wait_until(journal_committed, 10)
      first, second = (call["messages"] for call in state["requests"][:2])
      assert first[:2] == second[:2]
      assert first[0]["role"] == "system"
      assert first[0]["content"].startswith(
        "Put the control program in the final fenced code block tagged isos-python."
        "\n\n# Robot controls"
      )
      assert "control_primary__lift" in first[0]["content"]
      assert first[0]["content"] != _profile()["profile_markdown"]
      assert all(message["role"] == "user" for message in first[2:])
      assert "## Current environment" in first[-1]["content"]
      assert '"lift" — no interpreted reading.' in first[-1]["content"]
      assert 'Available controls: "control_primary__lift".' in first[-1]["content"]
      assert not any(
        key in str(first[2:])
        for key in ("cursor=", "semantic_status=", "mission_digest=")
      )
      assert "RuntimeError" in str(state["requests"][1]["messages"])
      assert "do not match the applied schema" in str(state["requests"][2]["messages"])
      assert "## Recent outcomes" in str(state["requests"][3]["messages"])
      assert outcome in str(state["requests"][3]["messages"])
      assert "## Current mission" in state["requests"][3]["messages"][-1]["content"]
      assert "## Current plan" in state["requests"][3]["messages"][-1]["content"]
      assert len(commands) == 1
      assert spoken == ["Lift checked."]
      assert mission_file.read_bytes() == mission_text.encode()
    finally:
      owner.fence_sdk_emissions(("run", REVISION))
      assert owner.stop_nodes() == []

  with sqlite3.connect(database) as journal:
    rows = journal.execute(
      "SELECT kind, encoding, body FROM events ORDER BY sequence"
    ).fetchall()
  records = [
    (kind, json.loads(zlib.decompress(body) if encoding == "zlib+json" else body))
    for kind, encoding, body in rows
  ]
  (finished,) = [record for kind, record in records if kind == "task_finished"]
  assert finished["result"] == {"message": "lift delivered"}
  assert any(
    kind == "task_finished" and encoding == "zlib+json" for kind, encoding, _ in rows
  )
  (prepared,) = [
    record
    for kind, record in records
    if kind == "step" and record["status"] == "prepared"
  ]
  assert prepared["task_instance_id"] == finished["instance_id"]
  assert prepared["actions"][0]["arguments"] == {"lift": 0.5, "lease_ms": 50}
  (receipt,) = [
    record
    for kind, record in records
    if kind == "step_result" and record["dispatch_id"] == prepared["dispatch_id"]
  ]
  assert receipt["status"] == outcome
  assert receipt["receipt"]["outcome"] == outcome
  assert receipt["actions"][0]["action_id"] == prepared["actions"][0]["action_id"]
  assert receipt["actions"][0]["command_outcome"] == outcome
  assert any(
    edit["op"] == "remove_step" and edit["step_id"] == "pending"
    for kind, record in records
    if kind == "cell"
    for edit in record.get("edits", [])
  )
  (speech_receipt,) = [
    record
    for kind, record in records
    if kind == "step_result" and record.get("step_id") == "say"
  ]
  assert speech_receipt["status"] == (
    "completed" if outcome == "completed" else "unknown"
  )
