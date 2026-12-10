"""Bounded chat completions transport and provider-specific options."""

from __future__ import annotations

import json
from dataclasses import dataclass, field
from typing import Any

from ei.core.cognition.model.client import ModelClientError
from ei.core.cognition.model_types import ModelResponse, Usage
from ei.lib.http import HttpCall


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
  temperature: float
  api_key: str = field(default="", repr=False, kw_only=True)

  def request_options(self) -> dict[str, Any]:
    return {}

  def headers(self) -> dict[str, str]:
    headers = {"Content-Type": "application/json"}
    if self.api_key:
      headers["Authorization"] = "Bearer " + self.api_key
    return headers

  def _json(
    self, call: HttpCall, path: str, payload: dict[str, Any] | None = None
  ) -> Any:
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
      return json.loads(response.read())

  def complete(self, call: HttpCall, messages: list[dict[str, Any]]) -> ModelResponse:
    """Discover at most one loaded alias and request one final completion."""
    try:
      model = self.model
      if model is None:
        catalog = self._json(call, "/v1/models")
        candidates = []
        for item in catalog["data"]:
          if item.get("status", {}).get("value") not in (None, "loaded"):
            continue
          candidate = item["id"]
          if (
            not isinstance(candidate, str)
            or not 1 <= len(candidate) <= 128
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
      body = self._json(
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
      choice = body["choices"][0]
      text = choice["message"].get("content")
      finish = choice["finish_reason"]
      usage = body.get("usage", {})
      if (
        not isinstance(text, str)
        or body["model"] != model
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
        text=text, model=model, finish_reason=finish, usage=Usage(**tokens)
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
