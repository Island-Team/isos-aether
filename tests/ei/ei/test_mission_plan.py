"""Exercise operator-order ownership of the Mission graph's Plan."""

from types import SimpleNamespace

import pytest

from ei.node.mission.mission import event, fit_context
from ei.node.mission.plan.plan import Plan, apply_edits, plan_view


def _new_task(task_id: str, step_id: str) -> list[dict]:
  return [
    {"op": "set_task", "id": task_id, "text": task_id},
    {
      "op": "append_step",
      "task_id": task_id,
      "step_id": step_id,
      "actions": [{"callable": "control", "arguments": {}}],
    },
  ]


def _cell(request_id: str, edits: list[dict], *, order_id: str | None = None) -> dict:
  return event(
    "cell",
    {
      "request_id": request_id,
      "outputs": [],
      "error": None,
      "edits": edits,
      **({"operator_order_id": order_id} if order_id is not None else {}),
    },
  )


def test_finishing_an_order_does_not_dispatch_an_older_task() -> None:
  publications: list[dict] = []
  dispatched: list[dict] = []
  plan = Plan()
  plan.on_start()
  plan.current = SimpleNamespace(publish=publications.append)

  plan.on_cell(_cell("old-request", _new_task("torso", "lift"), order_id="old-order"))

  def admit(operation: str, endpoint: str, dispatch_id: str, request: dict):
    assert operation == "action_send" and endpoint == "execute"
    assert dispatch_id == request["data"]["dispatch_id"]
    return lambda: dispatched.append(request["data"])

  plan._execution = SimpleNamespace(admit=admit)
  plan._endpoint = "execute"
  plan.on_cell(_cell("arm-request", _new_task("arm", "rise"), order_id="arm-order"))
  (arm,) = dispatched
  assert arm["task_id"] == "arm"
  assert plan_view(plan._tasks)["operator_order_id"] == "arm-order"
  plan._settle({**arm, "status": "completed"})
  plan.on_cell(
    _cell(
      "arm-continuation",
      [{"op": "finish_task", "task_id": "arm", "result": "Arm raised"}],
      order_id="arm-order",
    )
  )
  active = publications[-1]["data"]["plan"]
  assert (
    active["current_task"] == "torso" and active["operator_order_id"] == "old-order"
  )
  assert active["tasks"]["torso"]["steps"]["lift"]["status"] == "pending"
  plan.on_cell(_cell("chat-request", [], order_id="chat-order"))
  assert dispatched == [arm]

  plan.on_cell(_cell("autonomous-request", []))
  assert [request["task_id"] for request in dispatched] == ["arm", "torso"]


def test_step_edits_claim_the_task_atomically_for_an_order() -> None:
  original, _, _ = apply_edits({}, _new_task("arm", "rise"), operator_order_id="prior")
  replacement = {
    "op": "replace_step",
    "task_id": "arm",
    "step_id": "rise",
    "actions": [{"callable": "control", "arguments": {"up": True}}],
  }
  wrong_step = {**replacement, "step_id": "missing"}
  with pytest.raises(ValueError, match="Only a pending step"):
    apply_edits(original, [replacement, wrong_step], operator_order_id="new")
  assert plan_view(original)["operator_order_id"] == "prior"
  assert original["arm"]["steps"]["rise"]["actions"][0]["arguments"] == {}

  updated, _, _ = apply_edits(original, [replacement], operator_order_id="new")
  assert plan_view(updated)["operator_order_id"] == "new"


def test_fitting_a_large_plan_preserves_current_task_order_identity() -> None:
  edits = _new_task("arm", "rise")
  edits[0]["text"] = "Raise the arm. " * 100
  tasks, _, _ = apply_edits({}, edits, operator_order_id="arm-order")
  fitted = fit_context({"plan": plan_view(tasks)}, budget=256)
  assert fitted["plan"] == {
    "current_task": "arm",
    "operator_order_id": "arm-order",
    "omitted": True,
  }
