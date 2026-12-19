"""Exercise the installed Mock lifecycle and an optional EI worker and checker."""

from __future__ import annotations

import argparse
import hashlib
import http.client
import json
import os
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
from collections.abc import Callable
from pathlib import Path

try:
    import tomllib
except ModuleNotFoundError:
    import tomli as tomllib


def free_port() -> str:
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return str(listener.getsockname()[1])


def ui_exchange(port: int, route: str, body: dict | None = None) -> tuple[int, dict]:
    origin = f"http://127.0.0.1:{port}"
    method = "GET" if body is None else "POST"
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=15)
    try:
        connection.request(
            method,
            f"/api/isos/v1/{route}",
            body=None if body is None else json.dumps(body),
            headers={"Origin": origin, "Content-Type": "application/json"},
        )
        response = connection.getresponse()
        raw = response.read(8 * 1024 * 1024 + 1)
        assert len(raw) <= 8 * 1024 * 1024
        return response.status, json.loads(raw)
    finally:
        connection.close()


UI_TEXT_NODE = "isos/ui/text/send"
UI_SNAPSHOT_NODE = "eos/primary/pool/status/ui-snapshot"


def add_ui_text_profile(graph: dict) -> None:
    pools = graph["eos_instances"]["primary"].setdefault("pools", {})
    pools["ui_probe_status"] = {
        "kind": "status",
        "source_node": "eos/primary/hardware/mock/arm_observer",
        "source_port": "observation",
        "type_id": "arm_monitor_state@v0.2",
        "max_sample_bytes": 4096,
        "capacity_bytes": 65536,
        "max_age_ms": 1000,
    }
    graph["nodes"].update(
        {
            UI_TEXT_NODE: {
                "node_type": "isos.ui.text.speak_text@v0.2",
                "label": "Fixture text input",
            },
            UI_SNAPSHOT_NODE: {
                "node_type": "eos.pool.status.status_snapshot@v0.2",
                "label": "Fixture snapshot",
                "resources": {
                    "arm": {
                        "pool": "ui_probe_status",
                        "access": "copy",
                        "max_age_ms": 1000,
                        "max_borrowed_bytes": 4096,
                        "max_copy_bytes": 262144,
                    }
                },
            },
            "ei/cognition/context/observations": {
                "node_type": "ei.cognition.context.observations@v0.2",
                "label": "Fixture observations",
                "inputs": {
                    "snapshot": {"node": UI_SNAPSHOT_NODE, "output": "snapshot"}
                },
            },
            "ei/cognition/context/ui-probe": {
                "node_type": "ei.cognition.context.environment@v0.2",
                "label": "Fixture text receiver",
                "inputs": {
                    "hear_text": {"node": UI_TEXT_NODE, "output": "text"},
                    "snapshot": {
                        "node": "ei/cognition/context/observations",
                        "output": "snapshot",
                    },
                },
            },
        }
    )


def exercise_ui_events(
    port: int, run: dict, record: Callable[[str, dict], None]
) -> tuple[dict, dict]:
    status, catalog = ui_exchange(port, "library/nodes")
    assert status == 200 and catalog["ok"], catalog
    expected = {
        "isos.ui.button.trigger@v0.2": {"component": "button", "event": "activate"},
        "isos.ui.text.speak_text@v0.2": {"component": "text_speak", "event": "submit"},
    }
    renderers = {}
    for node in catalog["data"]["types"]:
        if node["id"] not in expected:
            continue
        assert node["implementation"] == {
            "kind": "built_in",
            "interface": "isos.ui.node.v1",
            "version": "1",
        }, node
        [component] = [
            entry for entry in node["extensions"] if entry["id"] == "isos.ui.component"
        ]
        renderers[node["id"]] = component["config"]
    assert renderers == expected, renderers
    record("ui-renderers", renderers)

    event = {
        "schema_version": "0.2.0",
        "source_node": "isos/ui/button/trigger",
        "output": "activation",
        "data_type": "button_activation@v0.2",
        "run_id": run["run_id"],
        "active_revision": run["revision"],
        "payload": {"event_id": "ui-parity-activate", "kind": "activate"},
    }
    stale = {**event, "active_revision": "0" * 64}
    status, reply = ui_exchange(port, "nodes/events", stale)
    assert status == 409 and not reply["ok"], reply
    record("ui-button-stale", reply)
    status, reply = ui_exchange(port, "nodes/events", event)
    assert status == 200 and reply["ok"], reply
    assert reply["data"]["event_id"] == event["payload"]["event_id"], reply
    assert reply["data"]["status"] in {"accepted", "running", "succeeded"}, reply
    record("ui-button-accepted", reply)
    text = {
        "schema_version": 1,
        "node": UI_TEXT_NODE,
        "run_id": run["run_id"],
        "active_revision": run["revision"],
        "event_id": "id1_0123456789abcdef0123456789abcdef",
        "text": "Send a fixture message.",
    }
    status, reply = ui_exchange(port, "nodes/text", {**text, "text": " "})
    assert status == 400 and not reply["ok"], reply
    record("ui-text-invalid", reply)
    status, reply = ui_exchange(port, "nodes/text", text)
    assert status == 200 and reply["ok"], reply
    assert reply["data"]["event_id"] == text["event_id"], reply
    record("ui-text-accepted", reply)
    status, reply = ui_exchange(port, "nodes/text", text)
    assert status == 200 and reply["data"]["event_id"] == text["event_id"], reply
    record("ui-text-retry", reply)
    status, reply = ui_exchange(port, "nodes/text", {**text, "text": "Different text."})
    assert status == 422 and reply["error"]["code"] == "text_input_rejected", reply
    record("ui-text-conflict", reply)
    for sequence in range(1, 257):
        event_id = f"{text['event_id']}_{sequence}"
        status, reply = ui_exchange(port, "nodes/text", {**text, "event_id": event_id})
        assert status == 200 and reply["data"]["event_id"] == event_id, reply
    record("ui-text-message-257", reply)
    return event, text


def scoped_owners(runtime: Path) -> list[int]:
    prefix = os.fsencode(runtime) + b"/"
    result = []
    for path in Path("/proc").glob("[0-9]*/cmdline"):
        try:
            args = path.read_bytes().split(b"\0")
        except (FileNotFoundError, ProcessLookupError, PermissionError):
            continue
        if any(arg.startswith(prefix) and arg.endswith(b"-owner.sock") for arg in args):
            result.append(int(path.parent.name))
    return result


def clean_owners(runtime: Path) -> None:
    # Owner setup services may survive manager exit for reattachment. Only
    # reap those bound to this test's private, disposable sockets.
    for sig in (signal.SIGTERM, signal.SIGKILL):
        for pid in scoped_owners(runtime):
            try:
                os.kill(pid, sig)
            except ProcessLookupError:
                pass
        deadline = time.monotonic() + 2
        while time.monotonic() < deadline and scoped_owners(runtime):
            time.sleep(0.05)
    assert not scoped_owners(runtime), "mock owner survived test cleanup"


EI_PACKAGE = "test/echo"
EI_VERSION = "0.2.0"
EI_PIN = f"{EI_PACKAGE}@{EI_VERSION}"
EI_NODE = "ei/cognition/pkg_test_echo/echo"
EI_NODE_TYPE = "ei.cognition.pkg_test_echo.echo@v0.2"
OWNER_MAX_REPLY = 1024 * 1024


def install_external_ei(
    home: Path,
    product: Path,
    evidence: Path,
    command: Callable[..., subprocess.CompletedProcess[str]],
    record: Callable[[str, dict], None],
    checker_kit: tuple[Path, str] | None,
) -> tuple[str, Path]:
    sdk = product / "share/isos/ei/pkg"
    assert (sdk / "ei/__init__.py").is_file(), "installed EI SDK is missing"
    source = home / "package-author"
    output = home / "package-build"
    command(
        "pkg",
        "new",
        EI_PACKAGE,
        "--interface",
        "ei.owner.stage.v1",
        "--with-check",
        "--output",
        str(source),
    )
    authoring_manifest = (source / "isos-package.toml").read_bytes()
    authoring = tomllib.loads(authoring_manifest.decode())
    [node] = authoring["nodes"]
    assert node["interface"] == "ei.owner.stage.v1" and "python" not in node, node
    checker_runtime = authoring["package_config"]["checker"]["runtime"]
    assert checker_runtime == "checker-runtime", authoring
    (evidence / "external-authoring.toml").write_bytes(authoring_manifest)
    preparation = (
        "pkg",
        "prepare-checker-runtime",
        "--output",
        str(source / checker_runtime),
    )
    if checker_kit is None:
        command(*preparation, "--python", sys.executable)
    else:
        kit, sha256 = checker_kit
        command(*preparation, "--kit", str(kit), "--sha256", sha256)
        with kit.open("rb") as archive:
            digest = hashlib.sha256()
            for chunk in iter(lambda: archive.read(1048576), b""):
                digest.update(chunk)
            actual = digest.hexdigest()
        assert actual == sha256.lower(), "checker kit digest changed after import"
        record(
            "external-checker-kit", {"sha256": actual, "size_bytes": kit.stat().st_size}
        )
    command(
        "pkg",
        "build",
        "--source",
        str(source),
        "--version",
        EI_VERSION,
        "--output",
        str(output),
    )
    manifest_path = output / "release.json"
    manifest_bytes = manifest_path.read_bytes()
    manifest = json.loads(manifest_bytes)
    assert (manifest["id"], manifest["version"]) == (EI_PACKAGE, EI_VERSION)
    assert not manifest.get("dependencies"), manifest
    [asset] = manifest["assets"]
    assert (
        asset["arch"]
        == json.loads((product / "RELEASE.json").read_bytes())["architecture"]
    )
    archive = output / "payload.tar.gz"
    archive_bytes = archive.read_bytes()
    archive_sha256 = hashlib.sha256(archive_bytes).hexdigest()
    assert (
        archive_sha256 == asset["sha256"] and len(archive_bytes) == asset["size_bytes"]
    )
    (evidence / "external-release.json").write_bytes(manifest_bytes)
    (evidence / "external-package.tar.gz").write_bytes(archive_bytes)

    # From here the consumer has only the reviewed local archive and manifest.
    shutil.rmtree(source)
    assert not source.exists()
    command("pkg", "verify", str(manifest_path), str(archive))
    args = (
        "pkg",
        "install",
        "--manifest",
        str(manifest_path),
        "--asset",
        str(archive),
        "--allow-unapproved",
    )
    preview = command(*args, required=False)
    assert preview.returncode != 0 and "--approve-plan " in preview.stderr, preview
    plan = json.loads(preview.stdout)
    [candidate] = plan["packages"]
    assert (candidate["id"], candidate["version"]) == (EI_PACKAGE, EI_VERSION), plan
    assert not candidate["installed"] and plan["download_bytes"] == 0, plan
    approval = plan["approval"]
    assert len(approval) == 64 and all(
        digit in "0123456789abcdef" for digit in approval
    )
    command(*args, "--approve-plan", approval)
    record("external-install-plan", plan)

    store = home / "data/isos/state/packages" / EI_PACKAGE / EI_VERSION
    receipt_bytes = (store / "receipt.json").read_bytes()
    receipt = json.loads(receipt_bytes)
    assert (receipt["id"], receipt["version"], receipt["asset_sha256"]) == (
        EI_PACKAGE,
        EI_VERSION,
        archive_sha256,
    ), receipt
    assert receipt.get("local_link") is None and receipt.get("source_checkout") is None
    [process] = manifest["node_contributions"]["processes"]
    assert process["node_type"] == EI_NODE_TYPE, process
    entrypoint = (store / process["entrypoint"]).resolve(strict=True)
    assert entrypoint.is_relative_to(store.resolve()), entrypoint
    receipt_sha256 = hashlib.sha256(receipt_bytes).hexdigest()
    record(
        "external-package",
        {
            "manifest": manifest,
            "manifest_sha256": hashlib.sha256(manifest_bytes).hexdigest(),
            "archive_sha256": archive_sha256,
            "receipt": receipt,
            "receipt_sha256": receipt_sha256,
            "entrypoint": str(entrypoint),
            "authoring_sdk": str(sdk),
            "authoring_source_removed": True,
        },
    )
    shutil.rmtree(output)
    exercise_installed_checker(home, store, manifest, command, record)
    return receipt_sha256, entrypoint


def assert_installed_checker(
    command: Callable[..., subprocess.CompletedProcess[str]],
    record: Callable[[str, dict], None],
    name: str,
    *args: str,
    accepted: bool,
) -> None:
    result = command("pkg", "config", "check", EI_PIN, *args, required=False)
    reply = json.loads(result.stdout)
    record(f"external-checker-{name}", {"exit_code": result.returncode, "reply": reply})
    assert (result.returncode == 0) == accepted and reply["valid"] is accepted, reply
    if accepted:
        assert reply["package_check"]["state"] == "passed", reply
        assert reply["package_check"]["message"] == "Configuration accepted", reply
        assert reply["diagnostics"] == [], reply
    else:
        assert reply["package_check"]["state"] == "rejected", reply
        assert reply["package_check"]["message"] == "Width must be divisible by 32", (
            reply
        )
        assert reply["package_check"]["path"] == "/host/width", reply
        assert reply["diagnostics"][0]["path"] == "/host/width", reply


def exercise_installed_checker(
    home: Path,
    store: Path,
    manifest: dict,
    command: Callable[..., subprocess.CompletedProcess[str]],
    record: Callable[[str, dict], None],
) -> None:
    configuration = manifest["package_config"]
    descriptor_bytes = (store / configuration["descriptor"]).read_bytes()
    assert (
        hashlib.sha256(descriptor_bytes).hexdigest()
        == configuration["descriptor_sha256"]
    )
    descriptor = json.loads(descriptor_bytes)
    assert descriptor["schema_version"] == "0.4.0", descriptor
    runtime = descriptor["check"]["python"]
    files = {item["path"] for item in runtime["files"]}
    minors = [minor for minor in range(10, 15) if f"bin/python3.{minor}" in files]
    assert len(minors) == 1, runtime
    assert {"lib/loader.so", f"lib/python3{minors[0]}.zip"} <= files, runtime
    record("external-checker-descriptor", descriptor)

    saved = command("pkg", "config", "show", EI_PIN).stdout
    assert tomllib.loads(saved)["host"]["width"] == 1280, saved
    assert_installed_checker(command, record, "accepted", accepted=True)

    rejected = home / "external-rejected-draft.toml"
    rejected.write_text(f'[package]\nid = "{EI_PACKAGE}"\n\n[host]\nwidth = 1000\n')
    command("pkg", "config", "validate", EI_PIN, str(rejected))
    assert_installed_checker(command, record, "rejected", str(rejected), accepted=False)
    assert command("pkg", "config", "show", EI_PIN).stdout == saved


def ei_exchange(
    runtime: Path, method: str, op: str, data: dict | None = None
) -> tuple[int, dict]:
    body = json.dumps(data).encode() if data is not None else b""
    request = (
        f"{method} /v1/{op} HTTP/1.1\r\nHost: owner\r\n"
        f"Content-Length: {len(body)}\r\nConnection: close\r\n\r\n"
    ).encode()
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as client:
        client.settimeout(8)
        client.connect(str(runtime / "ei-owner.sock"))
        client.sendall(request + body)
        with http.client.HTTPResponse(client) as response:
            response.begin()
            reply = response.read(OWNER_MAX_REPLY + 1)
            assert len(reply) <= OWNER_MAX_REPLY, "EI owner response exceeds 1 MiB"
            return response.status, json.loads(reply)


def external_ei_probe(
    runtime: Path, run: dict, revision: str, payload: dict
) -> tuple[int, dict]:
    return ei_exchange(
        runtime,
        "POST",
        "node-input",
        {
            "schema_version": 1,
            "core": "ei",
            "op": "node-input",
            "run_id": run["run_id"],
            "revision": revision,
            "core_session_id": run["core_sessions"]["ei"],
            "node": EI_NODE,
            "data": {"port": "text", "payload": payload},
        },
    )


def exercise_external_ei(
    runtime: Path,
    run: dict,
    product: Path,
    entrypoint: Path,
    record: Callable[[str, dict], None],
) -> int:
    run_id = run["run_id"]
    revision = run["revision"]
    session = run["core_sessions"]["ei"]
    assert isinstance(session, str) and session
    code, status = ei_exchange(
        runtime,
        "POST",
        "status",
        {
            "schema_version": 1,
            "core": "ei",
            "op": "status",
            "run_id": run_id,
            "revision": revision,
            "session_id": session,
        },
    )
    record("external-owner-status", {"status": code, "reply": status})
    assert code == 200 and status["ok"] is True and status["state"] == "running", status
    assert (status["run_id"], status["revision"], status["session_id"]) == (
        run_id,
        revision,
        session,
    ), status
    code, processes = ei_exchange(runtime, "GET", "processes")
    record("external-running-processes", {"status": code, "reply": processes})
    assert code == 200 and processes["core"] == "ei", processes
    [worker] = [entry for entry in processes["processes"] if entry["id"] == EI_NODE]
    assert worker["kind"] == "process" and worker["state"] == "ready", worker
    pid = worker["pid"]
    assert isinstance(pid, int) and pid > 0, worker
    process = Path("/proc") / str(pid)
    argv = (process / "cmdline").read_bytes().split(b"\0")
    assert os.fsencode(entrypoint) in argv and b"package-worker" in argv, worker
    sdk = (product / "share/isos/ei/pkg").resolve()
    assert os.fsencode(sdk) in argv, worker
    record(
        "external-worker",
        {
            "pid": pid,
            "executable": str((process / "exe").resolve(strict=True)),
            "module": str(entrypoint),
            "sdk": str(sdk),
        },
    )

    stale = "0" * 64 if revision != "0" * 64 else "1" * 64
    for label, probe_revision, payload, expected_code, error in (
        ("valid", revision, {"text": "installed"}, 200, None),
        ("invalid", revision, {"text": 7}, 503, "node_input_failed"),
        ("stale", stale, {"text": "ignored"}, 409, "run_identity_mismatch"),
        ("recovered", revision, {"text": "still running"}, 200, None),
    ):
        code, reply = external_ei_probe(runtime, run, probe_revision, payload)
        record(f"external-probe-{label}", {"status": code, "reply": reply})
        assert code == expected_code, reply
        if error:
            assert reply["error"] == error and not reply.get("outputs"), reply
        else:
            assert reply["ok"] is True, reply
            assert (reply["run_id"], reply["revision"], reply["core_session_id"]) == (
                run_id,
                revision,
                session,
            ), reply
            assert reply["outputs"] == [{"port": "result", "payload": payload}], reply
    return pid


def confirm_external_ei_stop(
    runtime: Path,
    run: dict,
    worker_pid: int,
    entrypoint: Path,
    record: Callable[[str, dict], None],
) -> None:
    code, processes = ei_exchange(runtime, "GET", "processes")
    record("external-stopped-processes", {"status": code, "reply": processes})
    assert code == 200 and processes["core"] == "ei", processes
    [worker] = [entry for entry in processes["processes"] if entry["id"] == EI_NODE]
    assert worker["state"] == "stopped" and worker["pid"] is None, worker
    try:
        argv = (Path("/proc") / str(worker_pid) / "cmdline").read_bytes().split(b"\0")
    except (FileNotFoundError, ProcessLookupError):
        pass
    else:
        assert os.fsencode(entrypoint) not in argv, (
            "archived worker survived confirmed Stop"
        )

    code, reply = external_ei_probe(runtime, run, run["revision"], {"text": "stopped"})
    record("external-probe-after-stop", {"status": code, "reply": reply})
    assert code == 409 and reply["error"] in {
        "core_session_mismatch",
        "run_identity_mismatch",
    }, reply


def run(
    binary: Path,
    evidence: Path,
    local_overrides: dict[str, str] | None = None,
    *,
    observe_mock: bool = False,
    ui_events: bool = False,
    external_ei_package: bool = False,
    checker_kit: tuple[Path, str] | None = None,
) -> None:
    evidence.mkdir(parents=True, exist_ok=True)

    def record(name: str, value: dict) -> None:
        (evidence / f"{name}.json").write_text(json.dumps(value, indent=2) + "\n")

    with tempfile.TemporaryDirectory(prefix="isos-mock-") as directory:
        home = Path(directory)
        runtime = home / "data/isos/run"
        env = os.environ.copy()
        if local_overrides is None:
            release = binary.resolve().parents[1] / "RELEASE.json"
            (evidence / "product.json").write_bytes(release.read_bytes())
            # The installed launcher must select its own product files and
            # interpreter without inheriting a developer checkout or venv.
            env = {
                name: value
                for name, value in env.items()
                if not name.startswith(("ISOS_", "ISOSUI_", "ISLAND_", "EI_", "EOS_"))
                and name not in {"PYTHONPATH", "PYTHONHOME", "VIRTUAL_ENV"}
            }
            env.update(
                HOME=directory,
                PYTHONNOUSERSITE="1",
                XDG_CACHE_HOME=str(home / "cache"),
                XDG_DATA_HOME=str(home / "xdg-data"),
            )
        else:
            for name in ("ISOS_PROFILE", "ISOS_CONFIG", "ISOS_MODE", "ISOSUI_PORT"):
                env.pop(name, None)
            env.update(local_overrides)
        env.update(
            ISOS_HOME=directory,
            XDG_CONFIG_HOME=str(home / "xdg"),
            ISOS_HTTP_PORT=free_port(),
        )

        def command(
            *args: str, required: bool = True
        ) -> subprocess.CompletedProcess[str]:
            output = subprocess.run(
                [binary, *args],
                cwd=home,
                env=env,
                stdin=subprocess.DEVNULL,
                capture_output=True,
                text=True,
                timeout=45,
                check=False,
            )
            print("$ isos", *args, "=>", output.returncode, flush=True)
            print(output.stdout, output.stderr, sep="\n", flush=True)
            if required:
                output.check_returncode()
            return output

        command("config", "init", "--template", "mock")
        command("init", "--mode", "product")
        graph_path = home / "config/graph-pool/demo.nodes.json"
        graph_bytes = graph_path.read_bytes()
        graph = json.loads(graph_bytes)
        assert graph["requirements"]["packages"] == {}
        assert (
            graph["nodes"]["eos/primary/hardware/mock/arm"]["node_type"]
            == "eos.hardware.mock.arm@v0.2"
        )
        external = None
        product = binary.resolve().parents[1]
        if external_ei_package:
            external = install_external_ei(
                home, product, evidence, command, record, checker_kit
            )
            graph["nodes"][EI_NODE] = {
                "node_type": EI_NODE_TYPE,
                "package": {"id": EI_PACKAGE, "version": EI_VERSION},
            }
            graph["requirements"]["packages"] = {EI_PACKAGE: EI_VERSION}
            graph_bytes = (json.dumps(graph, indent=2) + "\n").encode()
            graph_path.write_bytes(graph_bytes)
            (evidence / "external-graph.nodes.json").write_bytes(graph_bytes)
        if ui_events:
            add_ui_text_profile(graph)
            graph_bytes = (json.dumps(graph, indent=2) + "\n").encode()
            graph_path.write_bytes(graph_bytes)
            (evidence / "ui-profile.nodes.json").write_bytes(graph_bytes)
        revision = hashlib.sha256(graph_bytes).hexdigest()
        with (evidence / "manager.log").open("w") as log:
            manager = subprocess.Popen(
                [binary, "serve", "--no-ui"], cwd=home, env=env, stdout=log, stderr=log
            )
            try:
                deadline = time.monotonic() + 25
                while manager.poll() is None and time.monotonic() < deadline:
                    if (
                        (runtime / "manager.sock").exists()
                        and (runtime / "ei-owner.sock").exists()
                        and next(runtime.glob("eos*-owner.sock"), None) is not None
                    ):
                        break
                    time.sleep(0.1)
                else:
                    raise RuntimeError("isolated manager and owners did not start")
                doctor = json.loads(command("doctor").stdout)
                record("doctor", doctor)
                if local_overrides is None:
                    assert doctor["assets"] == {"ei": True, "eos": True, "ui": True}, (
                        doctor
                    )
                command("build")
                if external:
                    assert_installed_checker(
                        command,
                        record,
                        "selection",
                        "--graph",
                        "demo",
                        "--graph-revision",
                        revision,
                        accepted=True,
                    )
                command("apply", "demo")
                command("deployment", "start")
                running = json.loads(command("status", "--json").stdout)
                record("running", running)
                assert running["state"] == "running", running
                assert running["active_revision"] == revision, running
                if local_overrides is None:
                    assert running["manager"]["mode"] == "product", running
                    assert (
                        Path(running["manager"]["executable"]).resolve()
                        == binary.resolve().parents[1] / "libexec/isos"
                    )
                owner_run = json.loads((runtime / "default.owner-run.json").read_text())
                record("owner-run", owner_run)
                assert owner_run["run_id"] == running["run_id"]
                assert owner_run["revision"] == revision, owner_run
                if external:
                    receipt_sha256, entrypoint = external
                    assert owner_run["package_inventory"] == [
                        {
                            "id": EI_PACKAGE,
                            "version": EI_VERSION,
                            "receipt_sha256": receipt_sha256,
                        }
                    ], owner_run
                    worker_pid = exercise_external_ei(
                        runtime, owner_run, product, entrypoint, record
                    )
                else:
                    assert owner_run["package_inventory"] == [], owner_run
                if observe_mock:
                    sample = command(
                        "node",
                        "echo",
                        "eos/primary/hardware/mock/arm_observer",
                        "observation",
                        "--once",
                        "--timeout",
                        "5",
                    )
                    record("arm-observation", json.loads(sample.stdout))
                ui_event = (
                    exercise_ui_events(int(env["ISOS_HTTP_PORT"]), owner_run, record)
                    if ui_events
                    else None
                )
                stopped = json.loads(command("deployment", "stop").stdout)
                record("stop", stopped)
                assert stopped["terminal"]["run_id"] == running["run_id"], stopped
                assert stopped["terminal"]["outcome"] == "confirmed", stopped
                assert {
                    (process["id"], process["outcome"])
                    for process in stopped["terminal"]["processes"]
                } == {("ei", "confirmed"), ("eos-primary", "confirmed")}, stopped
                if external:
                    confirm_external_ei_stop(
                        runtime, owner_run, worker_pid, entrypoint, record
                    )
                if ui_event:
                    button, text = ui_event
                    for name, route, event in (
                        ("button", "nodes/events", button),
                        ("text", "nodes/text", text),
                    ):
                        code, reply = ui_exchange(
                            int(env["ISOS_HTTP_PORT"]), route, event
                        )
                        assert code == 409 and not reply["ok"], reply
                        record(f"ui-{name}-after-stop", reply)
                status = json.loads(command("status", "--json").stdout)
                record("stopped", status)
                assert status["state"] == "stopped", status
            finally:
                try:
                    if manager.poll() is None:
                        command("deployment", "stop", required=False)
                finally:
                    if manager.poll() is None:
                        manager.terminate()
                        try:
                            manager.wait(timeout=15)
                        except subprocess.TimeoutExpired:
                            manager.kill()
                            manager.wait(timeout=10)
                    clean_owners(runtime)
                    if (home / "data/log").is_dir():
                        shutil.copytree(
                            home / "data/log", evidence / "logs", dirs_exist_ok=True
                        )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin-dir", type=Path)
    parser.add_argument("--ei-bin-dir", type=Path)
    parser.add_argument("--ei-python", type=Path)
    parser.add_argument("--ei-defaults-dir", type=Path)
    parser.add_argument(
        "--product-prefix", type=Path, help="IsOS archive installation prefix"
    )
    parser.add_argument(
        "--observe-mock",
        action="store_true",
        help="capture one real EOS mock arm observation for independent scoring",
    )
    parser.add_argument(
        "--ui-events", action="store_true", help="exercise the native UI event contract"
    )
    parser.add_argument(
        "--external-ei-package",
        action="store_true",
        help="exercise the generated Python checker and worker from an installed package",
    )
    parser.add_argument(
        "--checker-kit", type=Path, help="SHA-256-pinned runtime kit tarball"
    )
    parser.add_argument(
        "--checker-kit-sha256", help="expected SHA-256 for the runtime kit"
    )
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args()
    if args.external_ei_package and not args.product_prefix:
        parser.error("--external-ei-package requires --product-prefix")
    if (args.checker_kit is None) != (args.checker_kit_sha256 is None):
        parser.error("--checker-kit and --checker-kit-sha256 are required together")
    checker_kit = None
    if args.checker_kit is not None:
        if not args.external_ei_package:
            parser.error("--checker-kit requires --external-ei-package")
        checker_kit = (args.checker_kit.resolve(strict=True), args.checker_kit_sha256)
    evidence = args.evidence.resolve()
    if args.product_prefix:
        if any((args.bin_dir, args.ei_bin_dir, args.ei_python, args.ei_defaults_dir)):
            parser.error("--product-prefix selects all installed runtime paths")
        run(
            args.product_prefix.resolve() / "bin/isos",
            evidence,
            observe_mock=args.observe_mock,
            ui_events=args.ui_events,
            external_ei_package=args.external_ei_package,
            checker_kit=checker_kit,
        )
    else:
        root = Path(__file__).resolve().parents[3]
        bins = (args.bin_dir or root / "target/debug").resolve()
        defaults = (args.ei_defaults_dir or root / "config").resolve()
        run(
            bins / "isos",
            evidence,
            {
                "ISOS_AETHER_BIN_DIR": str(bins),
                "ISOS_EI_BIN_DIR": str((args.ei_bin_dir or root / "ei/bin").resolve()),
                "ISOS_EI_DEFAULTS_DIR": str(defaults),
                "ISOS_EI_FACTORY_DEFAULTS_DIR": str(defaults),
                "EI_PYTHON": str(
                    (args.ei_python or root / "ei/.venv/bin/python").absolute()
                ),
            },
            observe_mock=args.observe_mock,
            ui_events=args.ui_events,
        )
