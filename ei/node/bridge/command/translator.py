"""SDK ports and lifecycle for the deterministic semantic-action translator."""

from typing import Any

from pydantic import ValidationError

from ei.lib.node import Node, Reject, Setup, node, shared_payload
from ei.lib.node.types import NodeContext
from ei.node.bridge.command.translator_runtime import ActionAdmissionError, ActionNode
from ei.node.bridge.command.translator_types import NODE_TYPE, ActionSettings
from ei.node.cognition.model.model import InferenceRequest, InferenceResult


def _contract(name: str) -> dict[str, str]:
  return {"owner": "ei", "id": name + "-local", "version": "1"}


@node(NODE_TYPE, documentation="ei/bridge/command.md")
class ActionTranslator(Node[ActionSettings]):
  """Translate a request-fenced semantic action into one configured primitive proposal."""

  def setup(self, setup: Setup) -> None:
    setup.input(
      "request",
      shared_payload("model_request@v0.2"),
      self.on_request,
      description="Arm the current inference request.",
      contract=_contract("request"),
    )
    setup.input(
      "result",
      shared_payload("model_result@v0.2"),
      self.on_result,
      description="Completed inference containing strict semantic action JSON.",
      contract=_contract("result"),
    )
    self.proposal = setup.output(
      "proposal",
      shared_payload("primitive_proposal@v0.2"),
      description="Validated proposal; no actuator authority.",
      contract=_contract("proposal"),
    )
    setup.ingress("result", "ei.cognition.model.infer@v0.2", "result")
    setup.ingress("request", "ei.cognition.context.compiler@v0.2", "request")

  def on_start(self) -> None:
    context = NodeContext(
      {
        **self.context.instance,
        "settings": self.settings.model_dump(exclude={"execution"}),
      },
      self.context.run_id,
      self.context.revision,
    )
    self._service = ActionNode(context, self._emit_proposal, self.clock)

  def _emit_proposal(self, value: dict[str, Any]) -> None:
    self.proposal.publish(value["payload"])

  def _input(self, port: str, payload: dict[str, Any]) -> None:
    try:
      model = InferenceRequest if port == "request" else InferenceResult
      model.model_validate(payload)
    except ValidationError as error:
      raise Reject(str(error)) from error
    try:
      self._service.input({"port": port, "payload": payload})
    except ActionAdmissionError as error:
      raise Reject(str(error)) from error

  def on_request(self, payload: dict[str, Any]) -> None:
    self._input("request", payload)

  def on_result(self, payload: dict[str, Any]) -> None:
    self._input("result", payload)

  def on_stop(self) -> None:
    if hasattr(self, "_service"):
      self._service.stop()
