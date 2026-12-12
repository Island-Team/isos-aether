"""Large compact requests through SDK, real loopback HTTP and typed commands."""

import copy
import json

import pytest

from ei.node.cognition.context.robot_event.task import parse_decision
from ei.node.cognition.model.compact import parse, render
from ei.node.cognition.model.llama import GraphInferenceSettings, LlamaInference
from tests.ei.ei.test_explicit_robot_chain import runtime
from tests.ei.ei.test_robot_control import model  # noqa: F401
from tests.ei.ei.test_robot_tasks import Chain, decision, wait_until


def connect_model(chain, port, **settings):
  chain.nodes["model"] = runtime(
    LlamaInference,
    lambda event: (
      chain.nodes["context"].input(
        {
          "port": "answer" if event["port"] == "text" else "model_result",
          "payload": event["payload"],
        }
      )
      if event["port"] in {"text", "result"}
      else None
    ),
    {"port": port, "model": "test", "input_protocol": "model_input/1", **settings},
  )


def test_large_complete_capabilities_survive_two_tasks_and_receipt_rounds(model):  # noqa: F811
  port, backend, _, _ = model
  chain = Chain(verify_effects=False)
  read = chain.read
  # The complete request exceeds the old 16KB envelope while each source snapshot remains valid.
  description = "完整能力，保持所有导航参数。" * 600

  def large_snapshot():
    value = read()
    value["capabilities"]["controls"][0]["description"] = description
    return value

  chain.host.bind(large_snapshot, lambda *_: pytest.fail("hidden hardware call"))
  backend["reply"] = lambda data: decision(
    data["request_id"],
    data["snapshot_id"],
    kind="done" if data["session"]["accepted_actions"] else "plan",
  )
  connect_model(chain, port)
  try:
    for index in (1, 2):
      chain.submit("起立" if index == 1 else "坐下", sequence=index)
      chain.nodes["context"].input(
        {"port": "start", "payload": {"request_id": f"session-{index}"}}
      )
      wait_until(
        lambda expected=index: len(chain.host.status()["task_history"]) == expected
      )
      assert chain.host.status()["state"] == "model_done", chain.host.status()
      assert not chain.host.status()["task_blocked"]
    assert len(chain.commands) == 2
    assert len(backend["requests"]) == 4
    for request in backend["requests"]:
      assert (
        parse(request["messages"][1]["content"])["capabilities"]["controls"][0][
          "description"
        ]
        == description
      )
      data = parse(request["messages"][-1]["content"])
      baseline = parse(request["messages"][-2]["content"])
      assert baseline["task_baseline"]
      assert data["observations"]
      if data["session"]["accepted_actions"]:
        assert data["last_action"]["receipt"]["ok"] is True
    assert chain.host.status()["request_bytes"] > 16000
    budget = chain.nodes["model"].node.status()["budget"]
    assert budget["context_window_tokens"] == 131072
    assert budget["available_input_tokens"] == 131072 - 1024
    assert "input_token_budget" not in budget
  finally:
    chain.close()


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
  chain = Chain(verify_effects=False)
  connect_model(chain, port, context_window_tokens=window)
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: chain.host.status()["state"] in {"model_done", "failed"})
    status = chain.nodes["model"].node.status()["budget"]
    assert status["text_tokens"] == tokens
    assert status["error"] == (None if accepted else "context_token_budget_exceeded")
    assert len(backend["requests"]) == int(accepted)
    assert not chain.commands
    assert not chain.host.status()["task_blocked"]
  finally:
    chain.close()


def test_context_has_no_independent_request_byte_limit():
  from ei.node.cognition.context.robot_event import ContextSettings

  assert "max_model_request_bytes" not in ContextSettings.model_fields
  with pytest.raises(ValueError):
    ContextSettings.model_validate({"max_model_request_bytes": 2 * 1024 * 1024})


def test_compact_records_preserve_types_strings_constraints_and_nested_proto_payloads():
  value = {
    "nullable": None,
    "$ref": "#/$defs/Foo",
    "properties": {"pose": {"enum": ["up", "down"]}},
    "values": [1, 1.5, True, False, {}, []],
    "untrusted": 'a=1\nkind="plan"\\"',
  }
  assert parse(render(value)) == value
  reply = {**decision("r", "s"), "protocol": "robot_task/2"}
  assert (
    parse_decision(render(reply), "r", "s").actions[0].payload
    == reply["actions"][0]["payload"]
  )


@pytest.mark.parametrize("change", ["duplicate", "nan", "extra", "stale", "injection"])
def test_compact_output_rejects_ambiguous_or_unbound_decisions(change):
  value = copy.deepcopy(decision("r", "s"))
  value["protocol"] = "robot_task/2"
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
  chain = Chain(verify_effects=False)
  connect_model(chain, port)
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "failed")
    assert (
      chain.nodes["model"].node.status()["budget"]["error"] == "token_count_unavailable"
    )
    assert not backend["requests"] and not chain.commands
  finally:
    chain.close()


def test_cancel_interrupts_token_count_without_completion_or_command(model):  # noqa: F811
  port, backend, entered, release = model
  backend["count_mode"] = "wait"
  chain = Chain(verify_effects=False)
  connect_model(chain, port)
  try:
    chain.submit()
    chain.start()
    assert entered.wait(1)
    key = chain.requests[0]["request_id"]
    chain.nodes["model"].input({"port": "cancel", "payload": {"request_id": key}})
    wait_until(lambda: chain.nodes["model"].node.status().get("status") == "cancelled")
    assert not backend["requests"] and not chain.commands
  finally:
    release.set()
    chain.close()


def test_window_ceiling_and_output_reservation_are_validated_at_configuration():
  assert GraphInferenceSettings().context_window_tokens == 131072
  for invalid in (
    {"context_window_tokens": 131073},
    {"context_window_tokens": 1024},
    {"input_token_budget": 65536},
  ):
    with pytest.raises(ValueError):
      GraphInferenceSettings.model_validate(invalid)
