"""Run-bound correlated service and action tasks on the SDK's supervised executor."""

from __future__ import annotations

import copy
import json
import re
import threading
import time
from collections.abc import Callable
from dataclasses import dataclass, field
from typing import TYPE_CHECKING, Any

if TYPE_CHECKING:
  from ei.lib.node.runtime import Runtime, TaskHandle


class Cancelled(Exception):
  """Raise after the handler has honored its cancellation token."""


@dataclass(frozen=True)
class EndpointContext:
  cancel: threading.Event
  deadline: float
  feedback: Callable[[Any], None]


@dataclass
class _Entry:
  endpoint: str
  request: str
  deadline_ms: int
  deadline: float
  status: str = "running"
  result: Any = None
  feedback: Any = None
  done: threading.Event = field(default_factory=threading.Event)
  task: TaskHandle | None = None

  def snapshot(self, identity: str) -> dict[str, Any]:
    status = (
      self.status
      if self.done.is_set() or time.monotonic() < self.deadline
      else "timed_out"
    )
    result = {"id": identity, "status": status, "result": copy.deepcopy(self.result)}
    if self.feedback is not None:
      result["feedback"] = copy.deepcopy(self.feedback)
    return result


@dataclass(frozen=True)
class BoundAction:
  """Client for one applied SDK action, without endpoint selection."""

  _endpoints: Endpoints
  _name: str

  def send(self, identity: str, value: Any) -> dict[str, Any]:
    return self._endpoints.admit("action_send", self._name, identity, value)()

  def take_completed(self, identity: str) -> dict[str, Any] | None:
    return self._endpoints.take_completed(self._name, identity)


class Endpoints:
  def __init__(self, runtime: Runtime):
    self._runtime = runtime
    self._lock = threading.Lock()
    self._entries: dict[str, _Entry] = {}

  def bind_action(self, output: str) -> BoundAction:
    """Select the unique action declaring this applied result output."""
    (name,) = (
      name
      for name, endpoint in self._runtime.compiled.signature["endpoints"].items()
      if endpoint["role"] == "action" and endpoint["output"] == output
    )
    return BoundAction(self, name)

  def take_completed(self, name: str, identity: str) -> dict[str, Any] | None:
    """Consume a local caller's terminal result after the supervised handler exits."""
    with self._lock:
      entry = self._entries.get(identity)
      if entry is None or entry.endpoint != name:
        raise ValueError("unknown action goal")
      if not entry.done.is_set():
        return None
      result = entry.snapshot(identity)
      del self._entries[identity]
      return result

  def admit(
    self,
    op: str,
    name: str,
    identity: str,
    value: Any,
    deadline_ms: int | None = None,
    deadline_ns: int | None = None,
  ) -> Callable[[], dict[str, Any]]:
    runtime = self._runtime
    descriptor = runtime.compiled.signature["endpoints"].get(name)
    if (
      op not in {"call", "action_send", "action_status", "action_cancel"}
      or not descriptor
      or descriptor["role"] != ("service" if op == "call" else "action")
    ):
      raise ValueError("unknown operation or endpoint")
    if not isinstance(identity, str) or not re.fullmatch(
      r"[a-zA-Z0-9_.-]{1,128}", identity
    ):
      raise ValueError("invalid endpoint identity")
    with self._lock:
      if not runtime.ready():
        raise ValueError("endpoint host unready")
      entry = self._entries.get(identity)
      if op in {"action_cancel", "action_status"}:
        if value is not None or entry is None or entry.endpoint != name:
          raise ValueError("unknown action goal")
        if op == "action_cancel" and entry.task is not None and not entry.done.is_set():
          entry.task.cancel()
          entry.status = "cancel_requested"
        response = entry.snapshot(identity)
        return lambda: response
      duration = (
        (2000 if op == "call" else 60000) if deadline_ms is None else deadline_ms
      )
      if type(duration) is not int or not 1 <= duration <= 60000:
        raise ValueError("invalid endpoint deadline")
      signature = json.dumps(
        value, allow_nan=False, sort_keys=True, separators=(",", ":")
      )
      if entry is not None:
        if (
          entry.endpoint != name
          or entry.request != signature
          or entry.deadline_ms != duration
        ):
          raise ValueError("endpoint ID conflict")
      else:
        if (
          len(self._entries) >= 1024
          or sum(not record.done.is_set() for record in self._entries.values()) >= 16
        ):
          raise ValueError("endpoint capacity exhausted")
        deadline = time.monotonic() + duration / 1000
        if deadline_ns is not None:
          if type(deadline_ns) is not int or deadline_ns <= time.monotonic_ns():
            raise ValueError("endpoint deadline expired")
          deadline = min(deadline, deadline_ns / 1e9)
        payload = runtime.compiled.inputs[descriptor["input"]].codec.validate(value)
        entry = _Entry(name, signature, duration, deadline)
        # Use the existing supervised task limit, Stop token and join path.
        current = entry

        def run(cancel: threading.Event) -> None:
          def feedback(sample: Any) -> None:
            port = descriptor.get("feedback")
            if not port or cancel.is_set() or time.monotonic() >= deadline:
              raise ValueError("feedback unavailable")
            encoded = runtime.compiled.outputs[port].shared_codec.encode(sample)
            with self._lock:
              if current.done.is_set():
                raise ValueError("goal has finished")
              current.feedback = encoded

          result = None
          try:
            if cancel.is_set():
              raise Cancelled
            if time.monotonic() >= deadline:
              raise TimeoutError("endpoint expired")
            callback = getattr(runtime.node, descriptor["handler"])
            raw = callback(payload, EndpointContext(cancel, deadline, feedback))
            result = runtime.compiled.outputs[descriptor["output"]].shared_codec.encode(
              raw
            )
            status = "succeeded"
          except Cancelled:
            status = "cancelled" if cancel.is_set() else "failed"
          except BaseException:  # noqa: BLE001 -- isolate a handler failure to its correlated operation
            status = "failed"
          with self._lock:
            if time.monotonic() >= deadline:
              status, result = "timed_out", None
            current.status, current.result = status, result
            current.done.set()

        entry.task = runtime.spawn(f"endpoint-{len(self._entries)}", run)
        self._entries[identity] = entry
      if op != "call":
        response = entry.snapshot(identity)
        return lambda: response

    def wait() -> dict[str, Any]:
      entry.done.wait(max(0, entry.deadline - time.monotonic()))
      with self._lock:
        return entry.snapshot(identity)

    return wait
