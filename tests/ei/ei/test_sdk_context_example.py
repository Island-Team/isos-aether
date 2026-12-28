"""Executable SDK examples use real shipped nodes without adding catalog types."""

import hashlib
import json
import runpy
from pathlib import Path

from ei.core.system.builtins import definitions

ROOT = Path(__file__).resolve().parents[3]


def test_sdk_context_example_preserves_demo_attribution_and_inventory(sdk_example_path):
  demo = ROOT / "tests/fixtures/graph/mock-control.nodes.json"
  digest = hashlib.sha256(demo.read_bytes()).digest()
  inventory = tuple(definitions())
  result = runpy.run_path(str(sdk_example_path("context_chain")))["run_demo"]()
  assert result["stopped"]
  request = result["request"]
  assert request["protocol"] == "model_input/1" and request["image_ref"] is None
  assert request["request_id"] == "sdk-example-1"
  context = json.loads(request["messages"][-1]["content"])
  assert context["context_id"] == request["request_id"]
  assert context["goal"]["text"] == "Describe the supplied arm status."
  section = context["sections"][0]
  assert section["part_id"] == "arm" and section["source_id"] == "sim"
  assert section["sequence"] == 1 and section["source_time"]
  assert json.loads(section["text"]) == {
    "joint_positions_rad": [0.1, 0.2],
    "state": "ready",
  }
  assert tuple(definitions()) == inventory
  assert hashlib.sha256(demo.read_bytes()).digest() == digest


def test_sdk_context_example_cleans_nodes_if_downstream_input_fails(
  monkeypatch, sdk_example_path
):
  import pytest

  namespace = runpy.run_path(str(sdk_example_path("context_chain")))
  actual_create = namespace["create"]
  created = []

  def create(*args):
    node = actual_create(*args)
    created.append(node)
    if len(created) == 1:

      def reject(_):
        raise ValueError("fixture failure")

      monkeypatch.setattr(node, "input", reject)
    return node

  # runpy returns a copy of the executed namespace; functions retain __globals__.
  namespace["run_demo"].__globals__["create"] = create
  with pytest.raises(ValueError, match="fixture failure"):
    namespace["run_demo"]()
  assert len(created) == 2 and all(not node.ready() for node in created)
