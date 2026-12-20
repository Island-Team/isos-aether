"""Llama-specific inference with standard text messages and separate image input."""

from __future__ import annotations

import copy
import threading
from typing import TYPE_CHECKING, Any, TypeVar

from ei.lib.clock import utc_timestamp
from ei.lib.node import (
  Node,
  Publisher,
  Reject,
  compile_node,
  input_sources,
  shared_payload,
)
from ei.node.cognition.model.infer.client import OpenAIClient
from ei.node.cognition.model.infer.runtime import InferenceNode
from ei.node.cognition.model.llama.input import bind_model_input, bind_request

if TYPE_CHECKING:
  from ei.node.cognition.model.llama import GraphInferenceSettings
  from ei.node.cognition.model.openai import OpenAISettings


GraphSettings = TypeVar(
  "GraphSettings", bound="GraphInferenceSettings | OpenAISettings"
)


class GraphRuntime(Node[GraphSettings]):
  result: Publisher
  info: Publisher
  text: Publisher
  speech: Publisher

  @staticmethod
  def validate_input_binding(
    settings: dict[str, Any], port: str, sources: list[dict[str, Any]]
  ) -> None:
    if port != "image":
      return
    if settings.get("modalities") == "text":
      raise ValueError("text-only inference cannot bind an image input")
    if len(sources) != 1:
      raise ValueError("model_input/1 requires a single declared image producer")

  def _inference_settings(self) -> GraphSettings:
    return self.settings

  def _provider(self) -> OpenAIClient | None:
    return None

  def _supports_image(self) -> bool:
    return True

  def _node_path(self) -> str:
    if hasattr(self, "_owner_node_path"):
      return self._owner_node_path
    return compile_node(type(self)).id.split("@")[0].replace(".", "/")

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
    self._observing = False
    self._next: tuple[str, dict[str, Any], bool] | None = None
    self._prepared: dict[str, Any] | None = None
    self._submitted = False
    self._accepted_requests = 0
    self._image_source: str | None = None
    binding = self.context.instance.get("inputs", {}).get("image")
    if binding is not None:
      sources = input_sources(binding)
      self.validate_input_binding(self.settings.model_dump(), "image", sources)
      self._image_source = sources[0]["node"]
    settings = self._inference_settings()
    self._service = InferenceNode(
      settings,
      self._receive,
      self.context.run_id,
      self.context.revision,
      direct_media=True,
      client=self._provider(),
      max_text_bytes=self.settings.text_limit(),
      token_limits=self.settings.token_budget(),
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
      speech = None
      if payload["status"] == "completed" and payload.get("finish_reason") == "stop":
        answer = {
          **self._pending,
          "source_id": self._node_path(),
          "text": payload["text"],
        }
        if payload["text"] and not self._observing:
          speech = {
            "message_id": payload["request_id"],
            "source_id": answer["source_id"],
            "source_time": utc_timestamp(),
            "sequence": 0,
            "text": payload["text"],
          }
        codec = shared_payload("text_message@v0.1")
        try:
          codec.validate(answer)
          if speech is not None:
            codec.validate(speech)
        except (TypeError, ValueError):
          payload = {
            key: value
            for key, value in payload.items()
            if key in {"request_id", "run_id", "revision", "model", "elapsed_ms"}
          }
          payload.update(status="failed", error_code="response_too_large")
          speech = None
      changed = self._last != payload
      self._last = payload
    if changed:
      self.result.publish(payload)
      self.info.publish({key: item for key, item in payload.items() if key != "text"})
      if speech is not None:
        self.speech.publish(speech)

  def on_image(self, value: dict[str, Any]) -> None:
    with self._lock:
      if self._supports_image():
        self._image = copy.deepcopy(value)

  def on_cancel(self, value: dict[str, Any]) -> None:
    with self._lock:
      if self._next is not None and self._next[0] == value["request_id"]:
        self._next = None
        return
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
              "model": self._service.settings.model,
              "status": "cancelled",
            }
          }
        )
        self._pending = None
        self._prepared = None
        self._advance()

  def _check_request_limit(self) -> None:
    limit = self.settings.submission_limit()
    if limit and self._accepted_requests >= limit:
      raise Reject("model request limit reached for this Run")

  def on_text(self, value: dict[str, Any]) -> None:
    with self._lock:
      if self._closed:
        raise Reject("model inference stopped for this Run")
      if self._pending is not None:
        raise Reject("model inference busy")
      self._check_request_limit()
      try:
        prepared = bind_model_input(
          value, self._image, self._image_source, self.settings
        )
      except (KeyError, TypeError, ValueError) as error:
        raise Reject("invalid model_input/1 request or image binding") from error
      self._accepted_requests += 1
      self._prepared = prepared
      self._last = {}
      self._budgeted = False
      self._observing = False
      self._submitted = False
      self._pending = copy.deepcopy(value)
      self._wake.set()

  def on_request(self, value: dict[str, Any]) -> None:
    self._offer(value, observing=False)

  def on_observation(self, value: dict[str, Any]) -> None:
    """Keep only the latest fully bound observation while inference is occupied."""
    self._offer(value, observing=True)

  def _offer(self, value: dict[str, Any], *, observing: bool) -> None:
    with self._lock:
      if self._closed:
        raise Reject("model inference stopped for this Run")
      if self._pending is not None:
        if self._next is not None and not self._next[2]:
          if observing:
            return
          raise Reject("model inference busy")
        if not observing and not self._observing:
          raise Reject("model inference busy")
      if self.settings.token_budget() is not None and self.settings.model is None:
        raise Reject("budgeted model requests require an explicit model alias")
      self._check_request_limit()
      key = value["request_id"]
      prepared = bind_request(
        value, key, self._image, self._image_source, self.settings
      )
      self._accepted_requests += 1
      self._next = (key, prepared, observing)
      self._advance()

  def _advance(self) -> None:
    if self._closed or self._pending is not None or self._next is None:
      return
    key, self._prepared, self._observing = self._next
    self._next = None
    self._budgeted = self.settings.token_budget() is not None
    self._last = {}
    self._submitted = False
    self._pending = {
      "message_id": key,
      "source_id": self._node_path(),
      "source_time": utc_timestamp(),
      "sequence": 0,
      "text": "",
    }
    self._wake.set()

  def model_request_snapshot(self, request_id: str) -> dict[str, Any] | None:
    return self._service.request_snapshot(request_id)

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
        budgeted = getattr(self, "_budgeted", False)
      if value is None:
        continue
      try:
        key = value["message_id"]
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
        self._service.wait_for_worker()
        if not stopped.is_set() and not self._closed:
          if (
            result.get("status") != "completed" or result.get("finish_reason") != "stop"
          ):
            raise ValueError("model inference did not complete")
          with self._lock:
            self._pending = None
            self._prepared = None
            self._advance()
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
      finally:
        with self._lock:
          if self._pending is value:
            self._pending = None
            self._prepared = None
            if not stopped.is_set():
              self._advance()

  def on_stop(self) -> None:
    with self._lock:
      self._closed = True
      self._next = None
    if hasattr(self, "_service"):
      self._service.stop()
    self._wake.set()
