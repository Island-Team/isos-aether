"""Supervised synchronous node execution with bounded delivery and cooperative Stop.

Source/data clocks are injectable. Lifecycle deadlines use host monotonic time so
an injected frozen or simulation clock cannot disable cancellation deadlines.
"""

from __future__ import annotations

import copy
import inspect
import threading
import time
from collections import deque
from collections.abc import Callable
from dataclasses import dataclass, field
from types import TracebackType
from typing import TYPE_CHECKING, Any, Generic, Protocol, TypeVar, cast

from pydantic import BaseModel
from typing_extensions import Self

from ei.lib.clock import SYSTEM_CLOCK, Clock
from ei.lib.node.diagnostics import NodeLogger, NodeMonitor
from ei.lib.node.endpoints import Endpoints
from ei.lib.node.models import ExecutionSettings, json_bytes
from ei.lib.node.private_settings import resolve_settings
from ei.lib.node.types import Emit, NodeContext

if TYPE_CHECKING:
  from ei.lib.node.definition import CompiledNode, Setup


def _synchronous(callback: Callable[..., Any]) -> None:
  if inspect.iscoroutinefunction(callback) or inspect.isasyncgenfunction(callback):
    raise TypeError(
      "SDK callbacks must be synchronous; supervise cooperative I/O with spawn"
    )


class Cancellation(Protocol):
  """A source Stop token or a composition of owner/source cancellation."""

  def is_set(self) -> bool: ...


class Reject(ValueError):
  """Recoverable input rejection; owner remains ready for subsequent input."""


class Retry(RuntimeError):
  """Explicitly request safe replay of an owned task before any side effect."""


_TASK_RETRY_DELAYS_S = (0.1, 0.2, 0.4)


@dataclass
class TaskHandle:
  """Cooperative cancellation token for one bounded node-owned task."""

  name: str
  stop_event: threading.Event = field(default_factory=threading.Event)
  _thread: threading.Thread | None = field(default=None, repr=False)

  def cancel(self) -> None:
    self.stop_event.set()

  @property
  def finished(self) -> bool:
    return self._thread is not None and not self._thread.is_alive()


class Publisher:
  """Typed publication handle returned by Setup.output, inactive during setup."""

  def __init__(self, owner: Node[Any], name: str) -> None:
    self._owner, self.name = owner, name

  def publish(self, value: Any) -> None:
    self._owner._publish(self.name, value)

  def __call__(self, value: Any) -> None:
    self.publish(value)


R = TypeVar("R")
S = TypeVar("S", bound=BaseModel)


class Node(Generic[S]):
  """Author base: declarations in setup, owned resources in lifecycle callbacks."""

  def _prepare_setup(self) -> None:
    self._sdk_runtime: Runtime | None = None
    self._sdk_phase = "setup"

  def _initialize(
    self, runtime: Runtime, settings: S, context: NodeContext, clock: Clock
  ) -> None:
    self._sdk_runtime = runtime
    self._sdk_phase = "setup"
    self._sdk_settings, self._sdk_context, self._sdk_clock = settings, context, clock

  @property
  def settings(self) -> S:
    if self._sdk_runtime is None:
      raise RuntimeError("settings are unavailable during descriptor discovery")
    return self._sdk_settings

  @property
  def context(self) -> NodeContext:
    if self._sdk_runtime is None:
      raise RuntimeError("run context is unavailable during descriptor discovery")
    return self._sdk_context

  @property
  def clock(self) -> Clock:
    if self._sdk_runtime is None:
      raise RuntimeError("clock is unavailable during descriptor discovery")
    return self._sdk_clock

  @property
  def logger(self) -> NodeLogger:
    if self._sdk_runtime is None:
      raise RuntimeError("logger is unavailable during descriptor discovery")
    return self._sdk_runtime.monitor.logger

  def setup(self, setup: Setup) -> None:
    """Declare static inputs/outputs/timers; override without starting resources."""

  def bind_owner(self, bindings: Any, /) -> None:
    """Receive the owning host's applied bindings before startup."""

  def on_start(self) -> None:
    """Open run-owned resources; long work belongs in cooperative tasks."""

  def on_stop(self) -> None:
    """Interrupt owned I/O and release resources after admissions are fenced."""

  def inspect_snapshot(self, topic: str, key: str) -> dict[str, Any] | None:
    """Return a detached view for a supported inspection topic and exact key."""
    return None

  def _publish(self, name: str, value: Any) -> None:
    if self._sdk_runtime is None or self._sdk_phase == "setup":
      raise RuntimeError("publication is unavailable during setup")
    self._sdk_runtime.publish(name, value)

  def spawn(self, name: str, callback: Callable[[threading.Event], None]) -> TaskHandle:
    """Start bounded owned work; callback must observe its cancellation event."""
    if self._sdk_runtime is None or self._sdk_phase == "setup":
      raise RuntimeError("tasks are unavailable during setup")
    return self._sdk_runtime.spawn(name, callback)


class Runtime:
  """Prepare typed settings; node lifecycle callbacks begin with start()."""

  def __init__(
    self,
    node_class: type[Node[Any]],
    compiled: CompiledNode,
    context: NodeContext,
    emit: Emit,
    *,
    clock: Clock = SYSTEM_CLOCK,
    allow_background: bool = True,
  ) -> None:
    from ei.lib.node.definition import Setup

    if compiled.graph_error is not None:
      raise ValueError(compiled.graph_error)
    if type(allow_background) is not bool:
      raise TypeError("allow_background must be boolean")
    if not allow_background and (
      compiled.timers
      or any(port.delivery != "direct" for port in compiled.inputs.values())
    ):
      raise ValueError("this host supports only direct synchronous SDK delivery")
    self._allow_background = allow_background
    self.compiled, self.context = compiled, context
    self._applied_inputs = copy.deepcopy(context.instance.get("inputs", {}))
    self.monitor = NodeMonitor(
      NodeLogger(compiled.id, context.run_id, context.diagnostics)
    )
    self._emit = emit
    self._condition = threading.Condition(threading.RLock())
    self._callback_lock = threading.RLock()
    self._feedback_callback = threading.local()
    self._stop_lock = threading.Lock()
    self._state = "prepared"
    self._failure: BaseException | None = None
    self._active = 0
    self._callback_threads: dict[int, int] = {}
    self._pending: deque[tuple[str, str, Any]] = deque()
    self._graph_ports: set[str] = set()
    self._graph_cancellation: dict[str, Cancellation] = {}
    self.endpoints = Endpoints(self)
    self._tasks: dict[str, TaskHandle] = {}
    self._worker: threading.Thread | None = None
    self._scheduler: threading.Thread | None = None
    self._stop_hook: threading.Thread | None = None
    self._stop_error: BaseException | None = None
    self._stop_requested = threading.Event()
    self._statistics = {
      "accepted": 0,
      "replaced": 0,
      "rejected": 0,
      "timer_coalesced": 0,
      "failures": 0,
    }
    self.node = object.__new__(node_class)
    settings = resolve_settings(
      compiled.settings_model, context.instance.get("settings", {})
    )
    self.execution = cast(ExecutionSettings, cast(Any, settings).execution)
    unknown_inputs = set(self.execution.inputs) - set(compiled.inputs)
    if unknown_inputs:
      raise ValueError(
        f"execution settings reference undeclared inputs: {sorted(unknown_inputs)}"
      )
    self._task_limit = (
      self.execution.task_limit
      if self.execution.task_limit is not None
      else compiled.task_limit
    )
    timeout = (
      getattr(settings, compiled.stop_timeout)
      if isinstance(compiled.stop_timeout, str)
      else compiled.stop_timeout
    )
    if self.execution.stop_timeout_s is not None:
      timeout = self.execution.stop_timeout_s
    import math

    if (
      isinstance(timeout, bool)
      or not isinstance(timeout, (int, float))
      or not math.isfinite(timeout)
      or not 0 < timeout <= 60
    ):
      raise ValueError("invalid effective SDK Stop timeout")
    self._stop_timeout = float(timeout)
    self.node._initialize(self, settings, context, clock)
    setup = Setup(self.node, compiled.id)
    self.node.setup(setup)
    if setup.signature() != compiled.signature:
      raise ValueError("runtime setup differs from discovered node declaration")
    self._handlers: dict[str, Callable[..., Any]] = {}
    for port in compiled.inputs.values():
      if port.handler is None:
        raise ValueError("input requires a synchronous handler")
      self._handlers[port.name] = getattr(self.node, port.handler)
    self._timers = {timer.name: timer for timer in compiled.timers}
    for timer in compiled.timers:
      self._handlers[f"timer:{timer.name}"] = getattr(self.node, timer.handler)
    for handler in (*self._handlers.values(), self.node.on_start, self.node.on_stop):
      _synchronous(handler)
    self.node._sdk_phase = "prepared"

  @property
  def cancel_event(self) -> threading.Event:
    """Admission cancellation token signalled by failure or Stop."""
    return self._stop_requested

  @property
  def publication_timeout(self) -> float:
    return self.execution.publish_timeout_s

  @property
  def failure(self) -> BaseException | None:
    with self._condition:
      return self._failure

  @property
  def statistics(self) -> dict[str, int]:
    with self._condition:
      return {
        **self._statistics,
        "pending": len(self._pending),
        "tasks": len(self._tasks),
      }

  @property
  def applied_inputs(self) -> dict[str, Any]:
    """Return a detached view of the input bindings used to prepare this run."""
    return copy.deepcopy(self._applied_inputs)

  def inspect_snapshot(self, topic: str, key: str) -> dict[str, Any] | None:
    """Read a node-defined snapshot while its run is ready."""
    topics = self.compiled.signature["snapshot_ports"]["outputs"]
    if not self.ready() or topic not in topics.values():
      return None
    try:
      result = copy.deepcopy(self._call(self.node.inspect_snapshot, topic, key))
    except Reject:
      return None
    return result if self.ready() else None

  def ready(self) -> bool:
    with self._condition:
      return self._state == "running" and self._failure is None

  def _fail(
    self, error: BaseException, *, operation: str, task: str | None = None
  ) -> None:
    with self._condition:
      first = self._failure is None
      if first:
        self._failure = error
        self._statistics["failures"] += 1
      if self._state not in {"stopping", "stopped"}:
        self._state = "failed"
      self._pending.clear()
      self._stop_requested.set()
      for handle in self._tasks.values():
        handle.cancel()
      self._condition.notify_all()
    if first:
      self.monitor.logger.error(
        "node_callback_failed",
        error_type=type(error).__name__,
        operation=operation,
        task=task,
      )

  def _call(self, callback: Callable[..., R], *args: Any) -> R:
    with self._condition:
      if self._state not in {"starting", "running"}:
        raise Reject("node stopped or not accepting callbacks")
      recoverable = self._state == "running"
      self._active += 1
      ident = threading.get_ident()
      self._callback_threads[ident] = self._callback_threads.get(ident, 0) + 1
    operation = getattr(callback, "__name__", "callback")
    try:
      result = callback(*args)
      if inspect.isawaitable(result) or inspect.isasyncgen(result):
        if inspect.iscoroutine(result):
          result.close()
        raise TypeError("SDK callback returned unsupported asynchronous work")
      with self._condition:
        outer = self._callback_threads.get(ident, 0) == 1
      if outer:
        self.monitor.success(operation)
      return result
    except Reject as exc:
      if recoverable:
        with self._condition:
          outer = self._callback_threads.get(ident, 0) == 1
          if outer:
            self._statistics["rejected"] += 1
        if outer:
          self.monitor.issue("node_input_rejected", operation=operation)
      else:
        self._fail(exc, operation=operation)
      raise
    except BaseException as exc:
      self._fail(exc, operation=operation)
      raise
    finally:
      with self._condition:
        self._active -= 1
        self._callback_threads[ident] -= 1
        if not self._callback_threads[ident]:
          del self._callback_threads[ident]
        self._condition.notify_all()

  def bind_owner(self, bindings: Any, /) -> None:
    with self._condition:
      if self._state != "prepared":
        raise RuntimeError("owner bindings must be provided before start")
      self.node.bind_owner(bindings)

  def start(self) -> Runtime:
    with self._condition:
      if self._state != "prepared":
        raise RuntimeError("node can only start once")
      self._state = "starting"
      self.node._sdk_phase = "starting"
    self.monitor.logger.info("node_starting")
    try:
      self._call(self.node.on_start)
      with self._condition:
        if self._state != "starting":
          raise RuntimeError("node failed or stopped during startup")
        self._state = "running"
        self.node._sdk_phase = "running"
        if (
          self._graph_ports
          or self.compiled.timers
          or any(port.delivery != "direct" for port in self.compiled.inputs.values())
        ):
          self._worker = threading.Thread(
            target=self._work, name=f"ei-node:{self.compiled.id}", daemon=True
          )
          self._worker.start()
        if self.compiled.timers:
          self._scheduler = threading.Thread(
            target=self._schedule, name=f"ei-timer:{self.compiled.id}", daemon=True
          )
          self._scheduler.start()
      self.monitor.observe_health(True)
      return self
    except BaseException:
      self.stop()
      raise

  def _input_callback(self, name: str, payload: Any) -> None:
    previous = getattr(self._feedback_callback, "active", False)
    self._feedback_callback.active = self.compiled.inputs[name].feedback
    try:
      self._call(self._handlers[name], payload)
      if self.context.record_input is not None:
        self.context.record_input(name)
    finally:
      self._feedback_callback.active = previous

  def _input_name(self, value: dict[str, Any]) -> str:
    try:
      if not isinstance(value, dict) or set(value) != {"port", "payload"}:
        raise ValueError("SDK input requires exactly port and payload")
      name = value["port"]
      if not isinstance(name, str) or name not in self.compiled.inputs:
        raise ValueError("undeclared node input")
    except ValueError:
      self.monitor.issue("node_input_invalid", operation="validation")
      raise
    return name

  def _input_payload(self, name: str, value: object) -> Any:
    try:
      payload = self.compiled.inputs[name].codec.validate(value)
    except (TypeError, ValueError):
      self.monitor.issue("node_input_invalid", operation="validation", port=name)
      raise
    self.monitor.success("validation")
    return payload

  def input(self, value: dict[str, Any]) -> None:
    name = self._input_name(value)
    with self._condition:
      graph_bound = name in self._graph_ports
    if graph_bound:
      self.admit(value)
      return
    port = self.compiled.inputs[name]
    payload = self._input_payload(name, value["payload"])
    if port.delivery == "direct":
      with self._callback_lock:
        with self._condition:
          if self._state != "running":
            raise Reject("node stopped or not accepting input")
          self._statistics["accepted"] += 1
        self._input_callback(name, payload)
      return
    with self._condition:
      if self._state != "running":
        raise Reject("node stopped or not accepting input")
      positions = [
        index for index, item in enumerate(self._pending) if item[:2] == ("input", name)
      ]
      if port.delivery == "latest" and positions:
        self._pending[positions[0]] = ("input", name, payload)
        self._statistics["replaced"] += 1
      elif len(positions) >= port.capacity:
        self._statistics["rejected"] += 1
        self.monitor.issue(
          "node_queue_capacity_reached", operation="admission", port=name
        )
        raise Reject("node input queue capacity exceeded")
      else:
        self._pending.append(("input", name, payload))
      self._statistics["accepted"] += 1
      self._condition.notify_all()
    self.monitor.success("admission")

  def bind_input(self, name: str, *, cancel: Cancellation | None = None) -> None:
    """Select FIFO graph admission before startup, independent of local policy."""
    if name not in self.compiled.inputs:
      raise ValueError("undeclared node input")
    if not self._allow_background:
      raise Reject("this host does not support graph queued delivery")
    with self._condition:
      if self._state not in {"prepared", "starting", "running"}:
        raise Reject("node stopped or not accepting input")
      self._graph_ports.add(name)
      if cancel is not None:
        current = self._graph_cancellation.get(name)
        if current is not None and current is not cancel:
          raise ValueError("graph input is already bound to another generation")
        self._graph_cancellation[name] = cancel

  def admit(
    self,
    value: dict[str, Any],
    *,
    deadline: float | None = None,
    cancel: Cancellation | None = None,
  ) -> None:
    """Queue graph delivery without invoking a handler on the publisher's stack.

    All producers merge into the destination port's bounded FIFO. A successful
    return confirms queue admission, not handler completion. Deadlines use the
    host monotonic clock; Stop/failure wakes blocked publishers.
    """
    name = self._input_name(value)
    self.bind_input(name)
    payload = self._input_payload(name, value["payload"])
    size = len(json_bytes(payload))
    override = self.execution.inputs.get(name)
    capacity = (
      override.capacity
      if override is not None and override.capacity is not None
      else self.execution.queue_capacity
    )
    max_bytes = (
      override.max_bytes
      if override is not None and override.max_bytes is not None
      else self.execution.queue_bytes
    )
    if size > max_bytes:
      raise Reject("node input exceeds queue byte capacity")
    if deadline is None:
      deadline = time.monotonic() + self.publication_timeout
    with self._condition:
      self._graph_ports.add(name)
      # Prepared runtimes buffer startup publications. Running runtimes can also
      # acquire their first graph binding after an inert construction/start.
      if self._state == "running" and self._worker is None:
        self._worker = threading.Thread(
          target=self._work, name=f"ei-node:{self.compiled.id}", daemon=True
        )
        self._worker.start()
      while True:
        if self._state not in {"prepared", "starting", "running"}:
          raise Reject("node stopped or not accepting input")
        generation = self._graph_cancellation.get(name)
        if generation is not None and generation.is_set():
          raise Reject("publication generation is closed")
        if cancel is not None and cancel.is_set():
          raise Reject("publication cancelled")
        remaining = deadline - time.monotonic()
        if remaining <= 0:
          self._statistics["rejected"] += 1
          self.monitor.issue(
            "node_queue_capacity_reached", operation="admission", port=name
          )
          raise Reject("node input admission deadline exceeded")
        pending = [item[2] for item in self._pending if item[:2] == ("input", name)]
        if (
          len(pending) < capacity
          and sum(len(json_bytes(item)) for item in pending) + size <= max_bytes
        ):
          self._pending.append(("input", name, payload))
          self._statistics["accepted"] += 1
          self._condition.notify_all()
          self.monitor.success("admission")
          return
        # An external source cancellation token cannot notify this condition.
        self._condition.wait(min(remaining, 0.05))

  def publish(self, name: str, value: Any) -> None:
    if getattr(self._feedback_callback, "active", False):
      raise Reject("stateful feedback callbacks may latch state, not publish")
    port = self.compiled.outputs.get(name)
    if port is None:
      raise ValueError("undeclared node output")
    payload = port.shared_codec.encode(value)
    self._call(self._emit, {"port": name, "payload": payload})

  def _work(self) -> None:
    while True:
      with self._condition:
        self._condition.wait_for(lambda: self._pending or self._stop_requested.is_set())
        if self._stop_requested.is_set():
          return
        kind, name, payload = self._pending.popleft()
        self._condition.notify_all()
      try:
        with self._callback_lock:
          if kind == "input":
            self._input_callback(name, payload)
          else:
            self._call(self._handlers[f"timer:{name}"])
      except Reject:
        continue
      except BaseException:  # noqa: BLE001 -- worker failures are recorded by _call
        return  # _call records callback failures; Stop fences selected work.

  def _schedule(self) -> None:
    due = {
      name: time.monotonic() + timer.interval_seconds
      for name, timer in self._timers.items()
    }
    while not self._stop_requested.is_set():
      now = time.monotonic()
      with self._condition:
        if self._state != "running" or self._stop_requested.is_set():
          return
        for name, timer in self._timers.items():
          if due[name] > now:
            continue
          if any(item[:2] == ("timer", name) for item in self._pending):
            self._statistics["timer_coalesced"] += 1
          else:
            self._pending.append(("timer", name, None))
          due[name] = now + timer.interval_seconds
        self._condition.notify_all()
      self._stop_requested.wait(max(0.001, min(due.values()) - time.monotonic()))

  def spawn(self, name: str, callback: Callable[[threading.Event], None]) -> TaskHandle:
    _synchronous(callback)
    if not self._allow_background:
      raise Reject("this host does not support background SDK tasks")
    if not isinstance(name, str) or not name or len(name) > 128:
      raise ValueError("task name must be a bounded nonempty string")
    with self._condition:
      if self._state not in {"starting", "running"}:
        raise Reject("node stopped or not accepting tasks")
      if name in self._tasks or len(self._tasks) >= self._task_limit:
        raise Reject("node task capacity exceeded or task name already active")
      handle = TaskHandle(name)
      self._tasks[name] = handle

      def run() -> None:
        try:
          for attempt in range(len(_TASK_RETRY_DELAYS_S) + 1):
            if handle.stop_event.is_set():
              return
            try:
              result = callback(handle.stop_event)
              if inspect.isawaitable(result) or inspect.isasyncgen(result):
                if inspect.iscoroutine(result):
                  result.close()
                raise TypeError("SDK task returned unsupported asynchronous work")
            except Retry:
              if attempt == len(_TASK_RETRY_DELAYS_S):
                raise
              if attempt == 0:
                self.monitor.logger.warning("node_task_retry", task=name)
              if handle.stop_event.wait(_TASK_RETRY_DELAYS_S[attempt]):
                return
            else:
              if attempt:
                self.monitor.logger.info(
                  "node_operation_recovered", operation="task", task=name
                )
              return
        except BaseException as exc:  # noqa: BLE001 -- supervised task failures cannot escape their thread
          self._fail(exc, operation="task", task=name)
        finally:
          with self._condition:
            self._tasks.pop(name, None)
            self._condition.notify_all()

      handle._thread = threading.Thread(target=run, name=f"ei-task:{name}", daemon=True)
      try:
        handle._thread.start()
      except BaseException:
        self._tasks.pop(name, None)
        raise
      return handle

  def stop(self) -> None:
    """Fence admissions, cancel tasks, interrupt I/O, then prove quiescence."""
    deadline = time.monotonic() + self._stop_timeout
    if not self._stop_lock.acquire(timeout=max(0, deadline - time.monotonic())):
      raise RuntimeError("node Stop unconfirmed: another Stop has not completed")
    try:
      with self._condition:
        if self._state == "stopped":
          return
        if self._state == "prepared":
          self._state = "stopped"
          self.node._sdk_phase = "stopped"
          self._stop_requested.set()
          self._pending.clear()
          self._condition.notify_all()
          return
        if threading.get_ident() in self._callback_threads:
          raise RuntimeError("Stop must be requested outside node callbacks")
        self._state = "stopping"
        self.node._sdk_phase = "stopping"
        self._stop_requested.set()
        self._pending.clear()
        for task in self._tasks.values():
          task.cancel()
        self._condition.notify_all()
        # A completed failed cleanup may be retried only by a later explicit
        # Stop. Never overlap hooks or rerun cleanup that already succeeded.
        retry_cleanup = (
          self._stop_hook is not None
          and not self._stop_hook.is_alive()
          and self._stop_error is not None
        )
        if self._stop_hook is None or retry_cleanup:
          self._stop_error = None

          def on_stop() -> None:
            try:
              result = self.node.on_stop()
              if inspect.isawaitable(result) or inspect.isasyncgen(result):
                if inspect.iscoroutine(result):
                  result.close()
                raise TypeError(
                  "SDK Stop callback returned unsupported asynchronous work"
                )
            except BaseException as exc:  # noqa: BLE001 -- retain Stop hook failure for the caller
              self._stop_error = exc

          self._stop_hook = threading.Thread(
            target=on_stop, name=f"ei-stop:{self.compiled.id}", daemon=True
          )
          self._stop_hook.start()
        threads = [
          self._stop_hook,
          self._worker,
          self._scheduler,
          *(task._thread for task in self._tasks.values()),
        ]
      for thread in threads:
        if thread is not None and thread is not threading.current_thread():
          thread.join(timeout=max(0, deadline - time.monotonic()))
      with self._condition:
        self._condition.wait_for(
          lambda: self._active == 0 and not self._tasks,
          timeout=max(0, deadline - time.monotonic()),
        )
        if self._stop_error is not None:
          raise RuntimeError(
            "node Stop unconfirmed: on_stop failed"
          ) from self._stop_error
        if (
          self._active
          or self._tasks
          or any(thread is not None and thread.is_alive() for thread in threads)
        ):
          raise RuntimeError("node Stop unconfirmed: cooperative work has not quiesced")
        self._state = "stopped"
        self.node._sdk_phase = "stopped"
      self.monitor.logger.info("node_stopped")
    except RuntimeError:
      self.monitor.issue("node_stop_unconfirmed")
      raise
    finally:
      self._stop_lock.release()

  def __enter__(self) -> Self:
    self.start()
    return self

  def __exit__(
    self,
    exc_type: type[BaseException] | None,
    exc: BaseException | None,
    traceback: TracebackType | None,
  ) -> None:
    self.stop()


def factory(context: NodeContext, emit: Emit) -> Runtime:
  """Prepare the selected trusted compiled node without opening resources."""
  from ei.lib.node.definition import REGISTRY

  spec = REGISTRY[context.instance["node_type"]]
  return Runtime(spec.cls, spec, context, emit)
