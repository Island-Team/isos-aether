"""Lossless compact model text: one key=value per line, nested records inline.

Strings use JSON escaping; bare record keys use = instead of JSON punctuation.
No evaluation, implicit scalar conversions, duplicate keys or nonfinite values.
"""

from __future__ import annotations

import json
import re
from typing import Any

_KEY = re.compile(r"[A-Za-z_][A-Za-z0-9_-]*\Z")
_TOKEN = re.compile(r'"(?:[^"\\]|\\.)*"|([A-Za-z_][A-Za-z0-9_-]*)\s*(=)|=')


def canonical(value: Any) -> str:
  return json.dumps(
    value, sort_keys=True, ensure_ascii=False, allow_nan=False, separators=(",", ":")
  )


def action_object(text: str) -> dict[str, Any]:
  """Reject duplicate keys and nonfinite JSON instead of silently choosing values."""

  def pairs(items: list[tuple[str, Any]]) -> dict[str, Any]:
    value: dict[str, Any] = {}
    for key, item in items:
      if key in value:
        raise ValueError("duplicate model action key")
      value[key] = item
    return value

  def invalid(value: str) -> None:
    raise ValueError(f"nonfinite model action: {value}")

  value = json.loads(text, object_pairs_hook=pairs, parse_constant=invalid)
  if not isinstance(value, dict):
    raise TypeError("model action must be an object")
  return value


def _key(key: str) -> str:
  return key if _KEY.fullmatch(key) else canonical(key)


def _value(value: Any) -> str:
  if isinstance(value, dict):
    return "{" + ",".join(f"{_key(k)}={_value(v)}" for k, v in value.items()) + "}"
  if isinstance(value, list):
    return "[" + ",".join(_value(v) for v in value) + "]"
  return canonical(value)


def render(value: dict[str, Any]) -> str:
  """Preserve every field and scalar while removing redundant key quoting."""
  return "\n".join(f"{_key(k)}={_value(v)}" for k, v in value.items())


def parse(text: str) -> dict[str, Any]:
  """Parse bounded compact records; strings cannot inject extra fields or lines."""
  if len(text.encode()) > 4 * 1024 * 1024:
    raise ValueError("compact record exceeds transport bound")

  def replace(match: re.Match[str]) -> str:
    if match.group(1) is not None:
      return json.dumps(match.group(1)) + ":"
    return ":" if match.group() == "=" else match.group()

  # Each top-level field occupies one physical line. Nested values are inline;
  # literal newlines in strings must use the JSON escape, never extra records.
  lines = text.splitlines()
  if not lines or any(not line.strip() for line in lines):
    raise ValueError("compact record requires nonempty field lines")
  try:
    return action_object(
      "{" + ",".join(_TOKEN.sub(replace, line) for line in lines) + "}"
    )
  except (ValueError, RecursionError) as error:
    raise ValueError("invalid compact record") from error
