"""Immutable bindings for the EI owner's generic publication carrier.

The shared node contract defines compatibility. These bindings contain only
selected endpoints; they never infer connections from node identities.
"""

from __future__ import annotations

import threading
import time
from collections.abc import Iterable, Mapping
from dataclasses import dataclass
from types import MappingProxyType

from ei.lib.node.runtime import Reject, Runtime


@dataclass(frozen=True)
class Connection:
  source: str
  output: str
  target: str
  input: str


class _Cancellation:
  def __init__(self, generation: threading.Event, source: threading.Event) -> None:
    self.generation, self.source = generation, source

  def is_set(self) -> bool:
    return self.generation.is_set() or self.source.is_set()


class Connections:
  """Select one-target or broadcast dispatch once for each applied output.

  Admission waits only on destination queues. A destination already admitted
  during this call is never retried if another destination rejects or stops.
  """

  def __init__(self, nodes: Mapping[str, Runtime], edges: Iterable[Connection]) -> None:
    self.nodes = MappingProxyType(dict(nodes))
    outgoing: dict[tuple[str, str], list[Connection]] = {}
    incoming: dict[tuple[str, str], int] = {}
    seen: set[Connection] = set()
    for edge in edges:
      if edge.source not in nodes or edge.target not in nodes:
        raise ValueError("publication connection requires live SDK endpoints")
      if edge in seen:
        raise ValueError("duplicate publication connection")
      seen.add(edge)
      source_port = nodes[edge.source].compiled.outputs.get(edge.output)
      target_port = nodes[edge.target].compiled.inputs.get(edge.input)
      if source_port is None or target_port is None:
        raise ValueError("publication connection requires declared endpoints")
      if target_port.owner_only or target_port.hidden:
        raise ValueError("publication connection cannot target owner-only input")
      if (
        source_port.transport != "in_process"
        or target_port.transport != "in_process"
        or source_port.shared_codec.descriptor != target_port.shared_codec.descriptor
        or source_port.contract is None
        or source_port.contract != target_port.contract
        or (
          source_port.data_class is not None
          and target_port.data_class is not None
          and source_port.data_class != target_port.data_class
        )
      ):
        raise ValueError("incompatible publication endpoints")
      outgoing.setdefault((edge.source, edge.output), []).append(edge)
      key = edge.target, edge.input
      incoming[key] = incoming.get(key, 0) + 1
      if target_port.cardinality == "one" and incoming[key] > 1:
        raise ValueError("publication input permits only one connection")
    self._closed = threading.Event()
    # Bind only after validating the complete plan, so invalid plans cannot
    # change an otherwise local input's delivery semantics.
    for target, input_name in incoming:
      nodes[target].bind_input(input_name, cancel=self._closed)
    self.outgoing = MappingProxyType({k: tuple(v) for k, v in outgoing.items()})
    self.incoming = MappingProxyType(incoming)
    self._locks = {key: threading.Lock() for key in outgoing}

  def close(self) -> None:
    self._closed.set()

  def deliver(self, source: str, output: str, payload: dict | str) -> None:
    source_node = self.nodes[source]
    cancellation = _Cancellation(self._closed, source_node.cancel_event)
    deadline = time.monotonic() + source_node.publication_timeout
    links = self.outgoing.get((source, output), ())
    if cancellation.is_set():
      raise Reject("publication generation is closed")
    if not links:
      return
    lock = self._locks[source, output]
    while not lock.acquire(timeout=min(0.05, max(0, deadline - time.monotonic()))):
      if cancellation.is_set() or time.monotonic() >= deadline:
        raise Reject("publication cancelled or timed out")
    try:
      if len(links) == 1:
        self._admit(links[0], payload, deadline, cancellation)
        return
      failure: Reject | None = None
      for index, edge in enumerate(links):
        now = time.monotonic()
        # Share the remaining publication budget so a full queue cannot
        # consume the time reserved for following destinations.
        remaining = max(0, deadline - now)
        target_deadline = now + remaining / (len(links) - index)
        try:
          self._admit(edge, payload, target_deadline, cancellation)
        except Reject as error:
          # A failed destination must not prevent admission to a later peer.
          failure = failure or error
      if failure is not None:
        raise failure
    finally:
      lock.release()

  def _admit(
    self, edge: Connection, payload: dict | str, deadline: float, cancel: _Cancellation
  ) -> None:
    self.nodes[edge.target].admit(
      {"port": edge.input, "payload": payload}, deadline=deadline, cancel=cancel
    )
