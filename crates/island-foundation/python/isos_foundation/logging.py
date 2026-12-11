"""Shared native event sanitation, formatting and local bounded file output."""

from __future__ import annotations

import math
from collections.abc import Mapping, Sequence
from functools import lru_cache
from pathlib import Path
from typing import Any

from ._binding import MAX_REQUEST_BYTES, call


@lru_cache(maxsize=1)
def _limits() -> dict[str, int]:
  return call({"op": "limits"})


def _json_value(value: object) -> Any:
  """Bound Python-only input adaptation before the native JSON ABI.

  The native codec owns redaction and event limits. This adapter only prevents
  unbounded/cyclic Python objects from exceeding the ABI transport allocation.
  """
  limits = _limits()
  budget = limits["buffer_bytes"] // 8
  seen: set[int] = set()

  def text(value: str) -> str:
    nonlocal budget
    # Slice before encoding so an existing huge Python string does not cause
    # another unbounded allocation merely to write a bounded diagnostic.
    prefix = value[: min(len(value), max(0, budget), limits["value_chars"] * 4 + 4)]
    encoded = prefix.encode("utf-8", errors="replace")
    size = min(len(encoded), max(0, budget))
    budget -= size
    result = encoded[:size].decode("utf-8", errors="ignore")
    return (
      result
      if len(prefix) == len(value) and size == len(encoded)
      else result + "<input-limit>"
    )

  def adapt(item: object, depth: int) -> Any:
    nonlocal budget
    if budget <= 0:
      return "<input-limit>"
    budget -= 1
    if isinstance(item, bytes | bytearray | memoryview):
      budget -= 32
      return {"type": "bytes", "bytes": len(item)}
    if isinstance(item, str):
      return text(item)
    if isinstance(item, float) and not math.isfinite(item):
      return text(str(item))
    if item is None or isinstance(item, bool):
      budget -= 4
      return item
    if isinstance(item, float):
      budget -= 24
      return item
    if isinstance(item, int):
      budget -= 20
      return item if item.bit_length() <= 64 else "<integer-out-of-range>"
    if depth > limits["value_depth"] + 2:
      return text("<input-limit>")
    if id(item) in seen:
      return text("<cycle>")
    if isinstance(item, Mapping):
      seen.add(id(item))
      result: dict[str, Any] = {}
      for key, child in item.items():
        if budget <= 0:
          result["_input_limit"] = True
          break
        result[text(str(key))] = adapt(child, depth + 1)
      seen.remove(id(item))
      return result
    if isinstance(item, Sequence):
      seen.add(id(item))
      result_items = []
      for child in item:
        if budget <= 0:
          result_items.append("<input-limit>")
          break
        result_items.append(adapt(child, depth + 1))
      seen.remove(id(item))
      return result_items
    try:
      return text(str(item))
    except Exception:
      return "<unrepresentable>"

  return adapt(value, 0)


def sanitize_value(value: object, *, key: str = "", depth: int = 0) -> Any:
  return call(
    {"op": "sanitize_value", "value": _json_value(value), "key": key, "depth": depth}
  )


def sanitize_text(text: str, *, max_bytes: int = 4096) -> str:
  return call({"op": "sanitize_text", "text": text, "max_bytes": max_bytes})


def normalize_event(event: Mapping[str, object]) -> dict[str, Any]:
  return call({"op": "normalize_event", "event": _json_value(event)})


def render_event(event: Mapping[str, object]) -> str:
  return call({"op": "render_event", "event": _json_value(event)})


def _exact_event(event: Mapping[str, object]) -> dict[str, object]:
  """Reject unsupported/oversized owner data without rewriting admitted values."""
  import json

  budget = MAX_REQUEST_BYTES
  active: set[int] = set()

  def validate(value: object, depth: int = 0) -> None:
    nonlocal budget
    if depth > 64:
      raise ValueError("foundation record nesting exceeds 64 levels")
    if budget <= 0:
      raise ValueError("foundation record exceeds the ABI request bound")
    if value is None or isinstance(value, bool):
      budget -= 5
    elif isinstance(value, str):
      if len(value) > MAX_REQUEST_BYTES:
        raise ValueError("foundation record exceeds the ABI request bound")
      budget -= len(json.dumps(value, ensure_ascii=False).encode())
    elif isinstance(value, int):
      if not -(1 << 63) <= value < 1 << 64:
        raise ValueError("foundation record integer is outside the native JSON range")
      budget -= len(str(value))
    elif isinstance(value, float):
      if not math.isfinite(value):
        raise ValueError("foundation record numbers must be finite")
      budget -= 24
    elif isinstance(value, dict | list):
      if id(value) in active:
        raise ValueError("foundation record must not contain cycles")
      if len(value) > MAX_REQUEST_BYTES:
        raise ValueError("foundation record exceeds the ABI request bound")
      active.add(id(value))
      budget -= 2 + len(value)
      if isinstance(value, dict):
        for key, item in value.items():
          if not isinstance(key, str):
            raise TypeError("foundation record object keys must be strings")
          validate(key, depth + 1)
          validate(item, depth + 1)
      else:
        for item in value:
          validate(item, depth + 1)
      active.remove(id(value))
    else:
      raise TypeError("foundation record must contain only JSON values")
    if budget <= 0:
      raise ValueError("foundation record exceeds the ABI request bound")

  selected = dict(event)
  validate(selected)
  return selected


def render_record(event: Mapping[str, object]) -> str:
  """Render a validated owner-admitted envelope without changing typed fields."""
  return call({"op": "render_record", "event": _exact_event(event)})


def append_record(
  directory: Path | str,
  stem: str,
  event: Mapping[str, object],
  *,
  max_bytes: int = 8_388_608,
  backups: int = 5,
  policy: Mapping[str, object],
) -> None:
  """Write an already admitted/normalized envelope without changing typed fields."""
  call(
    {
      "op": "append_record",
      "directory": str(Path(directory).absolute()),
      "stem": stem,
      "event": _exact_event(event),
      "max_bytes": max_bytes,
      "backups": backups,
      "policy": dict(policy),
    }
  )


def append_event(
  directory: Path | str,
  stem: str,
  event: Mapping[str, object],
  *,
  max_bytes: int = 8_388_608,
  backups: int = 5,
  policy: Mapping[str, object],
) -> None:
  """Normalize untrusted diagnostics, then write the same native envelope."""
  append_record(
    directory,
    stem,
    normalize_event(event),
    max_bytes=max_bytes,
    backups=backups,
    policy=policy,
  )


class EventStream:
  """Text-stream adapter for owner-admitted JSONL events and testable sinks."""

  def __init__(
    self,
    directory: Path | str,
    stem: str,
    *,
    max_bytes: int = 8_388_608,
    backups: int = 5,
    policy: Mapping[str, object],
  ) -> None:
    self.directory = Path(directory)
    self.stem = stem
    self.max_bytes = max_bytes
    self.backups = backups
    self.policy = dict(policy)

  def write(self, line: str) -> int:
    import json

    append_record(
      self.directory,
      self.stem,
      json.loads(line),
      max_bytes=self.max_bytes,
      backups=self.backups,
      policy=self.policy,
    )
    return len(line)

  def flush(self) -> None:
    pass
