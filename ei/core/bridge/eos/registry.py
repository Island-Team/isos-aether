"""In-memory registration and lookup of the EI session's EOS endpoint."""

from __future__ import annotations

from ei.core.bridge.eos.client import EosClient

__all__ = ["ClientRegistry"]

DEFAULT_BACKEND_ID = "default"


class ClientRegistry:
  """Register a single EOS client under its configured alias."""

  def __init__(self) -> None:
    self._binding: tuple[str, EosClient] | None = None

  def register(self, backend_id: str, client: EosClient) -> None:
    if self._binding is not None:
      raise ValueError("an EOS backend is already registered")
    self._binding = (backend_id, client)

  def client(self, backend_id: str | None = None) -> EosClient:
    if self._binding is None:
      raise LookupError("no EOS backend registered")
    registered_id, client = self._binding
    if backend_id is not None and backend_id != registered_id:
      raise LookupError(f"unknown backend: {backend_id!r}")
    return client
