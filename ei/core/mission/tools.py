"""Planned neural tool runtime for EI missions.

This boundary will own reusable EI compute operations, their typed inputs and
results, and invocation lifecycle. It has no implementations, registry, or graph
nodes. EOS primitive discovery and transport remain in the EOS bridge.
"""

from typing import NoReturn

from ei.core._planned import unavailable

__all__ = ["create_tool_runtime"]


def create_tool_runtime() -> NoReturn:
  """Reject creation until this planned component is implemented."""
  unavailable("neural tools", owner="mission")
