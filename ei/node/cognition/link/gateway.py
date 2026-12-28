"""EI Bridge link gateway node."""

from __future__ import annotations

import json
from datetime import timedelta
from typing import Any

from ei.lib.clock import parse_timestamp
from ei.lib.node import Node, Reject, Setup, node, shared_payload


@node("ei.cognition.link.gateway@v0.2", documentation="ei/cognition/link.mdx")
class Gateway(Node):
  """Forwards owner-supplied EOS resource records, operation results and health updates."""

  def setup(self, setup: Setup) -> None:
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
