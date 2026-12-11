"""Shipped direct-only node declaration."""

from __future__ import annotations

from datetime import datetime
from typing import TYPE_CHECKING, Any

from ei.lib.node import node
from ei.node.mission.memory.memory import MemoryHandler, MemorySettings
from ei.node.node import DirectDeclaration

if TYPE_CHECKING:
  from ei.node.node import IsolatedNode


class RecallHandler(MemoryHandler):
  """Resolve an existing record only when its policy scope matches."""

  def process(
    self,
    host: IsolatedNode,
    port: str,
    data_type: str,
    value: dict[str, Any],
    started: float,
    now: datetime,
  ) -> tuple[str, dict[str, Any]]:
    if port != "query" or data_type != "memory_reference@v0.2":
      raise ValueError("EI memory input port or type mismatch")
    record = host._records.get(value["record_id"])
    if record is None or record["policy_id"] != value["policy_id"]:
      raise ValueError("memory reference unavailable or policy denied")
    return data_type, record.copy()


@node(
  "ei.mission.memory.recall@v0.2",
  settings=MemorySettings,
  documentation="../core/ei/library.md",
  graph_error="isolated_node_only",
  availability="ready_for_direct_invocation",
  package_required=False,
  implementation="built_in",
)
class Recall(DirectDeclaration):
  """Isolated EI cognition node; direct owner invocation only."""

  handler = RecallHandler

  input_port = "query"
  input_type = output_type = "memory_reference@v0.2"
