"""P06 closed shared-event projection, independent of the private replay."""

from __future__ import annotations

import io
import json
import os
import subprocess
import sys
from pathlib import Path

import grpc
import pytest
from ei.core.bridge.eos import EosClient, LinkPrimitiveError
from ei.lib.config import GatewayConfig
from ei.lib.observability import events as shared_events
from ei.lib.observability import policy as shared_event_policy
from tests.ei.ei.stub.gateway import start_stub_gateway, stop_stub_gateway


def _lines(stream: io.StringIO) -> list[dict]:
  return [json.loads(line) for line in stream.getvalue().splitlines()]


def test_policy_matches_reviewed_fixture() -> None:
  fixture = json.loads(
    (
      Path(__file__).parents[1] / "fixtures/jsonl_events/ei-role-policy.json"
    ).read_text()
  )
  assert shared_event_policy.CODES == fixture["codes"]
  assert {
    key: list(value) if isinstance(value, tuple) else value
    for key, value in shared_event_policy.TYPES.items()
  } == fixture["types"]


def test_managed_binding_and_standalone_identity() -> None:
  assert shared_events.select_run_id(True, "r7-cde") == "r7-cde"
  local = shared_events.select_run_id(False, None)
  assert len(local) == 33 and local.startswith("l")
  for binding in (None, "l" + "a" * 32, "r" + "a" * 64, "r/bad"):
    try:
      shared_events.select_run_id(True, binding)
    except ValueError:
      pass
    else:
      raise AssertionError(f"accepted malformed managed binding: {binding!r}")
  try:
    shared_events.select_run_id(False, "r7-cde")
  except ValueError:
    pass
  else:
    raise AssertionError("standalone claimed a manager run")


def test_invalid_managed_process_exits_before_shared_event(tmp_path: Path) -> None:
  env = os.environ.copy()
  env.pop("ISOS_RUN_ID", None)
  env["ISLAND_STATE"] = str(tmp_path / "state")
  process = subprocess.run(
    [sys.executable, "-m", "ei.main", "--managed"],
    env=env,
    capture_output=True,
    text=True,
    timeout=5,
    check=False,
  )
  assert process.returncode == 2
  assert "EI run binding invalid" in process.stderr
  assert '"source":"ei"' not in process.stderr


def test_managed_logger_keeps_local_core_jsonl_and_projects_only_closed_events(
  tmp_path: Path,
) -> None:
  script = """
from pathlib import Path
from ei.lib.config import LoggingConfig
from ei.lib.observability.logging import configure_logging, get_logger
from ei.lib.observability import events as shared_events
import sys
import os
root = Path(sys.argv[1])
configure_logging(log_dir=root/'log', config=LoggingConfig(),
                  run_id='r7-cde', managed=True)
get_logger('ei.main').error('provider_failure', prompt='SECRET_PROMPT',
                              media='SECRET_MEDIA', token='SECRET_TOKEN')
print('UNTRUSTED_RAW_STDERR', file=sys.stderr)
os.write(2, b'NATIVE_SECRET_STDERR\\n')
shared_events.emit('ei_starting')
shared_events.emit('ei_start_failed', fields={'reason_code':'model_unavailable'})
"""
  process = subprocess.run(
    [sys.executable, "-c", script, str(tmp_path)],
    capture_output=True,
    text=True,
    timeout=5,
    check=False,
  )
  assert process.returncode == 0, process.stderr
  assert process.stderr == ""
  private = tmp_path / "log/ei.jsonl"
  assert private.is_file()
  events = [json.loads(line) for line in private.read_text().splitlines()]
  closed = [
    event
    for event in events
    if event.get("event_code") in {"ei_starting", "ei_start_failed"}
  ]
  assert [event["event_code"] for event in closed] == [
    "ei_starting",
    "ei_start_failed",
  ]
  assert all(event["run_id"] == "r7-cde" and "pid" not in event for event in closed)
  assert all(len(json.dumps(event).encode()) + 1 <= 8064 for event in closed)
  assert "SECRET_" not in process.stderr
  assert "UNTRUSTED_RAW_STDERR" not in process.stderr
  assert "NATIVE_SECRET_STDERR" not in process.stderr
  assert not (tmp_path / "log/raw-stderr.log").exists()
  replay = private.read_text()
  assert "provider_failure" in replay and "SECRET_" not in replay
  assert "UNTRUSTED_RAW_STDERR" not in replay
  assert "NATIVE_SECRET_STDERR" not in replay
  for path in (tmp_path / "log").rglob("*"):
    if path.is_file():
      assert "NATIVE_SECRET_STDERR" not in path.read_text()


def test_closed_policy_stop_severity_and_nonleak() -> None:
  stream = io.StringIO()
  sink = shared_events.EventSink("r7-cde", stream)
  assert sink.emit("ei_starting")
  assert sink.emit("ei_ready", fields={"generation": 3})
  assert not sink.emit("ei_ready", fields={"generation": 3})
  assert sink.ready_emitted
  assert sink.emit("ei_stopped", fields={"state": "stop_unconfirmed"})
  assert not sink.emit("ei_stopped", fields={"state": "stopped"})
  assert not sink.emit("ei_unlisted", fields={})
  assert not sink.emit(
    "ei_mission_started", fields={"mission_id": "secret prompt media"}
  )
  assert not sink.emit(
    "ei_mission_started", fields={"mission_id": "m1", "prompt": "secret"}
  )
  assert not sink.emit(
    "ei_operation_unknown",
    fields={"operation_id": "op1", "reason_code": "url=https://secret"},
  )
  assert not sink.emit(
    "ei_execution_rejected",
    fields={"reason_code": "policy_denied"},
    node_path="/cores/isos/layers/eos_x/groups/y/nodes/z",
  )
  lines = _lines(stream)
  assert [item["event_code"] for item in lines] == [
    "ei_starting",
    "ei_ready",
    "ei_stopped",
  ]
  assert lines[-1]["level"] == "error"
  confirmed = io.StringIO()
  assert shared_events.EventSink("r7-cde", confirmed).emit(
    "ei_stopped", fields={"state": "stopped"}
  )
  assert _lines(confirmed)[0]["level"] == "info"
  assert all(len(line.encode()) + 1 <= 8064 for line in stream.getvalue().splitlines())
  assert "secret" not in stream.getvalue()
  assert all("pid" not in item for item in lines)


def test_admitted_ei_node_uses_single_core_path() -> None:
  stream = io.StringIO()
  sink = shared_events.EventSink("r7-cde", stream)
  node_path = "/cores/isos/layers/ei_cognition/groups/planner/nodes/main"
  assert sink.emit(
    "ei_execution_rejected",
    fields={"reason_code": "policy_denied"},
    node_path=node_path,
    admitted_nodes=frozenset({node_path}),
  )
  assert _lines(stream)[0]["node_path"] == node_path


def test_first_refusal_preserved_and_repetitions_counted() -> None:
  stream = io.StringIO()
  sink = shared_events.EventSink("r7-cde", stream)
  for second in range(1000):
    assert sink.emit(
      "ei_execution_rejected",
      fields={"reason_code": "policy_denied"},
      now=second / 1000,
    )
  assert len(_lines(stream)) == 1
  sink.flush()
  lines = _lines(stream)
  assert [item["event_code"] for item in lines] == [
    "ei_execution_rejected",
    "ei_events_suppressed",
  ]
  assert lines[1]["fields"]["suppressed_count"] == 999


def test_distinct_correlations_keep_each_first_execution_refusal() -> None:
  stream = io.StringIO()
  sink = shared_events.EventSink("r7-cde", stream)
  for operation_id in ("op-a", "op-b", "op-a"):
    assert sink.emit(
      "ei_execution_rejected",
      fields={"reason_code": "policy_denied", "operation_id": operation_id},
      correlation_id=operation_id,
      now=1.0,
    )
  assert [event["correlation_id"] for event in _lines(stream)] == ["op-a", "op-b"]
  sink.flush()
  assert _lines(stream)[-1]["fields"] == {"suppressed_count": 1}


def test_collector_outage_cannot_block_terminal_or_private_work() -> None:
  class Broken(io.StringIO):
    def write(self, value: str) -> int:
      raise BrokenPipeError("collector closed")

  sink = shared_events.EventSink("r7-cde", Broken())
  assert not sink.emit("ei_ready", fields={"generation": 1})
  assert not sink.ready_emitted
  assert not sink.emit("ei_stopped", fields={"state": "stop_unconfirmed"})
  assert sink.write_failures == 2


def test_failed_first_refusal_is_retried_instead_of_suppressed() -> None:
  class Flaky(io.StringIO):
    failed = False

    def write(self, value: str) -> int:
      if not self.failed:
        self.failed = True
        raise BrokenPipeError("first append failed")
      return super().write(value)

  stream = Flaky()
  sink = shared_events.EventSink("r7-cde", stream)
  fields = {"reason_code": "policy_denied"}
  assert not sink.emit("ei_execution_rejected", fields=fields, now=1.0)
  assert sink.emit("ei_execution_rejected", fields=fields, now=1.1)
  assert [item["event_code"] for item in _lines(stream)] == ["ei_execution_rejected"]


@pytest.mark.asyncio
async def test_stub_eos_operation_receipt_and_unknown_are_projected(
  monkeypatch,
) -> None:
  stream = io.StringIO()
  monkeypatch.setattr(shared_events, "_sink", shared_events.EventSink("r7-cde", stream))
  stub = await start_stub_gateway()
  client = EosClient(
    GatewayConfig(host=stub.host, grpc_port=stub.port), backend="robot-a"
  )
  try:
    await client.initialize()
    await client.call_primitive(
      "speaker.play",
      "speaker-0",
      {"uri": "asset://alerts/ready.wav"},
      command_id="op-success",
    )
    stub.gateway.outcomes["speaker.play"] = "outcome_unknown"
    await client.call_primitive(
      "speaker.play",
      "speaker-0",
      {"uri": "asset://alerts/private.wav"},
      command_id="op-unknown",
    )
  finally:
    await client.aclose()
    await stop_stub_gateway(stub)
  events = _lines(stream)
  assert [event["event_code"] for event in events] == [
    "ei_operation_submitted",
    "ei_operation_terminal",
    "ei_operation_submitted",
    "ei_operation_unknown",
    "ei_recovery_required",
  ]
  assert events[1]["fields"] == {"operation_id": "op-success", "outcome": "succeeded"}
  assert events[3]["fields"] == {
    "operation_id": "op-unknown",
    "reason_code": "receipt_missing",
  }
  assert shared_events.stop_unconfirmed()
  assert "private.wav" not in stream.getvalue()


@pytest.mark.asyncio
async def test_submit_transport_loss_is_unknown_before_any_response(
  monkeypatch,
) -> None:
  stream = io.StringIO()
  sink = shared_events.EventSink("r7-cde", stream)
  monkeypatch.setattr(shared_events, "_sink", sink)
  stub = await start_stub_gateway()
  stub.gateway.errors["SubmitOperation"] = (
    grpc.StatusCode.UNAVAILABLE,
    "submission response lost",
  )
  client = EosClient(
    GatewayConfig(host=stub.host, grpc_port=stub.port), backend="robot-a"
  )
  try:
    with pytest.raises(LinkPrimitiveError) as error:
      await client.call_primitive(
        "speaker.play",
        "speaker-0",
        {"uri": "asset://alerts/ready.wav"},
        command_id="op-lost",
      )
    assert error.value.status == 503
    assert stub.gateway.calls == []
    assert [event["event_code"] for event in _lines(stream)] == [
      "ei_operation_unknown",
      "ei_recovery_required",
    ]
    assert _lines(stream)[0]["fields"] == {
      "operation_id": "op-lost",
      "reason_code": "disconnect",
    }
    assert sink.stop_unconfirmed
  finally:
    await client.aclose()
    await stop_stub_gateway(stub)


@pytest.mark.asyncio
@pytest.mark.parametrize("bad_id", ["", "bad/id", "x" * 65, "contains space"])
async def test_invalid_caller_operation_id_never_reaches_eos(bad_id: str) -> None:
  stub = await start_stub_gateway()
  client = EosClient(
    GatewayConfig(host=stub.host, grpc_port=stub.port), backend="robot-a"
  )
  try:
    with pytest.raises(LinkPrimitiveError) as error:
      await client.call_primitive(
        "speaker.play",
        "speaker-0",
        {"uri": "asset://alerts/ready.wav"},
        command_id=bad_id,
      )
    assert error.value.status == 400
    assert error.value.reason == "invalid operation ID"
    assert stub.gateway.calls == []
    assert client.generation == 0
  finally:
    await client.aclose()
    await stop_stub_gateway(stub)


@pytest.mark.parametrize(
  "code",
  [
    "ei_safety_latched",
    "ei_safety_reset_requested",
    "ei_safety_reset_completed",
    "ei_safety_reset_refused",
  ],
)
def test_removed_safety_events_are_not_emitted(code: str) -> None:
  stream = io.StringIO()
  sink = shared_events.EventSink("r7-cde", stream)
  assert not sink.emit(code)
  assert not stream.getvalue()


def test_execution_refusal_rejects_retired_latch_reason() -> None:
  stream = io.StringIO()
  sink = shared_events.EventSink("r7-cde", stream)
  assert not sink.emit("ei_execution_rejected", fields={"reason_code": "estop_latched"})
  assert not stream.getvalue()


def test_shared_identity_context_preserves_legacy_and_restores_after_failure(
  monkeypatch,
):
  from ei.lib.observability import context
  from isos_foundation import FoundationError
  from isos_foundation.identity import parse_id

  with context.bind_correlation_id() as allocated:
    assert allocated is not None
    assert parse_id(allocated)
    with context.bind_correlation_id("legacy-request-7") as legacy:
      assert legacy == "legacy-request-7"
      assert context.current_context()["correlation_id"] == legacy
    assert context.current_context()["correlation_id"] == allocated

  def unavailable():
    raise FoundationError("fixture entropy unavailable")

  monkeypatch.setattr(context, "new_id", unavailable)
  with context.bind_log_context(correlation_id="outer-log-correlation"):
    with context.bind_correlation_id("legacy-parent"):
      with context.bind_correlation_id() as missing:
        assert missing is None
        assert "correlation_id" not in context.current_context()
      assert context.current_context()["correlation_id"] == "legacy-parent"
    assert context.current_context()["correlation_id"] == "outer-log-correlation"


@pytest.mark.asyncio
async def test_command_identity_failure_rejects_before_primitive_release(monkeypatch):
  from ei.core.bridge.eos import client as client_module
  from isos_foundation import FoundationError

  def unavailable():
    raise FoundationError("fixture entropy unavailable")

  stub = await start_stub_gateway()
  client = EosClient(
    GatewayConfig(host=stub.host, grpc_port=stub.port), backend="robot-a"
  )
  try:
    await client.initialize()
    monkeypatch.setattr(client_module, "new_id", unavailable)
    with pytest.raises(LinkPrimitiveError, match="operation identity unavailable"):
      await client.call_primitive(
        "speaker.play", "speaker-0", {"uri": "asset://alerts/ready.wav"}
      )
    assert not stub.gateway.calls
    assert not stub.gateway.operation_requests
    # Explicit legacy identity bypasses root generation and preserves its receipt.
    receipt = await client.call_primitive(
      "speaker.play",
      "speaker-0",
      {"uri": "asset://alerts/ready.wav"},
      command_id="legacy-explicit",
    )
    assert receipt.command_id == "legacy-explicit"
  finally:
    await client.aclose()
    await stop_stub_gateway(stub)
