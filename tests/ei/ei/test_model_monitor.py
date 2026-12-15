"""Two-port model carrier retention and run fencing."""

from types import SimpleNamespace

from ei.lib.node import start
from ei.node.system.transfer.model_monitor import ModelMonitor, owner_snapshot


def test_transfer_keeps_two_independent_snapshots_and_fences_stop():
  outputs = []
  runtime = start(ModelMonitor, emit=outputs.append, run_id="r", revision="v")
  payload = {
    "request_id": "q",
    "run_id": "r",
    "revision": "v",
    "status": "completed",
    "model": "m",
    "text": "answer",
  }
  server = SimpleNamespace(
    run_id="r",
    revision="v",
    data_closed_run=None,
    custom_nodes={"ei/bridge/output/monitor": runtime},
  )
  request = {
    "schema_version": 1,
    "core": "ei",
    "op": "model-monitor",
    "run_id": "r",
    "revision": "v",
    "node": "ei/bridge/output/monitor",
  }
  try:
    runtime.input({"port": "result", "payload": payload})
    runtime.input(
      {
        "port": "info",
        "payload": {key: value for key, value in payload.items() if key != "text"},
      }
    )
    # SDK inputs may be queued; wait for admitted publication completion.
    import time

    deadline = time.monotonic() + 2
    while len(outputs) < 2 and time.monotonic() < deadline:
      time.sleep(0.01)
    status, snapshot = owner_snapshot(request, server)
    assert status == 200
    assert snapshot["result"]["text"] == "answer"
    assert "text" not in snapshot["info"]
    assert {item["port"] for item in outputs} == {"result", "info"}
    runtime.node.on_result({**payload, "request_id": "next"})
    assert owner_snapshot(request, server)[1].get("result") is None
    assert owner_snapshot({**request, "run_id": "old"}, server)[0] == 409
    server.data_closed_run = ("r", "v")
    assert owner_snapshot(request, server)[0] == 409
  finally:
    runtime.stop()
