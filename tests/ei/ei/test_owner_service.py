"""The persistent owner service exposes bounded setup and fenced lifecycle."""

from __future__ import annotations

import hashlib
import json
import socket
import threading
from pathlib import Path
from typing import Any

import pytest

from ei.core.system.owner_service import (
  _Handler,
  _OwnerServer,
)
from ei.lib.node import Runtime
from ei.node.mission.decision import mission
from ei.node.mission.mission import event
from ei.node.system.transfer.trigger.owner import (
  activation_eos_path as _activation_eos_path,
)
from ei.node.system.transfer.trigger.owner import activation_path as _activation_path


def _activation_graph(source, input_id):
  node = {
    "node_type": "ei.system.transfer.trigger@v0.2",
    "inputs": {"activation": {"node": source, "output": "activation"}},
  }
  return {
    "cores": {
      "ei": {
        "layers": {"system": {"groups": {"transfer": {"nodes": {input_id: node}}}}}
      }
    }
  }


def test_qualified_node_link_routes_to_the_eos_owner(
  tmp_path: Path, monkeypatch
) -> None:
  server = _OwnerServer(str(tmp_path / "ei.sock"), _Handler)
  try:
    server.run_id = "run-1"
    server.revision = "a" * 64
    server.eos_owner_instance_id = "right"
    server.eos_owner_path = str(tmp_path / "right.sock")
    source = "ei/bridge/output/step"
    server.node_outputs[source] = []
    server.cross_outputs[source] = [
      ("eos/right/dispatcher/parts/drive", "drive", "command")
    ]
    calls: list[tuple[str, dict[str, Any]]] = []

    def post(path: str, body: dict[str, Any]) -> tuple[int, dict[str, Any]]:
      calls.append((path, body))
      return 200, {
        "ok": True,
        "run_id": server.run_id,
        "revision": server.revision,
      }

    monkeypatch.setattr(server, "post_input", post)
    server.emit_node(source, {"port": "command", "payload": {"speed": 1}})
    assert len(calls) == 1
    assert calls[0][0] == str(tmp_path / "right.sock")
    assert calls[0][1]["node"] == "eos/dispatcher/parts/drive"
    server.cross_outputs[source] = [
      ("eos/other/dispatcher/parts/drive", "drive", "command")
    ]
    with pytest.raises(ValueError, match="selected EOS owner"):
      server.emit_node(source, {"port": "command", "payload": {"speed": 1}})
    assert len(calls) == 1
  finally:
    server.server_close()


def test_mission_eos_route_eof_rejects_speech_and_admits_the_next_turn(
  tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
  source = "ei/mission/decision/mission"
  target = "eos/primary/hardware/speech/speak"
  graph = {
    "cores": {
      "ei": {
        "layers": {
          "mission": {
            "groups": {
              "decision": {
                "nodes": {
                  "mission": {
                    "node_type": "ei.mission.decision.mission@v0.2",
                    "settings": {},
                    "inputs": {},
                  }
                }
              }
            }
          }
        }
      }
    }
  }
  route_failed, next_delivered = threading.Event(), threading.Event()
  calls: list[str] = []
  monkeypatch.setattr(
    mission,
    "run_cell",
    lambda *_args, **_kwargs: {"edits": [], "outputs": ["Ready"], "error": None},
  )
  with _OwnerServer(str(tmp_path / "ei.sock"), _Handler) as server:
    server.run_id, server.revision = "run", "a" * 64
    server.eos_owner_instance_id = "primary"
    server.eos_owner_path = str(tmp_path / "eos.sock")
    server.mission_profile = {"profile_raw": {"controls": []}}

    def post(path: str, body: dict[str, Any]) -> tuple[int, dict[str, Any]]:
      assert path == server.eos_owner_path
      assert body["node"] == "eos/hardware/speech/speak"
      assert body["source_node"] == source and body["source_port"] == "speech"
      assert body["port"] == "text" and body["payload"]["text"] == "Ready"
      calls.append(body["payload"]["message_id"])
      if len(calls) == 1:
        raise EOFError("peer closed")
      next_delivered.set()
      return 200, {"ok": True, "run_id": server.run_id, "revision": server.revision}

    monkeypatch.setattr(server, "post_input", post)
    server.start_nodes(
      graph,
      [],
      server.run_id,
      server.revision,
      [{"source": source, "output": "speech", "target": target, "input": "text"}],
    )
    runtime = server.custom_nodes[source]
    assert isinstance(runtime, Runtime)

    def warning(code: str, **_fields: Any) -> None:
      if code == "mission_display_unavailable":
        route_failed.set()

    monkeypatch.setattr(runtime.node.logger, "warning", warning)

    def turn(request_id: str) -> None:
      server.deliver_node_input(
        source,
        {
          "port": "turn",
          "payload": event(
            "turn",
            {
              "request_id": request_id,
              "operator": True,
              "context": {"mission_digest": "digest"},
            },
          ),
        },
      )
      server.deliver_node_input(
        source,
        {
          "port": "result",
          "payload": {
            "request_id": request_id,
            "run_id": server.run_id,
            "revision": server.revision,
            "model": "fixture",
            "status": "completed",
            "finish_reason": "stop",
            "text": "display('Ready')",
          },
        },
      )

    turn("first")
    assert route_failed.wait(3)
    assert runtime.ready()
    assert calls == ["first"]
    turn("next")
    assert next_delivered.wait(3)
    assert calls == ["first", "next"]
    assert server.node_health()["unavailable"] == 0


def test_disconnected_activation_cannot_reach_eos() -> None:
  source = "isos/ui/button/trigger"
  graph = _activation_graph(source, "trigger")
  assert _activation_path(graph, source)
  graph["cores"]["ei"]["layers"]["system"]["groups"]["transfer"]["nodes"]["trigger"][
    "inputs"
  ] = {}
  assert not _activation_path(graph, source)


@pytest.mark.parametrize("form", ["single", "array", "wrapped", "wrapped_array"])
def test_activation_uses_normalized_single_source_binding(form) -> None:
  source = "isos/ui/button/trigger"
  graph = _activation_graph(source, "trigger")
  for group in graph["cores"]["ei"]["layers"]["system"]["groups"].values():
    for node in group["nodes"].values():
      binding = {**node["inputs"]["activation"], "priority": 1}
      if form == "array":
        binding = [binding]
      elif form == "wrapped":
        binding = {"sources": binding}
      elif form == "wrapped_array":
        binding = {"sources": [binding]}
      node["inputs"]["activation"] = binding
  assert _activation_path(graph, source)


@pytest.mark.parametrize(
  "binding",
  [
    [],
    {"sources": []},
    {
      "sources": [
        {"node": "isos/ui/button/trigger", "output": "activation"},
        {"node": "isos/ui/button/other", "output": "activation"},
      ]
    },
    {
      "sources": {"node": "isos/ui/button/trigger", "output": "activation"},
      "desired_rate_hz": {"max": 0},
    },
  ],
)
def test_activation_rejects_empty_ambiguous_or_invalid_binding(binding) -> None:
  source = "isos/ui/button/trigger"
  graph = _activation_graph(source, "trigger")
  graph["cores"]["ei"]["layers"]["system"]["groups"]["transfer"]["nodes"]["trigger"][
    "inputs"
  ]["activation"] = binding
  assert not _activation_path(graph, source)


def test_activation_resolves_independent_chains_and_rejects_ambiguous_successors() -> (
  None
):
  first_source, second_source = "isos/ui/button/first", "isos/ui/button/second"
  graph = _activation_graph(first_source, "first")
  second = _activation_graph(second_source, "second")
  groups = graph["cores"]["ei"]["layers"]["system"]["groups"]
  for name, group in second["cores"]["ei"]["layers"]["system"]["groups"].items():
    groups[name]["nodes"].update(group["nodes"])
  assert _activation_path(graph, first_source)
  assert _activation_path(graph, second_source)
  groups["transfer"]["nodes"]["duplicate"] = groups["transfer"]["nodes"]["first"]
  assert not _activation_path(graph, first_source)
  assert _activation_path(graph, second_source)


def test_activation_uses_the_declared_eos_instance_owner() -> None:
  graph = _activation_graph("isos/ui/button/trigger", "trigger")
  edge = {
    "source": "ei/system/transfer/trigger",
    "output": "activation",
    "target": "eos/primary/skill/demo/trigger",
    "input": "activation",
  }
  endpoints = {"ei_to_eos_edges": [edge]}
  path = "/run/eos-primary.sock"
  assert _activation_eos_path(graph, endpoints, "primary", path) == path
  endpoints["ei_to_eos_edges"].append(
    {**edge, "target": "eos/other/skill/demo/trigger"}
  )
  assert _activation_eos_path(graph, endpoints, "primary", path) is None
  endpoints["ei_to_eos_edges"] = [{**edge, "target": "eos/unknown/skill/demo/trigger"}]
  assert _activation_eos_path(graph, endpoints, "primary", path) is None


def _exchange(path: Path, request: bytes) -> tuple[int, dict[str, object]]:
  with socket.socket(socket.AF_UNIX) as client:
    client.connect(str(path))
    client.sendall(request)
    client.shutdown(socket.SHUT_WR)
    response = bytearray()
    while part := client.recv(4096):
      response.extend(part)
  head, body = response.split(b"\r\n\r\n", 1)
  return int(head.split(b" ", 2)[1]), json.loads(body)


def _post(
  path: Path, route: str, body: dict[str, object]
) -> tuple[int, dict[str, object]]:
  encoded = json.dumps(body).encode()
  return _exchange(
    path,
    f"POST {route} HTTP/1.1\r\nHost: owner\r\nContent-Length: {len(encoded)}\r\n\r\n".encode()
    + encoded,
  )


def test_idle_owner_health_setup_and_closed_lifecycle(tmp_path: Path) -> None:
  path = tmp_path / "owner.sock"
  server = _OwnerServer(str(path), _Handler)
  worker = threading.Thread(target=server.serve_forever, daemon=True)
  worker.start()
  try:
    status, health = _exchange(path, b"GET /v1/health HTTP/1.1\r\nHost: owner\r\n\r\n")
    assert status == 200
    expected = {
      "schema_version": 1,
      "core": "ei",
      "state": "idle",
      "run_id": None,
      "revision": None,
      "session_id": None,
      "data_session_version": 3,
      "setup_schema_version": 3,
    }
    assert {key: health[key] for key in expected} == expected
    status, identity = _post(
      path, "/v1/identity", {"schema_version": 1, "core": "ei", "op": "identity"}
    )
    assert status == 200
    assert identity["schema_version"] == 3
    assert identity["identity"]["core"] == "ei"
    status, unavailable = _post(
      path, "/v1/run", {"schema_version": 1, "core": "ei", "op": "run"}
    )
    assert status == 400
    assert unavailable["error"] == "invalid_run_identity"
    status, unavailable = _post(
      path,
      "/v1/run",
      {
        "schema_version": 1,
        "core": "ei",
        "op": "run",
        "run_id": "run_1",
        "revision": "a" * 64,
      },
    )
    assert status == 400
    assert unavailable["error"] == "invalid_launch"
    status, invalid = _post(
      path, "/v1/catalog", {"schema_version": 1, "core": "eos", "op": "catalog"}
    )
    assert status == 400
    assert invalid["error"] == "invalid_envelope"
  finally:
    server.shutdown()
    server.server_close()
    worker.join()


def test_owner_log_pages_keep_operational_info_and_resume(
  tmp_path: Path, monkeypatch
) -> None:
  monkeypatch.setenv("ISOS_LOG_DIR", str(tmp_path / "logs"))
  from ei.core.system.owner_service import _core_log

  _core_log("info", "EI owner service listening")
  _core_log("info", "inference recovered")
  _core_log("debug", "internal detail")
  _core_log("warn", "setup warning")
  _core_log("error", "worker failure")
  path = tmp_path / "owner.sock"
  server = _OwnerServer(str(path), _Handler)
  worker = threading.Thread(target=server.serve_forever, daemon=True)
  worker.start()
  try:
    status, page = _exchange(
      path, b"GET /v1/logs?after=0 HTTP/1.1\r\nHost: owner\r\n\r\n"
    )
    assert status == 200
    assert [entry["message"] for entry in page["entries"]] == [
      "EI owner service listening",
      "inference recovered",
      "setup warning",
      "worker failure",
    ]
    cursor = page["next_cursor"]
    status, empty = _exchange(
      path,
      f"GET /v1/logs?after={cursor} HTTP/1.1\r\nHost: owner\r\n\r\n".encode(),
    )
    assert status == 200 and empty["entries"] == []
    assert empty["next_cursor"] == cursor
    status, bad = _exchange(
      path, b"GET /v1/logs?after=oops HTTP/1.1\r\nHost: owner\r\n\r\n"
    )
    assert status == 400 and bad["error"] == "invalid_log_cursor"
  finally:
    server.shutdown()
    server.server_close()
    worker.join()


def test_catalog_uses_existing_setup_validation(tmp_path: Path) -> None:
  path = tmp_path / "owner.sock"
  server = _OwnerServer(str(path), _Handler)
  worker = threading.Thread(target=server.serve_forever, daemon=True)
  worker.start()
  try:
    status, reply = _post(
      path,
      "/v1/catalog",
      {
        "schema_version": 1,
        "core": "ei",
        "op": "catalog",
        "revision": "abc",
        "graph": {},
        "endpoints": {},
        "packages": [],
      },
    )
    assert status == 422
    assert reply["schema_version"] == 3
    assert reply["ok"] is False
    assert reply["files"] == []
    assert reply["diagnostics"] == [
      {
        "path": "/graph/version",
        "code": "unsupported_graph_version",
        "message": "EI requires graph 0.2.1",
      }
    ]
  finally:
    server.shutdown()
    server.server_close()
    worker.join()


def test_catalog_reports_node_mismatch_at_exact_graph_path(tmp_path: Path) -> None:
  path = tmp_path / "owner.sock"
  server = _OwnerServer(str(path), _Handler)
  worker = threading.Thread(target=server.serve_forever, daemon=True)
  worker.start()
  try:
    status, reply = _post(
      path,
      "/v1/catalog",
      {
        "schema_version": 1,
        "core": "ei",
        "op": "catalog",
        "revision": "abc",
        "graph": {
          "version": "0.2.1",
          "cores": {
            "ei": {
              "layers": {
                "cognition": {
                  "groups": {
                    "context": {
                      "nodes": {
                        "bad": {"node_type": "ei.cognition.context.retired@v0.2"}
                      }
                    }
                  }
                }
              }
            },
          },
        },
        "endpoints": {},
        "packages": [],
      },
    )
    assert status == 422
    assert reply["diagnostics"][0]["path"] == (
      "/graph/cores/ei/layers/cognition/groups/context/nodes/bad/node_type"
    )
    assert reply["diagnostics"][0]["code"] == "unsupported_node_type_version"
  finally:
    server.shutdown()
    server.server_close()
    worker.join()


@pytest.mark.parametrize("unrelated_trigger", [False, True])
def test_activation_follows_trigger_and_fences_run(
  tmp_path: Path, monkeypatch, unrelated_trigger: bool
) -> None:
  from unittest.mock import Mock

  from ei.core.system import owner_service

  path = tmp_path / "owner.sock"
  server = _OwnerServer(str(path), _Handler)
  server.worker = Mock()
  server.worker.poll.return_value = None
  server.run_id = "run_1"
  server.revision = "a" * 64
  server.eos_owner_path = str(tmp_path / "eos.sock")
  source = "isos/ui/button/trigger"
  server.activation_graph = _activation_graph(source, "input")
  if unrelated_trigger:
    group = server.activation_graph["cores"]["ei"]["layers"]["system"]["groups"][
      "transfer"
    ]
    group["nodes"] = {
      "debug": {
        "node_type": "ei.system.transfer.trigger@v0.2",
        "inputs": {
          "activation": {
            "node": "isos/ui/button/debug",
            "output": "activation",
          }
        },
      },
      **group["nodes"],
    }
  server.start_nodes(server.activation_graph, [], server.run_id, server.revision)
  calls: list[dict] = []

  def eos_reply(_path: str, _route: str, request: dict) -> tuple[int, dict]:
    calls.append(request)
    return 200, {
      "schema_version": 1,
      "core": "eos",
      "ok": True,
      "run_id": request["run_id"],
      "revision": request["revision"],
      "event_id": request["event_id"],
      "command_id": "cmd-1",
      "status": "accepted",
    }

  monkeypatch.setattr(owner_service, "_post_owner", eos_reply)
  worker = threading.Thread(target=server.serve_forever, daemon=True)
  worker.start()
  request = {
    "schema_version": 1,
    "core": "ei",
    "op": "activate",
    "run_id": "run_1",
    "revision": "a" * 64,
    "source_node": source,
    "event_id": "click-1",
    "kind": "activate",
  }
  try:
    status, reply = _post(path, "/v1/activate", request)
    assert status == 200
    assert reply["core"] == "ei"
    assert reply["status"] == "accepted"
    assert calls[0]["core"] == "eos"
    status, stale = _post(path, "/v1/activate", {**request, "revision": "b" * 64})
    assert status == 409 and stale["error"] == "run_identity_mismatch"
    status, invalid = _post(
      path, "/v1/activate", {**request, "source_node": "isos/ui/button/other"}
    )
    assert status == 422 and invalid["error"] == "activation_path_invalid"
    assert len(calls) == 1

    def eos_result(_path: str, route: str, forwarded: dict) -> tuple[int, dict]:
      assert route == "/v1/result" and forwarded["core"] == "eos"
      return 200, {
        "schema_version": 1,
        "core": "eos",
        "ok": True,
        "run_id": forwarded["run_id"],
        "revision": forwarded["revision"],
        "event_id": forwarded["event_id"],
        "command_id": "cmd-1",
        "status": "succeeded",
        "joint_positions_rad": [0.0] * 6,
      }

    monkeypatch.setattr(owner_service, "_post_owner", eos_result)
    result_request = {
      key: request[key]
      for key in ("schema_version", "core", "run_id", "revision", "event_id")
    }
    result_request["op"] = "result"
    status, result = _post(path, "/v1/result", result_request)
    assert status == 200 and result["status"] == "succeeded" and result["core"] == "ei"
    status, stale_result = _post(
      path, "/v1/result", {**result_request, "revision": "b" * 64}
    )
    assert status == 409 and stale_result["error"] == "run_identity_mismatch"

    def eos_unavailable(_path: str, _route: str, _request: dict) -> tuple[int, dict]:
      raise OSError("socket closed")

    monkeypatch.setattr(owner_service, "_post_owner", eos_unavailable)
    status, failed = _post(path, "/v1/activate", request)
    assert status == 503 and failed["error"] == "eos_outcome_unknown"
    server.worker.poll.return_value = 1
    status, unavailable = _post(path, "/v1/activate", request)
    assert status == 503 and unavailable["error"] == "owner_worker_unavailable"
    server.run_id = None  # Stop closes admission before worker teardown.
    status, stopped = _post(path, "/v1/activate", request)
    assert status == 409 and stopped["error"] == "run_identity_mismatch"
  finally:
    server.worker = None
    server.shutdown()
    server.server_close()
    worker.join()


def test_retired_monitor_route_is_absent(tmp_path: Path) -> None:
  server = _OwnerServer(str(tmp_path / "owner.sock"), _Handler)
  worker = threading.Thread(target=server.serve_forever, daemon=True)
  worker.start()
  try:
    status, reply = _post(
      tmp_path / "owner.sock",
      "/v1/monitor",
      {"schema_version": 1, "core": "ei", "op": "monitor"},
    )
    assert status == 404 and reply == {"error": "not_found"}
  finally:
    server.shutdown()
    server.server_close()
    worker.join()


def test_run_is_fenced_and_stop_reaps_worker(tmp_path: Path, monkeypatch) -> None:
  program_dir = tmp_path / "bin"
  program_dir.mkdir()
  program = program_dir / "ei"
  program.write_text("#!/bin/sh\nexec sleep 30\n")
  program.chmod(0o700)
  monkeypatch.setenv("ISOS_EI_BIN_DIR", str(program_dir))
  path = tmp_path / "owner.sock"
  server = _OwnerServer(str(path), _Handler)
  worker = threading.Thread(target=server.serve_forever, daemon=True)
  worker.start()
  request = {
    "schema_version": 1,
    "core": "ei",
    "op": "run",
    "run_id": "run_1",
    "revision": "a" * 64,
    "graph": {"version": "0.2.1", "robot": {}, "cores": {"ei": {"layers": {}}}},
    "endpoints": {
      "eos_gateway": {"transport": "tcp", "host": "127.0.0.1", "port": 17002}
    },
    "packages": [],
    "launch": {
      "sha256": hashlib.sha256(program.read_bytes()).hexdigest(),
      "args": [],
      "env": {},
    },
  }
  try:
    status, started = _post(path, "/v1/run", request)
    assert status == 200
    assert started["run_id"] == "run_1"
    status, mismatch = _post(
      path,
      "/v1/stop",
      {
        "schema_version": 1,
        "core": "ei",
        "op": "stop",
        "run_id": "other",
        "revision": "a" * 64,
      },
    )
    assert status == 409
    assert mismatch["error"] == "run_identity_mismatch"
    status, stopped = _post(
      path,
      "/v1/stop",
      {
        "schema_version": 1,
        "core": "ei",
        "op": "stop",
        "run_id": "run_1",
        "revision": "a" * 64,
      },
    )
    assert status == 200
    assert stopped["terminal"]["outcome"] == "stopped"
    assert stopped["terminal"]["worker_exited"] is True
  finally:
    server.shutdown()
    server.server_close()
    worker.join()


def test_real_ei_worker_runs_health_only_without_configuration(
  tmp_path: Path, monkeypatch
) -> None:
  import time

  program_dir = Path(__file__).resolve().parents[3] / "ei" / "bin"
  program = program_dir / "ei"
  monkeypatch.setenv("ISOS_EI_BIN_DIR", str(program_dir))
  monkeypatch.setenv("ISOS_LOG_DIR", str(tmp_path / "ei-log"))
  monkeypatch.setenv(
    "EI_PYTHON",
    str(Path(__file__).resolve().parents[3] / "ei" / ".venv/bin/python"),
  )
  path = tmp_path / "owner.sock"
  server = _OwnerServer(str(path), _Handler)
  thread = threading.Thread(target=server.serve_forever, daemon=True)
  thread.start()
  identity = {
    "schema_version": 1,
    "core": "ei",
    "run_id": "health_1",
    "revision": "a" * 64,
  }
  request = {
    **identity,
    "op": "run",
    "graph": {"version": "0.2.1", "robot": {}, "cores": {"ei": {"layers": {}}}},
    "endpoints": {},
    "packages": [],
    "launch": {
      "sha256": hashlib.sha256(program.read_bytes()).hexdigest(),
      "args": ["--state-root", str(tmp_path / "state")],
      "env": {"ISOS_RUN_ID": "health_1"},
    },
  }
  try:
    status, started = _post(path, "/v1/run", request)
    assert status == 200, started
    for _ in range(40):
      time.sleep(0.05)
      status, health = _exchange(
        path, b"GET /v1/health HTTP/1.1\r\nHost: owner\r\n\r\n"
      )
      if health["state"] != "running":
        break
    assert status == 200
    assert health["state"] == "running"
    assert health["run_id"] == "health_1"
    assert health["revision"] == "a" * 64
    status, stopped = _post(path, "/v1/stop", {**identity, "op": "stop"})
    assert status == 200, stopped
    assert stopped["terminal"]["worker_exited"] is True
    assert server.worker is None
    status, stale = _post(path, "/v1/status", {**identity, "op": "status"})
    assert status == 409
    assert stale["error"] == "run_identity_mismatch"
    second = {
      **request,
      "run_id": "health_2",
      "launch": {**request["launch"], "env": {"ISOS_RUN_ID": "health_2"}},
    }
    status, started_again = _post(path, "/v1/run", second)
    assert status == 200, started_again
    status, stopped_again = _post(
      path, "/v1/stop", {**identity, "run_id": "health_2", "op": "stop"}
    )
    assert status == 200, stopped_again
    assert stopped_again["terminal"]["worker_exited"] is True
    records = [
      json.loads(line)
      for line in (tmp_path / "ei-log/ei.jsonl").read_text().splitlines()
    ]
    assert [record["message"] for record in records] == [
      "EI health worker started",
      "EI health worker stopped",
      "EI health worker started",
      "EI health worker stopped",
    ]
    assert all(
      {"timestamp", "level", "source", "message"} <= record.keys()
      and record["source"] == "ei.owner_service.py@aether-v0.2.2"
      for record in records
    )
  finally:
    server.shutdown()
    server.server_close()
    thread.join()


def test_two_owner_health_workers_share_state_root_without_lock_collision(
  tmp_path: Path, monkeypatch
) -> None:
  import time

  program_dir = Path(__file__).resolve().parents[3] / "ei" / "bin"
  program = program_dir / "ei"
  monkeypatch.setenv("ISOS_EI_BIN_DIR", str(program_dir))
  monkeypatch.setenv(
    "EI_PYTHON",
    str(Path(__file__).resolve().parents[3] / "ei" / ".venv/bin/python"),
  )
  monkeypatch.setenv("ISLAND_STATE", str(tmp_path / "shared-state"))
  monkeypatch.setenv("ISOS_LOG_DIR", str(tmp_path / "logs"))
  servers = [
    _OwnerServer(str(tmp_path / f"owner-{index}.sock"), _Handler) for index in (1, 2)
  ]
  threads = [
    threading.Thread(target=server.serve_forever, daemon=True) for server in servers
  ]
  for thread in threads:
    thread.start()
  requests = [
    {
      "schema_version": 1,
      "core": "ei",
      "op": "run",
      "run_id": f"parallel_{index}",
      "revision": "a" * 64,
      "graph": {"version": "0.2.1", "robot": {}, "cores": {"ei": {"layers": {}}}},
      "endpoints": {},
      "packages": [],
      "launch": {
        "sha256": hashlib.sha256(program.read_bytes()).hexdigest(),
        "args": [],
        "env": {},
      },
    }
    for index in (1, 2)
  ]
  try:
    for server, request in zip(servers, requests, strict=True):
      status, started = _post(Path(server.server_address), "/v1/run", request)
      assert status == 200, started
    time.sleep(0.2)
    for server, request in zip(servers, requests, strict=True):
      status, reply = _post(
        Path(server.server_address),
        "/v1/status",
        {
          "schema_version": 1,
          "core": "ei",
          "op": "status",
          "run_id": request["run_id"],
          "revision": request["revision"],
        },
      )
      assert status == 200 and reply["state"] == "running", reply
  finally:
    for server, request in zip(servers, requests, strict=True):
      _post(
        Path(server.server_address),
        "/v1/stop",
        {
          "schema_version": 1,
          "core": "ei",
          "op": "stop",
          "run_id": request["run_id"],
          "revision": request["revision"],
        },
      )
      server.shutdown()
      server.server_close()
    for thread in threads:
      thread.join()
