"""Shared context assembly, rendering and supervised publication services."""

from ei.core.cognition.context.builder import ContextBuilder
from ei.core.cognition.context.detection_digest import build_detection_digest
from ei.core.cognition.context.dynamic import (
  render_dynamic_message,
  render_lane_sections,
)
from ei.core.cognition.context.hardware import render_hardware
from ei.core.cognition.context.mode import ModeState
from ei.core.cognition.context.object_digest import build_object_digest
from ei.core.cognition.context.runtime import context_entry
from ei.core.cognition.context.skills import SkillContext, SkillSelection
from ei.core.cognition.context_types import ContextSnapshot

__all__ = [
  "ContextBuilder",
  "ContextSnapshot",
  "ModeState",
  "SkillContext",
  "SkillSelection",
  "build_detection_digest",
  "build_object_digest",
  "context_entry",
  "render_dynamic_message",
  "render_hardware",
  "render_lane_sections",
]
