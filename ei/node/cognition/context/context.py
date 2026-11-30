"""Shared context node identities, freshness and rejection helpers."""

from datetime import UTC, datetime, timedelta
from functools import wraps
from typing import Any

from ei.lib.clock import Clock
from ei.lib.node import Reject

TEXT_CONTRACT = {"owner": "shared", "id": "text_message", "version": "0.1"}

PART = "ei.cognition.context.part@v0.2"
COMPILER = "ei.cognition.context.compiler@v0.2"


def _legacy_port(name: str) -> dict[str, str]:
  if name == "goal":
    return TEXT_CONTRACT
  return {"owner": "ei", "id": name + "-local", "version": "1"}


def rejection(handler):
  @wraps(handler)
  def wrapped(self, value):
    try:
      return handler(self, value)
    except ValueError as error:
      raise Reject(str(error)) from error

  return wrapped


def _fresh(payload: dict[str, Any], clock: Clock, max_age_ms: int) -> None:
  stamp = datetime.fromisoformat(payload["source_time"])
  if stamp.tzinfo is None:
    raise ValueError("context source time requires an offset")
  age = clock.utc_now() - stamp.astimezone(UTC)
  if age < timedelta(0) or age > timedelta(milliseconds=max_age_ms):
    raise ValueError("context source time is stale or in the future")


def _newer(value: dict[str, Any], previous: dict[str, Any] | None) -> None:
  if previous is not None and (
    value["sequence"] <= previous["sequence"]
    or datetime.fromisoformat(value["source_time"])
    < datetime.fromisoformat(previous["source_time"])
    or value["message_id"] == previous["message_id"]
  ):
    raise ValueError("context source sequence or identity is replayed")
