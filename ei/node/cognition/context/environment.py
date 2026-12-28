"""Assemble Markdown model requests from user text, history and fresh observations."""

from __future__ import annotations

import base64
import hashlib
import threading
from collections import deque
from typing import Any, ClassVar, cast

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
from ei.node.cognition.context.model_context import (
  live_context,
  observation_roles,
  operator_order,
)
from ei.node.cognition.context.reference import model_reference, snapshot_reference
from ei.node.mission.mission import (
  EVENT_BYTES,
  EVENT_CONTRACT,
  SKILL_CONTEXT,
  SKILL_QUERY,
  encoded_size,
  event,
  event_codec,
  event_data,
  fit_context,
)


class EnvironmentSettings(Settings):
  skill_query_timeout_seconds: float = Field(default=2.0, ge=0.1, le=30)
  retained_events: int = Field(default=4096, ge=1, le=65536)
  autonomous_turns: bool = Field(
    default=True,
    description="Start or continue Mission turns without an active operator order.",
  )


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


@node(
  "ei.cognition.context.environment@v0.2",
  settings=EnvironmentSettings,
  documentation="ei/cognition/context.mdx",
)
class Environment(Node[EnvironmentSettings]):
  """Build model requests from user text, task history and current observations."""

  owner_handlers: ClassVar = {"text-input": text_input}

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
    setup.input(
      "memory",
      event_codec(),
      self.on_memory,
      required=False,
      cardinality="one",
      feedback=True,
      contract=EVENT_CONTRACT,
    )
    setup.input(
      "skill_context",
      event_codec(),
      self.on_skill_context,
      required=False,
      cardinality="one",
      feedback=True,
      contract=SKILL_CONTEXT,
    )
    self.skill_query = setup.output("skill_query", event_codec(), contract=SKILL_QUERY)
    self.turn = setup.output("turn", event_codec(), contract=EVENT_CONTRACT)
    self.current = setup.output("current", event_codec(), contract=EVENT_CONTRACT)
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
    self._path = node_path
    profile = getattr(owner, "mission_profile", {}) or {}
    self._profile = model_reference(profile)
    self._observation_roles = observation_roles(profile)
    owner_id = getattr(owner, "eos_owner_instance_id", None)
    self._control_names = {
      control["id"]: control["callable"]
      for control in profile.get("profile_raw", {}).get("controls", [])
      if not control.get("owner") or control["owner"] == owner_id
    }

  def on_start(self) -> None:
    self._memory: dict | None = None
    self._model_goal = ""
    self._model_history = ""
    self._pending_turn = False
    self._skill_request_id: str | None = None
    self._skill_resume = False
    self._active_order = ""
    self._active_order_id: str | None = None
    self._resume = None
    self._mission_enabled = "memory" in self.context.instance.get("inputs", {})
    self._skill_link = "skill_context" in self.context.instance.get("inputs", {})
    self._query: tuple[str, str, float] | None = None
    self._references: dict[str, Any] | None = None
    self._sequence = 0
    self._events: dict[str, bytes] = {}
    self._event_lock = threading.Lock()
    self._goals: deque[dict[str, Any]] = deque()
    self._frame: dict[str, Any] | None = None
    self._seen: tuple[Any, ...] | None = None
    if self._skill_link and not self._mission_enabled:
      raise ValueError("Skill feedback requires Mission memory")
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

  def on_memory(self, record: dict) -> None:
    memory = dict(event_data(record, "context"))
    self._model_goal = memory.pop("model_goal", "")
    self._model_history = memory.pop("model_history", "")
    self._memory = memory

  def on_skill_context(self, record: dict) -> None:
    """Latch one matching response. Only a fresh snapshot can start inference."""
    data = event_data(record, "context")
    key = data.get("request_id")
    order = data.get("operator_order_id")
    next_key = data.get("next_request_id")
    if self._references is not None or not isinstance(next_key, str) or not next_key:
      return
    if key == next_key:
      if not self._query or self._query[:2] != (order, key):
        return
    elif key and key == self._skill_request_id and order == self._active_order_id:
      self._skill_request_id = None
      self._skill_resume = True
    else:
      return
    self._references = data

  def _prepare_skills(self, order_id: str, order: str, key: str) -> bool:
    """Request once per ordinary turn. Skill continuations already have a reply."""
    if self._references and self._references["operator_order_id"] == order_id:
      return True
    if self._query and self._query[0] == order_id:
      if self.clock.monotonic() < self._query[2]:
        return False
      self.logger.warning("skill_query_timeout")
      self._query = None
      return True
    self._skill_request_id = None
    self._references = None
    query = event(
      "context", {"operator_order_id": order_id, "request_id": key, "text": order}
    )
    if encoded_size(query) > EVENT_BYTES:
      return True
    self._query = (
      order_id,
      key,
      self.clock.monotonic() + self.settings.skill_query_timeout_seconds,
    )
    self.skill_query.publish(query)
    return False

  def on_snapshot(self, snapshot: dict[str, Any]) -> None:
    image, self._frame = self._frame, None
    if (
      snapshot["run_id"] != self.context.run_id
      or snapshot["revision"] != self.context.revision
    ):
      raise Reject("environment run identity mismatch")
    memory = self._memory
    goal = self._goals[0] if self._goals else {}
    new_order = goal.get("text", "")
    order = new_order
    order_id = goal.get("message_id")
    resume = None
    if self._mission_enabled:
      if memory is None:
        return
      resume = memory.get("resume")
      if (
        self._pending_turn
        and not self._skill_resume
        and (resume is None or resume == self._resume)
      ):
        return
      plan_order = memory.get("plan", {}).get("operator_order_id")
      if not order and (
        self._skill_resume or (plan_order and plan_order == self._active_order_id)
      ):
        order = self._active_order
        order_id = self._active_order_id
      if not order:
        if self._skill_link and self._active_order_id:
          self.skill_query.publish(event("context", {"operator_order_id": None}))
        self._skill_request_id = None
        self._active_order = ""
        self._active_order_id = None
        self._query = None
        self._references = None
        if not self.settings.autonomous_turns:
          return
    identity = (snapshot["snapshot_id"], image and image["sample"])
    if not self._mission_enabled and not goal and identity == self._seen:
      return
    key = (
      goal["message_id"]
      if goal
      else (new_id() if self._mission_enabled else "observe-" + new_id())
    )
    try:
      capabilities, evidence = observation_sections(
        snapshot, snapshot.get("capabilities", {}).get("controls", [])
      )
      reference = self._profile if self._mission_enabled else ""
      if self._skill_link and order_id:
        if not self._prepare_skills(order_id, order, key):
          return
        if self._references:
          key = self._references["next_request_id"]
      tools = bool(self._references and self._references["tools"])
      skills = self._references or {}

      def messages(skills: dict, tools: bool) -> list[dict[str, str]]:
        return self._prompt.messages(
          skills=skills,
          skill_tools=tools,
          applied_reference=reference,
          capabilities="" if reference else snapshot_reference(capabilities),
          goal=operator_order(new_order, order or self._model_goal, active=bool(order)),
          history=f"## Recent outcomes\n{self._model_history}"
          if self._model_history
          else "",
          observations=live_context(
            memory or {},
            evidence,
            getattr(self, "_observation_roles", {}),
            control_names=getattr(self, "_control_names", {}),
          ),
          observing=not (goal or self._mission_enabled),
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
        "messages": messages(skills, tools),
        "image_ref": ref,
      }
      if skills or tools:
        codec = shared_payload("model_input@v0.1")
        try:
          codec.validate(payload)
        except ValueError:
          # Optional references must never displace required evidence.
          tools = False
          payload["messages"] = messages({}, False)
          codec.validate(payload)
      if self._mission_enabled:
        assert memory is not None
        current = {
          "request_id": key,
          "goal": goal,
          "observations": evidence,
          "image": ref,
        }
        self.current.publish(event("context", current))
        turn = {"request_id": key, "operator": bool(order), "context": {}}
        if order_id:
          turn["operator_order_id"] = order_id
        budget = EVENT_BYTES - encoded_size(event("turn", turn)) + 2
        context = {**memory, **current}
        if tools:
          context["skill_tools"] = True
        turn["context"] = fit_context(context, budget)
        self.turn.publish(event("turn", turn))
      if image:
        self.image.publish(image)
      output = self.request if goal or self._mission_enabled else self.observation
      output.publish(payload)
      if self._mission_enabled:
        self._resume = resume
        self._pending_turn = True
        self._references = None
        self._query = None
        self._skill_request_id = key if tools else None
        self._skill_resume = False
        self._active_order = order
        self._active_order_id = order_id
      if goal:
        self._goals.popleft()
      self._seen = identity
    except (KeyError, ValueError, TypeError) as error:
      raise Reject("environment assembly or publication failed") from error

  def on_stop(self) -> None:
    self._skill_request_id = None
    self._skill_resume = False
    self._references = None
    self._query = None
    self._memory = None
    self._model_goal = ""
    self._model_history = ""
    self._active_order = ""
    self._active_order_id = None
    self._goals.clear()
    self._frame = None
