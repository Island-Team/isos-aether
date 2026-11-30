"""Compatibility helper for custom payload descriptors."""

from __future__ import annotations

from typing import Any

from ei.lib.contracts import descriptor


def data_type(identifier: str, purpose: str) -> dict[str, Any]:
  # Retain the generic SDK constructor for callers defining their own IDs.
  # Shipped built-ins use shared_payload() instead of this template.
  value = descriptor("resource_bundle@v0.2")
  value.update(id=identifier, purpose=purpose)
  return value
