"""Two-port model carrier retention and run fencing."""

from types import SimpleNamespace

import pytest
from ei.core.system.api import NodeBindings, OwnerCallback
from ei.lib.node import NodeContext, Runtime, compile_node, start
from ei.node.cognition.model.anthropic import AnthropicInference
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
    custom_nodes={"ei/system/transfer/model_monitor": runtime},
  )
  callback = OwnerCallback(
    server, runtime.compiled.id, path="ei/system/transfer/model_monitor"
  )
  request = {
    "schema_version": 1,
    "core": "ei",
    "op": "model-monitor",
    "run_id": "r",
    "revision": "v",
    "node": "ei/system/transfer/model_monitor",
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
    status, snapshot = owner_snapshot(request, callback)
    assert status == 200
    assert snapshot["result"]["text"] == "answer"
    assert "text" not in snapshot["info"]
    assert {item["port"] for item in outputs} == {"result", "info"}
    runtime.node.on_result({**payload, "request_id": "next"})
    assert owner_snapshot(request, callback)[1].get("result") is None
    assert owner_snapshot({**request, "run_id": "old"}, callback)[0] == 409
    server.data_closed_run = ("r", "v")
    assert owner_snapshot(request, callback)[0] == 409
  finally:
    runtime.stop()


def test_stop_waits_for_an_admitted_inspection_and_discards_its_result():
  import threading
  from concurrent.futures import ThreadPoolExecutor

  runtime = start(AnthropicInference)
  inspected = threading.Event()
  release = threading.Event()

  def read(topic, key):
    inspected.set()
    assert release.wait(2)
    return {"key": key}

  runtime.node.inspect_snapshot = read
  with ThreadPoolExecutor(max_workers=2) as workers:
    reading = workers.submit(runtime.inspect_snapshot, "model_request_v1", "a")
    try:
      assert inspected.wait(2)
      stopping = workers.submit(runtime.stop)
      assert runtime.cancel_event.wait(2)
      assert runtime.inspect_snapshot("model_request_v1", "a") is None
      assert not stopping.done()
    finally:
      release.set()
    assert reading.result(timeout=2) is None
    stopping.result(timeout=2)


def test_snapshot_detaches_nested_values_and_fences_retained_bindings():
  from contextlib import ExitStack

  with ExitStack() as cleanup:
    inputs = {port: {"node": "source", "output": port} for port in ("info", "result")}
    consumer = Runtime(
      ModelMonitor,
      compile_node(ModelMonitor),
      NodeContext({"inputs": inputs}, "first", "v"),
      lambda _: None,
    ).start()
    cleanup.callback(consumer.stop)
    source = start(AnthropicInference, run_id="first", revision="v")
    cleanup.callback(source.stop)
    replacement = start(AnthropicInference, run_id="second", revision="v")
    cleanup.callback(replacement.stop)
    server = SimpleNamespace(
      run_id="first",
      revision="v",
      data_closed_run=None,
      custom_nodes={"consumer": consumer, "source": source},
    )
    bindings = NodeBindings(server, consumer, "consumer")
    bindings.inputs["info"]["node"] = "other"
    consumer.context.instance["inputs"]["info"]["node"] = "other"
    state = {"items": [1]}
    source.node.inspect_snapshot = lambda topic, key: state
    replacement.node.inspect_snapshot = lambda topic, key: {"items": [2]}
    assert bindings.source_snapshot("undeclared_v1", "a") is None
    with pytest.raises(ValueError, match="action result input"):
      bindings.action("info")
    view = bindings.source_snapshot("model_request_v1", "a")
    assert view == state
    view["items"].append(3)
    assert state == {"items": [1]}
    server.custom_nodes["source"] = replacement
    assert bindings.source_snapshot("model_request_v1", "a") is None
    server.run_id = "second"
    assert bindings.source_snapshot("model_request_v1", "a") is None
    server.run_id = "first"
    server.custom_nodes["source"] = source
    consumer.stop()
    assert bindings.source_snapshot("model_request_v1", "a") is None


@pytest.mark.parametrize(
  "bindings",
  [
    {"info": {"node": "source", "output": "info"}},
    {
      "info": {"node": "source", "output": "result"},
      "result": {"node": "source", "output": "info"},
    },
    {
      "info": {"node": "source", "output": "text"},
      "result": {"node": "source", "output": "result"},
    },
    {
      "info": {"node": "other", "output": "info"},
      "result": {"node": "source", "output": "result"},
    },
  ],
)
def test_inspection_requires_the_declared_port_pair(bindings):
  from contextlib import ExitStack

  with ExitStack() as cleanup:
    consumer = Runtime(
      ModelMonitor,
      compile_node(ModelMonitor),
      NodeContext({"inputs": bindings}, "run", "rev"),
      lambda _: None,
    ).start()
    cleanup.callback(consumer.stop)
    source = start(AnthropicInference, run_id="run", revision="rev")
    cleanup.callback(source.stop)
    source.node.inspect_snapshot = lambda *_: pytest.fail("unbound inspection")
    owner = SimpleNamespace(
      run_id="run",
      revision="rev",
      data_closed_run=None,
      custom_nodes={"consumer": consumer, "source": source, "other": source},
    )
    assert (
      NodeBindings(owner, consumer, "consumer").source_snapshot("model_request_v1", "q")
      is None
    )


def test_catalog_identifies_both_ends_of_the_snapshot_interface():
  from ei.node.cognition.model.openai import OpenAIInference

  for node_type, direction in (
    (OpenAIInference, "output"),
    (AnthropicInference, "output"),
    (ModelMonitor, "input"),
  ):
    capabilities = compile_node(node_type).catalog()["capabilities"]
    assert {c for c in capabilities if c.startswith("snapshot_")} == {
      f"snapshot_{direction}_v1:{port}:model_request_v1" for port in ("info", "result")
    }
