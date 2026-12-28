"""Boundary tests for deterministic context rendering and explicit compilation."""

import json
from datetime import datetime, timedelta, timezone
from typing import Any

import pytest
from ei.lib.node.types import NodeContext
from ei.node.cognition.context.compiler import ContextCompilerNode
from ei.node.cognition.context.part import PartContextNode


class Clock:
    now = datetime(2026, 11, 21, tzinfo=timezone.utc)

    def utc_now(self) -> datetime:
        return self.now

    def monotonic(self) -> float:
        return 0

    def monotonic_ns(self) -> int:
        return 0


def context(settings: dict[str, Any]) -> NodeContext:
    return NodeContext({"settings": settings}, "run-1", "revision-1")


def message(**fields: Any) -> dict[str, Any]:
    return {
        "message_id": "message-1",
        "source_id": "robot.arm",
        "source_time": "2026-11-21T00:00:00Z",
        "sequence": 1,
        **fields,
    }


def deliver(node: Any, port: str, payload: dict[str, Any]) -> None:
    node.input({"port": port, "payload": payload})


def test_part_renders_sorted_json_and_preserves_source_envelope() -> None:
    emitted = []
    node = PartContextNode(
        context({"part_id": "arm", "source_id": "robot.arm"}),
        emitted.append,
        clock=Clock(),
    )
    payload = message(part_id="arm", status={"z": 2, "a": {"ready": True}})
    deliver(node, "status", payload)
    assert emitted == [
        {
            "port": "section",
            "payload": message(part_id="arm", text='{"a":{"ready":true},"z":2}'),
        }
    ]
    payload["status"]["z"] = 3
    with pytest.raises(ValueError, match="replayed"):
        deliver(node, "status", payload)


@pytest.mark.parametrize(
    "changes",
    [
        {"part_id": "base"},
        {"source_id": "other"},
        {"source_time": "2026-11-20T00:00:00Z"},
        {"source_time": "2026-11-21T00:00:01Z"},
        {"source_time": "2026-02-30T00:00:00Z"},
        {"source_time": "2026-11-21T00:00:00"},
        {"status": {"bad": float("nan")}},
    ],
)
def test_part_rejects_wrong_identity_invalid_or_stale_evidence(
    changes: dict[str, Any],
) -> None:
    node = PartContextNode(
        context({"part_id": "arm", "source_id": "robot.arm"}),
        lambda _: None,
        clock=Clock(),
    )
    with pytest.raises(ValueError):
        deliver(
            node, "status", message(part_id="arm", status={"ready": True}) | changes
        )


def test_part_defaults_to_the_shared_section_limit() -> None:
    emitted = []
    node = PartContextNode(
        context({"part_id": "arm", "source_id": "robot.arm"}),
        emitted.append,
        clock=Clock(),
    )
    try:
        with pytest.raises(ValueError):
            deliver(
                node, "status", message(part_id="arm", status={"value": "x" * 16384})
            )
        value = "界" * 6000
        deliver(node, "status", message(part_id="arm", status={"value": value}))
        assert json.loads(emitted[0]["payload"]["text"]) == {"value": value}
    finally:
        node.stop()


def test_part_overflow_does_not_consume_sequence_and_stop_closes_admission() -> None:
    emitted = []
    node = PartContextNode(
        context({"part_id": "arm", "source_id": "robot.arm", "max_text_bytes": 128}),
        emitted.append,
        clock=Clock(),
    )
    with pytest.raises(ValueError, match="bound"):
        deliver(node, "status", message(part_id="arm", status={"value": "x" * 200}))
    deliver(node, "status", message(part_id="arm", status={"ready": True}))
    node.stop()
    assert not node.ready()
    with pytest.raises(ValueError, match="stopped"):
        deliver(node, "status", message(part_id="arm", status={}))


def test_compiler_only_emits_on_compile_and_sorts_sections() -> None:
    emitted = []
    node = ContextCompilerNode(context({}), emitted.append, clock=Clock())
    for part in ("gripper", "arm"):
        deliver(node, "section", message(part_id=part, text="ready"))
    deliver(node, "goal", message(source_id="operator", text="Hold position"))
    assert emitted == []
    deliver(node, "compile", {"request_id": "request-1"})
    request = emitted[0]["payload"]
    assert [item["role"] for item in request["messages"]] == ["system", "user"]
    user = json.loads(request["messages"][1]["content"])
    assert user["context_id"] == "request-1"
    assert [item["part_id"] for item in user["sections"]] == ["arm", "gripper"]
    deliver(node, "compile", {"request_id": "request-1"})
    assert [item["port"] for item in emitted] == ["request", "model_input"] * 2
    assert emitted[:2] == emitted[2:]
    assert emitted[1]["payload"] == {
        **request,
        "protocol": "model_input/1",
        "image_ref": None,
    }
    deliver(
        node,
        "goal",
        message(
            message_id="message-2", source_id="operator", sequence=2, text="New goal"
        ),
    )
    with pytest.raises(ValueError, match="conflict"):
        deliver(node, "compile", {"request_id": "request-1"})


def test_compiler_rejects_missing_goal_capacity_replay_and_stale_retention() -> None:
    clock = Clock()
    node = ContextCompilerNode(
        context({"max_sections": 1}), lambda _: None, clock=clock
    )
    with pytest.raises(ValueError, match="goal"):
        deliver(node, "compile", {"request_id": "request-1"})
    deliver(node, "goal", message(text="Hold"))
    section = message(part_id="arm", text="ready")
    deliver(node, "section", section)
    with pytest.raises(ValueError, match="replayed"):
        deliver(node, "section", section)
    with pytest.raises(ValueError, match="capacity"):
        deliver(node, "section", message(part_id="base", text="ready"))
    clock.now += timedelta(seconds=6)
    with pytest.raises(ValueError, match="stale"):
        deliver(node, "compile", {"request_id": "request-1"})
    node.stop()
    assert not node.ready()
    with pytest.raises(ValueError, match="stopped"):
        deliver(node, "compile", {"request_id": "request-2"})


def test_compiler_request_budget_rejects_without_emitting() -> None:
    emitted = []
    node = ContextCompilerNode(
        context({"max_request_bytes": 1024}), emitted.append, clock=Clock()
    )
    deliver(node, "goal", message(text="x" * 2000))
    with pytest.raises(ValueError, match="bound"):
        deliver(node, "compile", {"request_id": "request-1"})
    assert emitted == []


def test_compiler_request_capacity_preserves_all_admitted_identity_fences() -> None:
    emitted = []
    node = ContextCompilerNode(
        context({"max_requests": 1}), emitted.append, clock=Clock()
    )
    deliver(node, "goal", message(text="Hold"))
    deliver(node, "compile", {"request_id": "request-1"})
    with pytest.raises(ValueError, match="capacity"):
        deliver(node, "compile", {"request_id": "request-2"})
    deliver(node, "compile", {"request_id": "request-1"})
    assert len(emitted) == 4
    deliver(node, "goal", message(message_id="message-2", sequence=2, text="Move"))
    with pytest.raises(ValueError, match="conflict"):
        deliver(node, "compile", {"request_id": "request-1"})
