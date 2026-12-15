"""Apply notebook edits and release the next complete step for the current task."""

from copy import deepcopy
from typing import Any

from isos_foundation.identity import new_id

from ei.lib.node import Node, Setup, node
from ei.node.mission.mission import (
  EVENT_BYTES,
  EVENT_CONTRACT,
  encoded_size,
  event,
  event_codec,
  event_data,
)


def identifier(value: Any) -> str:
  if not isinstance(value, str) or not value.strip():
    raise ValueError("Task and step names must be nonempty strings.")
  return value


def apply_edits(tasks: dict, edits: list[dict]) -> tuple[dict, list, str | None]:
  """Apply an ordered batch wholly or leave the current plan intact."""
  updated = deepcopy(tasks)
  finished: list[dict] = []
  mission = None
  for edit in edits:
    op = edit["op"]
    if op == "replace_mission":
      mission = edit["markdown"]
      if not isinstance(mission, str):
        raise ValueError("The replacement mission must be Markdown text.")
      continue
    task_id = identifier(edit["id"] if op == "set_task" else edit["task_id"])
    if op == "set_task":
      text = identifier(edit["text"])
      task = updated.setdefault(task_id, {"text": text, "steps": {}, "settled": 0})
      task["text"] = text
      updated = {task_id: updated.pop(task_id), **updated}
      continue
    if task_id not in updated:
      raise ValueError(f"Unknown task {task_id!r}.")
    task = updated[task_id]
    if op == "finish_task":
      if any(
        step["status"] in {"pending", "running"} for step in task["steps"].values()
      ):
        raise ValueError("Wait for or remove pending steps before finishing a task.")
      finished.append(
        {
          "task_id": task_id,
          "description": task["text"],
          "result": edit["result"],
          "status": "finished",
          "steps": [{"id": step_id, **step} for step_id, step in task["steps"].items()],
        }
      )
      updated.pop(task_id)
      continue
    if op not in {"append_step", "replace_step", "remove_step"}:
      raise ValueError("Unknown Python plan edit.")
    step_id = identifier(edit["step_id"])
    prior = task["steps"].get(step_id)
    if op == "append_step":
      if prior is not None:
        raise ValueError(f"Step {step_id!r} already exists in this task.")
    elif prior is None or prior["status"] != "pending":
      raise ValueError("Only a pending step can be changed.")
    if op == "remove_step":
      del task["steps"][step_id]
      continue
    actions = edit["actions"]
    if (
      not isinstance(actions, list)
      or not actions
      or any(
        not isinstance(action, dict)
        or set(action) != {"callable", "arguments"}
        or not isinstance(action["callable"], str)
        or not isinstance(action["arguments"], dict)
        for action in actions
      )
    ):
      raise ValueError("Pass generated control calls as the step's actions.")
    task["steps"][step_id] = {"status": "pending", "actions": actions}
  projection = event(
    "plan",
    {
      "plan": {"current_task": next(iter(updated), None), "tasks": updated},
      "resume": None,
    },
  )
  if encoded_size(projection) > EVENT_BYTES:
    raise ValueError("The current plan exceeds the EI context transport budget.")
  return updated, finished, mission


@node("ei.mission.plan.plan@v0.2", documentation="ei/mission/queue.md")
class Plan(Node):
  def setup(self, setup: Setup) -> None:
    setup.input(
      "cell", event_codec(), self.on_cell, cardinality="one", contract=EVENT_CONTRACT
    )
    setup.input(
      "execution",
      event_codec(),
      self.on_execution,
      required=False,
      cardinality="one",
      feedback=True,
      contract=EVENT_CONTRACT,
    )
    setup.timer("settle", hz=20, callback=self.settle)
    self.next = setup.output("next", event_codec(), contract=EVENT_CONTRACT)
    self.current = setup.output("current", event_codec(), contract=EVENT_CONTRACT)

  def on_start(self) -> None:
    self._tasks: dict[str, dict] = {}
    self._active: tuple[str, str, str] | None = None
    self._receipt: dict | None = None

  def on_execution(self, record: dict) -> None:
    self._receipt = event_data(record, "step_result")

  def on_cell(self, record: dict) -> None:
    cell = event_data(record, "cell")
    if self._active is not None:
      return
    error = cell["error"]
    if not error:
      try:
        tasks, finished, mission = apply_edits(self._tasks, cell["edits"])
        if mission is not None:
          self.current.publish(
            event(
              "mission_replace",
              {
                "expected_digest": cell["mission_digest"],
                "text": mission,
              },
            )
          )
        for task in finished:
          self.current.publish(event("task_finished", task))
        self._tasks = tasks
      except (KeyError, TypeError, ValueError) as rejected:
        error = str(rejected)
    self.current.publish(
      event(
        "cell",
        {
          "request_id": cell["request_id"],
          "outputs": cell["outputs"],
          "error": error,
        },
      )
    )
    current = self._select_step() if not error else None
    self._publish_plan(resume=cell["request_id"] if self._active is None else None)
    if current is not None:
      self.next.publish(event("step", current))

  def settle(self) -> None:
    receipt, self._receipt = self._receipt, None
    if receipt is None or self._active != (
      receipt["task_id"],
      receipt["step_id"],
      receipt["dispatch_id"],
    ):
      return
    task_id, step_id = receipt["task_id"], receipt["step_id"]
    self._tasks[task_id]["steps"][step_id] = {
      "status": receipt["status"],
      "dispatch_id": receipt["dispatch_id"],
    }
    self._tasks[task_id]["settled"] += 1
    self._active = None
    self._publish_plan(resume=receipt["dispatch_id"])

  def _select_step(self) -> dict | None:
    if not self._tasks or "execution" not in self.context.instance.get("inputs", {}):
      return None
    task_id = next(iter(self._tasks))
    for step_id, step in self._tasks[task_id]["steps"].items():
      if step["status"] == "pending":
        dispatch_id = new_id()
        self._active = (task_id, step_id, dispatch_id)
        step.update(status="running", dispatch_id=dispatch_id)
        return {
          "task_id": task_id,
          "step_id": step_id,
          "dispatch_id": dispatch_id,
          "actions": step["actions"],
        }
    return None

  def _publish_plan(self, *, resume: str | None) -> None:
    self.current.publish(
      event(
        "plan",
        {
          "plan": {"current_task": next(iter(self._tasks), None), "tasks": self._tasks},
          "resume": resume,
        },
      )
    )
