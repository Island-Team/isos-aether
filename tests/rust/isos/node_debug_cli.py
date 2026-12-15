"""Real CLI → IsOS → EI/EOS mock-runtime node-debug acceptance.

Build `cargo build --locked -p island-foundation -p isos-server -p island-node-sdk -p eos-owner`, then run this file with
ei/.venv/bin/python. No live hardware or model service is used.
"""

import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import socket
import subprocess
import tempfile
import time
import unittest
from urllib.error import HTTPError
from urllib.request import Request, urlopen

from mock_product_lifecycle import add_ui_text_profile, UI_TEXT_NODE

ROOT = Path(__file__).resolve().parents[3]


def free_port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def ei_fixture(home):
    """Run the real owner with a test declaration discovered only in this isolated source tree."""
    source = home / "source"
    ei = source / "ei"
    shutil.copytree(
        ROOT / "ei", ei, ignore=shutil.ignore_patterns(".venv", "__pycache__", "tests")
    )
    shutil.copyfile(ROOT / "Cargo.toml", source / "Cargo.toml")
    for directory in ("contract", "config"):
        (source / directory).symlink_to(ROOT / directory, target_is_directory=True)
    shutil.copyfile(
        Path(__file__).parent / "fixtures/endpoint_probe.py",
        ei / "node/bridge/input/endpoint_probe.py",
    )
    # Python -m prioritizes its working directory over PYTHONPATH. Enter the
    # isolated source root for each owner process, including subordinate workers.
    shutil.copytree(
        ROOT / "crates/island-foundation/python",
        source / "crates/island-foundation/python",
        ignore=shutil.ignore_patterns("__pycache__"),
    )
    (source / "target/debug").mkdir(parents=True)
    for name in ("libisland_foundation.so", "libisland_node_sdk.so"):
        shutil.copyfile(ROOT / "target/debug" / name, source / "target/debug" / name)
    shutil.copyfile(
        ROOT / "crates/island-foundation/pyproject.toml",
        source / "crates/island-foundation/pyproject.toml",
    )
    bindir = ei / "bin"
    for command in ("ei", "ei-config"):
        wrapper = bindir / command
        wrapper.write_text(
            wrapper.read_text().replace(
                "set -euo pipefail", 'set -euo pipefail\ncd "$(dirname "$0")/../.."'
            )
        )
    return bindir


class NodeDebugCli(unittest.TestCase):
    def test_real_owner_debug_and_stop(self):
        with tempfile.TemporaryDirectory(prefix="isos-node-debug-") as directory:
            home = Path(directory)
            port = free_port()
            env = dict(
                os.environ,
                ISOS_HOME=str(home),
                ISOS_HTTP_PORT=str(port),
                ISOSUI_PORT=str(free_port()),
                ISOS_AETHER_BIN_DIR=str(ROOT / "target/debug"),
                ISOS_EI_BIN_DIR=str(ei_fixture(home)),
                ISOS_EI_FACTORY_DEFAULTS_DIR=str(ROOT / "config"),
                EI_PYTHON=str(ROOT / "ei/.venv/bin/python"),
            )
            env.pop("ISOS_CONFIG", None)
            binary = str(ROOT / "target/debug/isos")

            def command(*args, success=True, input=None):
                result = subprocess.run(
                    [binary, *map(str, args)],
                    env=env,
                    capture_output=True,
                    text=True,
                    input=input,
                    timeout=45,
                )
                print("$ isos", *args, "=>", result.returncode, flush=True)
                print(result.stdout, result.stderr, flush=True)
                self.assertEqual(result.returncode == 0, success)
                return result

            def api(route, body):
                request = Request(
                    f"http://127.0.0.1:{port}/api/isos/v1/{route}",
                    data=json.dumps(body).encode(),
                    headers={"Content-Type": "application/json"},
                )
                try:
                    with urlopen(request, timeout=45) as response:
                        return response.status, json.load(response)
                except HTTPError as error:
                    return error.code, json.load(error)

            command("config", "init", "--template", "mock")
            command("init", "--mode", "dev")
            graph_path = home / "config/graph-pool/demo.nodes.json"
            graph = json.loads(graph_path.read_text())
            add_ui_text_profile(graph)
            # Exercise the admitted rate-bearing binding form through all three owners.
            for path in (
                "ei/system/transfer/trigger",
                "eos/primary/skill/demo/joint_position",
            ):
                binding = graph["nodes"][path]["inputs"]["activation"]
                graph["nodes"][path]["inputs"]["activation"] = {"sources": binding}
            graph["nodes"]["isos/ui/button/debug"] = {
                "node_type": "isos.ui.button.trigger@v0.2"
            }
            graph["nodes"]["ei/system/transfer/debug"] = {
                "node_type": "ei.system.transfer.trigger@v0.2",
                "debug_inputs": ["activation"],
                "inputs": {
                    "activation": {
                        "node": "isos/ui/button/debug",
                        "output": "activation",
                    }
                },
            }
            probe = "ei/bridge/input/probe"
            graph["nodes"][probe] = {
                "node_type": "ei.bridge.input.endpoint_probe@v0.2",
                "debug_inputs": ["activation"],
                "debug_endpoints": ["reply", "hold"],
            }
            graph_path.write_text(json.dumps(graph, indent=2) + "\n")
            revision = hashlib.sha256(graph_path.read_bytes()).hexdigest()
            command("config", "apply", graph_path, "--revision", revision)
            log = (home / "serve.log").open("w")
            server = subprocess.Popen(
                [binary, "serve", "--no-ui"],
                env=env,
                stdout=log,
                stderr=subprocess.STDOUT,
            )
            echo = None
            try:
                for _ in range(200):
                    self.assertIsNone(server.poll(), (home / "serve.log").read_text())
                    try:
                        with urlopen(
                            f"http://127.0.0.1:{port}/api/isos/v1/system/health",
                            timeout=1,
                        ):
                            break
                    except OSError:
                        time.sleep(0.05)
                code, result = api(
                    "runtime/control",
                    {
                        "schema_version": "0.1.0",
                        "operation": "run",
                        "revision": revision,
                    },
                )
                self.assertEqual(code, 200, result)
                self.assertTrue(
                    any(
                        n["node"] == "ei/system/transfer/debug"
                        for n in json.loads(
                            command("node", "list", "--owner", "ei", "--json").stdout
                        )["nodes"]
                    )
                )
                info = json.loads(
                    command("node", "info", "ei/system/transfer/debug", "--json").stdout
                )
                self.assertEqual(info["instance"]["debug_inputs"], ["activation"])
                self.assertEqual(info["node_type_path"], info["node"])
                self.assertEqual(info["definition_id"], info["instance"]["node_type"])
                self.assertEqual(info["definition"]["inputs"][0]["port_type"], "sub")
                self.assertEqual(info["definition"]["outputs"][0]["port_type"], "pub")
                shared = json.loads(command("node", "info", probe, "--json").stdout)
                for side in ("inputs", "outputs"):
                    endpoint = shared["definition"][side][0]
                    self.assertEqual(endpoint["port_type"], "action")
                    self.assertEqual(endpoint["port_types"], ["action", "service"])
                rendered = command("node", "info", probe).stdout
                self.assertIn(f"Node type   {probe}", rendered)
                self.assertIn(f"Definition  {shared['definition_id']}", rendered)
                self.assertIn("action/service", rendered)
                used = {item["id"]: item for item in info["data_types"]}
                activation = used["button_activation@v0.2"]
                self.assertTrue(activation["available"])
                self.assertEqual(activation["descriptor"]["codec"], "json_v1")
                self.assertEqual(activation["provenance"]["origin"], "canonical")
                self.assertTrue(
                    any(
                        port["direction"] == "inputs" and port["port"] == "activation"
                        for port in activation["ports"]
                    )
                )
                command(
                    "pub",
                    "ei/system/transfer/debug",
                    "activation",
                    "--file",
                    "-",
                    input='{"event_id":"debug-1","kind":"activate"}',
                )
                sample = json.loads(
                    command(
                        "echo",
                        "ei/system/transfer/debug",
                        "activation",
                        "--once",
                        "--timeout",
                        "5",
                    ).stdout
                )
                self.assertEqual(
                    sample["sample"]["output"]["payload"]["event_id"], "debug-1"
                )
                self.assertEqual(sample["data_type"], "button_activation@v0.2")
                status = json.loads(command("status", "--json").stdout)
                text_event = {
                    "schema_version": 1,
                    "run_id": status["run_id"],
                    "active_revision": revision,
                    "node": UI_TEXT_NODE,
                    "event_id": "id1_0123456789abcdef0123456789abcdef",
                    "text": "fixture goal",
                }
                old_text = {
                    key: value for key, value in text_event.items() if key != "event_id"
                }
                old_text.update(schema_version=2, request_id="old-ui")
                self.assertEqual(api("nodes/text", old_text)[0], 400)
                self.assertEqual(
                    api("nodes/text", dict(text_event, run_id="stale"))[0], 409
                )
                self.assertEqual(
                    api("nodes/text", dict(text_event, op="start"))[0], 400
                )
                for _ in range(2):
                    code, reply = api("nodes/text", text_event)
                    self.assertEqual(code, 200, reply)
                    self.assertEqual(reply["data"]["event_id"], text_event["event_id"])
                self.assertEqual(
                    api("nodes/text", dict(text_event, text="changed"))[0], 409
                )
                probe_input = '{"event_id":"probe-1","kind":"activate"}'
                service = json.loads(
                    command(
                        "node",
                        "call",
                        probe,
                        "reply",
                        "--id",
                        "ei-call",
                        "--file",
                        "-",
                        input=probe_input,
                    ).stdout
                )
                self.assertEqual(service["result"], json.loads(probe_input))
                command(
                    "node",
                    "action",
                    "send",
                    probe,
                    "hold",
                    "--id",
                    "ei-goal",
                    "--file",
                    "-",
                    input=probe_input,
                )
                command("node", "action", "cancel", probe, "hold", "--id", "ei-goal")
                deadline = time.monotonic() + 3
                while True:
                    goal_state = json.loads(
                        command(
                            "node", "action", "status", probe, "hold", "--id", "ei-goal"
                        ).stdout
                    )
                    if goal_state["status"] == "cancelled":
                        break
                    self.assertLess(time.monotonic(), deadline)
                    time.sleep(0.02)
                event = {
                    "schema_version": "0.2.0",
                    "source_node": "isos/ui/button/trigger",
                    "output": "activation",
                    "data_type": "button_activation@v0.2",
                    "run_id": status["run_id"],
                    "active_revision": revision,
                    "payload": {"event_id": "pipes-1", "kind": "activate"},
                }
                code, accepted = api("nodes/events", event)
                self.assertEqual(code, 200, accepted)
                lookup = {
                    key: event[key]
                    for key in (
                        "schema_version",
                        "source_node",
                        "run_id",
                        "active_revision",
                    )
                }
                lookup["event_id"] = "pipes-1"
                deadline = time.monotonic() + 10
                while True:
                    code, terminal = api("nodes/events/result", lookup)
                    self.assertEqual(code, 200, terminal)
                    if terminal["data"]["status"] not in ("accepted", "running"):
                        break
                    self.assertLess(time.monotonic(), deadline, terminal)
                    time.sleep(0.05)
                self.assertEqual(terminal["data"]["status"], "succeeded", terminal)
                self.assertEqual(len(terminal["data"]["joint_positions_rad"]), 6)
                code, duplicate = api("nodes/events", event)
                self.assertEqual(code, 200, duplicate)
                self.assertEqual(
                    duplicate["data"]["command_id"], terminal["data"]["command_id"]
                )
                self.assertEqual(
                    api("nodes/events/result", lookup)[1]["data"][
                        "joint_positions_rad"
                    ],
                    terminal["data"]["joint_positions_rad"],
                )
                probe = {
                    "schema_version": 1,
                    "core": "eos",
                    "op": "debug-read",
                    "run_id": status["run_id"],
                    "revision": revision,
                    "node": "eos/hardware/mock/arm_observer",
                    "port": "observation",
                    "after_sequence": 0,
                    "payload": None,
                }
                with socket.socket(socket.AF_UNIX) as sock:
                    sock.settimeout(10)
                    sock.connect(str(home / "data/isos/run/eos-primary-owner.sock"))
                    body = json.dumps(probe).encode()
                    sock.sendall(
                        f"POST /v1/debug-read HTTP/1.1\r\nHost: localhost\r\nContent-Length: {len(body)}\r\nConnection: close\r\n\r\n".encode()
                        + body
                    )
                    response = bytearray()
                    while chunk := sock.recv(65536):
                        response.extend(chunk)
                    print("EOS debug probe:", response.decode(), flush=True)
                eos = json.loads(
                    command(
                        "node",
                        "echo",
                        "eos/primary/hardware/mock/arm_observer",
                        "observation",
                        "--once",
                        "--timeout",
                        "5",
                    ).stdout
                )
                self.assertEqual(eos["node"], "eos/primary/hardware/mock/arm_observer")
                command(
                    "pub",
                    "ei/system/transfer/debug",
                    "activation",
                    "--file",
                    "-",
                    input='{"bad":true}',
                    success=False,
                )
                command(
                    "pub",
                    "ei/system/transfer/trigger",
                    "activation",
                    "--file",
                    "-",
                    input='{"event_id":"blocked","kind":"activate"}',
                    success=False,
                )
                command(
                    "echo", "ei/system/transfer/debug", "missing", "--once", success=False
                )
                stale = {
                    "schema_version": 1,
                    "op": "echo",
                    "node": "ei/system/transfer/debug",
                    "port": "activation",
                    "run_id": "stale",
                    "active_revision": revision,
                }
                self.assertEqual(api("nodes/debug", stale)[0], 409)
                original = graph_path.read_bytes()
                graph_path.write_bytes(original + b"\n")
                command(
                    "echo",
                    "ei/system/transfer/debug",
                    "activation",
                    "--once",
                    success=False,
                )
                graph_path.write_bytes(original)
                # Ctrl-C detaches a long read without stopping this run.
                echo = subprocess.Popen(
                    [
                        binary,
                        "echo",
                        "ei/system/transfer/debug",
                        "activation",
                        "--timeout",
                        "20",
                    ],
                    env=env,
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                    text=True,
                )
                time.sleep(1)
                echo.send_signal(signal.SIGINT)
                echo_out, echo_err = echo.communicate(timeout=15)
                print("Detached echo:", echo_out, echo_err, flush=True)
                self.assertEqual(echo.returncode, 0)
                self.assertEqual(
                    json.loads(command("status", "--json").stdout)["state"], "running"
                )
                # Reattach the same live owners after a manager-only restart.
                server.terminate()
                server.wait(20)
                server = subprocess.Popen(
                    [binary, "serve", "--no-ui"],
                    env=env,
                    stdout=log,
                    stderr=subprocess.STDOUT,
                )
                for _ in range(200):
                    self.assertIsNone(server.poll(), (home / "serve.log").read_text())
                    try:
                        with urlopen(
                            f"http://127.0.0.1:{port}/api/isos/v1/system/health",
                            timeout=1,
                        ):
                            break
                    except OSError:
                        time.sleep(0.05)
                reattached = json.loads(command("status", "--json").stdout)
                self.assertEqual(reattached["state"], "running", reattached)
                self.assertEqual(reattached["run_id"], status["run_id"])
                self.assertEqual(
                    api("nodes/events/result", lookup)[1]["data"]["status"], "succeeded"
                )
                # Partial clients on each control endpoint must not monopolize Stop.
                stalled = []
                try:
                    for name in (
                        "manager.sock",
                        "ei-owner.sock",
                        "eos-primary-owner.sock",
                    ):
                        sock = socket.socket(socket.AF_UNIX)
                        sock.settimeout(5)
                        sock.connect(str(home / "data/isos/run" / name))
                        sock.sendall(
                            b"{"
                            if name == "manager.sock"
                            else b"POST /v1/input HTTP/1.1\r\n"
                        )
                        stalled.append(sock)
                    started = time.monotonic()
                    self.assertEqual(
                        json.loads(command("status", "--json").stdout)["state"],
                        "running",
                    )
                    self.assertLess(time.monotonic() - started, 1.5)
                    stop_started = time.monotonic()
                    code, result = api(
                        "runtime/control",
                        {
                            "schema_version": "0.1.0",
                            "operation": "stop",
                            "revision": revision,
                        },
                    )
                    self.assertEqual(code, 200, result)
                    self.assertLess(
                        time.monotonic() - stop_started,
                        3,
                        "Stop waited for a stalled control client",
                    )
                finally:
                    for sock in stalled:
                        sock.close()
                command(
                    "echo",
                    "ei/system/transfer/debug",
                    "activation",
                    "--once",
                    success=False,
                )
                command(
                    "pub",
                    "ei/system/transfer/debug",
                    "activation",
                    "--file",
                    "-",
                    input='{"event_id":"after-stop","kind":"activate"}',
                    success=False,
                )
                code, rejected = api("nodes/events", event)
                self.assertEqual(code, 409, rejected)
                self.assertEqual(rejected["error"]["code"], "run_fence_stale")
                self.assertEqual(api("nodes/text", text_event)[0], 409)
            finally:
                if echo is not None and echo.poll() is None:
                    echo.kill()
                    echo.wait()
                try:
                    api(
                        "runtime/control",
                        {
                            "schema_version": "0.1.0",
                            "operation": "stop",
                            "revision": revision,
                        },
                    )
                except OSError:
                    pass
                server.terminate()
                try:
                    server.wait(20)
                except subprocess.TimeoutExpired:
                    server.kill()
                    server.wait()
                log.close()
                # Owner services intentionally outlive the foreground server.
                # Reap only this test's exact private owner socket processes.
                for line in subprocess.check_output(
                    ["ps", "-eo", "pid,args"], text=True
                ).splitlines():
                    fields = line.strip().split(maxsplit=1)
                    if (
                        len(fields) == 2
                        and str(home / "data/isos/run/") in fields[1]
                        and "owner" in fields[1]
                    ):
                        try:
                            os.kill(int(fields[0]), signal.SIGTERM)
                        except ProcessLookupError:
                            pass
                evidence = os.environ.get("ISOS_DEBUG_EVIDENCE")
                if evidence:
                    shutil.copytree(
                        home,
                        Path(evidence) / "integration-home",
                        dirs_exist_ok=True,
                        ignore=shutil.ignore_patterns(
                            "*.sock", "*.sock.bridge", "source"
                        ),
                    )


if __name__ == "__main__":
    unittest.main()
