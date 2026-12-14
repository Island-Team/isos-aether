"""Routing to the single configured EOS owner."""

from __future__ import annotations

import pytest
from ei.core.bridge.eos import ClientRegistry
from ei.core.bridge.eos.primitives import PrimitiveRegistry
from ei.core.bridge.eos_types import PrimitiveAck
from ei.core.bridge.execution_types import ActionInvocation
from ei.core.bridge.operations.execution import ActionExecutor
from ei.core.mission.queue import MissionQueue


class FakeLink:
  """Record primitive calls to the configured endpoint."""

  def __init__(self, backend: str) -> None:
    self.backend = backend
    self.calls: list[tuple[str, str, dict]] = []

  async def call_primitive(self, name: str, device_id: str, body: dict) -> PrimitiveAck:
    self.calls.append((name, device_id, body))
    return PrimitiveAck(
      primitive_version="1.0.0",
      primitive=name,
      accepted=True,
      command_id=f"{self.backend}-command-{len(self.calls)}",
      sequence=len(self.calls),
      result={"status": "succeeded"},
    )


def _gate() -> tuple[ActionExecutor, FakeLink]:
  link = FakeLink("robot-a")
  links = ClientRegistry()
  links.register("robot-a", link)  # type: ignore[arg-type]
  gate = ActionExecutor(
    PrimitiveRegistry.from_contracts("robot-a"),
    links,
    MissionQueue(4),
  )
  return gate, link


def test_second_backend_is_rejected() -> None:
  links = ClientRegistry()
  first = FakeLink("robot-a")
  links.register("robot-a", first)  # type: ignore[arg-type]
  with pytest.raises(ValueError, match="an EOS backend is already registered"):
    links.register("robot-b", FakeLink("robot-b"))  # type: ignore[arg-type]
  assert links.client() is first


@pytest.mark.asyncio
async def test_addressed_primitive_egresses_only_to_selected_robot() -> None:
  gate, link = _gate()

  verdict = await gate.execute(
    ActionInvocation(
      action="base.velocity",
      robot_id="robot-a",
      device_id="base-0",
      arguments={"linear_x_m_s": 0.1},
    )
  )

  assert verdict.admitted is True
  assert verdict.ack is not None
  assert link.calls == [("base.velocity", "base-0", {"linear_x_m_s": 0.1})]


@pytest.mark.asyncio
async def test_unknown_explicit_target_is_rejected_before_egress() -> None:
  gate, link = _gate()

  verdict = await gate.execute(
    ActionInvocation(action="base.velocity", robot_id="missing", device_id="base-0")
  )

  assert verdict.admitted is False
  assert verdict.reason == "unknown_primitive"
  assert link.calls == []
