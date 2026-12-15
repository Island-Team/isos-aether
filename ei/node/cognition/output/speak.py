"""Project model speech to a run-scoped, read-only text monitor."""

from __future__ import annotations

import threading
from collections import deque
from typing import Any, cast

from pydantic import BaseModel, ConfigDict, Field

from ei.lib.clock import utc_timestamp
from ei.lib.node import Node, Runtime, Setup, node, shared_payload
from ei.node.cognition.model.model import completed_reply

_TEXT_CONTRACT = {"owner": "shared", "id": "string", "version": "0.1"}


class SpeakSettings(BaseModel):
  model_config = ConfigDict(extra="forbid", strict=True)
  retained_messages: int = Field(default=16, ge=1, le=32)


@node("ei.cognition.output.speak@v0.2", documentation="ei/cognition/output.md")
class Speak(Node[SpeakSettings]):
  def setup(self, setup: Setup) -> None:
    result = shared_payload("model_result@v0.2")
    contract = {"owner": "ei", "id": "result-local", "version": "1"}
    setup.input("result", result, self.on_result, contract=contract, cardinality="one")
    self.speak_text = setup.output(
      "speak_text",
      shared_payload("string@v0.1"),
      transport="unix_socket",
      contract=_TEXT_CONTRACT,
    )
    setup.route("speak_text", "isos.ui.text.hear_text@v0.2", "text")

  def _bind_owner(
    self, owner: Any, runtime: Any, instance: dict[str, Any], node_path: str
  ) -> None:
    self._path = node_path

  def on_start(self) -> None:
    self._sequence = 0
    self._lock = threading.Lock()
    self._messages: deque[dict[str, Any]] = deque(
      maxlen=self.settings.retained_messages
    )

  def on_result(self, value: dict[str, Any]) -> None:
    if (
      value["run_id"] != self.context.run_id
      or value["revision"] != self.context.revision
    ):
      return
    reply = completed_reply(value, self.context.run_id, self.context.revision)
    if reply is None:
      return
    text, _ = reply
    with self._lock:
      if any(v["message_id"] == value["request_id"] for v in self._messages):
        return
      self._sequence += 1
      self._messages.append(
        {
          "message_id": value["request_id"],
          "source_id": getattr(self, "_path", "ei/cognition/output/speak"),
          "sequence": self._sequence,
          "source_time": utc_timestamp(),
          "text": text,
        }
      )
    self.speak_text.publish(text)

  def snapshot(self) -> list[dict[str, Any]]:
    with self._lock:
      return [message.copy() for message in self._messages]

  def on_stop(self) -> None:
    with self._lock:
      self._messages.clear()


def owner_snapshot(request: dict[str, Any], server: Any) -> tuple[int, dict[str, Any]]:
  """The EI lifecycle lock fences the selected runtime throughout the read."""
  if set(request) != {
    "schema_version",
    "core",
    "op",
    "run_id",
    "revision",
    "node",
  } or not isinstance(request.get("node"), str):
    return 400, {"error": "invalid_text_monitor_request"}
  identity = (server.run_id, server.revision)
  if (
    request["run_id"],
    request["revision"],
  ) != identity or server.data_closed_run == identity:
    return 409, {"error": "run_identity_mismatch"}
  runtime = server.custom_nodes.get(request["node"])
  if (
    not isinstance(runtime, Runtime)
    or not isinstance(runtime.node, Speak)
    or not runtime.ready()
  ):
    return 422, {"error": "text_monitor_unavailable"}
  return 200, {
    "ok": True,
    "run_id": server.run_id,
    "revision": server.revision,
    "node": request["node"],
    "messages": cast(Speak, runtime.node).snapshot(),
  }
