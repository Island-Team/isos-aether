"""Decode and validate EI graph input bindings."""

from math import isfinite
from typing import Any


def input_sources(binding: Any) -> list[dict[str, Any]]:
  """Read the shared single/many source binding, including the rate wrapper."""
  if isinstance(binding, dict) and "sources" in binding:
    if set(binding) - {"sources", "desired_rate_hz"}:
      raise ValueError("unknown input binding field")
    desired = binding.get("desired_rate_hz")
    if "desired_rate_hz" in binding and (
      not isinstance(desired, dict)
      or not desired
      or set(desired) - {"min", "max"}
      or any(
        type(value) not in {int, float} or not isfinite(value) or value <= 0
        for value in desired.values()
      )
      or desired.get("min", 0) > desired.get("max", float("inf"))
    ):
      raise ValueError("invalid desired input rate")
    binding = binding["sources"]
  sources = binding if isinstance(binding, list) else [binding]
  if not sources:
    raise ValueError("input sources cannot be empty")
  seen = set()
  for source in sources:
    if (
      not isinstance(source, dict)
      or set(source) - {"node", "output", "priority", "frequency_hz"}
      or not isinstance(source.get("node"), str)
      or not source["node"]
      or not isinstance(source.get("output"), str)
      or not source["output"]
      or (
        "priority" in source
        and (type(source["priority"]) is not int or not -20 <= source["priority"] <= 19)
      )
      or (
        "frequency_hz" in source
        and (
          type(source["frequency_hz"]) not in {int, float}
          or not isfinite(source["frequency_hz"])
          or source["frequency_hz"] <= 0
        )
      )
    ):
      raise ValueError("input requires a source node and output")
    identity = (source["node"], source["output"])
    if identity in seen:
      raise ValueError("duplicate input source")
    seen.add(identity)
  return sources
