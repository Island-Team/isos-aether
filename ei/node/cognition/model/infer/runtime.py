"""One bounded llama.cpp HTTP inference at a time, retained for owner polling.

The worker never publishes into the owner's graph from another thread. Only an
admitted input call emits a snapshot. Closing the socket cancels local I/O; it
cannot prove that an independently supervised server has stopped computing.
"""

from __future__ import annotations

import copy
import hashlib
import threading
from collections import OrderedDict
from collections.abc import Callable
from typing import TYPE_CHECKING, Any

from ei.lib.clock import SYSTEM_CLOCK
from ei.lib.http import HttpCall, HttpError
from ei.node.cognition.model.infer.client import (
  LlamaClient,
  LlamaClientError,
  OpenAIClient,
)
from ei.node.cognition.model.model import (
  MAX_RESULT_BYTES,
  InferenceControl,
  InferenceRequest,
  LargeInferenceRequest,
  compact_json,
)

if TYPE_CHECKING:
  from ei.node.cognition.model.settings import InferenceExecutionSettings


class InferenceAdmissionError(ValueError):
  """Recoverable validation or admission failure at the explicit input boundary."""


class InferenceNode:
  """Run-local inference service; request, poll and cancel are explicit inputs."""

  def __init__(
    self,
    settings: dict[str, Any] | InferenceExecutionSettings,
    emit: Callable[[dict[str, Any]], None],
    run_id: str,
    revision: str,
    *,
    direct_media: bool = False,
    client: OpenAIClient | None = None,
    max_text_bytes: int | None = None,
    token_limits: tuple[int, int] | None = None,
  ) -> None:
    from ei.node.cognition.model.settings import (
      DirectMediaSettings,
      InferenceExecutionSettings,
      InferenceSettings,
    )

    settings_type = DirectMediaSettings if direct_media else InferenceSettings
    self.settings = (
      settings
      if isinstance(settings, InferenceExecutionSettings)
      else settings_type.model_validate(settings)
    )
    self._validation_context = self.settings.media_limits()
    self._request_type = LargeInferenceRequest if direct_media else InferenceRequest
    self._client = client
    self._max_text_bytes = max_text_bytes
    self._token_limits = token_limits
    self._emit = emit
    self._run_id, self._revision = run_id, revision
    self._lock = threading.RLock()
    self._records: OrderedDict[str, tuple[str, dict[str, Any]]] = OrderedDict()
    self._thread: threading.Thread | None = None
    self._call: HttpCall | None = None
    self._cancel = threading.Event()
    self._active: str | None = None
    self._abort_status: str | None = None
    self._stopped = False
    self._completed: list[dict[str, Any]] = []
    self._budget: dict[str, Any] = {}
    self._latest_request: dict[str, Any] | None = None

  def budget_status(self) -> dict[str, Any]:
    with self._lock:
      return copy.deepcopy(self._budget)

  def request_snapshot(self, request_id: str) -> dict[str, Any] | None:
    """Render the last submitted prompt without media bytes or transport settings."""
    with self._lock:
      trace = self._latest_request
      if self._stopped or trace is None or trace["request_id"] != request_id:
        return None
      return copy.deepcopy(trace)

  @staticmethod
  def _request_preview(
    request: InferenceRequest | LargeInferenceRequest,
  ) -> dict[str, Any]:
    remaining = MAX_RESULT_BYTES
    messages: list[dict[str, Any]] = []
    trace = {"request_id": request.request_id, "messages": messages, "truncated": False}
    for message in request.messages:
      parts: list[dict[str, str]] = []
      messages.append({"role": message.role, "parts": parts})
      if isinstance(message.content, str):
        content = [message.content]
      else:
        content = [
          part.text if part.type == "text" else None for part in message.content
        ]
      for text in content:
        remaining -= 32  # Bound metadata as well as text for multipart prompts.
        if remaining <= 0:
          trace["truncated"] = True
          return trace
        if text is None:
          parts.append({"type": "image"})
          continue
        encoded = text.encode()
        parts.append(
          {"type": "text", "text": encoded[:remaining].decode(errors="ignore")}
        )
        if len(encoded) > remaining:
          trace["truncated"] = True
          return trace
        remaining -= len(encoded)
    return trace

  def ready(self) -> bool:
    # Lifecycle readiness only: backend availability is established by each call.
    return not self._stopped

  def input(self, value: dict[str, Any], *, budgeted: bool = False) -> None:
    if budgeted and self._token_limits is None:
      raise InferenceAdmissionError("model token limits are not configured")
    if set(value) != {"port", "payload"} or value["port"] not in {
      "request",
      "poll",
      "cancel",
    }:
      raise InferenceAdmissionError("invalid inference input")
    port, payload = value["port"], value["payload"]
    request = (
      self._request_type.model_validate(payload, context=self._validation_context)
      if port == "request"
      else InferenceControl.model_validate(payload)
    )
    with self._lock:
      if self._stopped:
        raise InferenceAdmissionError("inference node stopped")
      key = request.request_id
      if port == "request":
        assert isinstance(request, (InferenceRequest, LargeInferenceRequest))
        encoded = compact_json(request.model_dump())
        signature = hashlib.sha256(
          encoded + (b"\x00token-budget-v1" if budgeted else b"")
        ).hexdigest()
        if key in self._records:
          if self._records[key][0] != signature:
            raise InferenceAdmissionError("inference request ID conflict")
        else:
          if self._thread is not None and self._thread.is_alive():
            raise InferenceAdmissionError("inference node busy")
          while len(self._records) >= self.settings.retained_results:
            self._records.popitem(last=False)
          self._records[key] = (signature, self._result(key, "running"))
          self._cancel.clear()
          self._abort_status = None
          self._active = key
          self._thread = threading.Thread(
            target=self._run, args=(request, budgeted), daemon=True
          )
          self._thread.start()
      elif key not in self._records:
        raise InferenceAdmissionError("unknown inference request ID")
      elif port == "cancel" and self._records[key][1]["status"] == "running":
        self._abort("cancelled")
        self._records[key] = (
          self._records[key][0],
          self._result(key, self._abort_status or "cancelled"),
        )
      result = copy.deepcopy(self._records[key][1])
    self._emit({"port": "result", "payload": result})

  def publish_completed(self) -> None:
    """Publish retained terminal transitions on the SDK timer thread."""
    with self._lock:
      completed, self._completed = self._completed, []
    for result in completed:
      self._emit({"port": "result", "payload": result})

  def _result(self, key: str, status: str, **fields: Any) -> dict[str, Any]:
    return {
      "request_id": key,
      "run_id": self._run_id,
      "revision": self._revision,
      "status": status,
      "model": self.settings.model,
      **fields,
    }

  def _abort(self, status: str) -> None:
    with self._lock:
      if self._active is None:
        return
      # The first cancellation cause wins over a simultaneous timeout.
      if self._abort_status is None:
        self._abort_status = status
      self._cancel.set()
      if self._call is not None:
        self._call.cancel(status)
        self._abort_status = self._call.reason or self._abort_status

  def _run(
    self, request: InferenceRequest | LargeInferenceRequest, budgeted: bool = False
  ) -> None:
    started = SYSTEM_CLOCK.monotonic()
    key = request.request_id
    result = self._result(key, "failed", error_code="backend_unavailable")
    call = HttpCall(self.settings.http_limits())
    client = self._client
    if client is None:
      from ei.node.cognition.model.settings import InferenceSettings

      assert isinstance(self.settings, InferenceSettings)
      address = (
        "127.0.0.1" if self.settings.address == "localhost" else self.settings.address
      )
      host = f"[{address}]" if ":" in address else address
      client = LlamaClient(
        f"http://{host}:{self.settings.port}",
        self.settings.model,
        self.settings.max_tokens,
        self.settings.temperature,
        self.settings.enable_thinking,
      )
    settings = self.settings
    window, reserve = self._token_limits or (0, 0)
    try:
      with self._lock:
        self._call = call
        if self._cancel.is_set():
          call.cancel(self._abort_status or "cancelled")
      with call:
        if budgeted:
          messages = [message.model_dump() for message in request.messages]
          images = 0
          for message in messages:
            if isinstance(message["content"], list):
              images += sum(part["type"] == "image_url" for part in message["content"])
              message["content"] = [
                p for p in message["content"] if p["type"] == "text"
              ]
          with self._lock:
            self._budget = {
              "request_id": key,
              "available_input_tokens": window - settings.max_tokens,
              "context_window_tokens": window,
              "output_token_reserve": settings.max_tokens,
              "image_token_reserve": images * reserve,
              "error": "token_count_unavailable",
            }
          text_tokens = client.count_prompt(call, messages)
          input_tokens = text_tokens + images * reserve
          with self._lock:
            self._budget.update(
              text_tokens=text_tokens, input_tokens=input_tokens, error=None
            )
          if input_tokens + settings.max_tokens > window:
            with self._lock:
              self._budget["error"] = "context_token_budget_exceeded"
            raise LlamaClientError("request_too_large")
        preview = self._request_preview(request)
        with self._lock:
          if not self._cancel.is_set():
            self._latest_request = preview
        response = client.complete(
          call, [message.model_dump() for message in request.messages]
        )
        if budgeted:
          with self._lock:
            self._budget["reported_prompt_tokens"] = response.usage.prompt_tokens
          if response.usage.prompt_tokens + settings.max_tokens > window:
            with self._lock:
              self._budget["error"] = "context_token_budget_exceeded"
            raise LlamaClientError("request_too_large")
      status = (
        "completed"
        if response.finish_reason == "stop" and response.text.strip()
        else "incomplete"
      )
      result = self._result(
        key,
        status,
        model=response.model,
        text=response.text,
        finish_reason=response.finish_reason,
        usage=response.usage.model_dump(),
      )
    except LlamaClientError as exc:
      details = {} if exc.http_status is None else {"http_status": exc.http_status}
      result = self._result(key, "failed", error_code=exc.code, **details)
    except HttpError as exc:
      if exc.code in {"timeout", "cancelled"}:
        self._abort(exc.code)
      else:
        code = (
          exc.code
          if exc.code in {"response_too_large", "request_too_large"}
          else "backend_unavailable"
        )
        result = self._result(key, "failed", error_code=code)
    finally:
      call.close()
      with self._lock:
        if self._abort_status is not None:
          result = self._result(key, self._abort_status)
        elapsed_ms = round((SYSTEM_CLOCK.monotonic() - started) * 1000, 3)
        result["elapsed_ms"] = elapsed_ms
        answer_exceeds_budget = (
          result["status"] == "completed"
          and self._max_text_bytes is not None
          and len(result["text"].encode()) > self._max_text_bytes
        )
        if (
          answer_exceeds_budget
          or len(compact_json(result)) > self.settings.result_limit()
        ):
          result = self._result(
            key, "failed", error_code="response_too_large", elapsed_ms=elapsed_ms
          )
        self._records[key] = (self._records[key][0], result)
        if not self._stopped:
          self._completed.append(copy.deepcopy(result))
          self._completed = self._completed[-self.settings.retained_results :]
        self._call = None
        self._active = None

  def stop(self) -> None:
    with self._lock:
      self._stopped = True
      self._abort("cancelled")
    self.wait_for_worker()

  def wait_for_worker(self) -> None:
    """Wait for the active HTTP worker to release its resources."""
    with self._lock:
      thread = self._thread
    if thread is not None:
      thread.join(timeout=self.settings.stop_timeout_seconds)
      if thread.is_alive():
        raise InferenceAdmissionError(
          "inference node stop did not prove local quiescence"
        )
