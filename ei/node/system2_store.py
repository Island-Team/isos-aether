"""Run-local Mission context and request evidence scoped to an Environment."""

import copy
import json
import threading
from collections import OrderedDict
from typing import Any

from ei.lib.node import Reject, input_sources

Record = dict[str, Any]


class System2Store:
  """Retain snapshots for one running and one pending request and no observation."""

  def __init__(self, observation_source: str, run_id: str, revision: str):
    self.observation_source = observation_source
    self._run = run_id, revision
    self._lock = threading.Lock()
    self._closed = False
    self._busy: str | None = None
    self._pending: OrderedDict[str, tuple[Record, Record]] = OrderedDict()
    self._goals: OrderedDict[str, Record] = OrderedDict()
    self._execution: Record | None = None

  def remember(self, request_id: str, goal: Record, snapshot: Record) -> bool:
    if (
      (snapshot.get("run_id"), snapshot.get("revision")) != self._run
      or not request_id
      or request_id.startswith("observe-")
      or not goal.get("text", "").strip()
    ):
      raise Reject("invalid System 2 request evidence")
    with self._lock:
      if self._closed or self._busy is not None:
        return False
      if request_id in self._goals:
        raise Reject("duplicate System 2 request")
      self._busy = request_id
      self._pending[request_id] = copy.deepcopy((goal, snapshot))
      self._goals[request_id] = {
        "goal_id": request_id,
        "goal": goal["text"][:512],
        "status": "submitted",
      }
      if len(self._pending) > 2:
        self._pending.popitem(last=False)
      if len(self._goals) > 16:
        self._goals.popitem(last=False)

      return True

  def withdraw(self, request_id: str) -> None:
    with self._lock:
      if self._busy == request_id:
        self._busy = None
        self._pending.pop(request_id, None)
        self._goals.pop(request_id, None)

  def release(self, request_id: str) -> None:
    with self._lock:
      if self._busy == request_id:
        self._busy = None
        goal = self._goals.get(request_id)
        if goal is not None and goal["status"] == "submitted":
          goal["status"] = "model_settled"

  def take(self, request_id: str) -> tuple[Record, Record] | None:
    with self._lock:
      return self._pending.pop(request_id, None)

  def put_history(self, value: Record) -> None:
    with self._lock:
      if self._closed:
        return
      for item in json.loads(value["text"])["history"]:
        goal = self._goals.get(item["request_id"])
        if goal is not None and isinstance(reply := item.get("message"), str):
          goal["reply"] = reply[:512]

  def put_execution(self, event: Record) -> None:
    with self._lock:
      if self._closed:
        return
      goal = self._goals.get(event.get("request_id", ""))
      if goal is not None and "state" in event:
        goal["status"] = event["state"]
      if (
        event.get("state") == "rejected"
        and self._execution is not None
        and event.get("request_id") != self._execution.get("request_id")
      ):
        return
      self._execution = copy.deepcopy(event)

  def mission_context(self) -> Record:
    """Read one coherent, bounded prompt projection without releasing evidence."""
    with self._lock:
      event = self._execution or {}
      execution = {
        key: event[key]
        for key in (
          "request_id",
          "state",
          "command_outcome",
          "effect_verified",
          "error",
        )
        if key in event
      }
      return copy.deepcopy(
        {
          "mission": {},
          "current_plan": event.get("plan"),
          "current_step": event.get("step"),
          "execution": execution or None,
          "goal_history": list(self._goals.values()),
        }
      )

  def close(self) -> None:
    with self._lock:
      self._closed = True
      self._busy = None
      self._pending.clear()
      self._goals.clear()
      self._execution = None

  def execution(self) -> Record | None:
    with self._lock:
      return copy.deepcopy(self._execution)


def _source(runtime: Any, port: str) -> str:
  links = input_sources(runtime.context.instance.get("inputs", {}).get(port))
  if len(links) != 1:
    raise ValueError(f"System 2 requires one upstream {port} binding")
  return links[0]["node"]


def store_for(owner: Any, runtime: Any) -> System2Store:
  """Resolve at startup, before publications open. Each Run creates fresh runtimes."""
  seen: set[int] = set()
  while True:
    port = getattr(runtime.node, "system2_parent", None)
    if port is None or id(runtime) in seen:
      raise ValueError("System 2 chain requires an Environment source")
    if not port:
      break
    seen.add(id(runtime))
    runtime = owner.custom_nodes[_source(runtime, port)]
  root = runtime.node
  store = getattr(root, "_system2_store", None)
  if store is None:
    observations = owner.custom_nodes[_source(runtime, "snapshot")]
    store = System2Store(
      _source(observations, "snapshot"),
      runtime.context.run_id,
      runtime.context.revision,
    )
    root._system2_store = store
  return store
