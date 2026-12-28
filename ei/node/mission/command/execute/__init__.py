"""Execute the selected Plan step through the configured EOS ingress."""

from pydantic import Field

from ei.lib.node import Settings, Setup, node, shared_payload
from ei.node.mission.command.dispatch_contract import STEP_CONTRACT
from ei.node.mission.command.execute.runtime import ExecuteRuntime
from ei.node.mission.mission import EVENT_CONTRACT, event_codec


class ExecuteSettings(Settings):
  task_verify_effects: bool = True
  task_verification_seconds: float = Field(default=5, ge=0.1, le=60)
  observation_timeout_seconds: float = Field(default=5, ge=0.1, le=60)
  max_snapshot_age_ms: int = Field(default=5000, ge=1, le=60000)
  stop_timeout_seconds: float = Field(default=3, ge=0.1, le=30)
  feedback_timeout_seconds: float = Field(default=90, ge=0.1, le=600)
  poll_interval_seconds: float = Field(default=0.05, ge=0.01, le=1)


@node(
  "ei.mission.command.execute@v0.2",
  settings=ExecuteSettings,
  documentation="ei/mission/command.mdx",
  stop_timeout="stop_timeout_seconds",
)
class Execute(ExecuteRuntime):
  """Execute the selected plan step through EOS and report the outcome."""

  owner_dependencies = ("applied_robot_profile_v1",)

  def setup(self, setup: Setup) -> None:
    setup.input(
      "next",
      event_codec(),
      self.reject_event,
      cardinality="one",
      required=False,
      contract=EVENT_CONTRACT,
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
    setup.ingress("snapshot", "eos.pool.status.status_snapshot@v0.2", "snapshot")
    setup.output("result", event_codec(), contract=EVENT_CONTRACT)
    setup.endpoint("execute_step", "action", "next", "result", self.execute_action)
    self.current = setup.output("current", event_codec(), contract=EVENT_CONTRACT)
    self.step = setup.output(
      "step",
      shared_payload(STEP_CONTRACT["id"]),
      contract=STEP_CONTRACT,
      transport="unix_socket",
    )
    setup.route(
      "step",
      "eos.dispatcher.parts.control_remote@v0.2",
      "step",
      owner_delivery=True,
    )
    self.speech = setup.output(
      "speech",
      shared_payload("text_message@v0.1"),
      transport="unix_socket",
      contract={"owner": "shared", "id": "speech-text", "version": "1"},
    )
    setup.route("speech", "eos.hardware.speech.speak@v0.2", "text", owner_delivery=True)
