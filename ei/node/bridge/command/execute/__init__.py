"""Execute a correlated System 2 plan through the configured EOS ingress."""

from pydantic import Field

from ei.lib.node import Settings, Setup, node, shared_payload
from ei.node.bridge.command.dispatch_contract import COMMAND_CONTRACT
from ei.node.bridge.command.execute.runtime import ExecuteRuntime


class ExecuteSettings(Settings):
  task_verify_effects: bool = True
  task_verification_seconds: float = Field(default=5, ge=0.1, le=60)
  observation_timeout_seconds: float = Field(default=5, ge=0.1, le=60)
  max_snapshot_age_ms: int = Field(default=5000, ge=1, le=60000)
  max_lease_ms: int = Field(default=1000, ge=1, le=60000)
  retained_commands: int = Field(default=4096, ge=1, le=4096)
  stop_timeout_seconds: float = Field(default=3, ge=0.1, le=30)
  feedback_timeout_seconds: float = Field(default=90, ge=0.1, le=600)
  poll_interval_seconds: float = Field(default=0.05, ge=0.01, le=1)


@node(
  "ei.bridge.command.execute@v0.2",
  settings=ExecuteSettings,
  documentation="ei/bridge/command.md",
  stop_timeout="stop_timeout_seconds",
)
class Execute(ExecuteRuntime):
  system2_parent = "result"
  owner_dependencies = ("system2_state_v1",)

  def setup(self, setup: Setup) -> None:
    setup.input(
      "result",
      shared_payload("model_result@v0.2"),
      self.on_result,
      cardinality="one",
      contract={"owner": "ei", "id": "result-local", "version": "1"},
    )
    setup.input(
      "snapshot",
      shared_payload("robot_snapshot@v0.1"),
      self.on_snapshot,
      cardinality="one",
      transport="unix_socket",
      data_class="observation",
      contract={"owner": "eos", "id": "robot_snapshot@v0.1", "version": "0.1"},
    )
    setup.ingress("snapshot", "eos.interface.egress.status_snapshot@v0.2", "snapshot")
    self.command = setup.output(
      "command",
      shared_payload(COMMAND_CONTRACT["id"]),
      contract=COMMAND_CONTRACT,
      transport="unix_socket",
    )
    setup.route(
      "command",
      "eos.interface.ingress.command_event@v0.2",
      "command",
      owner_delivery=True,
    )
