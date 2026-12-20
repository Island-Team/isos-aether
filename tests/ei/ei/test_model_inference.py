"""Inference admission, HTTP failures, lifecycle and run-fenced owner integration."""

from __future__ import annotations

import base64
import hashlib
import json
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pytest
from pydantic import ValidationError

from ei.core.system.owner_service import _Handler, _OwnerServer
from ei.core.system.setup import SetupDiagnostic, _setup_reply, _validate_ei_graph
from ei.lib.node import NodeContext, Reject, Runtime, compile_node
from ei.node.cognition.model.infer import NODE_TYPE
from ei.node.cognition.model.infer.runtime import InferenceNode
from ei.node.cognition.model.openai import OpenAIInference, OpenAISettings


@pytest.fixture
def backend():
  calls = []
  entered, release = threading.Event(), threading.Event()
  state = {"mode": "ok"}

  class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
      calls.append((self.path, None))
      models = [
        {"id": "test-model", "status": {"value": "loaded"}},
        {"id": "unused", "status": {"value": "unloaded"}},
      ]
      if state["mode"] == "ambiguous":
        models.append({"id": "another-model"})
      if state["mode"] == "empty":
        models = []
      raw = json.dumps({"data": models}).encode()
      self.send_response(200)
      self.send_header("Content-Length", str(len(raw)))
      self.end_headers()
      self.wfile.write(raw)

    def do_POST(self):
      calls.append(
        (
          self.path,
          json.loads(self.rfile.read(int(self.headers["Content-Length"]))),
        )
      )
      state["authorization"] = self.headers.get("Authorization")
      entered.set()
      if state["mode"] == "wait":
        release.wait(3)
      body = {
        "model": "test-model",
        "choices": [
          {
            "message": {
              "content": "19",
              "reasoning_content": "provider-private",
            },
            "finish_reason": "stop",
          }
        ],
        "usage": {
          "prompt_tokens": 12,
          "completion_tokens": 8,
          "total_tokens": 20,
        },
      }
      if state["mode"] == "length":
        body["choices"][0]["finish_reason"] = "length"
        body["choices"][0]["message"]["content"] = ""
      if state["mode"] == "wrong-model":
        body["model"] = "other-model"
      if state["mode"] == "invalid":
        body = {"choices": [None]}
      raw = json.dumps(body).encode()
      if state["mode"] == "oversize":
        raw = b"x" * (1024 * 1024 + 1)
      if state["mode"] == "large-result":
        body["choices"][0]["message"]["content"] = "x" * 65536
        raw = json.dumps(body).encode()
      streaming = state["mode"] in {
        "stream",
        "truncated-stream",
        "oversized-stream",
      }
      if streaming:
        chunks = [
          {
            "model": "test-model-2026-01-01",
            "choices": [
              {
                "index": 0,
                "delta": {
                  "content": fragment,
                  "reasoning_content": "private",
                },
                "finish_reason": finish,
              }
            ],
          }
          for fragment, finish in [("1", None), ("9", "stop")]
        ]
        if state["mode"] == "oversized-stream":
          chunks[0]["choices"][0]["delta"]["content"] = "x" * 65537
        chunks.append({"choices": [], "usage": body["usage"]})
        raw = b"".join(
          b"data: " + json.dumps(chunk).encode() + b"\n\n" for chunk in chunks
        )
        if state["mode"] != "truncated-stream":
          raw += b"data: [DONE]\n\n"
      self.send_response(503 if state["mode"] == "http-error" else 200)
      self.send_header(
        "Content-Type", "text/event-stream" if streaming else "application/json"
      )
      self.send_header("Content-Length", str(len(raw)))
      self.send_header("Connection", "close")
      self.end_headers()
      try:
        self.wfile.write(raw)
      except (BrokenPipeError, ConnectionResetError):
        pass

    def log_message(self, *args):
      pass

  server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
  thread = threading.Thread(target=server.serve_forever, daemon=True)
  thread.start()
  yield server.server_port, calls, state, entered, release
  release.set()
  server.shutdown()
  server.server_close()
  thread.join()


@pytest.fixture
def openai_node(backend, monkeypatch):
  monkeypatch.setenv("TEST_OPENAI_API_KEY", "fixture-secret")
  outputs = []
  terminal = threading.Event()
  spec = compile_node(OpenAIInference)

  def build(**settings):
    def emit(event):
      outputs.append(event)
      if event["port"] == "info" and event["payload"]["status"] != "running":
        terminal.set()

    instance = {
      "node_type": spec.id,
      "settings": {
        "base_url": f"http://localhost:{backend[0]}/gateway/v1/",
        "api_key_env": "TEST_OPENAI_API_KEY",
        "model": "test-model",
        **settings,
      },
      "inputs": {
        "image": {"node": "ei/cognition/context/environment", "output": "image"}
      },
    }
    return Runtime(
      OpenAIInference, spec, NodeContext(instance, "run", "a" * 64), emit
    ).start()

  return build, outputs, terminal


def model_input(key="openai-1", image_ref=None):
  return {
    "port": "request",
    "payload": {
      "protocol": "model_input/1",
      "request_id": key,
      "image_ref": image_ref,
      "messages": [{"role": "user", "content": "What is the answer?"}],
    },
  }


@pytest.mark.parametrize(
  "mode,status",
  [
    ("stream", "completed"),
    ("truncated-stream", "failed"),
    ("oversized-stream", "failed"),
  ],
)
def test_openai_request_uses_configured_base_and_streams_final_result(
  backend, openai_node, mode, status
):
  build, outputs, terminal = openai_node
  backend[2]["mode"] = mode
  with_runtime = build(
    stream=True,
    reasoning_options=["quick", "deep / extended"],
    reasoning_effort="deep / extended",
    max_tokens=512,
    request_limit=1,
  )
  try:
    with_runtime.input(model_input())
    assert terminal.wait(2)
    terminal_info = [item["payload"] for item in outputs if item["port"] == "info"][-1]
    assert terminal_info["status"] == status
    if status == "completed":
      assert terminal_info["model"] == "test-model-2026-01-01"
      assert terminal_info["usage"]["total_tokens"] == 20
      assert [
        item["payload"]["text"]
        for item in outputs
        if item["port"] == "result" and item["payload"]["status"] == "completed"
      ] == ["19"]
    else:
      assert terminal_info["error_code"] == (
        "response_too_large" if mode == "oversized-stream" else "invalid_response"
      )
    with pytest.raises(Reject, match="request limit reached"):
      with_runtime.input(model_input("openai-2"))
    [(path, request)] = backend[1]
    assert path == "/gateway/v1/chat/completions"
    assert backend[2]["authorization"] == "Bearer fixture-secret"
    assert request == {
      "model": "test-model",
      "messages": model_input()["payload"]["messages"],
      "stream": True,
      "stream_options": {"include_usage": True},
      "max_completion_tokens": 512,
      "reasoning_effort": "deep / extended",
      "temperature": 1.0,
    }
  finally:
    with_runtime.stop()


def test_openai_sends_bound_image_above_legacy_caps_with_provider_defaults(
  backend, openai_node
):
  build, outputs, terminal = openai_node
  raw = b"\xff\xd8" + b"x" * (5 * 1024 * 1024) + b"\xff\xd9"
  data = base64.b64encode(raw).decode()
  sample = {
    "clock": "simulation",
    "source_time_ns": 1,
    "sequence": 1,
    "frame_id": "camera",
  }
  runtime = build()
  try:
    assert runtime.node.settings.http_limits().timeout_seconds is None
    runtime.admit(
      {
        "port": "image",
        "payload": {
          "sample": sample,
          "width_px": 1,
          "height_px": 1,
          "encoding": "jpeg",
          "data": data,
        },
      }
    )
    deadline = time.monotonic() + 3
    while runtime.node._image is None:
      assert time.monotonic() < deadline
      time.sleep(0.01)
    runtime.input(
      model_input(
        image_ref={
          **sample,
          "source_node": "ei/cognition/context/environment",
          "data_sha256": hashlib.sha256(raw).hexdigest(),
        }
      )
    )
    assert terminal.wait(4)
    assert [item["payload"]["status"] for item in outputs if item["port"] == "info"][
      -1
    ] == "completed"
    [(path, request)] = backend[1]
    assert path == "/gateway/v1/chat/completions"
    assert (
      request["messages"][0]["content"][1]["image_url"]["url"]
      == "data:image/jpeg;base64," + data
    )
    trace = runtime.node.model_request_snapshot("openai-1")
    assert trace == {
      "request_id": "openai-1",
      "truncated": False,
      "messages": [
        {
          "role": "user",
          "parts": [
            {"type": "text", "text": "What is the answer?"},
            {"type": "image"},
          ],
        }
      ],
    }
    assert runtime.node.model_request_snapshot("other-request") is None
    assert request["stream"] is False
    assert (
      not {"max_tokens", "max_completion_tokens", "reasoning_effort"} & request.keys()
    )
  finally:
    runtime.stop()


@pytest.mark.parametrize("timeout", [0.0, 0.2])
def test_openai_stop_or_request_deadline_interrupts_pending_http(
  backend, openai_node, timeout
):
  build, outputs, terminal = openai_node
  backend[2]["mode"] = "wait"
  runtime = build(timeout_seconds=timeout)
  try:
    runtime.input(model_input())
    assert backend[3].wait(1)
    if timeout:
      assert terminal.wait(1)
      assert [item["payload"]["status"] for item in outputs if item["port"] == "info"][
        -1
      ] == "timeout"
  finally:
    runtime.stop()
  assert all(item["payload"].get("status") != "completed" for item in outputs)


@pytest.mark.parametrize(
  "url",
  [
    "http://remote.example/v1",
    "https://key@remote.example/v1",
    "https://remote.example/v1?key=secret",
  ],
)
def test_openai_rejects_insecure_credential_endpoints(url):
  with pytest.raises(ValidationError):
    OpenAISettings(base_url=url, api_key_env="TEST_OPENAI_API_KEY")


def test_openai_selected_effort_must_be_in_available_options():
  with pytest.raises(ValidationError, match="selected reasoning effort"):
    OpenAISettings(reasoning_options=["quick"], reasoning_effort="deep")
  assert OpenAISettings().temperature == 1.0


def test_openai_saved_credential_is_bound_to_the_exact_base_url(tmp_path, monkeypatch):
  credential = "f" * 32
  tmp_path.chmod(0o700)
  path = tmp_path / credential
  base = "https://provider.example/v1"
  path.write_text(json.dumps({"base_url": base, "api_key": "fixture-key"}))
  path.chmod(0o600)
  monkeypatch.setenv("ISOS_EI_MODEL_CREDENTIAL_DIR", str(tmp_path))
  spec = compile_node(OpenAIInference)

  def launch(base_url):
    instance = {
      "node_type": spec.id,
      "settings": {"base_url": base_url, "api_key_ref": credential},
    }
    return Runtime(
      OpenAIInference,
      spec,
      NodeContext(instance, "run", "a" * 64),
      lambda _: None,
    ).start()

  runtime = launch(base + "/")
  try:
    assert runtime.node.settings.api_key.get_secret_value() == "fixture-key"
  finally:
    runtime.stop()
  with pytest.raises(ValueError, match="unavailable for this base URL"):
    launch("https://other.example/v1")


@pytest.mark.parametrize("key", ["", 'fixture-#="key'])
def test_private_openai_connection_resolves_url_and_key_from_dotenv(
  tmp_path, monkeypatch, key
):
  reference = "e" * 32
  tmp_path.chmod(0o700)
  path = tmp_path / f".env.{reference}"
  base = "https://provider.example/private/v1"
  path.write_text(
    f"OPENAI_BASE_URL={json.dumps(base)}\nOPENAI_API_KEY={json.dumps(key)}\n"
  )
  path.chmod(0o600)
  monkeypatch.setenv("ISOS_EI_MODEL_CREDENTIAL_DIR", str(tmp_path))
  instance = {"settings": {"api_key_ref": reference}}
  with_runtime = Runtime(
    OpenAIInference,
    compile_node(OpenAIInference),
    NodeContext(instance, "run", "a" * 64),
    lambda _: None,
  ).start()
  try:
    assert with_runtime.node.settings.base_url == base
    assert with_runtime.node.settings.api_key.get_secret_value() == key
  finally:
    with_runtime.stop()


@pytest.mark.parametrize("legacy", [False, True])
def test_named_openai_connection_resolves_once_per_run_and_stays_out_of_graph(
  tmp_path, monkeypatch, backend, legacy
):
  tmp_path.chmod(0o700)
  path = tmp_path / (".env.profile.demo" if legacy else ".env.demo")
  base = f"http://127.0.0.1:{backend[0]}/gateway/v1"
  monkeypatch.setenv(
    "ISOS_EI_MODEL_CREDENTIAL_DIR" if legacy else "ISOS_PRIVATE_SETTINGS_DIR",
    str(tmp_path),
  )
  spec = compile_node(OpenAIInference)
  selector = "connection_profile" if legacy else "private_profile"
  instance = {"node_type": spec.id, "settings": {selector: "demo"}}

  def write(key, model):
    fields = {"base_url": base, "api_key": key, "model": model}
    path.write_text(
      "".join(
        f"{('OPENAI_' + name.upper()) if legacy else name}={json.dumps(value, ensure_ascii=False)}\n"
        for name, value in fields.items()
      )
    )
    path.chmod(0o600)

  def launch():
    terminal = threading.Event()

    def emit(event):
      if event["port"] == "info" and event["payload"]["status"] != "running":
        terminal.set()

    runtime = Runtime(
      OpenAIInference, spec, NodeContext(instance, "run", "a" * 64), emit
    ).start()
    return runtime, terminal

  diagnostic = (
    "local model connection profile" if legacy else "private settings profile"
  )
  with pytest.raises(ValueError, match=diagnostic):
    launch()
  write("fixture-key", "test-model")
  runtime, terminal = launch()
  try:
    write("replacement-key", "another\u2028model")
    runtime.input(model_input("profile-first"))
    assert terminal.wait(2)
    [(request_path, body)] = backend[1]
    assert request_path == "/gateway/v1/chat/completions"
    assert body["model"] == "test-model"
    assert backend[2]["authorization"] == "Bearer fixture-key"
    assert runtime.node.settings.model == "test-model"
    assert instance["settings"] == {selector: "demo"}
  finally:
    runtime.stop()
    assert not runtime.ready()
  next_runtime, _ = launch()
  try:
    assert next_runtime.node.settings.base_url == base
    assert next_runtime.node.settings.api_key.get_secret_value() == "replacement-key"
    assert next_runtime.node._service.settings.model == "another\u2028model"
  finally:
    next_runtime.stop()
    assert not next_runtime.ready()
  path.chmod(0o644)
  with pytest.raises(ValueError, match=diagnostic):
    launch()


@pytest.mark.parametrize(
  "settings",
  [
    {"connection_profile": "../private"},
    {"connection_profile": "demo", "model": "explicit"},
    {"connection_profile": "demo", "api_key_env": "KEY"},
    {"connection_profile": "demo", "base_url": "https://other.example/v1"},
  ],
)
def test_named_connection_rejects_invalid_name_and_conflicting_sources(settings):
  with pytest.raises(ValidationError):
    OpenAISettings(**settings)


def test_builtin_private_profile_preserves_model_specific_execution_defaults(
  tmp_path, monkeypatch
):
  from ei.core.system.builtins import create, definitions
  from ei.node.cognition.model.openai import IMAGE_QUEUE_BYTES

  tmp_path.chmod(0o700)
  path = tmp_path / ".env.local"
  path.write_text('base_url="http://127.0.0.1:8080/v1"\nmodel=null\napi_key=""\n')
  path.chmod(0o600)
  monkeypatch.setenv("ISOS_PRIVATE_SETTINGS_DIR", str(tmp_path))
  identifier = "ei.cognition.model.openai@v0.2"
  authored = {"private_profile": "local", "execution": {"queue_capacity": 8}}
  runtime = create(
    definitions()[identifier],
    NodeContext({"node_type": identifier, "settings": authored}, "run", "a" * 64),
    lambda _: None,
  )
  try:
    assert runtime.execution.queue_capacity == 8
    assert runtime.execution.queue_bytes == IMAGE_QUEUE_BYTES
    assert runtime.context.instance["settings"] == authored
    assert runtime.node.settings.model is None
  finally:
    runtime.stop()


@pytest.mark.parametrize("name", ["infer", "llama", "anthropic"])
def test_inference_nodes_share_private_endpoint_settings(
  tmp_path, monkeypatch, backend, name
):
  from ei.node.cognition.model.anthropic import AnthropicInference
  from ei.node.cognition.model.infer import ModelInference
  from ei.node.cognition.model.infer.client import LlamaClient
  from ei.node.cognition.model.llama import LlamaInference

  node_class = {
    "infer": ModelInference,
    "llama": LlamaInference,
    "anthropic": AnthropicInference,
  }[name]
  spec = compile_node(node_class)
  fields = {
    item["name"] for item in spec.catalog()["settings_fields"] if item.get("private")
  }
  assert fields == {"address", "port", "model"}
  tmp_path.chmod(0o700)
  profile = tmp_path / ".env.local"
  profile.write_text(f'address="127.0.0.1"\nport={backend[0]}\nmodel="test-model"\n')
  profile.chmod(0o600)
  monkeypatch.setenv("ISOS_PRIVATE_SETTINGS_DIR", str(tmp_path))
  # The fixture is a real HTTP completion server. Its tokenizer surface is
  # mocked independently for the budgeted graph node.
  monkeypatch.setattr(LlamaClient, "count_prompt", lambda *_: 1)
  settings = {"private_profile": "local"}
  terminal = threading.Event()
  outputs = []

  def emit(event):
    outputs.append(event)
    if event["port"] == "info" and event["payload"]["status"] != "running":
      terminal.set()

  runtime = Runtime(
    node_class,
    spec,
    NodeContext({"node_type": spec.id, "settings": settings}, "run", "a" * 64),
    emit,
  ).start()
  try:
    assert runtime.node.settings.address == "127.0.0.1"
    assert runtime.node.settings.port == backend[0]
    assert runtime.node.settings.model == "test-model"
    if name == "infer":
      submit(runtime)
    else:
      runtime.input(model_input())
    assert terminal.wait(4)
    result = [item["payload"] for item in outputs if item["port"] == "info"][-1]
    if name == "anthropic":
      assert result["status"] == "failed"
      assert result["error_code"] == "backend_unavailable"
      assert not backend[1]
    else:
      assert result["status"] == "completed"
      [(path, body)] = backend[1]
      assert path == "/v1/chat/completions"
      assert body["model"] == "test-model"
    assert settings == {"private_profile": "local"}
  finally:
    runtime.stop()


def make_node(backend, **settings):
  outputs = []
  node = InferenceNode(
    {"model": "test-model", "port": backend[0], **settings},
    outputs.append,
    "run-1",
    "a" * 64,
  )
  return node, outputs


def submit(node, key="q1", **fields):
  node.input(
    {
      "port": "request",
      "payload": {
        "request_id": key,
        "messages": [{"role": "user", "content": "17+8-6?"}],
        **fields,
      },
    }
  )


def poll(node, outputs, key="q1"):
  deadline = time.monotonic() + 4
  while time.monotonic() < deadline:
    node.input({"port": "poll", "payload": {"request_id": key}})
    result = outputs[-1]["payload"]
    if result["status"] != "running":
      return result
    time.sleep(0.005)
  raise AssertionError("inference did not settle")


def graph(settings):
  return {
    "version": "0.2.1",
    "cores": {
      "ei": {
        "layers": {
          "cognition": {
            "groups": {
              "model": {
                "nodes": {
                  "infer": {
                    "node_type": NODE_TYPE,
                    "settings": settings,
                  }
                }
              }
            }
          }
        }
      }
    },
  }


@pytest.mark.parametrize(
  "settings,thinking", [({}, False), ({"enable_thinking": True}, True)]
)
def test_success_duplicate_identity_and_wire_mapping(backend, settings, thinking):
  node, outputs = make_node(backend, **settings, max_tokens=256)
  try:
    submit(node)
    result = poll(node, outputs)
    assert result["status"] == "completed" and result["text"] == "19"
    assert result["run_id"] == "run-1" and result["revision"] == "a" * 64
    assert result["usage"]["total_tokens"] == 20
    assert "provider-private" not in json.dumps(outputs)
    submit(node)
    assert len(backend[1]) == 1
    path, body = backend[1][0]
    assert path == "/v1/chat/completions"
    assert body["chat_template_kwargs"] == {"enable_thinking": thinking}
    assert body["max_tokens"] == 256 and body["stream"] is False
    with pytest.raises(ValueError, match="conflict"):
      submit(node, messages=[{"role": "user", "content": "different"}])
    assert len(backend[1]) == 1
  finally:
    node.stop()


@pytest.mark.parametrize(
  "mode,status,error",
  [
    ("http-error", "failed", "backend_http_error"),
    ("invalid", "failed", "invalid_response"),
    ("wrong-model", "failed", "invalid_response"),
    ("oversize", "failed", "response_too_large"),
    ("large-result", "failed", "response_too_large"),
    ("length", "incomplete", None),
  ],
)
def test_backend_failure_and_incomplete_are_not_success(backend, mode, status, error):
  backend[2]["mode"] = mode
  node, outputs = make_node(backend)
  try:
    submit(node)
    result = poll(node, outputs)
    assert result["status"] == status
    assert result.get("error_code") == error
  finally:
    node.stop()


@pytest.mark.parametrize(
  "action,status",
  [("cancel", "cancelled"), ("timeout", "timeout"), ("stop", "cancelled")],
)
def test_pending_request_cancellation_timeout_and_stop(backend, action, status):
  backend[2]["mode"] = "wait"
  node, outputs = make_node(
    backend, timeout_seconds=0.15 if action == "timeout" else 5.0
  )
  try:
    started = time.monotonic()
    submit(node)
    assert backend[3].wait(1)
    with pytest.raises(ValueError, match="busy"):
      submit(node, "q2")
    if action == "cancel":
      node.input({"port": "cancel", "payload": {"request_id": "q1"}})
    if action == "stop":
      node.stop()
      assert not node.ready()
      assert node._records["q1"][1]["status"] == status
      with pytest.raises(ValueError, match="stopped"):
        submit(node)
    else:
      assert poll(node, outputs)["status"] == status
    assert time.monotonic() - started < 1.5
    assert len(backend[1]) == 1
  finally:
    node.stop()


def test_cancel_is_targeted_and_unknown_ids_reject(backend):
  backend[2]["mode"] = "wait"
  node, _ = make_node(backend)
  try:
    submit(node)
    with pytest.raises(ValueError, match="unknown"):
      node.input({"port": "cancel", "payload": {"request_id": "other"}})
    assert not node._cancel.is_set()
  finally:
    node.stop()


@pytest.mark.parametrize(
  "settings",
  [
    {"address": "http://localhost"},
    {"address": "example.com"},
    {"port": 0},
    {"port": True},
    {"timeout_seconds": float("nan")},
    {"max_tokens": 0},
    {"model": ""},
    {"extra": 1},
  ],
)
def test_invalid_settings_reject_at_setup(settings):
  with pytest.raises(SetupDiagnostic, match="settings"):
    _validate_ei_graph(graph({"model": "test-model", **settings}))


@pytest.mark.parametrize(
  "messages",
  [
    [],
    [{"role": "tool", "content": "bad"}],
    [{"role": "user", "content": ""}],
    [
      {
        "role": "user",
        "content": [
          {
            "type": "image_url",
            "image_url": {"url": "http://private/image.png"},
          }
        ],
      }
    ],
  ],
)
def test_invalid_request_does_not_reach_backend(backend, messages):
  node, _ = make_node(backend)
  try:
    with pytest.raises(ValidationError):
      submit(node, messages=messages)
    assert not backend[1]
  finally:
    node.stop()


def test_image_forwarded_as_inline_content(backend):
  node, outputs = make_node(backend, enable_thinking=False)
  url = (
    "data:image/png;base64," + base64.b64encode(b"\x89PNG\r\n\x1a\nfixture").decode()
  )
  try:
    submit(
      node,
      messages=[
        {
          "role": "user",
          "content": [
            {"type": "text", "text": "What color?"},
            {"type": "image_url", "image_url": {"url": url}},
          ],
        }
      ],
    )
    assert poll(node, outputs)["status"] == "completed"
    assert backend[1][0][1]["messages"][0]["content"][1]["image_url"]["url"] == url
  finally:
    node.stop()


def test_catalog_and_owner_factory_make_executable_node(backend, tmp_path):
  settings = {"model": "test-model", "port": backend[0]}
  _validate_ei_graph(graph(settings))
  catalog = _setup_reply({"op": "catalog", "packages": []})["catalog"]
  stage = next(item for item in catalog["stage_types"] if item["id"] == NODE_TYPE)
  assert {port["name"] for port in stage["inputs"]} == {"request", "poll", "cancel"}
  assert any(field["name"] == "port" for field in stage["settings_fields"])
  server = _OwnerServer(str(tmp_path / "ei.sock"), _Handler)
  try:
    server.start_nodes(graph(settings), [], "run-1", "a" * 64)
    node = server.custom_nodes["ei/cognition/model/infer"]
    from ei.lib.node import Runtime
    from ei.node.cognition.model.infer import ModelInference

    assert isinstance(node, Runtime)
    assert isinstance(node.node, ModelInference)
    assert not backend[1]  # Construction and readiness do not contact the service.
    server.run_id, server.revision = "run-1", "a" * 64
    handler = object.__new__(_Handler)
    handler.server = server

    def owner_input(port, payload):
      return handler._node_input(
        {
          "schema_version": 1,
          "core": "ei",
          "op": "node_input",
          "run_id": "run-1",
          "revision": "a" * 64,
          "node": "ei/cognition/model/infer",
          "data": {"port": port, "payload": payload},
        }
      )

    assert owner_input("poll", {"request_id": "unknown"})[0] == 503
    assert node.ready()
    request = {"request_id": "q1", "messages": [{"role": "user", "content": "Hi"}]}
    assert owner_input("request", request)[0] == 200
    deadline = time.monotonic() + 3
    while True:
      status, response = owner_input("poll", {"request_id": "q1"})
      assert status == 200
      result = response["outputs"][-1]["payload"]
      if result["status"] != "running":
        break
      assert time.monotonic() < deadline
      time.sleep(0.01)
    assert result["status"] == "completed"
    assert server.stop_nodes() == []
    assert not node.ready()
    assert owner_input("poll", {"request_id": "q1"})[0] != 200
  finally:
    server.server_close()


def test_unavailable_service_is_reported_without_retry(backend):
  import socket

  with socket.socket() as reservation:
    reservation.bind(("127.0.0.1", 0))
    port = reservation.getsockname()[1]
    node, outputs = make_node(backend, port=port)
    try:
      submit(node)
      assert poll(node, outputs)["error_code"] == "backend_unavailable"
      submit(node)
      assert outputs[-1]["payload"]["status"] == "failed"
      assert not backend[1]
    finally:
      node.stop()


def test_retained_results_are_bounded_and_evicted_ids_are_unknown(backend):
  node, outputs = make_node(backend)
  try:
    for index in range(17):
      submit(node, f"q{index}")
      assert poll(node, outputs, f"q{index}")["status"] == "completed"
    assert len(node._records) == 16
    with pytest.raises(ValueError, match="unknown"):
      node.input({"port": "poll", "payload": {"request_id": "q0"}})
    assert len(backend[1]) == 17
  finally:
    node.stop()


@pytest.mark.parametrize(
  "mode, expected",
  [
    ("ok", "completed"),
    ("ambiguous", "model_ambiguous"),
    ("empty", "model_unavailable"),
  ],
)
def test_address_and_port_only_discover_one_loaded_model(backend, mode, expected):
  backend[2]["mode"] = mode
  node, outputs = make_node(backend, model=None)
  try:
    submit(node)
    result = poll(node, outputs)
    assert backend[1][0] == ("/v1/models", None)
    if expected == "completed":
      assert result["status"] == "completed"
      assert result["model"] == "test-model"
      assert backend[1][1][1]["model"] == "test-model"
    else:
      assert result["error_code"] == expected
      assert len(backend[1]) == 1
  finally:
    node.stop()


@pytest.mark.parametrize(
  ("settings", "content"),
  [
    ({"max_request_bytes": 1024}, "x" * 1024),
    (
      {"max_image_bytes": 8},
      [
        {
          "type": "image_url",
          "image_url": {"url": "data:image/png;base64,iVBORw0KGgpmaXh0dXJl"},
        }
      ],
    ),
  ],
)
def test_configured_payload_limits_reject_before_http(backend, settings, content):
  node, _ = make_node(backend, **settings)
  try:
    with pytest.raises(ValidationError, match="bound"):
      submit(node, messages=[{"role": "user", "content": content}])
    assert not backend[1]
  finally:
    node.stop()


def test_configured_retention_and_response_budget_are_used(backend):
  node, outputs = make_node(backend, retained_results=1, max_result_bytes=1024)
  try:
    submit(node)
    assert poll(node, outputs)["status"] == "completed"
    submit(node, "q2")
    assert poll(node, outputs, "q2")["status"] == "completed"
    assert list(node._records) == ["q2"]
  finally:
    node.stop()


def test_demo_model_node_consumes_compiled_context_with_generic_settings():
  from pathlib import Path

  root = Path(__file__).resolve().parents[3]
  graph = json.loads(
    (root / "tests/fixtures/graph/mock-control.nodes.json").read_bytes()
  )
  path = "ei/cognition/model/infer"
  node = graph["nodes"][path]
  assert node["node_type"] == NODE_TYPE
  assert node["inputs"] == {
    "request": {"node": "ei/cognition/context/compiler", "output": "request"}
  }
  assert "model" not in node["settings"]
  assert node["settings"]["port"] == 18011
  translator = graph["nodes"]["ei/cognition/output/translator"]
  assert translator["inputs"]["result"] == {"node": path, "output": "result"}
  from ei.node.cognition.model.infer import InferenceSettings

  InferenceSettings.model_validate(node["settings"])


def test_cancel_cannot_relabel_an_already_expired_request(backend):
  backend[2]["mode"] = "wait"
  node, outputs = make_node(backend)
  try:
    submit(node)
    assert backend[3].wait(1)
    with node._lock:
      node._abort("timeout")
      node.input({"port": "cancel", "payload": {"request_id": "q1"}})
      assert outputs[-1]["payload"]["status"] == "timeout"
    assert poll(node, outputs)["status"] == "timeout"
  finally:
    node.stop()


def test_sdk_inference_success_rejection_failure_and_stop(backend):
  from ei.lib.node import Reject, start
  from ei.node.cognition.model.infer import ModelInference

  outputs = []
  runtime = start(
    ModelInference,
    settings={"model": "test-model", "port": backend[0]},
    emit=outputs.append,
    run_id="run-1",
    revision="a" * 64,
  )
  try:
    with pytest.raises(Reject, match="unknown inference request"):
      runtime.input({"port": "poll", "payload": {"request_id": "missing"}})
    assert runtime.ready()
    submit(runtime)
    deadline = time.monotonic() + 3
    while outputs[-1]["payload"]["status"] == "running":
      assert time.monotonic() < deadline
      time.sleep(0.01)
      runtime.input({"port": "poll", "payload": {"request_id": "q1"}})
    assert outputs[-1]["payload"]["status"] == "completed"
    backend[2]["mode"] = "http-error"
    submit(runtime, "r2")
    deadline = time.monotonic() + 3
    while outputs[-1]["payload"]["status"] == "running":
      assert time.monotonic() < deadline
      time.sleep(0.01)
      runtime.input({"port": "poll", "payload": {"request_id": "r2"}})
    assert outputs[-1]["payload"]["error_code"] == "backend_http_error"
    assert runtime.ready()
  finally:
    runtime.stop()
  assert not runtime.ready()
  assert not runtime.node._service._thread.is_alive()
  with pytest.raises(Reject):
    runtime.input({"port": "poll", "payload": {"request_id": "q1"}})


def test_sdk_inference_emitter_failure_is_not_recoverable(backend):
  from ei.lib.node import start
  from ei.node.cognition.model.infer import ModelInference

  def broken_emit(_value):
    raise ValueError("emitter failed")

  runtime = start(
    ModelInference,
    settings={"model": "test-model", "port": backend[0]},
    emit=broken_emit,
  )
  try:
    with pytest.raises(ValueError, match="emitter failed"):
      submit(runtime)
    assert not runtime.ready()
    assert isinstance(runtime.failure, ValueError)
  finally:
    runtime.stop()


def test_sdk_stop_cancels_and_joins_active_inference(backend):
  from ei.lib.node import Reject, start
  from ei.node.cognition.model.infer import ModelInference

  backend[2]["mode"] = "wait"
  runtime = start(
    ModelInference,
    settings={
      "model": "test-model",
      "port": backend[0],
      "stop_timeout_seconds": 0.5,
    },
  )
  submit(runtime)
  assert backend[3].wait(1)
  runtime.stop()
  assert not runtime.ready()
  assert not runtime.node._service._thread.is_alive()
  assert runtime.node._service._records["q1"][1]["status"] == "cancelled"
  with pytest.raises(Reject):
    submit(runtime, "after-stop")


def test_terminal_transition_can_publish_without_a_poll_input(backend):
  node, outputs = make_node(backend)
  try:
    submit(node)
    node._thread.join(3)
    node.publish_completed()
    terminal = outputs[-1]["payload"]
    assert terminal["status"] == "completed"
    assert terminal["usage"]["total_tokens"] > 0
    assert terminal["elapsed_ms"] >= 0
    count = len(outputs)
    node.publish_completed()
    assert len(outputs) == count
  finally:
    node.stop()


def test_sdk_timer_publishes_matching_result_and_info_without_poll(backend):
  from ei.lib.node import start
  from ei.node.cognition.model.infer import ModelInference

  outputs = []
  runtime = start(
    ModelInference,
    settings={"port": backend[0], "model": "test-model"},
    emit=outputs.append,
  )
  try:
    runtime.input(
      {
        "port": "request",
        "payload": {
          "request_id": "monitor",
          "messages": [{"role": "user", "content": "Hello"}],
        },
      }
    )
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
      terminal = [item for item in outputs if item["payload"]["status"] == "completed"]
      if {item["port"] for item in terminal} == {"result", "info"}:
        break
      time.sleep(0.01)
    else:
      pytest.fail("SDK timer did not publish terminal result and info")
    result = next(item["payload"] for item in terminal if item["port"] == "result")
    info = next(item["payload"] for item in terminal if item["port"] == "info")
    assert info == {key: value for key, value in result.items() if key != "text"}
    assert info["elapsed_ms"] >= 0
  finally:
    runtime.stop()


@pytest.mark.parametrize("mode,status", [("ok", "completed"), ("http-error", "failed")])
def test_infer_terminal_flows_through_declared_two_port_carrier(backend, mode, status):
  from ei.lib.node import start
  from ei.lib.node.connections import Connection, Connections
  from ei.node.cognition.model.infer import ModelInference
  from ei.node.system.transfer.model_monitor import ModelMonitor

  backend[2]["mode"] = mode
  transfer = start(ModelMonitor)
  connections = None

  def publish(value):
    assert connections is not None
    connections.deliver("infer", value["port"], value["payload"])

  infer = start(
    ModelInference,
    settings={"port": backend[0], "model": "test-model"},
    emit=publish,
  )
  connections = Connections(
    {"infer": infer, "transfer": transfer},
    [Connection("infer", port, "transfer", port) for port in ("result", "info")],
  )
  try:
    submit(infer)
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
      snapshot = transfer.node.snapshot()
      if snapshot.get("info", {}).get("status") == status:
        break
      time.sleep(0.01)
    else:
      pytest.fail("terminal result/info did not traverse carrier")
    assert snapshot["result"]["request_id"] == snapshot["info"]["request_id"] == "q1"
    assert "text" not in snapshot["info"]
  finally:
    connections.close()
    infer.stop()
    transfer.stop()


@pytest.mark.parametrize(
  "mode, expected", [("ok", "completed"), ("http-error", "failed")]
)
def test_llama_monitor_ports_reach_carrier_and_preserve_text(backend, mode, expected):
  from ei.lib.node import start
  from ei.lib.node.connections import Connection, Connections
  from ei.node.cognition.model.llama import LlamaInference
  from ei.node.system.transfer.model_monitor import ModelMonitor

  backend[2]["mode"] = mode
  outputs = []
  carrier = start(ModelMonitor, emit=lambda _: None)
  links = None

  def emit(value):
    outputs.append(value)
    if value["port"] in {"result", "info"}:
      links.deliver("llama", value["port"], value["payload"])

  llama = start(
    LlamaInference, settings={"port": backend[0], "model": "test-model"}, emit=emit
  )
  links = Connections(
    {"llama": llama, "carrier": carrier},
    [Connection("llama", port, "carrier", port) for port in ("result", "info")],
  )
  try:
    llama.input(
      {
        "port": "text",
        "payload": {
          "message_id": "q",
          "source_id": "ui",
          "source_time": "2026-11-23T00:00:00Z",
          "sequence": 1,
          "text": json.dumps(
            {
              "protocol": "model_input/1",
              "request_id": "q",
              "image_ref": None,
              "messages": [{"role": "user", "content": "hello"}],
            }
          ),
        },
      }
    )
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
      pair = carrier.node.snapshot()
      if pair.get("info", {}).get("status") == expected and (
        expected == "failed" or any(item["port"] == "text" for item in outputs)
      ):
        break
      time.sleep(0.01)
    else:
      pytest.fail("llama did not publish terminal monitor pair and text")
    assert any(item["port"] == "text" for item in outputs) == (expected == "completed")
    assert pair["result"]["request_id"] == pair["info"]["request_id"] == "q"
    assert "text" not in pair["info"]
    assert pair["info"]["elapsed_ms"] >= 0
  finally:
    links.close()
    llama.stop()
    carrier.stop()
