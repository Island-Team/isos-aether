"""Southbound link to one or more EOS GatewayService processes.

This is the only module that speaks to a backend. ``ei.core.bridge.operator`` is northbound
(WebUI) exclusively; every admitted primitive call and every pulled resource leaves
EI through here, per invariant 1 in ``docs/core/ei/runtime/bridge.md``.
"""

from ei.core.bridge.eos.client import (
  CameraFrame,
  DeviceBinding,
  EosClient,
  EosDiscovery,
  LinkPrimitiveError,
  PrimitiveBinding,
  ResourceBinding,
  SkillBinding,
  SkillExecution,
)
from ei.core.bridge.eos.registry import DEFAULT_BACKEND_ID, ClientRegistry
from ei.core.bridge.eos.status import (
  BackendStatusTracker,
  backend_section_renderer,
  backend_section_renderers,
  render_backend_status,
)

__all__ = [
  "DEFAULT_BACKEND_ID",
  "BackendStatusTracker",
  "CameraFrame",
  "ClientRegistry",
  "DeviceBinding",
  "EosClient",
  "EosDiscovery",
  "LinkPrimitiveError",
  "PrimitiveBinding",
  "ResourceBinding",
  "SkillBinding",
  "SkillExecution",
  "backend_section_renderer",
  "backend_section_renderers",
  "render_backend_status",
]
