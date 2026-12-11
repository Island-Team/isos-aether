"""Shipped direct-only node declaration."""

from __future__ import annotations

from datetime import datetime
from typing import TYPE_CHECKING, Any

from ei.lib.node import node
from ei.node.mission.memory.memory import MemoryHandler, MemorySettings
from ei.node.node import DirectDeclaration

if TYPE_CHECKING:
  from ei.node.node import IsolatedNode


class RememberHandler(MemoryHandler):
  """Store one unique bounded record in the caller-owned run store."""

  def process(
    self,
    host: IsolatedNode,
    port: str,
    data_type: str,
    value: dict[str, Any],
    started: float,
    now: datetime,
  ) -> tuple[str, dict[str, Any]]:
    if port != "record" or data_type != "memory_reference@v0.2":
      raise ValueError("EI memory input port or type mismatch")
    if value["record_id"] in host._records or len(host._records) >= host.settings.get(
      "max_records", 32
    ):
      raise ValueError("duplicate memory ID or exhausted budget")
    host._records[value["record_id"]] = value.copy()
    return data_type, value.copy()


@node(
  "ei.mission.memory.remember@v0.2",
  settings=MemorySettings,
  documentation="../core/ei/library.md",
  graph_error="isolated_node_only",
  availability="ready_for_direct_invocation",
  package_required=False,
  implementation="built_in",
)
class Remember(DirectDeclaration):
  """Isolated EI cognition node; direct owner invocation only."""

  handler = RememberHandler

  input_port = "record"
  input_type = output_type = "memory_reference@v0.2"
