"""Exercise exact media binding through both SDK inference nodes."""

import base64
import hashlib
import io
import json
import threading
import time
from contextlib import contextmanager

import pytest
from ei.core.system.setup import SetupDiagnostic, _validate_ei_graph
from ei.lib.clock import SYSTEM_CLOCK
from ei.lib.http import HttpCall, HttpError
from ei.lib.node import NodeContext, Reject, Runtime, compile_node
from ei.node.cognition.model.anthropic import AnthropicSettings
from ei.node.cognition.model.llama import (
  GraphInference,
  GraphInferenceSettings,
  LlamaInference,
)
from ei.node.cognition.model.openai import OpenAIInference, OpenAISettings

SOURCE = "ei/cognition/context/environment"


def test_anthropic_settings_default_to_c2_and_accept_explicit_c2():
  assert AnthropicSettings().input_protocol == "model_input/1"
  assert (
    AnthropicSettings.model_validate({"input_protocol": "model_input/1"}).input_protocol
    == "model_input/1"
  )


@pytest.mark.parametrize("protocol", ["legacy", "unsupported", None])
@pytest.mark.parametrize(
  "settings", [GraphInferenceSettings, OpenAISettings, AnthropicSettings]
)
def test_models_reject_protocols_outside_c2(settings, protocol):
  with pytest.raises(ValueError):
    settings.model_validate({"input_protocol": protocol})


def frame(sequence):
  raw = b"\xff\xd8" + bytes([sequence]) + b"\xff\xd9"
  image = {
    "sample": {
      "clock": "simulation",
      "source_time_ns": sequence,
      "sequence": sequence,
      "frame_id": "camera",
    },
    "width_px": 1,
    "height_px": 1,
    "encoding": "jpeg",
    "data": base64.b64encode(raw).decode(),
  }
  return image, {
    **image["sample"],
    "source_node": SOURCE,
    "data_sha256": hashlib.sha256(raw).hexdigest(),
  }


def text(ref, *, request_id="request"):
  return {
    "message_id": "request",
    "source_id": SOURCE,
    "source_time": "2026-11-23T00:00:00Z",
    "sequence": 1,
    "text": json.dumps(
      {
        "protocol": "model_input/1",
        "request_id": request_id,
        "image_ref": ref,
        "messages": [{"role": "user", "content": "color?"}],
      }
    ),
  }


@pytest.fixture(
  params=[LlamaInference, OpenAIInference],
  ids=["llama", "openai"],
)
def inference(request, monkeypatch):
  # These port tests use an HTTP stub and Python's monotonic clock. The
  # platform clock and real transport are covered independently.
  monkeypatch.setattr(SYSTEM_CLOCK, "monotonic", time.monotonic)
  node_type = request.param
  spec = compile_node(node_type)
  release = threading.Event()
  terminal = threading.Event()
  answer = threading.Event()
  entered = threading.Event()
  outputs, calls = [], []
  behavior = {"finish": "stop", "failure": False, "wait": False, "text": "red"}
  run = GraphInference._run

  def gated_run(self, stopped):
    while not stopped.is_set() and not release.wait(0.01):
      pass
    run(self, stopped)

  @contextmanager
  def provider(call, url, *, method, body, headers):
    calls.append((url, json.loads(body), headers))
    entered.set()
    if behavior["wait"]:
      # Simulate I/O returning a successful response after its caller cancels.
      while call.reason is None:
        threading.Event().wait(0.01)
    if call.reason == "timeout":
      raise HttpError("timeout")
    if behavior["failure"]:
      raise HttpError("connection_failed")
    response = io.BytesIO(
      json.dumps(
        {
          "model": "test-model",
          "choices": [
            {
              "finish_reason": behavior["finish"],
              "message": {"content": behavior["text"]},
            }
          ],
        }
      ).encode()
    )
    response.status = 200
    yield response

  def emit(item):
    outputs.append(item)
    if item["port"] == "info" and item["payload"]["status"] != "running":
      terminal.set()
    if item["port"] == "text":
      answer.set()

  monkeypatch.setattr(GraphInference, "_run", gated_run)
  monkeypatch.setattr(HttpCall, "open", provider)
  settings = {
    "input_protocol": "model_input/1",
    "model": "test-model",
  }
  if node_type is OpenAIInference:
    monkeypatch.setenv("TEST_MODEL_CREDENTIAL", "test-secret")
    settings["api_key_env"] = "TEST_MODEL_CREDENTIAL"
  instance = {
    "node_type": spec.id,
    "settings": settings,
    "inputs": {"image": {"node": SOURCE, "output": "image"}},
  }
  runtime = Runtime(
    node_type, spec, NodeContext(instance, "run", "0" * 64), emit
  ).start()
  try:
    yield runtime, release, terminal, answer, entered, outputs, calls, behavior
  finally:
    runtime.stop()


def send(runtime, port, payload):
  runtime.input({"port": port, "payload": payload})


def test_request_larger_than_two_mib_uses_the_shared_carrier_bound(inference):
  runtime, _release, terminal, _answer, _entered, _outputs, calls, _behavior = inference
  request = json.loads(text(None)["text"])
  request["messages"] = [{"role": "user", "content": "a" * 900000} for _ in range(3)]
  assert len(json.dumps(request).encode()) > 2 * 1024 * 1024
  send(runtime, "request", request)
  assert runtime.node._prepared["messages"] == request["messages"]
  send(runtime, "cancel", {"request_id": "request"})
  assert terminal.wait(1)
  assert not calls


def test_large_request_port_preserves_text_and_exact_image_before_dispatch(inference):
  runtime, _release, terminal, _answer, _entered, _outputs, calls, _behavior = inference
  image, ref = frame(1)
  send(runtime, "image", image)
  request = json.loads(text(ref)["text"])
  content = "保留完整能力与必要观测。" * 10000
  request["messages"][0]["content"] = content
  send(runtime, "request", request)
  prepared = runtime.node._prepared
  assert prepared["messages"][0]["content"][0]["text"] == content
  assert prepared["messages"][0]["content"][1]["image_url"]["url"].endswith(
    image["data"]
  )
  send(runtime, "image", frame(2)[0])
  assert prepared == runtime.node._prepared
  send(runtime, "cancel", {"request_id": "request"})
  assert terminal.wait(1)
  assert not calls


def test_request_binds_image_before_background_work(inference):
  runtime, release, terminal, answer, _, outputs, calls, _ = inference
  a, ref = frame(1)
  b, _ = frame(2)
  send(runtime, "image", a)
  send(runtime, "text", text(ref))
  send(runtime, "image", b)
  release.set()
  assert terminal.wait(2) and answer.wait(2)
  runtime.stop()
  [(url, body, headers)] = calls
  part = body["messages"][0]["content"][1]
  assert url.endswith("/v1/chat/completions")
  assert part["image_url"]["url"].endswith(a["data"])
  assert "image_ref" not in body
  assert {
    item["payload"]["request_id"]
    for item in outputs
    if item["port"] in {"info", "result"}
  } == {
    "request",
  }
  if isinstance(runtime.node, OpenAIInference):
    assert "chat_template_kwargs" not in body
    assert headers["Authorization"] == "Bearer test-secret"
  elif isinstance(runtime.node, LlamaInference):
    assert body["chat_template_kwargs"] == {"enable_thinking": False}


@pytest.mark.parametrize(
  "field", ["source_node", "sequence", "data_sha256", "request_id"]
)
def test_mismatched_identity_rejects_at_text_port(inference, field):
  runtime, _, _, _, _, outputs, calls, _ = inference
  image, ref = frame(1)
  send(runtime, "image", image)
  if field == "request_id":
    value = text(ref, request_id="other")
  else:
    ref[field] = {"source_node": "other", "sequence": 2, "data_sha256": "0" * 64}[field]
    value = text(ref)
  with pytest.raises(Reject, match="invalid model_input"):
    send(runtime, "text", value)
  assert not outputs and not calls


def test_referenced_frame_must_arrive_before_request(inference):
  runtime, release, terminal, answer, _, outputs, calls, _ = inference
  image, ref = frame(1)
  with pytest.raises(Reject, match="invalid model_input"):
    send(runtime, "text", text(ref))
  assert not outputs and not calls
  send(runtime, "image", image)
  send(runtime, "text", text(ref))
  release.set()
  assert terminal.wait(2) and answer.wait(2)
  assert len(calls) == 1


def test_text_only_uses_no_cached_image_and_ignores_wrong_result(inference):
  runtime, release, terminal, answer, _, outputs, calls, _ = inference
  send(runtime, "image", frame(1)[0])
  send(runtime, "text", text(None))
  rogue = {
    "request_id": "request",
    "run_id": "run",
    "revision": "0" * 64,
    "status": "completed",
    "text": "wrong",
    "finish_reason": "stop",
  }
  for wrong in ({"request_id": "other"}, {"run_id": "other"}, {"revision": "1" * 64}):
    runtime.node._receive({"payload": {**rogue, **wrong}})
  assert not outputs
  release.set()
  assert terminal.wait(2) and answer.wait(2)
  assert calls[0][1]["messages"] == [{"role": "user", "content": "color?"}]


@pytest.mark.parametrize("status", ["incomplete", "failed", "timeout", "cancelled"])
def test_only_completed_response_publishes_text(inference, status):
  runtime, release, terminal, _, entered, outputs, _, behavior = inference
  if status == "incomplete":
    behavior["finish"] = "length"
  elif status == "failed":
    behavior["failure"] = True
  else:
    behavior["wait"] = True
    # Set a short deadline before the request starts.
    runtime.node._service.settings.timeout_seconds = 0.5
  send(runtime, "text", text(None))
  release.set()
  assert entered.wait(2)
  if status == "cancelled":
    send(runtime, "cancel", {"request_id": "request"})
  assert terminal.wait(2)
  runtime.stop()
  assert [item["payload"]["status"] for item in outputs if item["port"] == "result"][
    -1
  ] == status
  assert all(item["port"] != "text" for item in outputs)


def test_cancel_pending_request_without_calling_backend(inference):
  runtime, release, terminal, answer, _, outputs, calls, _ = inference
  send(runtime, "text", text(None))
  send(runtime, "cancel", {"request_id": "request"})
  assert terminal.is_set()
  assert [(item["port"], item["payload"]["status"]) for item in outputs] == [
    ("result", "cancelled"),
    ("info", "cancelled"),
  ]
  assert not calls

  next_request = text(None, request_id="next")
  next_request["message_id"] = "next"
  send(runtime, "text", next_request)
  release.set()
  assert answer.wait(2)
  assert len(calls) == 1
  assert outputs[-1]["payload"]["message_id"] == "next"


def test_cancel_for_other_request_leaves_active_request_running(inference):
  runtime, release, terminal, _, entered, outputs, calls, behavior = inference
  behavior["wait"] = True
  send(runtime, "text", text(None))
  release.set()
  assert entered.wait(2)
  with pytest.raises(Reject, match="cancel request ID"):
    send(runtime, "cancel", {"request_id": "old-request"})
  assert not terminal.is_set()
  send(runtime, "cancel", {"request_id": "request"})
  assert terminal.wait(2)
  assert len(calls) == 1
  assert [
    item["payload"]["status"] for item in outputs if item["port"] == "result"
  ] == ["running", "cancelled"]
  behavior["wait"] = False
  next_request = text(None, request_id="next")
  next_request["message_id"] = "next"
  deadline = time.monotonic() + 2
  while True:
    try:
      send(runtime, "text", next_request)
      break
    except Reject as error:
      assert "busy" in str(error) and time.monotonic() < deadline
      time.sleep(0.01)
  assert inference[3].wait(2)
  assert len(calls) == 2
  assert outputs[-1]["payload"]["message_id"] == "next"


def test_stop_fences_late_response(inference):
  runtime, release, _, _, entered, outputs, _, behavior = inference
  behavior["wait"] = True
  send(runtime, "text", text(None))
  release.set()
  assert entered.wait(2)
  runtime.stop()
  assert all(
    item["port"] != "text" and item["payload"]["status"] != "completed"
    for item in outputs
  )


@pytest.mark.parametrize(
  "provider, settings, source_count, error",
  [
    ("llama", {"input_protocol": "model_input/1"}, 2, "single declared image producer"),
    ("openai", {}, 2, "single declared image producer"),
    ("openai", {"modalities": "text"}, 1, "text-only inference"),
    ("openai", {"modalities": "text"}, 0, None),
    ("openai", {}, 1, None),
    ("llama", {}, 2, "single declared image producer"),
    ("llama", {}, 1, None),
  ],
)
def test_graph_setup_checks_image_binding(provider, settings, source_count, error):
  sources = [
    {"node": f"{SOURCE}-{index}", "output": "image"} for index in range(source_count)
  ]
  inference = {
    "node_type": f"ei.cognition.model.{provider}@v0.2",
    "settings": settings,
    "inputs": {"image": {"sources": sources}} if sources else {},
  }
  graph = {
    "version": "0.2.1",
    "cores": {
      "ei": {
        "layers": {"cognition": {"groups": {"model": {"nodes": {"infer": inference}}}}}
      }
    },
  }
  if error is None:
    _validate_ei_graph(graph, validate_edges=False)
    return
  with pytest.raises(SetupDiagnostic, match=error) as raised:
    _validate_ei_graph(graph, validate_edges=False)
  assert raised.value.path.endswith("/nodes/infer/inputs/image")
  assert raised.value.code == "invalid_node_input"


def test_output_over_byte_budget_reports_failure_without_answer(inference):
  runtime, release, terminal, _, _, outputs, _, behavior = inference
  runtime.node._service._max_text_bytes = 4
  behavior["text"] = "彩图"  # Two characters, six UTF-8 bytes.
  send(runtime, "text", text(None))
  release.set()
  assert terminal.wait(2)
  runtime.stop()
  for port in ("result", "info"):
    snapshots = [item["payload"] for item in outputs if item["port"] == port]
    assert [item["status"] for item in snapshots] == ["running", "failed"]
    assert snapshots[-1]["request_id"] == "request"
    assert snapshots[-1]["error_code"] == "response_too_large"
    assert "text" not in snapshots[-1]
  assert all(item["port"] != "text" for item in outputs)


@pytest.mark.parametrize("characters", [6000, 16385])
def test_default_text_budget_follows_the_graph_payload(inference, characters):
  runtime, release, terminal, answer, _, outputs, _, behavior = inference
  behavior["text"] = "界" * characters
  send(runtime, "text", text(None))
  release.set()
  assert terminal.wait(2)
  if characters == 6000:
    assert answer.wait(2)
    assert (
      next(item for item in outputs if item["port"] == "text")["payload"]["text"]
      == behavior["text"]
    )
  else:
    runtime.stop()
    terminal_result = [item["payload"] for item in outputs if item["port"] == "result"][
      -1
    ]
    assert terminal_result["status"] == "failed"
    assert terminal_result["error_code"] == "response_too_large"
    assert not any(item["port"] in {"text", "speech"} for item in outputs)
