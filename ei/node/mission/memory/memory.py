"""Shared bounded direct-memory settings and handler interface."""

from typing import Any

from pydantic import Field

from ei.node.node import DirectSettings


class MemorySettings(DirectSettings):
  max_records: int = Field(default=32, ge=1, le=256)


class MemoryHandler:
  def validate_settings(self, settings: dict[str, Any]) -> None:
    pass
