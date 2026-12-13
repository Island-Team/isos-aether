"""Assemble Markdown model requests from user text, history and fresh observations."""

from __future__ import annotations

import base64
import hashlib
import json
import threading
from collections import deque
from typing import Any, cast

from isos_foundation.identity import new_id
from pydantic import Field

from ei.lib.clock import utc_timestamp
from ei.lib.node import (
  Node,
  Reject,
  Runtime,
  Settings,
  Setup,
  input_sources,
  node,
  shared_payload,
)
from ei.node.cognition.context.context import (
  IMAGE_CONTRACT,
  SNAPSHOT_CONTRACT,
  observation_sections,
)
from ei.node.cognition.model.compact import render


class EnvironmentSettings(Settings):
  retained_events: int = Field(default=4096, ge=1, le=65536)


@node(
  "ei.cognition.context.environment@v0.2",
  settings=EnvironmentSettings,
  documentation="ei/cognition/context.md",
)
class Environment(Node[EnvironmentSettings]):
  system2_parent = ""
  owner_dependencies = ("system2_state_v1",)

  def setup(self, setup: Setup) -> None:
    setup.input(
      "hear_text",
      shared_payload("string@v0.1"),
      self.on_hear_text,
      required=False,
      cardinality="one",
      transport="unix_socket",
      contract={"owner": "shared", "id": "string", "version": "0.1"},
    )
    setup.ingress("hear_text", "isos.ui.text.speak_text@v0.2", "text")

    setup.input(
      "snapshot",
      shared_payload("robot_snapshot@v0.1"),
      self.on_snapshot,
      contract=SNAPSHOT_CONTRACT,
      data_class="observation",
      cardinality="one",
    )
    setup.input(
      "image",
      shared_payload("image_frame@v0.2"),
      self.on_image,
      required=False,
      contract=IMAGE_CONTRACT,
      data_class="image",
      cardinality="one",
    )
    self.image = setup.output(
      "image", shared_payload("image_frame@v0.2"), contract=IMAGE_CONTRACT
    )
    contract = {"owner": "ei", "id": "model-input", "version": "1"}
    self.request = setup.output(
      "request", shared_payload("model_input@v0.1"), contract=contract
    )
    self.observation = setup.output(
      "observation", shared_payload("model_input@v0.1"), contract=contract
    )

  def _bind_owner(
    self, owner: Any, runtime: Any, instance: dict[str, Any], node_path: str
  ) -> None:
    from ei.node.system2_store import store_for

    self._path = node_path
    self._store = store_for(owner, runtime)

  def on_start(self) -> None:
    self._sequence = 0
    self._events: dict[str, bytes] = {}
    self._event_lock = threading.Lock()
    self._goals: deque[dict[str, Any]] = deque()
    self._frame: dict[str, Any] | None = None
    self._seen: tuple[Any, ...] | None = None
    self._prompt = self.context.environment
    self._path = getattr(self, "_path", "ei/cognition/context/environment")
    source = self.context.instance.get("inputs", {}).get("hear_text")
    self._source = input_sources(source)[0]["node"] if source else None

  def receive_text(self, runtime: Any, source: str, event: str, text: str) -> None:
    if not self._source or source != self._source or not event or len(event) > 128:
      raise Reject("unknown text source or event")
    digest = hashlib.sha256(text.encode()).digest()
    with self._event_lock:
      if event in self._events:
        if digest != self._events[event]:
          raise Reject("conflicting text event")
        return
      if len(self._events) >= self.settings.retained_events:
        raise Reject("text event capacity reached")
      runtime.input({"port": "hear_text", "payload": text})
      self._events[event] = digest

  def on_hear_text(self, text: str) -> None:
    if not text.strip():
      raise Reject("empty text")
    if len(self._goals) >= self.settings.retained_events:
      raise Reject("pending text capacity reached")
    self._sequence += 1
    self._goals.append(
      {
        "source_id": self._path,
        "message_id": new_id(),
        "source_time": utc_timestamp(),
        "sequence": self._sequence,
        "text": text,
      }
    )

  def on_image(self, value: dict[str, Any]) -> None:
    self._frame = value

  def _history(self) -> str:
    history: dict[str, Any] = {"history": [], "current_commands": []}
    if hasattr(self, "_store"):
      if message := self._store.history():
        history = json.loads(message["text"])
      if execution := self._store.execution():
        history["execution"] = execution
    return render(history)

  def on_snapshot(self, snapshot: dict[str, Any]) -> None:
    image, self._frame = self._frame, None
    if (
      snapshot["run_id"] != self.context.run_id
      or snapshot["revision"] != self.context.revision
    ):
      raise Reject("environment run identity mismatch")
    identity = (snapshot["snapshot_id"], image and image["sample"])
    if not self._goals and identity == self._seen:
      return
    goal = self._goals[0] if self._goals else {}
    key = goal["message_id"] if goal else "observe-" + new_id()
    try:
      capabilities, evidence = observation_sections(
        snapshot, snapshot.get("capabilities", {}).get("controls", [])
      )
      observations = render(
        {
          "request_id": key,
          "snapshot_id": snapshot["snapshot_id"],
          **evidence,
        }
      )
      messages = self._prompt.messages(
        capabilities=render(capabilities),
        goal=render({"goal": goal}),
        history=self._history(),
        observations=observations,
        observing=not goal,
      )
      ref = None
      if image:
        ref = {
          **image["sample"],
          "source_node": self._path,
          "data_sha256": hashlib.sha256(
            base64.b64decode(image["data"], validate=True)
          ).hexdigest(),
        }
      payload = {
        "protocol": "model_input/1",
        "request_id": key,
        "messages": messages,
        "image_ref": ref,
      }
      store = getattr(self, "_store", None) if goal else None
      if store is not None and store.remember(key, goal, snapshot) is False:
        return
      try:
        if image:
          self.image.publish(image)
        output = self.request if goal else self.observation
        output.publish(payload)
      except Exception:
        if store is not None:
          store.withdraw(key)
        raise
      if goal:
        self._goals.popleft()
      self._seen = identity
    except (KeyError, ValueError, TypeError) as error:
      raise Reject("environment assembly or publication failed") from error

  def on_stop(self) -> None:
    if (store := getattr(self, "_system2_store", None)) is not None:
      store.close()
    self._goals.clear()
    self._frame = None


def text_input(request: dict[str, Any], owner: Any) -> tuple[int, dict[str, Any]]:
  expected = {
    "schema_version",
    "core",
    "op",
    "run_id",
    "revision",
    "node",
    "port",
    "payload",
    "source_id",
    "event_id",
  }
  if (
    set(request) != expected
    or not isinstance(request.get("node"), str)
    or request["port"] != "hear_text"
  ):
    return 400, {"error": "invalid_text_input"}
  if (
    request.get("run_id") != owner.run_id
    or request.get("revision") != owner.revision
    or owner.data_closed_run == (owner.run_id, owner.revision)
  ):
    return 409, {"error": "run_identity_mismatch"}
  runtime = owner.custom_nodes.get(request.get("node"))

  if (
    not isinstance(runtime, Runtime)
    or not isinstance(runtime.node, Environment)
    or not all(
      isinstance(request[k], str) for k in ("source_id", "event_id", "payload")
    )
  ):
    return 422, {"error": "text_input_unavailable"}
  try:
    cast(Environment, runtime.node).receive_text(
      runtime, request["source_id"], request["event_id"], request["payload"]
    )
  except (ValueError, TypeError, OSError):
    return 422, {"error": "text_input_rejected"}
  return 200, {"ok": True, "run_id": owner.run_id, "revision": owner.revision}
