"""Per-Environment Run state for the System 2 chain, scoped by authored inputs."""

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
    self._user: OrderedDict[str, str] = OrderedDict()
    self._history: Record | None = None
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
      if request_id in self._user:
        raise Reject("duplicate System 2 request")
      self._busy = request_id
      self._pending[request_id] = copy.deepcopy((goal, snapshot))
      self._user[request_id] = goal["text"][:512]
      if len(self._pending) > 2:
        self._pending.popitem(last=False)
      if len(self._user) > 16:
        self._user.popitem(last=False)

      return True

  def withdraw(self, request_id: str) -> None:
    with self._lock:
      if self._busy == request_id:
        self._busy = None
        self._pending.pop(request_id, None)
        self._user.pop(request_id, None)

  def release(self, request_id: str) -> None:
    with self._lock:
      if self._busy == request_id:
        self._busy = None

  def take(self, request_id: str) -> tuple[Record, Record] | None:
    with self._lock:
      return self._pending.pop(request_id, None)

  def put_history(self, value: Record) -> None:
    with self._lock:
      if self._closed:
        return
      # Match the model's history with the user's actual words for clarification.
      state = json.loads(value["text"])
      for item in state["history"]:
        text = self._user.get(item["request_id"])
        if text is not None:
          item["user"] = text
      self._history = {**value, "text": json.dumps(state, ensure_ascii=False)}

  def history(self) -> Record | None:
    with self._lock:
      return copy.deepcopy(self._history)

  def put_execution(self, event: Record) -> None:
    with self._lock:
      if not self._closed:
        self._execution = copy.deepcopy(event)

  def close(self) -> None:
    with self._lock:
      self._closed = True
      self._busy = None
      self._pending.clear()
      self._user.clear()
      self._history = self._execution = None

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
