"""Large compact requests through SDK, real loopback HTTP and typed commands."""

import json

import pytest

from ei.node.cognition.model.compact import parse, render
from ei.node.cognition.model.openai import OpenAIInference, OpenAISettings
from tests.ei.ei.system2_fixtures import (
  model,  # noqa: F401
  runtime,
  wait_until,
)


def connect_model(port, **settings):
  node = runtime(
    OpenAIInference,
    lambda _: None,
    {"base_url": f"http://127.0.0.1:{port}/v1", "model": "test", **settings},
  )
  node.input(
    {
      "port": "request",
      "payload": {
        "protocol": "model_input/1",
        "request_id": "q",
        "image_ref": None,
        "messages": [
          {
            "role": "user",
            "content": render(
              {
                "request_id": "q",
                "snapshot_id": "s",
                "description": "完整能力，保持所有导航参数。" * 600,
              }
            ),
          }
        ],
      },
    }
  )
  return node


def test_large_compact_request_uses_provider_context_admission(model):  # noqa: F811
  port, backend, _, _ = model
  backend["reply"] = lambda _: "display('done')"
  node = connect_model(port, max_tokens=1024)
  try:
    wait_until(lambda: node.node.status().get("status") == "completed")
    (request,) = backend["requests"]
    assert len(request["messages"][0]["content"].encode()) > 16000
    assert request["max_completion_tokens"] == 1024
  finally:
    node.stop()


def test_context_has_no_independent_request_byte_limit():
  from ei.node.cognition.context.environment import EnvironmentSettings

  assert "max_model_request_bytes" not in EnvironmentSettings.model_fields
  with pytest.raises(ValueError):
    EnvironmentSettings.model_validate({"max_model_request_bytes": 2 * 1024 * 1024})


def test_compact_records_preserve_types_strings_constraints_and_nested_proto_payloads():
  value = {
    "nullable": None,
    "$ref": "#/$defs/Foo",
    "properties": {"pose": {"enum": ["up", "down"]}},
    "values": [1, 1.5, True, False, {}, []],
    "untrusted": 'a=1\nkind="plan"\\"',
  }
  assert parse(render(value)) == value


def test_compact_input_is_smaller_than_json_without_removing_information():
  value = {
    "capabilities": {
      "controls": [
        {
          "id": "robot",
          "schema": {
            "type": "object",
            "properties": {"pose": {"enum": ["up", "down"]}},
            "additionalProperties": False,
          },
        }
      ]
    }
  }
  compact = render(value)
  assert parse(compact) == value
  assert len(compact.encode()) < len(json.dumps(value, separators=(",", ":")).encode())


def test_cancel_interrupts_pending_completion(model):  # noqa: F811
  port, backend, entered, release = model
  backend["mode"] = "wait"
  backend["reply"] = lambda _: "late"
  node = connect_model(port)
  try:
    assert entered.wait(1)
    key = "q"
    node.input({"port": "cancel", "payload": {"request_id": key}})
    wait_until(lambda: node.node.status().get("status") == "cancelled")
    assert len(backend["requests"]) == 1
  finally:
    release.set()
    node.stop()


def test_openai_rejects_local_context_budget_settings():
  for field in ("context_window_tokens", "input_token_budget", "image_token_reserve"):
    with pytest.raises(ValueError):
      OpenAISettings.model_validate({field: 1024})
