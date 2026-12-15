"""Large compact requests through SDK, real loopback HTTP and typed commands."""

import copy
import json

import pytest
from ei.node.cognition.model.compact import parse, render
from ei.node.cognition.model.decision import parse_decision
from ei.node.cognition.model.llama import GraphInferenceSettings, LlamaInference
from tests.ei.ei.system2_fixtures import (
  decision,
  model,  # noqa: F401
  runtime,
  wait_until,
)


def connect_model(port, **settings):
  node = runtime(
    LlamaInference, lambda _: None, {"port": port, "model": "test", **settings}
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


@pytest.mark.parametrize(
  "tokens,window,accepted",
  [
    (65537, 131072, True),
    (100000, 131072, True),
    (130048, 131072, True),
    (130049, 131072, False),
    (131072, 131072, False),
    (64512, 65536, True),
    (64513, 65536, False),
  ],
)
def test_actual_backend_token_count_and_output_reservation(
  model,  # noqa: F811
  tokens,
  window,
  accepted,
):
  port, backend, _, _ = model
  backend["input_tokens"] = tokens
  backend["reply"] = lambda data: decision(
    data["request_id"], data["snapshot_id"], kind="done"
  )
  node = connect_model(port, context_window_tokens=window)
  try:
    wait_until(lambda: node.node.status().get("status") in {"completed", "failed"})
    status = node.node.status()["budget"]
    assert status["text_tokens"] == tokens
    assert status["error"] == (None if accepted else "context_token_budget_exceeded")
    assert len(backend["requests"]) == int(accepted)
    if accepted:
      assert len(backend["requests"][0]["messages"][0]["content"].encode()) > 16000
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
  reply = {**decision("r", "s"), "protocol": "robot_task/3"}
  assert (
    parse_decision(render(reply), "r", "s").steps[0].actions[0].payload
    == reply["steps"][0]["actions"][0]["payload"]
  )


@pytest.mark.parametrize("change", ["duplicate", "nan", "extra", "stale", "injection"])
def test_compact_output_rejects_ambiguous_or_unbound_decisions(change):
  value = copy.deepcopy(decision("r", "s"))
  value["protocol"] = "robot_task/3"
  text = render(value)
  if change == "duplicate":
    text += '\nkind="done"'
  elif change == "nan":
    text = text.replace("0.1", "NaN")
  elif change == "extra":
    text += '\nauthority="bypass"'
  elif change == "stale":
    text = text.replace('snapshot_id="s"', 'snapshot_id="old"')
  else:
    text += '\n__import__("os")'
  with pytest.raises(ValueError):
    parse_decision(text, "r", "s")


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


def test_missing_backend_tokenizer_never_falls_back_to_character_estimation(model):  # noqa: F811
  port, backend, _, _ = model
  backend["count_mode"] = "invalid"
  node = connect_model(port)
  try:
    wait_until(lambda: node.node.status().get("status") == "failed")
    assert node.node.status()["budget"]["error"] == "token_count_unavailable"
    assert not backend["requests"]
  finally:
    node.stop()


def test_cancel_interrupts_token_count_without_completion_or_command(model):  # noqa: F811
  port, backend, entered, release = model
  backend["count_mode"] = "wait"
  node = connect_model(port)
  try:
    assert entered.wait(1)
    key = "q"
    node.input({"port": "cancel", "payload": {"request_id": key}})
    wait_until(lambda: node.node.status().get("status") == "cancelled")
    assert not backend["requests"]
  finally:
    release.set()
    node.stop()


def test_window_ceiling_and_output_reservation_are_validated_at_configuration():
  assert GraphInferenceSettings().context_window_tokens == 131072
  for invalid in (
    {"context_window_tokens": 131073},
    {"context_window_tokens": 1024},
    {"input_token_budget": 65536},
  ):
    with pytest.raises(ValueError):
      GraphInferenceSettings.model_validate(invalid)
