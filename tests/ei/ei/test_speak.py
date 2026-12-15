"""Run-fenced speech is independent of command execution."""

from types import SimpleNamespace
from typing import cast

from ei.lib.node import start
from ei.node.cognition.output.speak import Speak, owner_snapshot


def test_speech_publication_retention_and_stop():
  outputs = []
  runtime = start(Speak, emit=outputs.append, run_id="r", revision="v")
  path = "ei/cognition/output/speak"
  server = SimpleNamespace(
    run_id="r", revision="v", data_closed_run=None, custom_nodes={path: runtime}
  )
  request = {
    "schema_version": 1,
    "core": "ei",
    "op": "text-monitor",
    "node": path,
    "run_id": "r",
    "revision": "v",
  }
  try:
    sent = []
    for sequence in range(17):
      payload = {
        "model": "test",
        "request_id": f"speech-{sequence}",
        "run_id": "r",
        "revision": "v",
        "status": "completed",
        "finish_reason": "stop",
        "text": f"message {sequence}",
      }
      sent.append(payload["text"])
      runtime.input({"port": "result", "payload": payload})
    status, snapshot = owner_snapshot(request, server)
    assert status == 200
    assert [item["sequence"] for item in snapshot["messages"]] == list(range(2, 18))
    assert outputs[-1]["port"] == "speak_text" and outputs[-1]["payload"] == sent[-1]
    snapshot["messages"][-1]["text"] = "edited"
    assert owner_snapshot(request, server)[1]["messages"][-1]["text"] == sent[-1]
    assert owner_snapshot({**request, "run_id": "old"}, server)[0] == 409
    assert owner_snapshot({**request, "node": "other"}, server)[0] == 422
    assert owner_snapshot({**request, "node": []}, server)[0] == 400
    server.data_closed_run = ("r", "v")
    assert owner_snapshot(request, server)[0] == 409
  finally:
    runtime.stop()
  assert cast(Speak, runtime.node).snapshot() == []
