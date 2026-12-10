"""Owned SDK work is bounded, validated, supervised and fenced by Stop."""

from __future__ import annotations

import itertools
import json
import threading
import time
from typing import Any, cast

import pytest
from ei.core.system.owner_logs import NodeLogWriter
from ei.lib.node.definition import compile_node, node
from ei.lib.node.models import Payload, Settings
from ei.lib.node.runtime import Node, Reject, Retry, Runtime
from ei.lib.node.types import NodeContext
from pydantic import ValidationError

_ids = itertools.count()


class Config(Settings):
  multiplier: int = 2


class Number(Payload):
  value: int


def _wait(stop: threading.Event) -> None:
  stop.wait()


def declaration(**options):
  return node(f"ei.cognition.sdk.test{next(_ids)}@v0.2", settings=Config, **options)


def runtime(cls, outputs=None, settings=None):
  context = NodeContext({"settings": settings or {}}, "sdk-test", "a" * 64)
  return Runtime(
    cls, compile_node(cls), context, (outputs if outputs is not None else []).append
  )


def eventually(predicate):
  deadline = time.monotonic() + 2
  while not predicate():
    assert time.monotonic() < deadline
    time.sleep(0.001)


def test_setup_is_inert_and_direct_delivery_is_typed_and_fenced():
  calls = []

  @declaration()
  class Multiply(Node[Config]):
    def setup(self, setup):
      self.result = setup.output("result", Number)
      setup.input("number", Number, self.receive)

    def on_start(self):
      calls.append(
        (self.context.run_id, self.settings.multiplier, self.clock.monotonic())
      )

    def receive(self, message):
      assert isinstance(message, Number)
      self.result.publish(Number(value=message.value * self.settings.multiplier))

  assert calls == []
  outputs = []
  prepared = runtime(Multiply, outputs)
  assert calls == [] and not prepared.ready()
  with prepared as owner:
    assert owner.ready() and calls[0][:2] == ("sdk-test", 2)
    with pytest.raises(ValueError):
      owner.input({"port": "number", "payload": {"value": "3"}})
    assert owner.ready()
    owner.input({"port": "number", "payload": {"value": 3}})
    assert outputs == [{"port": "result", "payload": {"value": 6}}]
  assert not prepared.ready()
  with pytest.raises(Reject, match="not accepting"):
    prepared.input({"port": "number", "payload": {"value": 4}})
  assert isinstance(prepared.node, Multiply)
  with pytest.raises(Reject):
    cast(Any, prepared.node).result.publish(Number(value=8))
  prepared.stop()
  with pytest.raises(ValidationError):
    runtime(Multiply, settings={"multiplier": "2"})


def test_discovery_publication_and_runtime_shape_changes_are_rejected():
  class BadSetup(Node[Config]):
    def setup(self, setup):
      setup.output("result", Number).publish(Number(value=1))

  with pytest.raises(RuntimeError, match="setup"):
    declaration()(BadSetup)

  @declaration()
  class ChangesShape(Node[Config]):
    def setup(self, setup):
      setup.output("first" if self._sdk_runtime is None else "second", Number)

  with pytest.raises(ValueError, match="differs"):
    runtime(ChangesShape)


@pytest.mark.parametrize("policy", ["queue", "latest"])
def test_bounded_pending_work_and_latest_replacement(policy):
  entered, release = threading.Event(), threading.Event()
  received = []

  @declaration()
  class Queued(Node[Config]):
    def setup(self, setup):
      setup.input("number", Number, self.receive, delivery=policy, capacity=1)

    def receive(self, message):
      received.append(message.value)
      if message.value == 1:
        entered.set()
        assert release.wait(2)

  owner = runtime(Queued).start()
  try:
    owner.input({"port": "number", "payload": {"value": 1}})
    assert entered.wait(1)
    owner.input({"port": "number", "payload": {"value": 2}})
    if policy == "queue":
      with pytest.raises(Reject, match="capacity"):
        owner.input({"port": "number", "payload": {"value": 3}})
    else:
      owner.input({"port": "number", "payload": {"value": 3}})
      assert owner.statistics["replaced"] == 1
    assert owner.statistics["pending"] == 1
    release.set()
    eventually(lambda: len(received) == 2)
    assert received == ([1, 2] if policy == "queue" else [1, 3])
  finally:
    release.set()
    owner.stop()


def test_queued_callback_failure_is_observable_and_stops_further_work():
  @declaration()
  class Fails(Node[Config]):
    def setup(self, setup):
      setup.input("number", Number, self.receive, delivery="queue", capacity=2)

    def receive(self, message):
      raise ValueError(f"cannot process {message.value}")

  owner = runtime(Fails).start()
  owner.input({"port": "number", "payload": {"value": 1}})
  eventually(lambda: owner.failure is not None)
  assert not owner.ready() and isinstance(owner.failure, ValueError)
  with pytest.raises(Reject):
    owner.input({"port": "number", "payload": {"value": 2}})
  assert owner.statistics["failures"] == 1
  owner.stop()


def test_timer_notifications_coalesce_and_stop_quiesces_callback():
  entered, release = threading.Event(), threading.Event()
  ticks = []

  @declaration()
  class Timed(Node[Config]):
    def setup(self, setup):
      setup.timer("tick", hz=1000, callback=self.tick)

    def tick(self):
      ticks.append(1)
      entered.set()
      assert release.wait(2)

    def on_stop(self):
      release.set()

  owner = runtime(Timed).start()
  assert entered.wait(1)
  eventually(lambda: owner.statistics["timer_coalesced"] > 0)
  assert owner.statistics["pending"] <= 1
  owner.stop()
  count = len(ticks)
  assert count == 1 and owner.statistics["pending"] == 0
  assert not owner.ready()


def test_task_capacity_cancellation_and_partial_start_cleanup():
  finished = threading.Event()
  closed = []

  @declaration(task_limit=1)
  class Background(Node[Config]):
    def setup(self, setup):
      pass

    def on_start(self):
      self.task = self.spawn("reader", self.read)

    def read(self, stop):
      stop.wait()
      finished.set()

    def on_stop(self):
      closed.append(True)

  owner = runtime(Background).start()
  with pytest.raises(Reject, match="capacity"):
    owner.node.spawn("extra", _wait)
  owner.stop()
  assert finished.is_set() and closed == [True]
  assert isinstance(owner.node, Background)
  assert cast(Any, owner.node).task.finished

  @declaration(task_limit=1)
  class Partial(Background):
    def on_start(self):
      super().on_start()
      raise ValueError("startup failed")

  partial = runtime(Partial)
  with pytest.raises(ValueError, match="startup failed"):
    partial.start()
  assert isinstance(partial.node, Partial)
  assert cast(Any, partial.node).task.finished and closed == [True, True]
  assert not partial.ready()


def test_uncooperative_task_keeps_stop_unconfirmed_until_it_exits():
  release = threading.Event()

  @declaration(stop_timeout=0.04)
  class Stuck(Node[Config]):
    def on_start(self):
      self.spawn("stuck", self.work)

    def work(self, stop):
      release.wait()

  owner = runtime(Stuck).start()
  started = time.monotonic()
  try:
    with pytest.raises(RuntimeError, match="unconfirmed"):
      owner.stop()
    assert time.monotonic() - started < 0.5
    assert not owner.ready()
  finally:
    release.set()
    eventually(lambda: owner.statistics["tasks"] == 0)
    owner.stop()


def test_stop_deadline_applies_to_interrupt_hook_and_direct_callback():
  entered, release = threading.Event(), threading.Event()

  @declaration(stop_timeout=0.04)
  class StuckInput(Node[Config]):
    def setup(self, setup):
      setup.input("number", Number, self.receive)

    def receive(self, message):
      entered.set()
      release.wait()

    def on_stop(self):
      release.wait()

  owner = runtime(StuckInput).start()
  thread = threading.Thread(
    target=lambda: owner.input({"port": "number", "payload": {"value": 1}})
  )
  thread.start()
  assert entered.wait(1)
  try:
    with pytest.raises(RuntimeError, match="unconfirmed"):
      owner.stop()
  finally:
    release.set()
    thread.join(timeout=1)
    assert not thread.is_alive()
    owner.stop()


def test_async_lifecycle_is_rejected_before_start_and_stop_failure_is_retained():
  @declaration()
  class AsyncStart(Node[Config]):
    async def on_start(self):  # type: ignore[reportIncompatibleMethodOverride]
      pass

  with pytest.raises(TypeError, match="synchronous"):
    runtime(AsyncStart)

  @declaration()
  class BadStop(Node[Config]):
    def on_stop(self):
      raise ValueError("close failed")

  owner = runtime(BadStop).start()
  with pytest.raises(RuntimeError, match="on_stop failed"):
    owner.stop()
  assert not owner.ready()


@pytest.mark.parametrize("policy", ["direct", "queue"])
def test_explicit_rejection_is_recoverable_for_later_input(policy):
  accepted = []

  @declaration()
  class Selective(Node[Config]):
    def setup(self, setup):
      setup.input("number", Number, self.receive, delivery=policy, capacity=2)

    def receive(self, message):
      if message.value < 0:
        raise Reject("negative values are not admitted")
      accepted.append(message.value)

  owner = runtime(Selective).start()
  try:
    if policy == "direct":
      with pytest.raises(Reject):
        owner.input({"port": "number", "payload": {"value": -1}})
    else:
      owner.input({"port": "number", "payload": {"value": -1}})
      eventually(lambda: owner.statistics["rejected"] == 1)
    assert owner.ready() and owner.failure is None
    owner.input({"port": "number", "payload": {"value": 2}})
    eventually(lambda: accepted == [2])
  finally:
    owner.stop()


def test_external_synchronous_host_rejects_background_declarations_and_spawn():
  @declaration()
  class BackgroundPort(Node[Config]):
    def setup(self, setup):
      setup.input("number", Number, self.receive, delivery="queue")

    def receive(self, message):
      pass

  context = NodeContext({"settings": {}}, "sync-worker", "a" * 64)
  with pytest.raises(ValueError, match="direct synchronous"):
    Runtime(
      BackgroundPort,
      compile_node(BackgroundPort),
      context,
      lambda output: None,
      allow_background=False,
    )

  @declaration()
  class DirectOnly(Node[Config]):
    pass

  owner = Runtime(
    DirectOnly,
    compile_node(DirectOnly),
    context,
    lambda output: None,
    allow_background=False,
  ).start()
  try:
    with pytest.raises(Reject, match="background"):
      owner.node.spawn("disallowed", _wait)
    assert owner.statistics["tasks"] == 0 and owner.ready()
  finally:
    owner.stop()


def test_startup_reject_is_fatal_and_failure_logging_omits_payload():
  diagnostics = []

  @declaration()
  class FailedStart(Node[Config]):
    def on_start(self):
      raise Reject("private payload text must not be logged")

  context = NodeContext(
    {}, "sdk-test", "a" * 64, lambda *record: diagnostics.append(record)
  )
  owner = Runtime(FailedStart, compile_node(FailedStart), context, lambda _: None)
  with pytest.raises(Reject):
    owner.start()
  assert owner.failure is not None and not owner.ready()
  assert any(record[1] == "node_callback_failed" for record in diagnostics)
  assert "private payload" not in str(diagnostics)


def test_explicit_stop_retries_failed_resource_join_until_cleanup_succeeds():
  release = threading.Event()
  attempts = []

  @declaration(stop_timeout=0.2)
  class ResourceOwner(Node[Config]):
    def on_start(self):
      self.resource = threading.Thread(target=release.wait, daemon=True)
      self.resource.start()

    def on_stop(self):
      attempts.append(True)
      self.resource.join(timeout=0.01)
      if self.resource.is_alive():
        raise ValueError("resource join has not proved quiescence")

  owner = runtime(ResourceOwner).start()
  try:
    for expected_attempts in (1, 2):
      with pytest.raises(RuntimeError, match="on_stop failed"):
        owner.stop()
      assert len(attempts) == expected_attempts
      assert not owner.ready()
      assert owner._state == "stopping"
    release.set()
    eventually(lambda: not cast(Any, owner.node).resource.is_alive())
    owner.stop()
    assert len(attempts) == 3
    assert owner._state == "stopped"
    owner.stop()
    assert len(attempts) == 3
  finally:
    release.set()
    owner.stop()


def test_repeated_stop_does_not_overlap_pending_cleanup_hook():
  release = threading.Event()
  attempts = []

  @declaration(stop_timeout=0.02)
  class PendingCleanup(Node[Config]):
    def on_stop(self):
      attempts.append(True)
      release.wait()

  owner = runtime(PendingCleanup).start()
  try:
    for _ in range(2):
      with pytest.raises(RuntimeError, match="unconfirmed"):
        owner.stop()
    assert len(attempts) == 1
  finally:
    release.set()
    owner.stop()
  assert len(attempts) == 1


def test_graph_admission_merges_producers_and_buffers_prepared_runtime():
  received = []
  callback_threads = []

  @declaration()
  class Consumer(Node[Config]):
    def setup(self, setup):
      setup.input("number", Number, self.receive)

    def receive(self, message):
      received.append(message.value)
      callback_threads.append(threading.get_ident())

  owner = runtime(Consumer, settings={"execution": {"queue_capacity": 8}})
  caller = threading.get_ident()
  owner.admit({"port": "number", "payload": {"value": 1}})
  owner.admit({"port": "number", "payload": {"value": 2}})
  assert received == []
  with owner:

    def produce():
      for value in range(3, 6):
        owner.admit({"port": "number", "payload": {"value": value}})

    producer = threading.Thread(target=produce)
    producer.start()
    producer.join(1)
    assert not producer.is_alive()
    eventually(lambda: len(received) == 5)
    assert received == [1, 2, 3, 4, 5]
    assert caller not in callback_threads


def test_graph_admission_backpressure_configurable_limits_and_cancellation():
  @declaration()
  class Consumer(Node[Config]):
    def setup(self, setup):
      setup.input("number", Number, self.receive)

    def receive(self, value):
      pass

  owner = runtime(
    Consumer,
    settings={
      "execution": {
        "queue_capacity": 4,
        "inputs": {"number": {"capacity": 1, "max_bytes": 16}},
        "publish_timeout_s": 0.1,
      }
    },
  )
  owner.admit({"port": "number", "payload": {"value": 1}})
  with pytest.raises(Reject, match="deadline"):
    owner.admit({"port": "number", "payload": {"value": 2}})
  cancelled = threading.Event()
  errors = []

  def blocked():
    try:
      owner.admit(
        {"port": "number", "payload": {"value": 3}},
        deadline=time.monotonic() + 2,
        cancel=cancelled,
      )
    except Reject as error:
      errors.append(str(error))

  publisher = threading.Thread(target=blocked)
  publisher.start()
  cancelled.set()
  publisher.join(1)
  assert errors == ["publication cancelled"]
  with pytest.raises(Reject, match="byte capacity"):
    owner.admit({"port": "number", "payload": {"value": 12345678901234567890}})
  owner.stop()
  with pytest.raises(Reject, match="not accepting"):
    owner.admit({"port": "number", "payload": {"value": 4}})
  with pytest.raises(ValueError, match="undeclared inputs"):
    runtime(Consumer, settings={"execution": {"inputs": {"missing": {}}}})


def test_stop_wakes_graph_publishers_and_failure_fences_queued_input():
  entered, release = threading.Event(), threading.Event()

  @declaration()
  class Consumer(Node[Config]):
    def setup(self, setup):
      setup.input("number", Number, self.receive)

    def receive(self, value):
      entered.set()
      assert release.wait(2)
      raise RuntimeError("consumer failed")

  owner = runtime(Consumer, settings={"execution": {"queue_capacity": 1}}).start()
  errors = []
  try:
    owner.admit({"port": "number", "payload": {"value": 1}})
    assert entered.wait(1)
    owner.admit({"port": "number", "payload": {"value": 2}})

    def blocked():
      try:
        owner.admit(
          {"port": "number", "payload": {"value": 3}}, deadline=time.monotonic() + 2
        )
      except Reject as error:
        errors.append(str(error))

    publisher = threading.Thread(target=blocked)
    publisher.start()
    release.set()
    publisher.join(1)
    assert errors == ["node stopped or not accepting input"]
    assert not owner.ready()
    assert owner.statistics["pending"] == 0
  finally:
    release.set()
    owner.stop()


def test_graph_admission_isolates_mutable_payloads_between_consumers():
  class Values(Payload):
    values: list[int]

  seen = []

  @declaration()
  class Consumer(Node[Config]):
    def setup(self, setup):
      setup.input("values", Values, self.receive)

    def receive(self, value):
      seen.append(list(value.values))
      value.values.append(999)

  first, second = runtime(Consumer), runtime(Consumer)
  payload = {"values": [1, 2]}
  for owner in (first, second):
    owner.admit({"port": "values", "payload": payload})
  payload["values"].append(3)
  with first, second:
    eventually(lambda: len(seen) == 2)
    assert seen == [[1, 2], [1, 2]]


def test_prepared_stop_wakes_blocked_publisher_and_discards_buffered_input():
  @declaration()
  class Consumer(Node[Config]):
    def setup(self, setup):
      setup.input("number", Number, self.receive)

    def receive(self, value):
      pytest.fail("prepared stopped runtime must not execute handlers")

  owner = runtime(Consumer, settings={"execution": {"queue_capacity": 1}})
  owner.admit({"port": "number", "payload": {"value": 1}})
  errors = []

  def blocked():
    try:
      owner.admit(
        {"port": "number", "payload": {"value": 2}}, deadline=time.monotonic() + 5
      )
    except Reject as error:
      errors.append(str(error))

  publisher = threading.Thread(target=blocked)
  publisher.start()
  owner.stop()
  publisher.join(1)
  assert errors == ["node stopped or not accepting input"]
  assert owner.cancel_event.is_set()
  assert owner.statistics["pending"] == 0


def test_execution_settings_override_declaration_task_and_stop_limits():
  @declaration(task_limit=4, stop_timeout=3)
  class Tasks(Node[Config]):
    pass

  owner = runtime(
    Tasks,
    settings={
      "execution": {
        "task_limit": 1,
        "stop_timeout_s": 0.5,
      }
    },
  )
  with owner:
    owner.node.spawn("first", _wait)
    with pytest.raises(Reject, match="task capacity"):
      owner.node.spawn("second", _wait)
    assert owner._stop_timeout == 0.5
  fallback = runtime(Tasks)
  assert fallback._task_limit == 4
  assert fallback._stop_timeout == 3
  fallback.stop()


@pytest.mark.parametrize("bind_first", [False, True])
def test_graph_bound_input_preserves_fifo_and_byte_budget_across_local_api(bind_first):
  received = []

  @declaration()
  class Latest(Node[Config]):
    def setup(self, setup):
      setup.input("number", Number, self.receive, delivery="latest", capacity=1)

    def receive(self, value):
      received.append(value.value)

  owner = runtime(
    Latest, settings={"execution": {"queue_capacity": 3, "queue_bytes": 40}}
  )
  if bind_first:
    owner.bind_input("number")
    owner.input({"port": "number", "payload": {"value": 1}})
  else:
    owner.admit({"port": "number", "payload": {"value": 1}})
  owner.admit({"port": "number", "payload": {"value": 2}})
  owner.input({"port": "number", "payload": {"value": 3}})
  assert owner.statistics["pending"] == 3
  assert owner.statistics["replaced"] == 0
  with pytest.raises(Reject, match="byte capacity"):
    owner.input({"port": "number", "payload": {"value": 10**50}})
  with owner:
    eventually(lambda: len(received) == 3)
    assert received == [1, 2, 3]


def test_graph_generation_fence_rejects_local_ingress_and_wakes_waiters():
  @declaration()
  class Consumer(Node[Config]):
    def setup(self, setup):
      setup.input("number", Number, self.receive)

    def receive(self, value):
      pass

  owner = runtime(Consumer, settings={"execution": {"queue_capacity": 1}})
  generation = threading.Event()
  owner.bind_input("number", cancel=generation)
  owner.input({"port": "number", "payload": {"value": 1}})
  errors = []

  def blocked():
    try:
      owner.input({"port": "number", "payload": {"value": 2}})
    except Reject as error:
      errors.append(str(error))

  caller = threading.Thread(target=blocked)
  caller.start()
  generation.set()
  caller.join(1)
  assert errors == ["publication generation is closed"]
  with pytest.raises(Reject, match="generation is closed"):
    owner.input({"port": "number", "payload": {"value": 3}})
  owner.stop()


def test_owner_node_file_logs_and_retries_only_explicit_safe_tasks(
  tmp_path, monkeypatch
):
  monkeypatch.setenv("ISOS_LOG_DIR", str(tmp_path))
  monkeypatch.setenv("ISOS_LOG_LEVEL", "info")
  attempts = 0
  recovered = threading.Event()

  @declaration()
  class Recovering(Node[Config]):
    def setup(self, setup):
      setup.input("number", Number, self.receive)

    def on_start(self):
      self.logger.info(
        "developer_node_started", token="fixture-secret", state="starting"
      )
      self.spawn("readiness", self.refresh)

    def refresh(self, stop):
      nonlocal attempts
      attempts += 1
      if attempts == 1:
        raise Retry("nothing was released")
      recovered.set()

    def receive(self, number):
      if number.value < 0:
        raise Reject("declined")

  writer = NodeLogWriter()
  spec = compile_node(Recovering)
  context = NodeContext(
    {}, "run-sdk-test", "a" * 64, writer.bind("ei/cognition/sdk/local", "run-sdk-test")
  )
  runtime = Runtime(Recovering, spec, context, lambda _: None).start()
  try:
    with pytest.raises(Reject):
      runtime.input({"port": "number", "payload": {"value": -1}})
    runtime.input({"port": "number", "payload": {"value": 1}})
    assert recovered.wait(timeout=2)
    assert attempts == 2 and runtime.ready()
  finally:
    runtime.stop()
    writer.close()
  entries = [
    json.loads(line) for line in (tmp_path / "ei.jsonl").read_text().splitlines()
  ]
  assert all(
    entry["node_path"] == "/cores/ei/layers/cognition/groups/sdk/nodes/local"
    for entry in entries
  )
  events = {entry["event_code"] for entry in entries}
  assert {
    "node_starting",
    "node_ready",
    "node_stopped",
    "node_task_retry",
    "node_input_rejected",
    "node_operation_recovered",
    "developer_node_started",
  } <= events
  assert "fixture-secret" not in (tmp_path / "ei.jsonl").read_text()
  assert (
    "developer_node_started" in (tmp_path / "ei.log").read_text()
    or "developer node started" in (tmp_path / "ei.log").read_text()
  )
