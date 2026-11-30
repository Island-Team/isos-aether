"""Explicit unavailability for reserved EI components."""

from typing import NoReturn


def unavailable(component: str, *, owner: str = "cognition") -> NoReturn:
  """Reject use of a component that has no runtime implementation yet."""
  raise NotImplementedError(f"EI {owner} {component} is planned and unavailable")
