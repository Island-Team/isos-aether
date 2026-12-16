"""Bounded chat completions transport and provider-specific options."""

from __future__ import annotations

import json
from collections.abc import Iterator
from contextlib import contextmanager
from dataclasses import dataclass, field
from typing import Any

from ei.core.cognition.model.client import ModelClientError
from ei.core.cognition.model_types import ModelResponse, Usage
from ei.lib.http import HttpCall, HttpResponse
from ei.node.cognition.model.model import MAX_RESULT_BYTES


class LlamaClientError(ModelClientError):
  def __init__(self, code: str, http_status: int | None = None) -> None:
    super().__init__(code)
    self.code, self.http_status = code, http_status


@dataclass(frozen=True)
class OpenAIClient:
  """Chat completions protocol over a caller-owned HTTP lifetime."""

  endpoint: str
  model: str | None
  max_tokens: int
  temperature: float | None
  api_key: str = field(default="", repr=False, kw_only=True)

  def request_options(self) -> dict[str, Any]:
    return {}

  def headers(self) -> dict[str, str]:
    headers = {"Content-Type": "application/json"}
    if self.api_key:
      headers["Authorization"] = "Bearer " + self.api_key
    return headers

  @contextmanager
  def _open(
    self, call: HttpCall, path: str, payload: dict[str, Any] | None = None
  ) -> Iterator[HttpResponse]:
    with call.open(
      self.endpoint.rstrip("/") + path,
      method="GET" if payload is None else "POST",
      body=None
      if payload is None
      else json.dumps(
        payload, ensure_ascii=False, allow_nan=False, separators=(",", ":")
      ).encode(),
      headers=self.headers(),
    ) as response:
      if response.status != 200:
        raise LlamaClientError("backend_http_error", response.status)
      yield response

  def _json(
    self, call: HttpCall, path: str, payload: dict[str, Any] | None = None
  ) -> Any:
    with self._open(call, path, payload) as response:
      return json.loads(response.read())

  def _models_path(self) -> str:
    return "/v1/models"

  def _completion(
    self, call: HttpCall, model: str, messages: list[dict[str, Any]]
  ) -> dict[str, Any]:
    return self._json(
      call,
      "/v1/chat/completions",
      {
        "model": model,
        "messages": messages,
        "max_tokens": self.max_tokens,
        "temperature": self.temperature,
        **self.request_options(),
        "stream": False,
      },
    )

  def _response_model(self, requested: str, actual: Any) -> str:
    if actual != requested:
      raise ValueError("model identity differs from selected alias")
    return requested

  def complete(self, call: HttpCall, messages: list[dict[str, Any]]) -> ModelResponse:
    """Discover at most one loaded alias and request one final completion."""
    try:
      model = self.model
      if model is None:
        catalog = self._json(call, self._models_path())
        candidates = []
        for item in catalog["data"]:
          if item.get("status", {}).get("value") not in (None, "loaded"):
            continue
          candidate = item["id"]
          if (
            not isinstance(candidate, str)
            or not candidate.strip()
            or not candidate.isprintable()
          ):
            raise ValueError("invalid model identity")
          if candidate not in candidates:
            candidates.append(candidate)
        if len(candidates) != 1:
          raise LlamaClientError(
            "model_ambiguous" if candidates else "model_unavailable"
          )
        model = candidates[0]
      body = self._completion(call, model, messages)
      response_model = self._response_model(model, body["model"])
      choice = body["choices"][0]
      text = choice["message"].get("content")
      finish = choice["finish_reason"]
      usage = body.get("usage", {})
      if (
        not isinstance(text, str)
        or finish not in {"stop", "length"}
        or not isinstance(usage, dict)
      ):
        raise ValueError("invalid model response")
      tokens = {
        name: usage.get(name, 0)
        for name in ("prompt_tokens", "completion_tokens", "total_tokens")
      }
      if any(type(value) is not int or value < 0 for value in tokens.values()):
        raise ValueError("invalid token accounting")
      return ModelResponse(
        text=text, model=response_model, finish_reason=finish, usage=Usage(**tokens)
      )
    except LlamaClientError:
      raise
    except (ValueError, KeyError, IndexError, TypeError, AttributeError):
      raise LlamaClientError("invalid_response") from None

  def count_prompt(self, call: HttpCall, messages: list[dict[str, Any]]) -> int:
    """Count the selected backend's rendered text, never serialized HTTP bytes.

    Requires llama-compatible template/tokenizer endpoints. Unsupported providers
    fail explicitly rather than silently substituting a character estimate.
    """
    try:
      rendered = self._json(
        call,
        "/apply-template",
        {
          "messages": messages,
          "model": self.model,
          "add_generation_prompt": True,
          **self.request_options(),
        },
      )
      if not isinstance(rendered.get("prompt"), str):
        raise TypeError("invalid template result")
      result = self._json(
        call,
        "/tokenize",
        {
          "content": rendered["prompt"],
          "model": self.model,
          "add_special": False,
          "parse_special": True,
        },
      )
      tokens = result["tokens"]
      if not isinstance(tokens, list) or any(
        type(token) is not int or token < 0 for token in tokens
      ):
        raise ValueError("invalid tokenizer result")
      return len(tokens)
    except (LlamaClientError, ValueError, KeyError, TypeError, AttributeError) as error:
      raise LlamaClientError("backend_unavailable") from error


@dataclass(frozen=True)
class LlamaClient(OpenAIClient):
  enable_thinking: bool

  def request_options(self) -> dict[str, Any]:
    return {"chat_template_kwargs": {"enable_thinking": self.enable_thinking}}


@dataclass(frozen=True)
class OpenAICompatibleClient(OpenAIClient):
  reasoning_effort: str | None = field(default=None, kw_only=True)
  stream: bool = field(default=False, kw_only=True)

  def _models_path(self) -> str:
    return "/models"

  def _response_model(self, requested: str, actual: Any) -> str:
    # OpenAI can resolve an alias to a dated model snapshot.
    if not isinstance(actual, str) or not actual.strip() or not actual.isprintable():
      raise ValueError("invalid model identity")
    return actual

  def _completion(
    self, call: HttpCall, model: str, messages: list[dict[str, Any]]
  ) -> dict[str, Any]:
    payload: dict[str, Any] = {
      "model": model,
      "messages": messages,
      "stream": self.stream,
    }
    if self.max_tokens:
      payload["max_completion_tokens"] = self.max_tokens
    if self.temperature is not None:
      payload["temperature"] = self.temperature
    if self.reasoning_effort is not None:
      payload["reasoning_effort"] = self.reasoning_effort
    if not self.stream:
      return self._json(call, "/chat/completions", payload)
    payload["stream_options"] = {"include_usage": True}
    with self._open(call, "/chat/completions", payload) as response:
      if response.headers.get_content_type() != "text/event-stream":
        return json.loads(response.read())
      return self._stream_completion(response)

  @staticmethod
  def _stream_completion(response: HttpResponse) -> dict[str, Any]:
    content: list[str] = []
    content_bytes = 0
    data: list[bytes] = []
    model = None
    usage = {}
    finish = None
    for line in response:
      if line.strip(b"\r\n").startswith(b"data:"):
        data.append(line.rstrip(b"\r\n")[5:].removeprefix(b" "))
        continue
      if line.strip(b"\r\n") or not data:
        continue
      event = b"\n".join(data)
      data.clear()
      if event == b"[DONE]":
        break
      chunk = json.loads(event)
      if chunk.get("error"):
        raise LlamaClientError("invalid_response")
      if chunk.get("model"):
        if model is not None and model != chunk["model"]:
          raise ValueError("model identity changed during completion")
        model = chunk["model"]
      if chunk.get("usage") is not None:
        usage = chunk["usage"]
      for choice in chunk.get("choices", []):
        if choice.get("index", 0) != 0:
          continue
        token = choice["delta"].get("content")
        if token is not None:
          if not isinstance(token, str):
            raise ValueError("invalid streamed content")
          content_bytes += len(token.encode())
          if content_bytes > MAX_RESULT_BYTES:
            raise LlamaClientError("response_too_large")
          content.append(token)
        if choice["finish_reason"] is not None:
          finish = choice["finish_reason"]
    else:
      raise ValueError("incomplete completion stream")
    return {
      "model": model,
      "usage": usage,
      "choices": [{"message": {"content": "".join(content)}, "finish_reason": finish}],
    }
