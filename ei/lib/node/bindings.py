"""Decode and validate EI graph input bindings."""

from typing import Any


def input_sources(binding: Any) -> list[dict[str, Any]]:
  """Read the shared single/many source binding, including the sources wrapper."""
  if isinstance(binding, dict) and "sources" in binding:
    if set(binding) - {"sources"}:
      raise ValueError("unknown input binding field")
    binding = binding["sources"]
  sources = binding if isinstance(binding, list) else [binding]
  if not sources:
    raise ValueError("input sources cannot be empty")
  seen = set()
  for source in sources:
    if (
      not isinstance(source, dict)
      or set(source) - {"node", "output", "priority"}
      or not isinstance(source.get("node"), str)
      or not source["node"]
      or not isinstance(source.get("output"), str)
      or not source["output"]
      or (
        "priority" in source
        and (type(source["priority"]) is not int or not -20 <= source["priority"] <= 19)
      )
    ):
      raise ValueError("input requires a source node and output")
    identity = (source["node"], source["output"])
    if identity in seen:
      raise ValueError("duplicate input source")
    seen.add(identity)
  return sources
