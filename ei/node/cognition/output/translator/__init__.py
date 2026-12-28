"""SDK ports and lifecycle for the deterministic semantic-action translator."""

from typing import Any

from pydantic import BaseModel, ConfigDict, Field, ValidationError, field_validator

from ei.lib.node import Node, NodeContext, Reject, Setup, node, shared_payload
from ei.node.cognition.model.model import InferenceRequest, InferenceResult
from ei.node.cognition.output.translator.runtime import (
  ActionAdmissionError,
  ActionNode,
  validate_argument_schema,
)

NODE_TYPE = "ei.cognition.output.translator@v0.2"


class ActionSettings(BaseModel):
  model_config = ConfigDict(extra="forbid", strict=True, allow_inf_nan=False)

  target: str = Field(pattern=r"^[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}$")
  primitive: str = Field(pattern=r"^[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}$")
  version: str = Field(min_length=1, max_length=32)
  backend: str = Field(pattern=r"^[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}$")
  device: str = Field(pattern=r"^[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}$")
  argument_schema: dict[str, Any]
  deadline_ms: int = Field(default=60000, ge=1, le=300000)
  proposal_ttl_ms: int = Field(default=1000, ge=1, le=30000)
  max_requests: int = Field(default=256, ge=1, le=4096)

  @field_validator("argument_schema")
  @classmethod
  def validate_schema(cls, value: dict[str, Any]) -> dict[str, Any]:
    return validate_argument_schema(value)


def _contract(name: str) -> dict[str, str]:
  return {"owner": "ei", "id": name + "-local", "version": "1"}


@node(NODE_TYPE, documentation="ei/cognition/output.mdx")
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
    setup.ingress("result", "ei.cognition.model.openai@v0.2", "result")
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
