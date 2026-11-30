"""Planned shared mission state builder.

This boundary will derive attributed, versioned state from perception for
planning and evaluation. It provides no state estimator or inference today.
Existing perception admission and context snapshots remain their own working
components; this package does not replace those implementations.
"""

from typing import NoReturn

from ei.core._planned import unavailable

__all__ = ["create_state_builder"]


def create_state_builder() -> NoReturn:
  """Reject creation until this planned component is implemented."""
  unavailable("state builder", owner="mission")
