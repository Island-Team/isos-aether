"""SDK declaration for the run-local HTTP inference service."""

from __future__ import annotations

import ipaddress
from typing import Any

from pydantic import Field, ValidationError, field_validator

from ei.lib.node import Node, Reject, Setup, node, shared_payload
from ei.node.cognition.model.infer.runtime import InferenceAdmissionError, InferenceNode
from ei.node.cognition.model.model import (
  MAX_REQUEST_BYTES,
  MAX_RESULT_BYTES,
  InferenceControl,
  InferenceRequest,
  StrictValue,
)

NODE_TYPE = "ei.cognition.model.infer@v0.2"


class InferenceSettings(StrictValue):
  address: str = "127.0.0.1"
  port: int = Field(default=8080, ge=1, le=65535)
  model: str | None = Field(default=None, min_length=1, max_length=128)
  timeout_seconds: float = Field(default=60.0, ge=0.1, le=300)
  max_tokens: int = Field(default=1024, ge=1, le=8192)
  temperature: float = Field(default=0.3, ge=0, le=2)
  enable_thinking: bool = False
  connect_timeout_seconds: float = Field(default=2.0, ge=0.1, le=30)
  stop_timeout_seconds: float = Field(default=3.0, ge=0.1, le=30)
  retained_results: int = Field(default=16, ge=1, le=256)
  max_request_bytes: int = Field(
    default=MAX_REQUEST_BYTES, ge=1024, le=MAX_REQUEST_BYTES
  )
  max_image_bytes: int = Field(default=256 * 1024, ge=1, le=256 * 1024)
  max_response_bytes: int = Field(default=1024 * 1024, ge=1024, le=8 * 1024 * 1024)
  max_result_bytes: int = Field(default=MAX_RESULT_BYTES, ge=1024, le=MAX_RESULT_BYTES)

  @field_validator("address")
  @classmethod
  def validate_address(cls, value: str) -> str:
    # Resolve localhost without DNS; arbitrary resolver work has no Stop bound.
    if value != "localhost":
      ipaddress.ip_address(value)
    return value

  @field_validator("model")
  @classmethod
  def validate_model(cls, value: str | None) -> str | None:
    if value is None:
      return None
    if not value.strip() or any(ord(char) < 32 for char in value):
      raise ValueError("model must be a nonempty printable alias")
    return value


class DirectMediaSettings(InferenceSettings):
  """Private direct-call media budget; the model_request@v0.2 graph wire is unchanged."""

  max_request_bytes: int = Field(default=4 * 1024 * 1024, ge=1024, le=8 * 1024 * 1024)
  max_image_bytes: int = Field(default=2 * 1024 * 1024, ge=1, le=4 * 1024 * 1024)


def _contract(name: str) -> dict[str, str]:
  return {"owner": "ei", "id": name + "-local", "version": "1"}


@node(
  NODE_TYPE,
  documentation="ei/cognition/model.md",
  stop_timeout="stop_timeout_seconds",
)
class ModelInference(Node[InferenceSettings]):
  """Bounded text/image inference through an external llama.cpp HTTP service."""

  def setup(self, setup: Setup) -> None:
    setup.input(
      "request",
      shared_payload("model_request@v0.2"),
      self.on_request,
      required=False,
      description="Submit one inference.",
      contract=_contract("request"),
    )
    setup.input(
      "poll",
      shared_payload("model_control@v0.2"),
      self.on_poll,
      required=False,
      description="Read a retained inference snapshot.",
      contract=_contract("poll"),
    )
    setup.input(
      "cancel",
      shared_payload("model_control@v0.2"),
      self.on_cancel,
      required=False,
      description="Cancel local inference I/O.",
      contract=_contract("cancel"),
    )
    self.result = setup.output(
      "result",
      shared_payload("model_result@v0.2"),
      description="Inference snapshot.",
      contract=_contract("result"),
    )

    self.info = setup.output(
      "info",
      shared_payload("model_result@v0.2"),
      description="Request identity, status, token usage and local elapsed time; text omitted.",
      contract=_contract("info"),
    )
    setup.timer("completed", hz=10, callback=self.on_completed)

  def on_completed(self) -> None:
    self._service.publish_completed()

  def on_start(self) -> None:
    # The service owns exactly one HTTP worker; Stop interrupts and joins it.
    self._service = InferenceNode(
      self.settings.model_dump(exclude={"execution"}),
      self._emit_result,
      self.context.run_id,
      self.context.revision,
    )

  def _emit_result(self, value: dict[str, Any]) -> None:
    payload = value["payload"]
    if payload.get("status") in {"failed", "timeout"}:
      self.logger.warning("model_inference_failed", status=payload["status"])
    self.result.publish(payload)
    self.info.publish({key: item for key, item in payload.items() if key != "text"})

  def _input(self, port: str, payload: dict[str, Any]) -> None:
    try:
      model = InferenceRequest if port == "request" else InferenceControl
      model.model_validate(payload)
    except ValidationError as error:
      raise Reject(str(error)) from error
    try:
      self._service.input({"port": port, "payload": payload})
    except InferenceAdmissionError as error:
      raise Reject(str(error)) from error

  def on_request(self, payload: dict[str, Any]) -> None:
    self._input("request", payload)

  def on_poll(self, payload: dict[str, Any]) -> None:
    self._input("poll", payload)

  def on_cancel(self, payload: dict[str, Any]) -> None:
    self._input("cancel", payload)

  def on_stop(self) -> None:
    if hasattr(self, "_service"):
      self._service.stop()
