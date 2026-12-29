"""Evaluate model Python and publish its current outputs and requested edits."""

from __future__ import annotations

import re
from typing import Any, ClassVar

from pydantic import Field

from ei.core.system.api import NodeBindings
from ei.lib.node import Node, Reject, Settings, Setup, node, shared_payload
from ei.node.mission.decision.runner import MAX_INPUT_BYTES, run_cell
from ei.node.mission.mission import (
  EVENT_CONTRACT,
  SKILL_REQUEST,
  encoded_size,
  event,
  event_codec,
  event_data,
  fit_context,
)

RESULT_CONTRACT = {"owner": "ei", "id": "result-local", "version": "1"}
_PYTHON_FENCE = re.compile(r"(`{3,}|~{3,})(?:python|py)[ \t\r]*", re.IGNORECASE)
_FENCE_LINE = re.compile(r"^[ \t]*(`{3,}|~{3,})([^\r\n]*)\r?$", re.MULTILINE)


def _python_source(reply: str) -> str:
  """Select the explicitly marked final cell or unwrap a standalone Python fence."""
  text = reply.strip(" \t\r\n")
  opening, _, remainder = text.partition("\n")
  fence = _PYTHON_FENCE.fullmatch(opening)
  if fence:
    marker = fence[1]
    body, separator, closing = remainder.rpartition("\n")
    if (
      separator
      and closing.lstrip(" \t") == marker
      and all(not line.lstrip(" \t").startswith(marker) for line in body.split("\n"))
    ):
      return body
  fences = list(_FENCE_LINE.finditer(text))
  if len(fences) == 2:
    start, end = fences
    body = text[start.end() + 1 : end.start()].rstrip("\r\n")
    if (
      start[2].strip().lower() == "isos-python"
      and end[2].strip() == ""
      and start[1] == end[1]
      and end.end() == len(text)
      and body.strip()
    ):
      return body
  return reply


def _inference_error(result: dict[str, Any]) -> str:
  details = [result["status"]]
  if code := result.get("error_code"):
    details.append(code)
  if reason := result.get("finish_reason"):
    details.append(f"finish={reason}")
  http_status = result.get("http_status")
  if type(http_status) is int and 100 <= http_status <= 599:
    details.append(f"HTTP {http_status}")
  return f"Model inference did not return Python ({', '.join(details)})."


class MissionSettings(Settings):
  python_timeout_seconds: float = Field(default=5, ge=0.1, le=30)
  stop_timeout_seconds: float = Field(default=3, ge=0.5, le=30)


@node(
  "ei.mission.decision.mission@v0.2",
  settings=MissionSettings,
  documentation="ei/mission/decision.mdx",
  stop_timeout="stop_timeout_seconds",
)
class Mission(Node[MissionSettings]):
  """Evaluate the Python cell returned by the model and publish its outputs and requested edits."""

  owner_dependencies = ("mission_python_v1", "applied_robot_profile_v1")

  @staticmethod
  def check_python() -> None:
    from ei.node.mission.decision.runner import check_sandbox

    check_sandbox()

  dependency_checks: ClassVar = {
    "mission_python_v1": ("mission_python_unavailable", check_python)
  }

  def setup(self, setup: Setup) -> None:
    setup.input(
      "turn", event_codec(), self.on_turn, cardinality="one", contract=EVENT_CONTRACT
    )
    setup.input(
      "result",
      shared_payload("model_result@v0.2"),
      self.on_result,
      cardinality="one",
      contract=RESULT_CONTRACT,
    )
    self.skill_request = setup.output(
      "skill_request", event_codec(), contract=SKILL_REQUEST
    )
    self.cell = setup.output("cell", event_codec(), contract=EVENT_CONTRACT)

  def bind_owner(self, owner: NodeBindings) -> None:
    self._callables = [
      entry["callable"] for entry in owner.mission_profile["profile_raw"]["controls"]
    ]

  def on_start(self) -> None:
    self._turn: dict | None = None

  def on_turn(self, record: dict) -> None:
    if self._turn is not None:
      raise Reject("Mission already has a model turn")
    self._turn = event_data(record, "turn")

  def on_result(self, result: dict) -> None:
    if (
      result["run_id"] != self.context.run_id
      or result["revision"] != self.context.revision
      or result["status"] == "running"
      or self._turn is None
      or result["request_id"] != self._turn["request_id"]
    ):
      return
    turn, self._turn = self._turn, None

    def evaluate(stopped: Any) -> None:
      text = result.get("text")
      if (
        result["status"] == "completed"
        and result.get("finish_reason") == "stop"
        and isinstance(text, str)
        and text.strip()
      ):
        source = _python_source(text)
        envelope = {"source": source, "context": {}, "callables": self._callables}
        budget = MAX_INPUT_BYTES - encoded_size(envelope) + 2
        cell = run_cell(
          source,
          fit_context(turn["context"], budget),
          self._callables,
          stopped,
          timeout_seconds=self.settings.python_timeout_seconds,
        )
      else:
        cell = {
          "edits": [],
          "outputs": [],
          "error": _inference_error(result),
        }
      if stopped.is_set():
        return
      record = {
        **cell,
        "request_id": result["request_id"],
        "mission_digest": turn["context"]["mission_digest"],
      }
      if order_id := turn.get("operator_order_id"):
        record["operator_order_id"] = order_id
      if (
        order_id
        and turn["context"].get("skill_tools") is True
        and not cell["error"]
        and any(
          edit.get("op")
          in ("search_skills", "list_skills", "load_skill", "unload_skill")
          for edit in cell["edits"]
        )
      ):
        # Route the whole batch for atomic validation, including mixed edits.
        self.skill_request.publish(
          event(
            "cell",
            {
              "request_id": result["request_id"],
              "operator_order_id": order_id,
              "operations": cell["edits"],
            },
          )
        )
        return
      self.cell.publish(event("cell", record))

    self.spawn(result["request_id"], evaluate)
