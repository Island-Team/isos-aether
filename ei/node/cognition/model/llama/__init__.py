"""Llama-specific inference with standard text messages and separate image input."""

from __future__ import annotations

from typing import Literal

from pydantic import Field, model_validator

from ei.lib.node import Setup, node, shared_payload
from ei.node.cognition.context.context import TEXT_CONTRACT
from ei.node.cognition.model.infer import DirectMediaSettings
from ei.node.cognition.model.llama.runtime import GraphRuntime, GraphSettings


class GraphInferenceSettings(DirectMediaSettings):
  input_protocol: Literal["model_input/1"] = "model_input/1"
  enable_thinking: bool = False
  max_text_bytes: int = Field(default=16000, ge=1, le=16000)
  poll_interval_seconds: float = Field(default=0.05, ge=0.01, le=1)
  context_window_tokens: int = Field(default=131072, ge=2, le=131072)
  image_token_reserve: int = Field(default=8192, ge=1, le=262144)

  @model_validator(mode="after")
  def validate_context_window(self) -> GraphInferenceSettings:
    if self.max_tokens >= self.context_window_tokens:
      raise ValueError(
        "context window must leave space for input after output reservation"
      )
    return self


class GraphInference(GraphRuntime[GraphSettings]):
  def setup(self, setup: Setup) -> None:
    setup.input(
      "text",
      shared_payload("text_message@v0.1"),
      self.on_text,
      required=False,
      contract=TEXT_CONTRACT,
    )
    setup.input(
      "image",
      shared_payload("image_frame@v0.2"),
      self.on_image,
      required=False,
      contract={"owner": "eos", "id": "image_frame@v0.2", "version": "0.2"},
    )
    setup.input(
      "request",
      shared_payload("model_input@v0.1"),
      self.on_request,
      required=False,
      contract={"owner": "ei", "id": "model-input", "version": "1"},
    )
    setup.input(
      "observation",
      shared_payload("model_input@v0.1"),
      self.on_observation,
      required=False,
      cardinality="one",
      contract={"owner": "ei", "id": "model-input", "version": "1"},
    )
    setup.input(
      "cancel",
      shared_payload("model_control@v0.2"),
      self.on_cancel,
      required=False,
      contract={"owner": "ei", "id": "cancel-local", "version": "1"},
    )
    self.text = setup.output(
      "text", shared_payload("text_message@v0.1"), contract=TEXT_CONTRACT
    )

    self.speech = setup.output(
      "speech",
      shared_payload("text_message@v0.1"),
      transport="unix_socket",
      contract={"owner": "shared", "id": "speech-text", "version": "1"},
    )
    setup.route("speech", "eos.hardware.speech.speak@v0.2", "text", owner_delivery=True)

    self.result = setup.output(
      "result",
      shared_payload("model_result@v0.2"),
      contract={"owner": "ei", "id": "result-local", "version": "1"},
    )
    self.decision = setup.output(
      "decision",
      shared_payload("model_result@v0.2"),
      contract={"owner": "ei", "id": "result-local", "version": "1"},
    )
    self.info = setup.output(
      "info",
      shared_payload("model_result@v0.2"),
      contract={"owner": "ei", "id": "info-local", "version": "1"},
    )


@node(
  "ei.cognition.model.llama@v0.2",
  settings=GraphInferenceSettings,
  documentation="ei/cognition/model.md",
  stop_timeout="stop_timeout_seconds",
)
class LlamaInference(GraphInference[GraphInferenceSettings]):
  """Existing llama.cpp graph binding."""

  system2_parent = "request"
  owner_dependencies = ("system2_state_v1",)
