"""Pure model-facing Mission context and bounded diagnostic rendering."""

from __future__ import annotations

import json
from typing import Any

from ei.core.mission.decision.command import CommandReply as _Reply
from ei.core.mission.decision.plan import _ready_step_ids
from ei.core.mission.plans import PlanStep, PlanStepStatus
from ei.core.mission.records import MissionRecord


def _render_result(payload: dict, *, max_chars: int = 512) -> str:
  """Compact and bound one primitive result for the next request."""
  text = json.dumps(payload, ensure_ascii=False, sort_keys=True)
  return text if len(text) <= max_chars else text[: max_chars - 3] + "..."


def _render_context_item(item: Any) -> str:
  """Render one vision, object, or stock record without discarding fields."""
  if not isinstance(item, dict):
    return f"- {_compact_json(item)}"

  consumed: set[str] = set()
  if "object_id" in item:
    identity = f"{item.get('kind', '?')} {item['object_id']}"
    consumed.update({"kind", "object_id"})
  elif "inventory_id" in item:
    identity = f"{item.get('inventory_id', '?')}/{item.get('kind', '?')}"
    consumed.update({"inventory_id", "kind"})
  else:
    return f"- {_compact_json(item)}"

  facts: list[str] = []
  location = item.get("location")
  if isinstance(location, dict):
    place = location.get("place_id", "?")
    slot = location.get("slot_id")
    facts.append(f"@{place}/{slot}" if slot else f"@{place}")
    consumed.add("location")
  elif "location" in item:
    facts.append("@-")
    consumed.add("location")
  states = item.get("states")
  if isinstance(states, list):
    facts.append("states=" + ("|".join(map(str, states)) or "-"))
    consumed.add("states")
  if "variant" in item:
    facts.append(f"variant={item.get('variant') or '-'}")
    consumed.add("variant")
  if "available" in item:
    facts.append(f"available={item['available']}")
    consumed.add("available")

  lines = [f"- {identity}" + (" " + " ".join(facts) if facts else "")]
  relations = item.get("relations")
  if isinstance(relations, list):
    rendered = []
    for relation in relations:
      if not isinstance(relation, dict):
        rendered.append(_compact_json(relation))
        continue
      slot = f"#{relation['slot_id']}" if relation.get("slot_id") else ""
      rendered.append(
        f"{relation.get('kind', '?')}->{relation.get('target_id', '?')}{slot}"
      )
    lines.append("  relations=" + ("; ".join(rendered) or "-"))
    consumed.add("relations")
  slots = item.get("slots")
  if isinstance(slots, list):
    rendered_slots = []
    for slot in slots:
      if not isinstance(slot, dict):
        rendered_slots.append(_compact_json(slot))
        continue
      accepts = "|".join(map(str, slot.get("accepts", []))) or "-"
      occupants = "|".join(map(str, slot.get("occupants", []))) or "-"
      properties = _render_properties(slot.get("properties"))
      rendered_slots.append(
        f"{slot.get('slot_id', '?')}<{accepts}>={occupants}"
        + (f" {{{properties}}}" if properties else "")
      )
    lines.append("  slots=" + ("; ".join(rendered_slots) or "-"))
    consumed.add("slots")
  if "properties" in item:
    properties = _render_properties(item.get("properties"))
    lines.append("  properties=" + (properties or "-"))
    consumed.add("properties")

  extras = {key: item[key] for key in sorted(item) if key not in consumed}
  if extras:
    lines.append(f"  extra={_compact_json(extras)}")
  return "\n".join(lines)


def _render_properties(value: Any) -> str:
  if not isinstance(value, dict):
    return _compact_json(value) if value is not None else ""
  return ",".join(f"{key}={_compact_json(value[key])}" for key in sorted(value))


def _log_excerpt(text: str, limit: int = 768) -> tuple[str, bool]:
  """Bound model text in INFO logs while retaining the failing command."""
  normalized = " ".join(text.split())
  truncated = len(normalized) > limit
  return (normalized[: limit - 3] + "..." if truncated else normalized), truncated


def _reply_kind(reply: _Reply) -> str:
  """Stable log label for one adapted semantic reply."""
  if reply.final is not None:
    return "final"
  if reply.actions:
    return "step"
  return "plan"


def _compact_json(value: Any) -> str:
  return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def _render_plan_block(plan: list[PlanStep]) -> str:
  """The mission's semantic plan as the model sees it."""
  running = [item.id for item in plan if item.status is PlanStepStatus.RUNNING]
  ready = _ready_step_ids(plan)
  lines = ["PLAN", "CURRENT_STEP " + (running[0] if running else "none")]
  if not plan:
    lines.append("STEP none")
  else:
    for item in plan:
      role = (
        "current"
        if item.status is PlanStepStatus.RUNNING
        else "verify"
        if item.status is PlanStepStatus.VERIFYING
        else "settled"
        if item.status in {PlanStepStatus.DONE, PlanStepStatus.FAILED}
        else "ready"
        if item.id in ready
        else "future"
      )
      attributes = [
        f"role={role}",
        f"id={item.id}",
        f"state={item.status.value}",
        f"required={str(item.required).lower()}",
        "after=[" + ",".join(item.after) + "]",
        f"terminal={str(item.terminal).lower()}",
        "text=" + json.dumps(item.sentence, ensure_ascii=False),
      ]
      lines.append("STEP " + " ".join(attributes))
      for command in item.commands:
        lines.append(f"  COMMAND {command}")
      if item.reason:
        lines.append("  REASON " + json.dumps(item.reason, ensure_ascii=False))
      if item.evidence:
        lines.append("  EVIDENCE " + json.dumps(item.evidence, ensure_ascii=False))
  return "\n".join(lines)


def _render_execution_history(history: list[str]) -> str | None:
  """Render the chronological event ledger since the latest LLM summary."""
  if not history:
    return None
  return "\n".join(
    f"EVENT {index}: {event}" for index, event in enumerate(history, start=1)
  )


def _render_active_mission(mission: MissionRecord) -> str:
  """Render the planner's authoritative active Mission with explicit state."""
  return " ".join(
    (
      "MISSION",
      "role=active",
      f"id={mission.id[:8]}",
      f"state={mission.state.value}",
      "order=" + json.dumps(mission.order, ensure_ascii=False),
    )
  )


def _reasoning_mode_hint(mode: str) -> str:
  """Short, provider-neutral selection guidance embedded in the prompt."""
  return {
    "none": "fastest reply; use for simple acknowledgements and direct actions",
    "low": "light deliberation; use for routine multi-step work",
    "medium": "balanced speed and deliberation; use when state is uncertain",
    "high": "deepest deliberation; reserve for complex, risky, or ambiguous work",
  }.get(mode, "choose only when its extra deliberation is useful")
