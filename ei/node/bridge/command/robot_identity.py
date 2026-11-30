"""Robot-owned namespaces over foundation identity primitives, with legacy ingress."""

from __future__ import annotations

from isos_foundation import FoundationError
from isos_foundation.identity import child_id, new_id, parse_id, root_id


def operation_scope() -> str:
  """Reserve one random scope before session admission, never during Stop."""
  try:
    return new_id()
  except FoundationError as error:
    raise ValueError("robot identity scope unavailable; no session admitted") from error


def canonical_id(value: str) -> bool:
  """Legacy input remains opaque rather than silently becoming a new identity."""
  try:
    parse_id(value)
  except FoundationError:
    return False
  return True


def _child(parent: str, index: int) -> str:
  try:
    return child_id(parent, index)
  except FoundationError as error:
    raise ValueError("robot identity namespace exhausted or unavailable") from error


def request_id(scope: str | None, session: int, iteration: int) -> str:
  if scope is None:
    raise ValueError("robot operation scope is missing")
  # Branch 1 is exclusively session/iteration requests; branch 2 is Run-final Stop.
  return _child(_child(_child(scope, 1), session), iteration + 1)


def motion_id(request: str, step: int) -> str:
  return (
    _child(request, step + 1) if canonical_id(request) else f"{request}-step-{step}"
  )


def stop_request_id(scope: str) -> str:
  return _child(scope, 2)


def stop_command_id(request: str, dispatcher: int) -> str:
  if not canonical_id(request):
    return f"stop-{request[:100]}-{dispatcher}"
  try:
    scope = root_id(request)
  except FoundationError as error:
    raise ValueError("robot Stop identity unavailable") from error
  return _child(stop_request_id(scope), dispatcher + 1)
