"""Apply notebook edits and release the next complete step for the current task."""

from copy import deepcopy
from typing import Any

from isos_foundation.identity import new_id

from ei.lib.node import Node, Reject, Runtime, Setup, input_sources, node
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


def plan_view(tasks: dict) -> dict:
  current_task = next(iter(tasks), None)
  view = {
    "current_task": current_task,
    "task_order": list(tasks),
    "tasks": {
      task_id: {**task, "step_order": list(task["steps"])}
      for task_id, task in tasks.items()
    },
  }
  if current_task is not None and "operator_order_id" in tasks[current_task]:
    view["operator_order_id"] = tasks[current_task]["operator_order_id"]
  return view


def apply_edits(
  tasks: dict, edits: list[dict], *, operator_order_id: str | None = None
) -> tuple[dict, list, str | None]:
  """Apply an ordered batch wholly or leave the current plan intact."""
  if operator_order_id is not None and (
    not isinstance(operator_order_id, str) or not operator_order_id.strip()
  ):
    raise ValueError("Operator order identity must be a nonempty string.")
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
      if task_id not in updated:
        updated[task_id] = {"instance_id": new_id(), "steps": {}, "settled": 0}
      task = updated[task_id]
      task["text"] = text
      if operator_order_id is not None:
        task["operator_order_id"] = operator_order_id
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
          "instance_id": task["instance_id"],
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
    if operator_order_id is not None:
      task["operator_order_id"] = operator_order_id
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
      "plan": plan_view(updated),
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
    setup.action_result(
      "execution",
      event_codec(),
      self.reject_event,
      required=False,
      contract=EVENT_CONTRACT,
    )
    setup.timer("settle", hz=20, callback=self.settle)
    self.current = setup.output("current", event_codec(), contract=EVENT_CONTRACT)

  def _bind_owner(
    self, owner: Any, runtime: Runtime, instance: dict, path: str
  ) -> None:
    self._execution = None
    binding = instance.get("inputs", {}).get("execution")
    if binding is None:
      return
    (link,) = input_sources(binding)
    host = owner.custom_nodes[link["node"]]
    if not isinstance(host, Runtime):
      raise TypeError("Plan execution requires a local SDK action.")
    (self._endpoint,) = (
      name
      for name, endpoint in host.compiled.signature["endpoints"].items()
      if endpoint["role"] == "action" and endpoint["output"] == link["output"]
    )
    self._execution = host.endpoints

  def on_start(self) -> None:
    self._tasks: dict[str, dict] = {}
    self._active: tuple[str, str, str] | None = None

  def reject_event(self, record: dict) -> None:
    raise Reject("Execution results are read from the selected action.")

  def on_cell(self, record: dict) -> None:
    cell = event_data(record, "cell")
    if self._active is not None:
      return
    if "skill_requests" in cell:
      # A reference lookup must not release even a previously queued step.
      self.current.publish(
        event(
          "cell",
          {
            "request_id": cell["request_id"],
            "operator_order_id": cell["operator_order_id"],
            "skill_requests": cell["skill_requests"],
          },
        )
      )
      return
    error = cell["error"]
    operator_order_id = cell.get("operator_order_id")
    edits = []
    if not error:
      try:
        tasks, finished, mission = apply_edits(
          self._tasks, cell["edits"], operator_order_id=operator_order_id
        )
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
        edits = [edit for edit in cell["edits"] if edit["op"] != "replace_mission"]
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
          "edits": edits,
        },
      )
    )
    current = self._select_step(operator_order_id) if not error else None
    self._publish_plan(resume=cell["request_id"] if self._active is None else None)
    if current is not None:
      assert self._execution is not None
      try:
        self.current.publish(event("step", {**current, "status": "requested"}))
        self._execution.admit(
          "action_send", self._endpoint, current["dispatch_id"], event("step", current)
        )()
      except ValueError as error:
        self._settle(
          {
            **{key: value for key, value in current.items() if key != "actions"},
            "status": "rejected",
            "error": str(error),
          },
          archive=True,
        )

  def settle(self) -> None:
    if self._active is None or self._execution is None:
      return
    task_id, step_id, dispatch_id = self._active
    reply = self._execution.take_completed(self._endpoint, dispatch_id)
    if reply is None:
      return
    if reply["status"] == "succeeded":
      self._settle(event_data(reply["result"], "step_result"))
    else:
      self._settle(
        {
          "task_id": task_id,
          "task_instance_id": self._tasks[task_id]["instance_id"],
          "step_id": step_id,
          "dispatch_id": dispatch_id,
          "status": "unknown",
          "error": "Execution action " + reply["status"],
        },
        archive=True,
      )

  def _settle(self, receipt: dict, *, archive: bool = False) -> None:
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
    if archive:
      self.current.publish(event("step_result", receipt))
    self._publish_plan(resume=receipt["dispatch_id"])

  def _select_step(self, operator_order_id: str | None) -> dict | None:
    if not self._tasks or getattr(self, "_execution", None) is None:
      return None
    task_id = next(iter(self._tasks))
    task = self._tasks[task_id]
    if (
      operator_order_id is not None
      and task.get("operator_order_id") != operator_order_id
    ):
      return None
    for step_id, step in task["steps"].items():
      if step["status"] == "pending":
        dispatch_id = new_id()
        self._active = (task_id, step_id, dispatch_id)
        step.update(status="running", dispatch_id=dispatch_id)
        return {
          "task_id": task_id,
          "task_instance_id": task["instance_id"],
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
          "plan": plan_view(self._tasks),
          "resume": resume,
        },
      )
    )
