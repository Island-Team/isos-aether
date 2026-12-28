"""Binary model-camera transport preserves full resolution and run fences."""

import base64
import hashlib
import json
import socket
import threading
from pathlib import Path

import pytest

from ei.node.cognition.model.model import InferenceRequest
from ei.node.cognition.model.openai import OpenAIInference, OpenAISettings
from ei.node.media import read_frame

JPEG = Path(__file__).parents[1] / "fixtures/media/camera-1280x720.jpg"


@pytest.mark.parametrize("fault", [None, "oversize", "stale", "stop"])
def test_binary_camera_bounds_identity_and_stop(tmp_path, fault):
  pixels = JPEG.read_bytes()
  assert len(pixels) > 256 * 1024
  path = str(tmp_path / "media.sock")
  server = socket.socket(socket.AF_UNIX)
  server.bind(path)
  server.listen(1)
  source, revision = "eos/interface/egress/agent", "a" * 64
  header = {
    "run_id": "run",
    "revision": revision,
    "source_path": source,
    "output_sequence": 1,
    "sample": {"clock": "simulation", "source_time_ns": 1, "sequence": 1},
    "width_px": 1280,
    "height_px": 720,
    "encoding": "jpeg",
  }
  if fault == "stale":
    header["revision"] = "b" * 64
  raw = json.dumps(header).encode()
  packet = len(raw).to_bytes(4, "big") + raw + len(pixels).to_bytes(4, "big") + pixels

  def serve():
    with server, server.accept()[0] as client:
      request = bytearray()
      while chunk := client.recv(4096):
        request.extend(chunk)
      assert json.loads(request)["node"] == source
      if fault != "stop":
        try:
          client.sendall(packet)
        except BrokenPipeError:
          pass

  thread = threading.Thread(target=serve)
  thread.start()
  ticket = {
    "run_id": "run",
    "revision": revision,
    "source_path": source,
    "worker_socket": path,
    "vision_token": "c" * 64,
    "source_port": "frame",
    "max_payload_bytes": 4 * 1024 * 1024,
  }
  try:
    if fault is None:
      frame = read_frame(ticket, "run", revision, source, 2 * 1024 * 1024, 1)
      assert (frame["width_px"], frame["height_px"]) == (1280, 720)
      assert base64.b64decode(frame["data"]) == pixels
    else:
      with pytest.raises((ValueError, BlockingIOError)):
        read_frame(
          ticket,
          "run",
          revision,
          source,
          32768 if fault == "oversize" else 2 * 1024 * 1024,
          1,
        )
  finally:
    thread.join(timeout=2)
    assert not thread.is_alive()


def test_private_robot_media_budget_preserves_existing_request_wire():
  url = "data:image/jpeg;base64," + base64.b64encode(JPEG.read_bytes()).decode()
  request = {
    "request_id": "camera",
    "messages": [
      {"role": "user", "content": [{"type": "image_url", "image_url": {"url": url}}]}
    ],
  }
  with pytest.raises(ValueError):
    InferenceRequest.model_validate(request)
  context = OpenAISettings().media_limits()
  assert (
    InferenceRequest.model_validate(request, context=context).request_id == "camera"
  )
  with pytest.raises(ValueError):
    InferenceRequest.model_validate(
      request, context={**context, "max_image_bytes": 32768}
    )


def test_full_resolution_image_reaches_direct_model_http():
  from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

  from ei.lib.node import NodeContext, Runtime, compile_node

  pixels = JPEG.read_bytes()
  received, finished = [], threading.Event()

  class Model(BaseHTTPRequestHandler):
    def do_POST(self):
      request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
      url = request["messages"][0]["content"][-1]["image_url"]["url"]
      received.append(base64.b64decode(url.split(",", 1)[1]))
      body = json.dumps(
        {
          "model": "camera-test",
          "usage": {"prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2},
          "choices": [{"message": {"content": "done"}, "finish_reason": "stop"}],
        }
      ).encode()
      self.send_response(200)
      self.send_header("Content-Length", str(len(body)))
      self.end_headers()
      self.wfile.write(body)

    def log_message(self, *args):
      pass

  server = ThreadingHTTPServer(("127.0.0.1", 0), Model)
  thread = threading.Thread(target=server.serve_forever)
  thread.start()
  results = []

  def emit(value):
    if value["port"] == "result" and value["payload"]["status"] != "running":
      results.append(value["payload"])
      finished.set()

  source = "ei/cognition/context/environment"
  instance = {
    "settings": {
      "base_url": f"http://127.0.0.1:{server.server_port}/v1",
      "model": "camera-test",
    },
    "inputs": {"image": {"node": source, "output": "image"}},
  }
  node = Runtime(
    OpenAIInference,
    compile_node(OpenAIInference),
    NodeContext(instance, "run", "a" * 64),
    emit,
  ).start()
  try:
    sample = {
      "clock": "simulation",
      "source_time_ns": 1,
      "sequence": 1,
      "frame_id": "camera",
    }
    image = {
      "sample": sample,
      "width_px": 1280,
      "height_px": 720,
      "encoding": "jpeg",
      "data": base64.b64encode(pixels).decode(),
    }
    node.input({"port": "image", "payload": image})
    request = {
      "protocol": "model_input/1",
      "request_id": "camera",
      "image_ref": {
        **sample,
        "source_node": source,
        "data_sha256": hashlib.sha256(pixels).hexdigest(),
      },
      "messages": [{"role": "user", "content": "Describe the image."}],
    }
    node.input({"port": "request", "payload": request})
    assert finished.wait(3)
    (result,) = results
    assert result["status"] == "completed", result
    assert received == [pixels]
  finally:
    node.stop()
    server.shutdown()
    server.server_close()
    thread.join(timeout=2)
