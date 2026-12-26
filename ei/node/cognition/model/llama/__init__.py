"""Llama-specific inference with standard text messages and separate image input."""

from __future__ import annotations

from ei.lib.node import node
from ei.node.cognition.model.graph import GraphInference
from ei.node.cognition.model.settings import GraphInferenceSettings


@node(
  "ei.cognition.model.llama@v0.2",
  settings=GraphInferenceSettings,
  documentation="ei/cognition/model.md",
  stop_timeout="stop_timeout_seconds",
)
class LlamaInference(GraphInference[GraphInferenceSettings]):
  """Existing llama.cpp graph binding."""
