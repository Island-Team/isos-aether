"""Shipped direct-only node declaration."""

from __future__ import annotations

from datetime import datetime
from typing import TYPE_CHECKING, Any

from ei.lib.node import node
from ei.node.node import DirectDeclaration, DirectSettings

if TYPE_CHECKING:
  from ei.node.node import IsolatedNode


class PredictorSettings(DirectSettings):
  shadow_mode: bool = True


class PredictorHandler:
  """Deterministic non-actuating baseline for one candidate proposal."""

  def validate_settings(self, settings: dict[str, Any]) -> None:
    if not settings.get("shadow_mode", True):
      raise ValueError("predictor requires shadow_mode:true")

  def process(
    self,
    host: IsolatedNode,
    port: str,
    data_type: str,
    value: dict[str, Any],
    started: float,
    now: datetime,
  ) -> tuple[str, dict[str, Any]]:
    from ei.node.node import validate_value

    if port != "candidate" or data_type != "motion_proposal@v0.2":
      raise ValueError("EI predictor input port or type mismatch")
    output_type = "prediction@v0.2"
    output = {
      **{
        key: value[key] for key in ("source_id", "source_time", "sequence", "frame_id")
      },
      "target_id": value["target_id"],
      "predicted_value": value["delta_rad"][0],
      "unit": "rad",
      "uncertainty_rad": 0.25,
      "shadow_mode": True,
    }
    validate_value(output_type, output, now=now)
    return output_type, output


@node(
  "ei.cognition.world.predictor@v0.2",
  settings=PredictorSettings,
  documentation="ei/cognition/world.mdx",
  graph_error="isolated_node_only",
  availability="ready_for_direct_invocation",
  package_required=False,
  implementation="built_in",
)
class Predictor(DirectDeclaration):
  """Predict the first joint delta of a candidate motion proposal in a direct shadow-mode call."""

  handler = PredictorHandler

  input_port = "candidate"
  input_type = "motion_proposal@v0.2"
  output_type = "prediction@v0.2"
