"""Planned EI skill runtime.

This boundary will compose EI Mission operations into reusable skills with
explicit progress, results, cancellation, and evaluation. No EI skill can be
created or invoked here yet. Existing EOS-native skill transport remains in the
EOS bridge and the current decision planner.
"""

from typing import NoReturn

from ei.core._planned import unavailable

__all__ = ["create_skill_runtime"]


def create_skill_runtime() -> NoReturn:
  """Reject creation until this planned component is implemented."""
  unavailable("skills", owner="mission")
