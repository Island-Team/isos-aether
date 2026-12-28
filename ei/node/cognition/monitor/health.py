"""EI Bridge monitor health node."""

from __future__ import annotations

from typing import Any

from ei.lib.node import Node, Setup, node, shared_payload


@node("ei.cognition.monitor.health@v0.2", documentation="ei/cognition/monitor.mdx")
class HealthMonitor(Node):
  """Reports backend health without action policy."""

  def setup(self, setup: Setup) -> None:
    setup.input(
      "health",
      shared_payload("health_update@v0.2"),
      self.on_health,
      description="Health update from gateway.",
      data_class="feedback",
      required=False,
      contract={"owner": "ei", "id": "gateway-health", "version": "1"},
    )
    self.status = setup.output(
      "status",
      shared_payload("health_status@v0.2"),
      description="Health status report.",
      data_class="feedback",
      contract={"owner": "ei", "id": "status-local", "version": "1"},
    )

  def on_start(self) -> None:
    self._latest_health: dict[str, Any] | None = None

  def on_health(self, value: dict[str, Any]) -> None:
    self._latest_health = value
    self.status.publish({"health": "ok", "detail": value})

  def on_stop(self) -> None:
    self._latest_health = None
