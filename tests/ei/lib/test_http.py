"""Real local HTTP boundaries for the leaf transport and shared model clients."""

from __future__ import annotations

import asyncio
import json
import socket
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pytest

from ei.core.cognition.model.client import ChatMessage, VLMClient
from ei.lib.http import HttpCall, HttpError, HttpLimits


@pytest.fixture
def service():
  state = {"body": b"hello", "mode": "bytes"}
  requests, entered, release = [], threading.Event(), threading.Event()

  class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
      requests.append(self.path)
      entered.set()
      if state["mode"] == "wait":
        release.wait(2)
      self.send_response(302 if state["mode"] == "redirect" else 200)
      self.send_header("Location", "/redirected")
      self.send_header("Content-Length", str(len(state["body"])))
      self.send_header("Connection", "close")
      self.end_headers()
      try:
        if state["mode"] == "drip":
          for octet in state["body"]:
            self.wfile.write(bytes([octet]))
            self.wfile.flush()
            time.sleep(0.04)
        else:
          self.wfile.write(state["body"])
      except (BrokenPipeError, ConnectionResetError):
        pass

    def do_POST(self):
      self.rfile.read(int(self.headers["Content-Length"]))
      self.do_GET()

    def log_message(self, *_args):
      pass

  server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
  thread = threading.Thread(target=server.serve_forever, daemon=True)
  thread.start()
  yield f"http://127.0.0.1:{server.server_port}", state, requests, entered, release
  release.set()
  server.shutdown()
  server.server_close()
  thread.join()


def test_sequential_exchanges_and_connection_close_keep_deadline_owner(service):
  url, _, requests, *_ = service
  with HttpCall(HttpLimits(max_response_bytes=5)) as call:
    for path in ("/one", "/two"):
      with call.open(url + path) as response:
        assert response.status == 200
        assert response.read(2) == b"he"
        assert response.read() == b"llo"
  assert requests == ["/one", "/two"]
  assert call.reason is None


@pytest.mark.parametrize("limit,expected", [(4, "response_too_large"), (5, None)])
def test_response_limit_is_cumulative(service, limit, expected):
  with HttpCall(HttpLimits(max_response_bytes=limit)) as call:
    response = call.open(service[0])
    assert response.read(2) == b"he"
    if expected:
      with pytest.raises(HttpError, match=expected):
        response.read()
    else:
      assert response.read() == b"llo"


def test_request_budget_rejects_before_network(service):
  with (
    HttpCall(HttpLimits(max_request_bytes=3)) as call,
    pytest.raises(HttpError, match="request_too_large"),
  ):
    call.open(service[0], method="POST", body=b"four")
  assert not service[2]


def test_line_budget_and_no_redirect_or_retry(service):
  url, state, requests, *_ = service
  state["body"] = b"abcdef\n"
  with (
    HttpCall(HttpLimits(max_line_bytes=4)) as call,
    pytest.raises(HttpError, match="line_too_large"),
  ):
    list(call.open(url))
  state["mode"] = "redirect"
  with HttpCall() as call:
    assert call.open(url).status == 302
  assert requests == ["/", "/"]


@pytest.mark.parametrize("mode", ["wait", "drip"])
def test_whole_deadline_interrupts_headers_and_slow_body(service, mode):
  service[1]["mode"] = mode
  service[1]["body"] = b"x" * 20
  started = time.monotonic()
  with (
    HttpCall(HttpLimits(timeout_seconds=0.15)) as call,
    pytest.raises(HttpError, match="timeout"),
  ):
    call.open(service[0]).read()
  assert time.monotonic() - started < 1
  assert len(service[2]) == 1


def test_explicit_cancellation_interrupts_pending_headers(service):
  service[1]["mode"] = "wait"
  call = HttpCall()
  outcomes = []

  def worker():
    with call:
      try:
        call.open(service[0]).read()
      except HttpError as error:
        outcomes.append(error.code)

  thread = threading.Thread(target=worker)
  thread.start()
  assert service[3].wait(1)
  call.cancel()
  thread.join(1)
  assert not thread.is_alive()
  assert outcomes == ["cancelled"]


def test_cancellation_interrupts_tls_handshake_without_a_deadline():
  call = HttpCall(HttpLimits(timeout_seconds=None, connect_timeout_seconds=None))
  outcomes = []
  with socket.create_server(("127.0.0.1", 0)) as listener:
    listener.settimeout(2)
    url = f"https://127.0.0.1:{listener.getsockname()[1]}"

    def worker():
      with call:
        try:
          call.open(url)
        except HttpError as error:
          outcomes.append(error.code)

    thread = threading.Thread(target=worker)
    thread.start()
    try:
      peer, _ = listener.accept()
      with peer:
        peer.settimeout(2)
        assert peer.recv(1)
        call.cancel()
        thread.join(1)
        assert not thread.is_alive()
        assert outcomes == ["cancelled"]
    finally:
      call.cancel()
      thread.join(2)


@pytest.mark.parametrize(
  "url",
  ["file:///tmp/private", "http://user:secret@localhost", "http://localhost/#fragment"],
)
def test_invalid_url_is_sanitized_before_network(service, url):
  with HttpCall() as call:
    with pytest.raises(HttpError) as error:
      call.open(url)
    assert str(error.value) == "invalid_url"
  assert not service[2]


async def test_shared_vlm_client_uses_real_bounded_transport(service):
  service[1]["body"] = json.dumps(
    {
      "model": "test-model",
      "choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}],
    }
  ).encode()
  client = VLMClient(service[0] + "/v1", "test-model")
  response = await client.complete([ChatMessage(role="user", content="hello")])
  assert response.text == "ok"
  assert service[2] == ["/v1/chat/completions"]


async def test_vlm_cancellation_joins_local_http_worker(service):
  service[1]["mode"] = "wait"
  client = VLMClient(service[0] + "/v1", "test-model")
  task = asyncio.create_task(
    client.complete([ChatMessage(role="user", content="hello")])
  )
  assert await asyncio.to_thread(service[3].wait, 1)
  task.cancel()
  with pytest.raises(asyncio.CancelledError):
    await asyncio.wait_for(task, timeout=1)
  assert service[2] == ["/v1/chat/completions"]


def test_invalid_host_is_sanitized():
  with HttpCall() as call, pytest.raises(HttpError) as caught:
    call.open("http://SECRET\x01host")
  assert str(caught.value) == "invalid_url"
  assert caught.value.__suppress_context__


@pytest.mark.parametrize(
  "kwargs",
  [
    {"headers": {"Authorization": "Bearer SECRET\nvalue"}},
    {"method": "SECRET\nmethod"},
  ],
)
def test_invalid_request_is_sanitized(service, kwargs):
  with HttpCall() as call, pytest.raises(HttpError) as caught:
    call.open(service[0], **kwargs)
  assert str(caught.value) == "invalid_request"
  assert caught.value.__suppress_context__
  assert not service[2]
