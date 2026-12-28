"""Render a configured robot part into graph context and support direct callers."""

from __future__ import annotations

import json
from typing import Any

from pydantic import BaseModel, ConfigDict, Field

from ei.lib.clock import SYSTEM_CLOCK, Clock
from ei.lib.node import (
  Emit,
  Node,
  NodeContext,
  Runtime,
  Setup,
  compile_node,
  node,
  shared_payload,
)
from ei.node.cognition.context.context import (
  COMPILER,
  PART,
  _fresh,
  _newer,
  _port_contract,
  rejection,
)


class PartSettings(BaseModel):
  model_config = ConfigDict(extra="forbid", strict=True)

  part_id: str = Field(pattern=r"^[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}$")
  source_id: str = Field(pattern=r"^[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}$")
  max_age_ms: int = Field(default=5000, ge=1, le=60000)
  max_text_bytes: int = Field(default=0, ge=0, le=16384)


@node(PART, documentation="ei/cognition/context.mdx")
class PartContext(Node[PartSettings]):
  """Render one configured robot part into deterministic JSON context text."""

  def setup(self, setup: Setup) -> None:
    setup.input(
      "status",
      shared_payload("part_status@v0.1"),
      self.on_status,
      contract=_port_contract("status"),
      data_class="evidence",
    )
    self.section = setup.output(
      "section",
      shared_payload("context_section@v0.1"),
      data_class="evidence",
      contract=_port_contract("section"),
    )
    setup.route("section", COMPILER, "section")

  def on_start(self) -> None:
    self._previous: dict[str, Any] | None = None

  @rejection
  def on_status(self, payload: dict[str, Any]) -> None:
    if (
      payload["part_id"] != self.settings.part_id
      or payload["source_id"] != self.settings.source_id
    ):
      raise ValueError("part context source identity mismatch")
    _fresh(payload, self.clock, self.settings.max_age_ms)
    _newer(payload, self._previous)
    text = json.dumps(
      payload["status"],
      sort_keys=True,
      ensure_ascii=False,
      allow_nan=False,
      separators=(",", ":"),
    )
    budget = self.settings.max_text_bytes
    if budget and len(text.encode()) > budget:
      raise ValueError("part context text exceeds configured bound")
    section = {key: item for key, item in payload.items() if key != "status"}
    section["text"] = text
    shared_payload("context_section@v0.1").validate(section)
    self._previous = payload
    self.section.publish(section)

  def on_stop(self) -> None:
    self._previous = None


class PartContextNode(Runtime):
  def __init__(
    self, context: NodeContext, emit: Emit, *, clock: Clock = SYSTEM_CLOCK
  ) -> None:
    super().__init__(PartContext, compile_node(PartContext), context, emit, clock=clock)
    self.start()
