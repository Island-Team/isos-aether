"""Planned model manager for EI cognition.

This boundary will own model inventory, selection, loading, and inference lifecycle.
The configured provider client, binding and bounded HTTP inference node live
beside this factory; the manager itself remains unimplemented. Importing this package does not load a model.
"""

from typing import NoReturn

from ei.core._planned import unavailable

__all__ = ["create_manager"]


def create_manager() -> NoReturn:
  """Reject creation until this planned component is implemented."""
  unavailable("model manager")
