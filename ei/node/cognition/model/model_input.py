"""Bind a model_input/1 request to the declared producer's exact frame."""

import base64
import hashlib
from typing import Any, Literal

from pydantic import Field

from ei.node.bridge.command.robot_context import action_object
from ei.node.cognition.model.infer_types import DirectMediaSettings
from ei.node.cognition.model.model import ImagePart, LargeInferenceRequest, StrictValue


class ImageReference(StrictValue):
  source_node: str = Field(min_length=1)
  source_time_ns: int = Field(ge=0)
  clock: Literal["system", "simulation", "monotonic"]
  sequence: int = Field(ge=0)
  frame_id: str = Field(min_length=1, max_length=128)
  data_sha256: str = Field(pattern=r"^[0-9a-f]{64}$")


class ModelInput(LargeInferenceRequest):
  protocol: Literal["model_input/1"]
  image_ref: ImageReference | None


def bind_model_input(
  text: dict[str, Any],
  image: dict[str, Any] | None,
  source_node: str | None,
  settings: DirectMediaSettings,
) -> dict[str, Any]:
  return bind_request(
    action_object(text["text"]), text["message_id"], image, source_node, settings
  )


def bind_request(
  payload: dict[str, Any],
  request_id: str,
  image: dict[str, Any] | None,
  source_node: str | None,
  settings: DirectMediaSettings,
) -> dict[str, Any]:
  """Share exact identity/media admission for text and large request ports."""
  limits = {
    "max_request_bytes": settings.max_request_bytes,
    "max_image_bytes": settings.max_image_bytes,
    "max_text_chars": 1048576,
  }
  value = ModelInput.model_validate(payload, context=limits)
  if request_id != value.request_id:
    raise ValueError("model request identity mismatch")
  if any(
    isinstance(part, ImagePart)
    for message in value.messages
    if isinstance(message.content, list)
    for part in message.content
  ):
    raise ValueError("model_input/1 images must use the bound image port")
  request = value.model_dump(exclude={"protocol", "image_ref"})
  if value.image_ref is not None:
    ref = value.image_ref
    if image is None or source_node != ref.source_node:
      raise ValueError("model image source unavailable or mismatched")
    if image["encoding"] != "jpeg" or image["sample"] != ref.model_dump(
      exclude={"source_node", "data_sha256"}
    ):
      raise ValueError("model image frame mismatch")
    encoded = image["data"]
    if len(encoded) > 4 * ((settings.max_image_bytes + 2) // 3):
      raise ValueError("model image exceeds configured bound")
    raw = base64.b64decode(encoded, validate=True)
    if hashlib.sha256(raw).hexdigest() != ref.data_sha256:
      raise ValueError("model image digest mismatch")
    message = next(
      (item for item in reversed(request["messages"]) if item["role"] == "user"),
      None,
    )
    if message is None:
      raise ValueError("model image requires a user message")
    content = message["content"]
    parts = [{"type": "text", "text": content}] if isinstance(content, str) else content
    message["content"] = [
      *parts,
      {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + encoded}},
    ]
  return LargeInferenceRequest.model_validate(request, context=limits).model_dump()
