"""Semantic action proposals require explicit requests, exact bindings and Stop."""

from __future__ import annotations

import json
from datetime import UTC, datetime

import pytest
from ei.lib.node.types import NodeContext
from ei.node.cognition.output.translator import ActionSettings
from ei.node.cognition.output.translator.runtime import ActionNode


class Clock:
  elapsed = 0.0

  def monotonic(self):
    return self.elapsed

  def monotonic_ns(self):
    return int(self.elapsed * 1_000_000_000)

  def utc_now(self):
    return datetime(2026, 1, 1, tzinfo=UTC)


def make_node(**settings):
  outputs = []
  clock = Clock()
  node = ActionNode(
    NodeContext(
      {
        "settings": {
          "target": "arm",
          "primitive": "move",
          "version": "1",
          "backend": "sim",
          "device": "arm-1",
          "argument_schema": {
            "type": "object",
            "properties": {"position": {"type": "number", "minimum": -1, "maximum": 1}},
            "required": ["position"],
            "additionalProperties": False,
          },
          **settings,
        }
      },
      "run",
      "revision",
    ),
    outputs.append,
    clock,
  )
  return node, outputs, clock


def request(node, request_id="r1"):
  node.input(
    {
      "port": "request",
      "payload": {
        "request_id": request_id,
        "messages": [{"role": "user", "content": "move"}],
      },
    }
  )


def result(**changes):
  action = {
    "action_id": "a1",
    "request_id": "r1",
    "context_id": "r1",
    "target": "arm",
    "primitive": "move",
    "version": "1",
    "arguments": {"position": 0.5},
  }
  return {
    "port": "result",
    "payload": {
      "request_id": "r1",
      "run_id": "run",
      "revision": "revision",
      "status": "completed",
      "model": "model",
      "text": json.dumps(action),
      "finish_reason": "stop",
      **changes,
    },
  }


def test_translates_only_configured_primitive_without_dispatch():
  node, outputs, _ = make_node()
  request(node)
  node.input(result())
  assert outputs == [
    {
      "port": "proposal",
      "payload": {
        "backend": "sim",
        "device": "arm-1",
        "primitive": "move",
        "version": "1",
        "target_id": "arm",
        "arguments": {"position": 0.5},
        "expires_at": "2026-01-01T00:00:01+00:00",
      },
    }
  ]
  node.input(result())
  request(node)
  assert len(outputs) == 1
  changed = result(text="{}")
  with pytest.raises(ValueError, match="conflict"):
    node.input(changed)
  with pytest.raises(ValueError, match="conflict"):
    node.input(
      {
        "port": "request",
        "payload": {
          "request_id": "r1",
          "messages": [{"role": "user", "content": "changed"}],
        },
      }
    )


@pytest.mark.parametrize(
  "changes",
  [
    {"run_id": "old"},
    {"revision": "old"},
    {"request_id": "other"},
    {"status": "incomplete"},
    {"finish_reason": "length"},
    {"text": "```json\n{}\n```"},
    {"text": "{}"},
    {"text": None},
  ],
)
def test_rejects_untrusted_or_incomplete_results(changes):
  node, outputs, _ = make_node()
  request(node)
  with pytest.raises(ValueError):
    node.input(result(**changes))
  assert outputs == []


@pytest.mark.parametrize(
  "changes",
  [
    {"request_id": "other"},
    {"context_id": "other"},
    {"target": "base"},
    {"primitive": "other"},
    {"version": "2"},
    {"extra": 1},
    {"arguments": {"position": 2}},
    {"arguments": {"position": True}},
    {"arguments": {"position": 0, "extra": 1}},
  ],
)
def test_rejects_action_outside_context_and_argument_allowlist(changes):
  node, outputs, _ = make_node()
  request(node)
  value = result()
  action = json.loads(value["payload"]["text"])
  action.update(changes)
  value["payload"]["text"] = json.dumps(action)
  with pytest.raises(ValueError):
    node.input(value)
  assert outputs == []


def test_rejects_duplicates_and_nonfinite_json():
  node, outputs, _ = make_node()
  request(node)
  for text in [
    '{"target":"arm","target":"base"}',
    result()["payload"]["text"].replace("0.5", "NaN"),
  ]:
    with pytest.raises(ValueError):
      node.input(result(text=text))
  assert outputs == []


def test_request_replacement_deadline_capacity_and_stop():
  node, outputs, clock = make_node(max_requests=2, deadline_ms=100)
  with pytest.raises(ValueError):
    node.input(result())
  request(node)
  request(node, "r2")
  with pytest.raises(ValueError):
    node.input(result())
  with pytest.raises(ValueError, match="capacity"):
    request(node, "r3")
  clock.elapsed = 0.1
  with pytest.raises(ValueError, match="deadline"):
    node.input(result(request_id="r2"))
  node.stop()
  assert not node.ready()
  with pytest.raises(ValueError, match="stopped"):
    request(node, "r4")
  assert outputs == []


@pytest.mark.parametrize(
  "schema",
  [
    {"type": "object"},
    {"$ref": "https://example.com/schema"},
    {"type": "invalid"},
    {
      "type": "object",
      "additionalProperties": False,
      "patternProperties": {".*": {"type": "number"}},
    },
  ],
)
def test_argument_schema_rejects_open_and_remote_features(schema):
  with pytest.raises(ValueError):
    make_node(argument_schema=schema)


def test_settings_are_uniform_and_descriptor_declares_real_routes():
  from ei.lib.node import compile_node
  from ei.node.cognition.output.translator import ActionTranslator

  definition = compile_node(ActionTranslator).definition()
  assert definition.runtime_factory == "ei.lib.node.runtime:factory"
  assert definition.settings_model is not None
  assert issubclass(definition.settings_model, ActionSettings)
  assert "execution" in definition.settings_model.model_fields
  assert definition.input_names() == {"request", "result"}
  assert {route["input"] for route in definition.routes} == {"request", "result"}
  assert all(route["target_type"] == definition.id for route in definition.routes)


def test_running_snapshot_is_safe_before_request_fanout_arms_translator():
  node, outputs, _ = make_node()
  node.input(result(status="running", text=None, finish_reason=None))
  assert outputs == []
  request(node)
  node.input(result())
  assert len(outputs) == 1


def test_identical_replaced_request_does_not_rearm_old_context():
  node, outputs, _ = make_node()
  request(node)
  request(node, "r2")
  request(node)
  with pytest.raises(ValueError):
    node.input(result())
  assert outputs == []


def test_sdk_action_rejection_success_and_stop():
  from ei.lib.node import Reject, start
  from ei.node.cognition.output.translator import ActionTranslator

  service, _, clock = make_node()
  outputs = []
  runtime = start(
    ActionTranslator,
    settings=service.settings,
    emit=outputs.append,
    run_id="run",
    revision="revision",
    clock=clock,
  )
  try:
    with pytest.raises(Reject, match="active request"):
      runtime.input(result())
    assert runtime.ready()
    request(runtime)
    runtime.input(result())
    assert len(outputs) == 1
    runtime.input(result())
    assert len(outputs) == 1
  finally:
    runtime.stop()
  assert not runtime.ready()
  with pytest.raises(Reject):
    request(runtime, "r2")


def test_sdk_action_emitter_failure_is_not_recoverable():
  from ei.lib.node import start
  from ei.node.cognition.output.translator import ActionTranslator

  service, _, clock = make_node()

  def broken_emit(_value):
    raise ValueError("emitter failed")

  runtime = start(
    ActionTranslator,
    settings=service.settings,
    emit=broken_emit,
    run_id="run",
    revision="revision",
    clock=clock,
  )
  try:
    request(runtime)
    with pytest.raises(ValueError, match="emitter failed"):
      runtime.input(result())
    assert not runtime.ready()
    assert isinstance(runtime.failure, ValueError)
  finally:
    runtime.stop()
