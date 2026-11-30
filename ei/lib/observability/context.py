"""Task-local lifecycle and correlation identities shared by diagnostics."""

from __future__ import annotations

from collections.abc import Iterator
from contextlib import contextmanager
from contextvars import ContextVar

from isos_foundation import FoundationError
from isos_foundation.identity import new_id

_correlation_id: ContextVar[str | None] = ContextVar("ei_correlation_id", default=None)
_log_context: ContextVar[dict[str, str] | None] = ContextVar(
  "ei_log_context", default=None
)

_CONTEXT_FIELDS = frozenset(
  {
    "run_id",
    "correlation_id",
    "mission_id",
    "step_id",
    "backend",
    "command_id",
    "execution_id",
  }
)


def set_run_context(run_id: str | None) -> None:
  """Initialize the launch context; None clears it for an isolated test."""
  _log_context.set({"run_id": run_id} if run_id is not None else None)


def current_context() -> dict[str, str]:
  """Return an isolated snapshot; correlation scopes override inherited IDs."""
  result = dict(_log_context.get() or {})
  correlation = _correlation_id.get()
  if correlation is not None:
    if correlation:
      result["correlation_id"] = correlation
    else:
      result.pop("correlation_id", None)
  return result


@contextmanager
def bind_correlation_id(correlation_id: str | None = None) -> Iterator[str | None]:
  """Bind a correlation ID to every event emitted inside the context.

  Args:
    correlation_id: Existing ID to propagate, or ``None`` to allocate a shared canonical root.

  Yields:
    The effective correlation ID.
  """
  cid = correlation_id
  if cid is None:
    try:
      cid = new_id()
    except FoundationError:
      # Diagnostics cannot prevent launch, cancellation or Stop on entropy loss.
      cid = None
  token = _correlation_id.set(cid if cid is not None else "")
  try:
    yield cid
  finally:
    _correlation_id.reset(token)


@contextmanager
def bind_log_context(**fields: str | None) -> Iterator[dict[str, str]]:
  """Bind supported lifecycle identities to every event in the current context.

  Supported identities are ``run_id``, ``correlation_id``, ``mission_id``,
  ``step_id``, ``backend``, ``command_id``, and ``execution_id``. ``None``
  removes a field for the nested context; unknown names fail closed.
  """
  unknown = set(fields) - _CONTEXT_FIELDS
  if unknown:
    raise ValueError(f"unknown logging context fields: {sorted(unknown)}")
  context = dict(_log_context.get() or {})
  for key, value in fields.items():
    if value is None:
      context.pop(key, None)
    else:
      context[key] = str(value)
  token = _log_context.set(context)
  try:
    yield dict(context)
  finally:
    _log_context.reset(token)
