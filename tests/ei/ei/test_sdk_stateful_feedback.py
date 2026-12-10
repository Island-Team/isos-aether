"""Explicit state latches break graph dependency cycles without callback recursion."""

from __future__ import annotations

import copy
import threading

import pytest
from ei.core.system.setup import SetupDiagnostic, _validate_local_routes
from ei.lib.node import Node, Payload, Runtime, compile_node, node
from ei.lib.node.types import NodeContext


class Value(Payload):
  value: int


@node("ei.bridge.feedback.latch@v0.2")
class Latch(Node):
  def setup(self, setup):
    setup.input("feedback", Value, self.receive, feedback=True)
    self.output = setup.output("value", Value)

  def on_start(self):
    self.received = threading.Event()

  def receive(self, value):
    self.latest = value
    self.received.set()
    if value.value < 0:
      self.output.publish(value)


@node("ei.bridge.feedback.echo@v0.2")
class Echo(Node):
  def setup(self, setup):
    setup.input("value", Value, self.receive)
    self.output = setup.output("feedback", Value)

  def receive(self, value):
    self.output.publish(value)


def test_only_explicit_feedback_latch_breaks_dependency_cycle():
  registry = {
    spec.id: spec.catalog() for spec in (compile_node(Latch), compile_node(Echo))
  }
  graph = {
    "cores": {
      "ei": {
        "layers": {
          "bridge": {
            "groups": {
              "feedback": {
                "nodes": {
                  "latch": {
                    "node_type": "ei.bridge.feedback.latch@v0.2",
                    "inputs": {
                      "feedback": {
                        "node": "ei/bridge/feedback/echo",
                        "output": "feedback",
                      }
                    },
                  },
                  "echo": {
                    "node_type": "ei.bridge.feedback.echo@v0.2",
                    "inputs": {
                      "value": {"node": "ei/bridge/feedback/latch", "output": "value"}
                    },
                  },
                }
              }
            }
          }
        }
      }
    }
  }
  _validate_local_routes(graph, registry, [])
  unqualified = copy.deepcopy(registry)
  unqualified["ei.bridge.feedback.latch@v0.2"]["capabilities"].remove(
    "stateful_feedback_v1:feedback"
  )
  with pytest.raises(SetupDiagnostic, match="cycle"):
    _validate_local_routes(graph, unqualified, [])


def test_feedback_callback_latches_but_cannot_publish_and_stop_fences_input():
  outputs = []
  runtime = Runtime(
    Latch,
    compile_node(Latch),
    NodeContext({"settings": {}}, "r", "a" * 64),
    outputs.append,
  ).start()
  try:
    runtime.input({"port": "feedback", "payload": {"value": -1}})
    assert runtime.node.received.wait(1)
    assert outputs == []
  finally:
    runtime.stop()
  with pytest.raises(ValueError, match="stopped"):
    runtime.input({"port": "feedback", "payload": {"value": 1}})
