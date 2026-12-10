"""Real CLI → IsOS → EI/EOS mock-runtime node-debug acceptance.

Build `cargo build --locked -p isos-foundation -p isos -p aether-runtime`, then run this file with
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

ROOT = Path(__file__).resolve().parents[3]


def free_port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def ei_fixture(home):
    """Run the real owner with a test declaration discovered only in this isolated source tree."""
    source = home / "source"
    ei = source / "ei"
    shutil.copytree(ROOT / "ei", ei, ignore=shutil.ignore_patterns(".venv", "__pycache__", "tests"))
    for directory in ("contract", "config"):
        (source / directory).symlink_to(ROOT / directory, target_is_directory=True)
    shutil.copyfile(Path(__file__).parent / "fixtures/endpoint_probe.py",
                    ei / "node/bridge/input/endpoint_probe.py")
    # Python -m prioritizes its working directory over PYTHONPATH. Enter the
    # isolated source root for each owner process, including subordinate workers.
    shutil.copytree(ROOT / "crates/isos-foundation/python",
                    source / "crates/isos-foundation/python", ignore=shutil.ignore_patterns("__pycache__"))
    native = source / "target/debug/libisos_foundation.so"
    native.parent.mkdir(parents=True)
    shutil.copyfile(ROOT / "target/debug/libisos_foundation.so", native)
    shutil.copyfile(ROOT / "crates/isos-foundation/pyproject.toml", source / "crates/isos-foundation/pyproject.toml")
    bindir = ei / "bin"
    for command in ("ei", "ei-config"):
        wrapper = bindir / command
        wrapper.write_text(wrapper.read_text().replace("set -euo pipefail", 'set -euo pipefail\ncd "$(dirname "$0")/../.."'))
    return bindir


class NodeDebugCli(unittest.TestCase):
    def test_real_owner_debug_and_stop(self):
        with tempfile.TemporaryDirectory(prefix="isos-node-debug-") as directory:
            home = Path(directory)
            port = free_port()
            env = dict(os.environ, ISOS_HOME=str(home), ISOS_HTTP_PORT=str(port),
                       ISOSUI_PORT=str(free_port()), ISOS_AETHER_BIN_DIR=str(ROOT / "target/debug"),
                       ISOS_EI_BIN_DIR=str(ei_fixture(home)), ISOS_EI_FACTORY_DEFAULTS_DIR=str(ROOT / "config"), EI_PYTHON=str(ROOT / "ei/.venv/bin/python"))
            env.pop("ISOS_CONFIG", None)
            binary = str(ROOT / "target/debug/isos")

            def command(*args, success=True, input=None):
                result = subprocess.run([binary, *map(str, args)], env=env, capture_output=True,
                                        text=True, input=input, timeout=45)
                print("$ isos", *args, "=>", result.returncode, flush=True)
                print(result.stdout, result.stderr, flush=True)
                self.assertEqual(result.returncode == 0, success)
                return result

            def api(route, body):
                request = Request(f"http://127.0.0.1:{port}/api/isos/v1/{route}",
                                  data=json.dumps(body).encode(), headers={"Content-Type": "application/json"})
                try:
                    with urlopen(request, timeout=45) as response:
                        return response.status, json.load(response)
                except HTTPError as error:
                    return error.code, json.load(error)

            command("config", "init", "--template", "mock")
            command("init", "--mode", "dev")
            package = home / "sdk-package"
            subprocess.run([ROOT / "examples/isos-sdk/build.sh", package], cwd=ROOT, check=True)
            command("pkg", "link", "example/isos-sdk", "0.2.3", package / "payload",
                    "--manifest", package / "release.json")
            graph_path = home / "config/graph-pool/demo.nodes.json"
            graph = json.loads(graph_path.read_text())
            sdk_path = "isos/ui/example/scale"
            sdk_graph = json.loads((ROOT / "tests/fixtures/graph/isos-sdk.nodes.json").read_text())
            graph["nodes"][sdk_path] = sdk_graph["nodes"][sdk_path]
            workbench_path = "isos/ui/example/workbench"
            graph["nodes"][workbench_path] = {
                key: value for key, value in graph["nodes"][sdk_path].items()
                if key not in {"debug_inputs", "debug_endpoints"}
            }
            graph["requirements"]["packages"].update(sdk_graph["requirements"]["packages"])
            # Exercise the admitted rate-bearing binding form through all three owners.
            for path in ("ei/bridge/output/forwarder", "eos/primary/interface/ingress/trigger"):
                binding = graph["nodes"][path]["inputs"]["activation"]
                graph["nodes"][path]["inputs"]["activation"] = {
                    "sources": binding, "desired_rate_hz": {"min": 1},
                }
            graph["nodes"]["isos/ui/button/debug"] = {"node_type": "isos.ui.button.trigger@v0.2"}
            graph["nodes"]["ei/bridge/input/debug"] = {
                "node_type": "ei.bridge.input.trigger@v0.2",
                "debug_inputs": ["activation"],
                "inputs": {"activation": {"node": "isos/ui/button/debug", "output": "activation"}},
            }
            probe = "ei/bridge/input/probe"
            graph["nodes"][probe] = {"node_type":"ei.bridge.input.endpoint_probe@v0.2",
                                     "debug_inputs":["activation"],"debug_endpoints":["reply","hold"]}
            graph_path.write_text(json.dumps(graph, indent=2) + "\n")
            revision = hashlib.sha256(graph_path.read_bytes()).hexdigest()
            command("config", "apply", graph_path, "--revision", revision)
            log = (home / "serve.log").open("w")
            server = subprocess.Popen([binary, "serve", "--no-ui"], env=env, stdout=log, stderr=subprocess.STDOUT)
            echo = None
            try:
                for _ in range(200):
                    self.assertIsNone(server.poll(), (home / "serve.log").read_text())
                    try:
                        with urlopen(f"http://127.0.0.1:{port}/api/isos/v1/system/health", timeout=1):
                            break
                    except OSError:
                        time.sleep(0.05)
                code, result = api("runtime/control", {"schema_version": "0.1.0", "operation": "run", "revision": revision})
                self.assertEqual(code, 200, result)
                self.assertTrue(any(n["node"] == "ei/bridge/input/debug" for n in json.loads(command("node", "list", "--owner", "ei", "--json").stdout)["nodes"]))
                info = json.loads(command("node", "info", "ei/bridge/input/debug", "--json").stdout)
                self.assertEqual(info["instance"]["debug_inputs"], ["activation"])
                used = {item["id"]: item for item in info["data_types"]}
                activation = used["button_activation@v0.2"]
                self.assertTrue(activation["available"])
                self.assertEqual(activation["descriptor"]["codec"], "json_v1")
                self.assertEqual(activation["provenance"]["origin"], "canonical")
                self.assertTrue(any(port["direction"] == "inputs" and port["port"] == "activation" for port in activation["ports"]))
                command("pub", "ei/bridge/input/debug", "activation", "--file", "-", input='{"event_id":"debug-1","kind":"activate"}')
                sample = json.loads(command("echo", "ei/bridge/input/debug", "activation", "--once", "--timeout", "5").stdout)
                self.assertEqual(sample["sample"]["output"]["payload"]["event_id"], "debug-1")
                self.assertEqual(sample["data_type"], "button_activation@v0.2")
                # Workbench controls keep the original typed input/read response and
                # cannot use the debug CLI to inject into a non-admitted input.
                worker = {"schema_version": 1, "node_path": workbench_path,
                          "run_id": info["run_id"], "active_revision": revision}
                expected = {k: v for k, v in worker.items() if k != "schema_version"}
                for op, port_name, payload, reply_payload in [
                    ("input", "sample", {"value": 5}, None),
                    ("read", "scaled", None, {"value": 10}),
                ]:
                    code, reply = api("nodes/external", {**worker, "op": op,
                                      "port": port_name, "payload": payload})
                    self.assertEqual(code, 200, reply)
                    self.assertEqual(reply["data"], {**expected, "port": port_name,
                                                     "payload": reply_payload})
                command("node", "pub", workbench_path, "sample", "--file", "-",
                        input='{"value":9}', success=False)
                command("node", "call", workbench_path, "scale", "--id", "disabled",
                        "--file", "-", input='{"value":9}', success=False)
                self.assertEqual(api("nodes/external", {**worker, "op": "call", "port": "scale",
                                                        "payload": {"value": 9}})[0], 400)
                command("node", "pub", sdk_path, "sample", "--file", "-", input='{"value":3}')
                scaled = json.loads(command("node", "echo", sdk_path, "scaled", "--once").stdout)
                self.assertEqual(scaled["sample"]["output"]["payload"], {"value": 6})
                call = ("node", "call", sdk_path, "scale", "--id", "svc-1", "--file", "-")
                for _ in range(2):
                    reply = json.loads(command(*call, input='{"value":7}').stdout)
                    self.assertEqual((reply["status"], reply["result"]), ("succeeded", {"value": 14}))
                command(*call, input='{"value":8}', success=False)
                goal = (sdk_path, "scale_later", "--id", "goal-1")
                command("node", "action", "send", *goal, "--file", "-", input='{"value":4}')
                command("node", "action", "cancel", *goal, "--run-id", info["run_id"],
                        "--revision", revision)
                until = time.monotonic() + 5
                while True:
                    result = json.loads(command("node", "action", "status", *goal).stdout)
                    if result["status"] == "cancelled":
                        break
                    self.assertIn(result["status"], ("running", "cancel_requested"))
                    self.assertLess(time.monotonic(), until)
                    time.sleep(0.05)
                command("node", "action", "cancel", *goal, "--run-id", "stale",
                        "--revision", revision, success=False)
                status = json.loads(command("status", "--json").stdout)
                probe_input = '{"event_id":"probe-1","kind":"activate"}'
                service = json.loads(command("node","call",probe,"reply","--id","ei-call","--file","-",
                                             input=probe_input).stdout)
                self.assertEqual(service["result"],json.loads(probe_input))
                command("node","action","send",probe,"hold","--id","ei-goal","--file","-",input=probe_input)
                command("node","action","cancel",probe,"hold","--id","ei-goal")
                deadline = time.monotonic()+3
                while True:
                    goal_state=json.loads(command("node","action","status",probe,"hold","--id","ei-goal").stdout)
                    if goal_state["status"]=="cancelled":
                        break
                    self.assertLess(time.monotonic(),deadline)
                    time.sleep(0.02)
                event = {"schema_version": "0.2.0", "source_node": "isos/ui/button/trigger",
                         "output": "activation", "data_type": "button_activation@v0.2",
                         "run_id": status["run_id"], "active_revision": revision,
                         "payload": {"event_id": "pipes-1", "kind": "activate"}}
                code, accepted = api("nodes/events", event)
                self.assertEqual(code, 200, accepted)
                lookup = {key: event[key] for key in ("schema_version", "source_node", "run_id", "active_revision")}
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
                self.assertEqual(duplicate["data"]["command_id"], terminal["data"]["command_id"])
                self.assertEqual(api("nodes/events/result", lookup)[1]["data"]["joint_positions_rad"],
                                 terminal["data"]["joint_positions_rad"])
                probe = {"schema_version": 1, "core": "eos", "op": "debug-read", "run_id": status["run_id"], "revision": revision, "node": "eos/hardware/mock/arm_observer", "port": "observation", "after_sequence": 0, "payload": None}
                with socket.socket(socket.AF_UNIX) as sock:
                    sock.settimeout(10)
                    sock.connect(str(home / "data/isos/run/eos-primary-owner.sock"))
                    body = json.dumps(probe).encode()
                    sock.sendall(f"POST /v1/debug-read HTTP/1.1\r\nHost: localhost\r\nContent-Length: {len(body)}\r\nConnection: close\r\n\r\n".encode() + body)
                    response = bytearray()
                    while chunk := sock.recv(65536):
                        response.extend(chunk)
                    print("EOS debug probe:", response.decode(), flush=True)
                eos = json.loads(command("node", "echo", "eos/primary/hardware/mock/arm_observer", "observation", "--once", "--timeout", "5").stdout)
                self.assertEqual(eos["node"], "eos/primary/hardware/mock/arm_observer")
                command("pub", "ei/bridge/input/debug", "activation", "--file", "-", input='{"bad":true}', success=False)
                command("pub", "ei/bridge/input/trigger", "activation", "--file", "-", input='{"event_id":"blocked","kind":"activate"}', success=False)
                command("echo", "ei/bridge/input/debug", "missing", "--once", success=False)
                stale = {"schema_version": 1, "op": "echo", "node": "ei/bridge/input/debug", "port": "activation", "run_id": "stale", "active_revision": revision}
                self.assertEqual(api("nodes/debug", stale)[0], 409)
                original = graph_path.read_bytes()
                graph_path.write_bytes(original + b"\n")
                command("echo", "ei/bridge/input/debug", "activation", "--once", success=False)
                graph_path.write_bytes(original)
                # Ctrl-C detaches a long read without stopping this run.
                echo = subprocess.Popen([binary, "echo", "ei/bridge/input/debug", "activation", "--timeout", "20"], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
                time.sleep(1)
                echo.send_signal(signal.SIGINT)
                echo_out, echo_err = echo.communicate(timeout=15)
                print("Detached echo:", echo_out, echo_err, flush=True)
                self.assertEqual(echo.returncode, 0)
                self.assertEqual(json.loads(command("status", "--json").stdout)["state"], "running")
                # Reattach the same live owners after a manager-only restart.
                server.terminate()
                server.wait(20)
                server = subprocess.Popen([binary, "serve", "--no-ui"], env=env,
                                          stdout=log, stderr=subprocess.STDOUT)
                for _ in range(200):
                    self.assertIsNone(server.poll(), (home / "serve.log").read_text())
                    try:
                        with urlopen(f"http://127.0.0.1:{port}/api/isos/v1/system/health", timeout=1):
                            break
                    except OSError:
                        time.sleep(0.05)
                reattached = json.loads(command("status", "--json").stdout)
                self.assertEqual(reattached["state"], "running", reattached)
                self.assertEqual(reattached["run_id"], status["run_id"])
                self.assertEqual(api("nodes/events/result", lookup)[1]["data"]["status"], "succeeded")
                # Partial clients on each control endpoint must not monopolize Stop.
                stalled = []
                try:
                    for name in ("manager.sock", "ei-owner.sock", "eos-primary-owner.sock"):
                        sock = socket.socket(socket.AF_UNIX)
                        sock.settimeout(5)
                        sock.connect(str(home / "data/isos/run" / name))
                        sock.sendall(b"{" if name == "manager.sock" else b"POST /v1/input HTTP/1.1\r\n")
                        stalled.append(sock)
                    started = time.monotonic()
                    self.assertEqual(json.loads(command("status", "--json").stdout)["state"], "running")
                    self.assertLess(time.monotonic() - started, 1.5)
                    stop_started = time.monotonic()
                    code, result = api("runtime/control", {"schema_version": "0.1.0", "operation": "stop", "revision": revision})
                    self.assertEqual(code, 200, result)
                    self.assertLess(time.monotonic() - stop_started, 3, "Stop waited for a stalled control client")
                finally:
                    for sock in stalled:
                        sock.close()
                command("echo", "ei/bridge/input/debug", "activation", "--once", success=False)
                command("pub", "ei/bridge/input/debug", "activation", "--file", "-", input='{"event_id":"after-stop","kind":"activate"}', success=False)
            finally:
                if echo is not None and echo.poll() is None:
                    echo.kill()
                    echo.wait()
                try:
                    api("runtime/control", {"schema_version": "0.1.0", "operation": "stop", "revision": revision})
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
                for line in subprocess.check_output(["ps", "-eo", "pid,args"], text=True).splitlines():
                    fields = line.strip().split(maxsplit=1)
                    if len(fields) == 2 and str(home / "data/isos/run/") in fields[1] and "owner" in fields[1]:
                        try:
                            os.kill(int(fields[0]), signal.SIGTERM)
                        except ProcessLookupError:
                            pass
                evidence = os.environ.get("ISOS_DEBUG_EVIDENCE")
                if evidence:
                    shutil.copytree(home, Path(evidence) / "integration-home", dirs_exist_ok=True, ignore=shutil.ignore_patterns("*.sock", "*.sock.bridge", "source"))


if __name__ == "__main__":
    unittest.main()
