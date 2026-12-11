"""Expose generated package payloads only while loading their own node."""

from __future__ import annotations

import json
from collections.abc import Iterator
from contextlib import contextmanager
from contextvars import ContextVar
from pathlib import Path
from typing import Any

from ei.lib.node.models import Codec

_context: ContextVar[tuple[dict[str, Any], dict[str, str], dict[str, Codec]] | None] = (
  ContextVar("package_payloads", default=None)
)
_MAX_CATALOG_BYTES = 4 * 1024 * 1024


@contextmanager
def package_types(path: Path | None) -> Iterator[None]:
  context = None
  if path is not None:
    with path.open("rb") as stream:
      raw = stream.read(_MAX_CATALOG_BYTES + 1)
    if len(raw) > _MAX_CATALOG_BYTES:
      raise ValueError("generated package payload catalog is too large")
    catalog = json.loads(raw)
    if isinstance(catalog, list):
      payloads = {}
      for descriptor in catalog:
        prefix, namespace, symbol = descriptor["id"].rsplit("@v", 1)[0].split(".", 2)
        if prefix != "pkg" or not namespace.startswith("p") or symbol in payloads:
          raise ValueError("invalid generated package payload identity")
        payloads[symbol] = descriptor
      rejected = {}
    else:
      payloads = {
        name: entry["descriptor"] for name, entry in catalog["exports"].items()
      }
      rejected = catalog["rejected"]
    context = (payloads, rejected, {})
  token = _context.set(context)
  try:
    yield
  finally:
    _context.reset(token)


def package_payload(symbol: str) -> Codec:
  """Resolve a generated datatype for a graph port in this package."""
  context = _context.get()
  if context is None:
    raise ValueError("package_payload requires generated package contracts")
  payloads, rejected, codecs = context
  if symbol not in payloads:
    reason = rejected.get(symbol, "message is not exported by this package")
    raise ValueError(f"{symbol}: {reason}")
  if symbol not in codecs:
    codecs[symbol] = Codec(payloads[symbol])
  return codecs[symbol]
