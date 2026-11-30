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
from typing import Any

from ei.lib.clock import SYSTEM_CLOCK
from ei.lib.http import HttpCall, HttpError, HttpLimits
from ei.node.cognition.model.infer_client import (
  LlamaClient,
  LlamaClientError,
  OpenAIClient,
)
from ei.node.cognition.model.infer_types import DirectMediaSettings, InferenceSettings
from ei.node.cognition.model.model import (
  ImagePart,
  InferenceControl,
  InferenceRequest,
  compact_json,
)


class InferenceAdmissionError(ValueError):
  """Recoverable validation or admission failure at the explicit input boundary."""


class InferenceNode:
  """Run-local inference service; request, poll and cancel are explicit inputs."""

  def __init__(
    self,
    settings: dict[str, Any] | InferenceSettings,
    emit: Callable[[dict[str, Any]], None],
    run_id: str,
    revision: str,
    *,
    direct_media: bool = False,
    client: OpenAIClient | None = None,
    max_text_bytes: int | None = None,
  ) -> None:
    settings_type = DirectMediaSettings if direct_media else InferenceSettings
    self.settings = (
      settings
      if isinstance(settings, settings_type)
      else settings_type.model_validate(settings)
    )
    self._validation_context = (
      {
        "max_request_bytes": self.settings.max_request_bytes,
        "max_image_bytes": self.settings.max_image_bytes,
      }
      if direct_media
      else None
    )
    self._client = client
    self._max_text_bytes = max_text_bytes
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

  def ready(self) -> bool:
    # Lifecycle readiness only: backend availability is established by each call.
    return not self._stopped

  def input(self, value: dict[str, Any]) -> None:
    if set(value) != {"port", "payload"} or value["port"] not in {
      "request",
      "poll",
      "cancel",
    }:
      raise InferenceAdmissionError("invalid inference input")
    port, payload = value["port"], value["payload"]
    request = (
      InferenceRequest.model_validate(payload, context=self._validation_context)
      if port == "request"
      else InferenceControl.model_validate(payload)
    )
    with self._lock:
      if self._stopped:
        raise InferenceAdmissionError("inference node stopped")
      key = request.request_id
      if port == "request":
        assert isinstance(request, InferenceRequest)
        encoded = compact_json(request.model_dump())
        if len(encoded) > self.settings.max_request_bytes:
          raise InferenceAdmissionError("inference request exceeds configured bound")
        for message in request.messages:
          if isinstance(message.content, list):
            for part in message.content:
              if isinstance(part, ImagePart):
                image = part.image_url.url.partition(",")[2]
                decoded_bytes = len(image) // 4 * 3 - (
                  len(image) - len(image.rstrip("="))
                )
                if decoded_bytes > self.settings.max_image_bytes:
                  raise InferenceAdmissionError(
                    "inference image exceeds configured bound"
                  )
        signature = hashlib.sha256(encoded).hexdigest()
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
            target=self._run, args=(request,), daemon=True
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

  def _run(self, request: InferenceRequest) -> None:
    started = SYSTEM_CLOCK.monotonic()
    key = request.request_id
    result = self._result(key, "failed", error_code="backend_unavailable")
    limits = HttpLimits(
      self.settings.timeout_seconds,
      self.settings.connect_timeout_seconds,
      self.settings.max_request_bytes,
      self.settings.max_response_bytes,
    )
    call = HttpCall(limits)
    address = (
      "127.0.0.1" if self.settings.address == "localhost" else self.settings.address
    )
    host = f"[{address}]" if ":" in address else address
    client = self._client or LlamaClient(
      f"http://{host}:{self.settings.port}",
      self.settings.model,
      self.settings.max_tokens,
      self.settings.temperature,
      self.settings.enable_thinking,
    )
    try:
      with self._lock:
        self._call = call
        if self._cancel.is_set():
          call.cancel(self._abort_status or "cancelled")
      with call:
        response = client.complete(
          call, [message.model_dump() for message in request.messages]
        )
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
          or len(compact_json(result)) > self.settings.max_result_bytes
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
