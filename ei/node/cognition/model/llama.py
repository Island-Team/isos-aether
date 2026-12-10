"""Llama-specific inference with standard text messages and separate image input."""

from __future__ import annotations

import copy
import threading
from typing import Any, Literal, TypeVar

from pydantic import Field, model_validator

from ei.lib.clock import utc_timestamp
from ei.lib.node import (
  Node,
  Reject,
  Setup,
  compile_node,
  input_sources,
  node,
  shared_payload,
)
from ei.node.bridge.command.robot_context import action_object, canonical
from ei.node.cognition.context.context import TEXT_CONTRACT
from ei.node.cognition.model.infer_client import OpenAIClient
from ei.node.cognition.model.infer_runtime import InferenceNode
from ei.node.cognition.model.infer_types import DirectMediaSettings
from ei.node.cognition.model.model_input import bind_model_input, bind_request


class GraphInferenceSettings(DirectMediaSettings):
  input_protocol: Literal["legacy", "model_input/1"] = "legacy"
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


GraphSettings = TypeVar("GraphSettings", bound=GraphInferenceSettings)


class GraphInference(Node[GraphSettings]):
  @staticmethod
  def validate_input_binding(
    settings: dict[str, Any], port: str, sources: list[dict[str, Any]]
  ) -> None:
    if port == "request" and settings.get("input_protocol") != "model_input/1":
      raise ValueError("large model requests require model_input/1")
    if port != "image":
      return
    if settings.get("modalities") == "text":
      raise ValueError("text-only inference cannot bind an image input")
    if settings["input_protocol"] == "model_input/1" and len(sources) != 1:
      raise ValueError("model_input/1 requires a single declared image producer")

  def _provider(self) -> OpenAIClient | None:
    return None

  def _supports_image(self) -> bool:
    return True

  def _node_path(self) -> str:
    if hasattr(self, "_owner_node_path"):
      return self._owner_node_path
    return compile_node(type(self)).id.split("@")[0].replace(".", "/")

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
      "cancel",
      shared_payload("model_control@v0.2"),
      self.on_cancel,
      required=False,
      contract={"owner": "ei", "id": "cancel-local", "version": "1"},
    )
    self.text = setup.output(
      "text", shared_payload("text_message@v0.1"), contract=TEXT_CONTRACT
    )

    self.result = setup.output(
      "result",
      shared_payload("model_result@v0.2"),
      contract={"owner": "ei", "id": "result-local", "version": "1"},
    )
    self.info = setup.output(
      "info",
      shared_payload("model_result@v0.2"),
      contract={"owner": "ei", "id": "info-local", "version": "1"},
    )

  def _bind_owner(
    self, owner: Any, runtime: Any, instance: dict[str, Any], node_path: str
  ) -> None:
    self._owner_node_path = node_path

  def on_start(self) -> None:
    self._lock = threading.RLock()
    self._wake = threading.Event()
    self._closed = False
    self._image: dict[str, Any] | None = None
    self._pending: dict[str, Any] | None = None
    self._last: dict[str, Any] = {}
    self._prepared: dict[str, Any] | None = None
    self._submitted = False
    self._image_source: str | None = None
    if self.settings.input_protocol == "model_input/1":
      binding = self.context.instance.get("inputs", {}).get("image")
      if binding is not None:
        sources = input_sources(binding)
        self.validate_input_binding(self.settings.model_dump(), "image", sources)
        self._image_source = sources[0]["node"]
    self._service = InferenceNode(
      self.settings,
      self._receive,
      self.context.run_id,
      self.context.revision,
      direct_media=True,
      client=self._provider(),
      max_text_bytes=self.settings.max_text_bytes,
      token_limits=(
        self.settings.context_window_tokens,
        self.settings.image_token_reserve,
      ),
    )
    self.spawn("model-completion", self._run)

  def _receive(self, value: dict[str, Any]) -> None:
    with self._lock:
      payload = value["payload"]
      if self._pending is None or (
        payload["request_id"] != self._pending["message_id"]
        or payload["run_id"] != self.context.run_id
        or payload["revision"] != self.context.revision
      ):
        return
      if self._closed and payload["status"] != "cancelled":
        return
      changed = self._last != payload
      self._last = payload
    if changed:
      self.result.publish(payload)
      self.info.publish({key: item for key, item in payload.items() if key != "text"})

  def on_image(self, value: dict[str, Any]) -> None:
    with self._lock:
      if self._supports_image():
        self._image = copy.deepcopy(value)

  def on_cancel(self, value: dict[str, Any]) -> None:
    if self.settings.input_protocol == "model_input/1":
      with self._lock:
        if self._pending is None or self._pending["message_id"] != value["request_id"]:
          raise Reject("cancel request ID does not match pending inference")
        if self._submitted:
          self._service.input({"port": "cancel", "payload": value})
        else:
          self._receive(
            {
              "payload": {
                "request_id": value["request_id"],
                "run_id": self.context.run_id,
                "revision": self.context.revision,
                "model": self.settings.model,
                "status": "cancelled",
              }
            }
          )
          self._pending = None
          self._prepared = None
      return
    with self._lock:
      self._closed = True
      last = copy.deepcopy(self._last)
    self._service.stop()
    if last.get("status") == "running":
      self._receive({"payload": {**last, "status": "cancelled"}})

  def on_text(self, value: dict[str, Any]) -> None:
    with self._lock:
      if self._closed:
        raise Reject("model inference stopped for this Run")
      if self._pending is not None:
        raise Reject("model inference busy")
      if self.settings.input_protocol == "model_input/1":
        try:
          self._prepared = bind_model_input(
            value, self._image, self._image_source, self.settings
          )
        except (KeyError, TypeError, ValueError) as error:
          raise Reject("invalid model_input/1 request or image binding") from error
      self._last = {}
      self._budgeted = False
      self._submitted = False
      self._pending = copy.deepcopy(value)
      self._wake.set()

  def on_request(self, value: dict[str, Any]) -> None:
    """Admit a complete request without the small text_message envelope."""
    with self._lock:
      if self.settings.input_protocol != "model_input/1":
        raise Reject("large model requests require model_input/1")
      if self._closed:
        raise Reject("model inference stopped for this Run")
      if self._pending is not None:
        raise Reject("model inference busy")
      if self.settings.model is None:
        raise Reject("budgeted model requests require an explicit model alias")
      prepared = bind_request(
        value, value["request_id"], self._image, self._image_source, self.settings
      )
      self._prepared = prepared
      self._budgeted = True
      self._last = {}
      self._submitted = False
      self._pending = {
        "message_id": value["request_id"],
        "source_id": self._node_path(),
        "source_time": utc_timestamp(),
        "sequence": 0,
        "text": "",
      }
      self._wake.set()

  def status(self) -> dict[str, Any]:
    with self._lock:
      return {**copy.deepcopy(self._last), "budget": self._service.budget_status()}

  def _run(self, stopped: threading.Event) -> None:
    while not stopped.is_set():
      if not self._wake.wait(self.settings.poll_interval_seconds):
        continue
      self._wake.clear()
      with self._lock:
        value = self._pending
        prepared = self._prepared
        image = copy.deepcopy(self._image) if prepared is None else None
        budgeted = getattr(self, "_budgeted", False)
      if value is None:
        continue
      try:
        key = value["message_id"]
        if prepared is None:
          parsed = (
            action_object(value["text"])
            if value["text"].lstrip().startswith("{")
            else None
          )
          messages = (
            parsed["messages"]
            if parsed is not None and "messages" in parsed
            else [{"role": "user", "content": value["text"]}]
          )
          if image is not None and (
            parsed is None or parsed.get("use_image") is not False
          ):
            messages[-1]["content"] = [
              {"type": "text", "text": messages[-1]["content"]},
              {
                "type": "image_url",
                "image_url": {"url": "data:image/jpeg;base64," + image["data"]},
              },
            ]
          prepared = {"request_id": key, "messages": messages}
        with self._lock:
          if self._pending is not value or self._closed or stopped.is_set():
            continue
          self._service.input(
            {"port": "request", "payload": prepared}, budgeted=budgeted
          )
          self._submitted = True
        result: dict[str, Any] = {}
        while not stopped.is_set():
          with self._lock:
            self._service.input({"port": "poll", "payload": {"request_id": key}})
            result = copy.deepcopy(self._last)
          if result.get("status") != "running":
            break
          stopped.wait(self.settings.poll_interval_seconds)
        if result.get("status") in {"cancelled", "timeout"}:
          self._service.wait_for_worker()
        if not stopped.is_set() and not self._closed:
          if (
            result.get("status") != "completed" or result.get("finish_reason") != "stop"
          ):
            raise ValueError("model inference did not complete")
          with self._lock:
            self._pending = None
            self._prepared = None
          self.text.publish(
            {
              **value,
              "source_id": self._node_path(),
              "text": result["text"],
            }
          )
      except (OSError, ValueError, TypeError, KeyError) as error:
        if not stopped.is_set() and not self._closed:
          self.logger.warning("model_inference_failed", error_type=type(error).__name__)
        if (
          not stopped.is_set()
          and not self._closed
          and self.settings.input_protocol == "legacy"
        ):
          with self._lock:
            if self._pending is value:
              self._pending = None
              self._prepared = None
          self.text.publish(
            {
              **value,
              "source_id": self._node_path(),
              "text": canonical(
                {
                  "request_id": value["message_id"],
                  "ok": False,
                  "outcome": "rejected",
                  "error": str(error)[:512],
                }
              ),
            }
          )
      finally:
        with self._lock:
          if self._pending is value:
            self._pending = None
            self._prepared = None

  def on_stop(self) -> None:
    if hasattr(self, "_service"):
      self._service.stop()
    self._wake.set()


@node(
  "ei.cognition.model.llama@v0.2",
  settings=GraphInferenceSettings,
  documentation="ei/cognition/model.md",
  stop_timeout="stop_timeout_seconds",
)
class LlamaInference(GraphInference[GraphInferenceSettings]):
  """Existing llama.cpp graph binding."""
