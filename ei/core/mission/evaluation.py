"""Planned mission evaluation.

This boundary will evaluate plan and skill outcomes against their objectives
using attributed evidence. No evaluator, score, or successful result is produced
here. Existing mission and EOS terminal outcomes retain their current meaning.
"""

from typing import NoReturn

from ei.core._planned import unavailable

__all__ = ["create_evaluator"]


def create_evaluator() -> NoReturn:
  """Reject creation until this planned component is implemented."""
  unavailable("evaluation", owner="mission")
