"""Record bounded model history and the latest proposed commands for this Run."""

from collections import deque
from typing import Any

from pydantic import BaseModel, ConfigDict, Field

from ei.lib.clock import utc_timestamp
from ei.lib.node import Node, Reject, Settings, Setup, node, shared_payload
from ei.node.cognition.context.context import TEXT_CONTRACT
from ei.node.cognition.model.compact import action_object, canonical
from ei.node.cognition.model.decision import TaskAction


class HistorySettings(Settings):
  retained_results: int = Field(default=8, ge=1, le=16)


class _Record(BaseModel):
  model_config = ConfigDict(extra="forbid", strict=True)

  request_id: str
  message: str = Field(min_length=1, max_length=512)


class _Control(BaseModel):
  model_config = ConfigDict(extra="forbid", strict=True)

  control_id: str = Field(min_length=1, max_length=128)


class _Projection(BaseModel):
  model_config = ConfigDict(extra="forbid", strict=True)

  history: list[_Record] = Field(min_length=1, max_length=1)
  current_commands: list[TaskAction | _Control] = Field(max_length=16)


@node(
  "ei.mission.decision.history@v0.2",
  settings=HistorySettings,
  documentation="ei/mission/decision.md",
)
class History(Node[HistorySettings]):
  system2_parent = "state"
  owner_dependencies = ("system2_state_v1",)

  def setup(self, setup: Setup) -> None:
    state = shared_payload("text_message@v0.1")
    setup.input(
      "state", state, self.on_state, cardinality="one", contract=TEXT_CONTRACT
    )
    self.state = setup.output("state", state, contract=TEXT_CONTRACT)

  def _bind_owner(
    self, owner: Any, runtime: Any, instance: dict[str, Any], node_path: str
  ) -> None:
    from ei.node.system2_store import store_for

    self._path = node_path
    self._store = store_for(owner, runtime)

  def on_start(self) -> None:
    self._history: deque[dict[str, str]] = deque(maxlen=self.settings.retained_results)
    self._sequence = 0

  def on_state(self, value: dict[str, Any]) -> None:
    try:
      record = _Projection.model_validate(action_object(value["text"]))
      commands = [command.model_dump() for command in record.current_commands]
      if len(canonical(record.model_dump())) > 16384:
        raise Reject("oversized System 2 record")
    except (ValueError, TypeError, RecursionError) as error:
      raise Reject("invalid System 2 record") from error
    entry = record.history[0]
    if entry.request_id != value["message_id"]:
      raise Reject("System 2 record identity mismatch")
    if any(item["request_id"] == entry.request_id for item in self._history):
      return
    self._history.append(entry.model_dump())
    history = list(self._history)
    text = canonical({"history": history, "current_commands": commands})
    while len(text) > 16384 and len(history) > 1:
      history.pop(0)
      text = canonical({"history": history, "current_commands": commands})
    self._sequence += 1
    state = {
      "source_id": getattr(self, "_path", "ei/mission/decision/history"),
      "message_id": entry.request_id,
      "source_time": utc_timestamp(),
      "sequence": self._sequence,
      "text": text,
    }
    if hasattr(self, "_store"):
      self._store.put_history(state)
    self.state.publish(state)

  def on_stop(self) -> None:
    self._history.clear()
