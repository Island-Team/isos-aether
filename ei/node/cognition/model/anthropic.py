"""Reserved Anthropic C2 node; the provider transport is not implemented yet."""

from __future__ import annotations

from typing import Any, Literal

from ei.core.cognition.model_types import ModelResponse
from ei.lib.http import HttpCall
from ei.lib.node import node
from ei.node.cognition.model.graph import GraphInference
from ei.node.cognition.model.infer.client import LlamaClientError, OpenAIClient
from ei.node.cognition.model.settings import GraphInferenceSettings


class AnthropicSettings(GraphInferenceSettings):
  modalities: Literal["text_image"] = "text_image"


class _UnavailableAnthropicClient(OpenAIClient):
  def count_prompt(self, call: HttpCall, messages: list[dict[str, Any]]) -> int:
    raise LlamaClientError("backend_unavailable")

  def complete(self, call: HttpCall, messages: list[dict[str, Any]]) -> ModelResponse:
    raise LlamaClientError("backend_unavailable")


@node(
  "ei.cognition.model.anthropic@v0.2",
  settings=AnthropicSettings,
  documentation="ei/cognition/model.md",
  stop_timeout="stop_timeout_seconds",
)
class AnthropicInference(GraphInference[AnthropicSettings]):
  """C2-compatible placeholder that never makes a network request."""

  def _provider(self) -> OpenAIClient:
    return _UnavailableAnthropicClient(
      "", self.settings.model, self.settings.max_tokens, self.settings.temperature
    )
