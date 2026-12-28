"""EI Bridge link gateway node."""

from __future__ import annotations

import json
from datetime import timedelta
from typing import Any

from ei.lib.clock import parse_timestamp
from ei.lib.node import Node, Reject, Setup, node, shared_payload


@node("ei.cognition.link.gateway@v0.2", documentation="ei/cognition/link.mdx")
class Gateway(Node):
  """Connects a stable backend alias to verified EOS discovery and operation results."""

  def setup(self, setup: Setup) -> None:
    setup.input(
      "proposal",
      shared_payload("primitive_proposal@v0.2"),
      self.on_fixed,
      description="Typed primitive proposal for execution.",
      data_class="proposal",
      required=False,
      owner_only=True,
      contract={"owner": "ei", "id": "proposal-local", "version": "1"},
    )
    setup.input(
      "gateway",
      shared_payload("gateway_endpoint@v0.2"),
      self.on_fixed,
      description="Gateway endpoint configuration.",
      data_class="configuration",
      required=False,
      owner_only=True,
      contract={"owner": "ei", "id": "gateway-cfg", "version": "1"},
    )
    self.discovery = setup.output(
      "discovery",
      shared_payload("discovery_result@v0.2"),
      description="Discovered backend resources.",
      data_class="evidence",
      contract={"owner": "ei", "id": "gateway-discovery", "version": "1"},
    )
    self.resource = setup.output(
      "resource",
      shared_payload("resource_bundle@v0.2"),
      description="Resource descriptors for admission.",
      data_class="evidence",
      contract={"owner": "ei", "id": "gateway-resource", "version": "1"},
    )
    self.result = setup.output(
      "result",
      shared_payload("operation_result@v0.2"),
      description="Operation result feedback.",
      data_class="feedback",
      contract={"owner": "ei", "id": "gateway-result", "version": "1"},
    )
    self.health = setup.output(
      "health",
      shared_payload("health_update@v0.2"),
      description="Backend health update.",
      data_class="feedback",
      contract={"owner": "ei", "id": "gateway-health", "version": "1"},
    )
    setup.owner_input(
      "resource", shared_payload("resource_bundle@v0.2"), self.on_resource
    )
    setup.owner_input("result", shared_payload("operation_result@v0.2"), self.on_result)
    setup.owner_input("health", shared_payload("health_update@v0.2"), self.on_health)
    setup.route("health", "ei.cognition.monitor.health@v0.2", "health")

  def on_start(self) -> None:
    self._latest_health: dict[str, Any] | None = None

  def on_fixed(self, value: dict[str, Any]) -> None:
    """Endpoint and proposal admission belongs to the enclosing EI owner."""

  def _record(self, data: dict[str, Any]) -> None:
    if data.get("owner") != "eos" or data.get("run_id") != self.context.run_id:
      raise Reject("Gateway record owner or run mismatch")
    source_time = data.get("source_time")
    if not isinstance(source_time, str):
      raise Reject("Gateway record requires source time")
    try:
      observed = parse_timestamp(source_time)
    except ValueError as error:
      raise Reject("Gateway source time is invalid") from error
    age = self.clock.utc_now() - observed if observed.tzinfo else None
    if age is None or not timedelta(seconds=-1) <= age <= timedelta(seconds=300):
      raise Reject("Gateway source time is stale or in the future")
    if len(json.dumps(data, allow_nan=False).encode()) > 65_536:
      raise Reject("Gateway record exceeds byte bound")

  def on_resource(self, value: dict[str, Any]) -> None:
    self._record(value)
    self.resource.publish(value)

  def on_result(self, value: dict[str, Any]) -> None:
    self._record(value)
    self.result.publish(value)

  def on_health(self, value: dict[str, Any]) -> None:
    self._record(value)
    self._latest_health = value
    self.health.publish(value)

  def on_stop(self) -> None:
    self._latest_health = None
