"""EI Bridge input arm status node."""

from __future__ import annotations

from typing import Any

from ei.lib.node import Node, Setup, node, shared_payload


@node("ei.cognition.input.arm_status@v0.2", documentation="ei/cognition/input.mdx")
class ArmStatusInput(Node):
  """Pass a typed read-only arm observation through EI."""

  def setup(self, setup: Setup) -> None:
    codec = shared_payload("arm_monitor_state@v0.2")
    setup.input(
      "observation",
      codec,
      self.on_observation,
      description="Read-only six-joint arm state.",
      data_class="observation",
      contract={"owner": "ei", "id": "arm-monitor-local", "version": "1"},
    )
    self.observation = setup.output(
      "observation",
      codec,
      description="Read-only six-joint arm state.",
      data_class="observation",
      contract={"owner": "ei", "id": "arm-monitor-local", "version": "1"},
    )
    setup.route("observation", "ei.cognition.monitor.arm_status@v0.2", "observation")

  def on_observation(self, value: dict[str, Any]) -> None:
    self.observation.publish(value)
