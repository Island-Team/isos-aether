"""Provider-independent completion values and the cognition model protocol."""

from __future__ import annotations

from collections.abc import Callable
from typing import Literal, Protocol, runtime_checkable

from pydantic import BaseModel

ReasoningEffort = Literal["none", "low", "medium", "high"]


class ContentPart(BaseModel):
  """One part of a multimodal message (OpenAI content-parts wire shape)."""

  type: Literal["text", "image_url"]
  text: str | None = None
  image_url: dict[str, str] | None = None


class ChatMessage(BaseModel):
  role: Literal["system", "user", "assistant"]
  content: str | list[ContentPart]


class Usage(BaseModel):
  prompt_tokens: int = 0
  completion_tokens: int = 0
  total_tokens: int = 0


class ModelResponse(BaseModel):
  """One completion: the assistant text plus token accounting."""

  text: str
  thinking: str | None = None
  model: str = ""
  usage: Usage = Usage()
  finish_reason: str = ""


class ModelStreamDelta(BaseModel):
  """One provider-visible text fragment from a streaming completion.

  ``reasoning`` is emitted only when the endpoint explicitly returns a
  separate reasoning field. It is not inferred from, or extracted out of,
  the assistant answer.
  """

  kind: Literal["content", "reasoning"]
  text: str
  model: str = ""


@runtime_checkable
class DecisionModel(Protocol):
  """One completion request, one response. Retry policy lives in the caller."""

  async def complete(
    self,
    messages: list[ChatMessage],
    *,
    max_tokens: int | None = None,
    temperature: float | None = None,
    reasoning_effort: Literal["none", "low", "medium", "high"] | None = None,
    on_delta: Callable[[ModelStreamDelta], None] | None = None,
  ) -> ModelResponse: ...
