"""Qualify stopped named-to-UUID cutover in an offline native product.

Pass a disposable fixture stage and the installed IsOS launcher. The stage
must contain the native graph fixture as native-mujoco.nodes.json,
MuJoCo 3.3.1 under sim/, configure-native.py, and the signed Center envelope,
config, archived package, release manifest, and UUID under data/. Mount the
source checkout paths named by isos-checkout and simulator-checkout out of
reach and start the test with loopback networking only. Pass --named-profile
to exercise journal recovery across two deployments in a registered profile.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import socket
import subprocess
import time
from pathlib import Path

from mock_product_lifecycle import clean_owners, free_port


def qualify(
    stage: Path, launcher: Path, *, exercise_faults: bool, named_profile: bool
) -> None:
    evidence = stage / "bundle-results"
    evidence.mkdir()
    home = stage / "bundle-home"
    if not named_profile:
        home.mkdir()
    image = launcher.resolve().parents[1]
    share = image / "share/isos"
    bins = image / "libexec"
    command = launcher
    runtime = home / "data/isos/run"
    pkg = json.loads((stage / "data/release.json").read_text())
    pin = f"{pkg['id']}@{pkg['version']}"
    manifest = stage / "data/release.json"
    archive = stage / "data" / pkg["assets"][0]["name"]
    assert not (
        Path((stage / "isos-checkout").read_text().strip()) / "Cargo.toml"
    ).exists()
    assert not (
        Path((stage / "simulator-checkout").read_text().strip()) / "CMakeLists.txt"
    ).exists()
    net = subprocess.run(
        ["/usr/sbin/ip", "-j", "link"], text=True, check=True, stdout=subprocess.PIPE
    )
    assert [nic["ifname"] for nic in json.loads(net.stdout)] == ["lo"], net.stdout
    (evidence / "isolated-network.json").write_text(net.stdout)
    env = os.environ.copy()
    env.update(
        {
            "ISOS_HTTP_PORT": free_port(),
            "ISOSUI_PORT": free_port(),
            "ISOS_LOG_DETAIL": "verbose",
            "EI_PYTHON": "/usr/bin/python3.12",
            "PYTHONNOUSERSITE": "1",
            "LIBGL_ALWAYS_SOFTWARE": "1",
            "VISUAL": f"/usr/bin/python3.12 {stage / 'configure-native.py'} {stage / 'sim/mujoco-3.3.1'}",
        }
    )

    profile_args = []
    if not named_profile:
        env["ISOS_HOME"] = str(home)

    def run(
        *args,
        expected=True,
        timeout=60,
        fault=None,
        fault_deployment="default",
        deployment=None,
    ):
        command_env = env.copy()
        deployment_args = ["--deployment", deployment] if deployment else []
        if fault:
            command_env["ISOS_P04_TEST_FAIL_SYNC"] = fault
            command_env["ISOS_P04_TEST_FAIL_SYNC_DEPLOYMENT"] = fault_deployment
        result = subprocess.run(
            [str(command), *profile_args, *deployment_args, *map(str, args)],
            cwd=stage / "neutral",
            env=command_env,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
        )
        label = f" [sync fault {fault}]" if fault else ""
        display_args = [*profile_args, *deployment_args, *map(str, args)]
        line = f"$ isos {' '.join(display_args)}{label} => {result.returncode}\n{result.stdout}{result.stderr}\n"
        with (evidence / "commands.log").open("a") as log:
            log.write(line)
        print(line, flush=True)
        if expected is True:
            result.check_returncode()
        if expected is False:
            assert result.returncode, args
        return result

    def save(name, value):
        (evidence / f"{name}.json").write_text(json.dumps(value, indent=2) + "\n")

    def probe(executable):
        result = subprocess.run(
            [executable, "--capabilities"],
            cwd=stage / "neutral",
            env=env,
            capture_output=True,
            text=True,
            check=True,
            timeout=15,
        )
        payload = json.loads(result.stdout)
        assert payload["product_version"] == "0.2.3", payload
        save(Path(executable).name + "-capabilities", payload)

    probe(bins / "aether-profile")
    probe(share / "ei/bin/ei")
    run("--version")
    if named_profile:
        profile = json.loads(
            run(
                "profile",
                "create",
                "fixture",
                "--path",
                home,
                "--store",
                stage / "shared-packages",
            ).stdout
        )
        assert profile["home"] == str(home)
        profile_args = ["--profile", "fixture"]
    run("init", "--mode", "product")
    run("pkg", "verify", manifest, archive)
    uuid = (stage / "data/package-uuid").read_text()
    uuid_pin = f"{uuid}@{pkg['version']}"
    center_config = home / "config/package-centers.toml"
    shutil.copyfile(stage / "data/package-centers.toml", center_config)
    cache = home / "data/isos/package-indices"
    cache.mkdir()
    shutil.copyfile(stage / "data/center.json", cache / "fixture.json")

    def proc_names(run_scoped):
        result = []
        for p in Path("/proc").glob("[0-9]*/cmdline"):
            try:
                a = p.read_bytes().split(b"\0")
            except (FileNotFoundError, ProcessLookupError, PermissionError):
                continue
            if not a or not a[0]:
                continue
            name = Path(os.fsdecode(a[0])).name
            if name in run_scoped:
                result.append({"pid": int(p.parent.name), "name": name})
        return result

    def observe(path, key, run_state):
        req = json.dumps(
            {
                "schema_version": 1,
                "core": "eos",
                "op": "observe",
                "node": path,
                "run_id": run_state["run_id"],
                "core_session_id": run_state["core_sessions"]["eos-primary"],
                "revision": run_state["active_revision"],
            }
        ).encode()
        chunks = []
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as connection:
            connection.settimeout(8)
            connection.connect(str(runtime / "eos-primary-owner.sock"))
            connection.sendall(
                f"POST /v1/observe HTTP/1.1\r\nHost: owner\r\nContent-Length: {len(req)}\r\nConnection: close\r\n\r\n".encode()
                + req
            )
            connection.shutdown(socket.SHUT_WR)
            while chunk := connection.recv(65536):
                chunks.append(chunk)
        headers, body = b"".join(chunks).split(b"\r\n\r\n", 1)
        reply = json.loads(body)
        save(key, reply)
        assert reply.get("ok") is True and reply.get("outputs"), (headers, reply)

    old_name = "demo-mujoco-native"
    new_name = "demo-mujoco-uuid"
    old_path = home / f"config/graph-pool/{old_name}.nodes.json"
    new_path = home / f"config/graph-pool/{new_name}.nodes.json"
    for uuid_store in (False, True):
        args = ["pkg", "install", pin, "--center", "fixture", "--asset", archive]
        if uuid_store:
            args.append("--uuid-store")
        plan = json.loads(run(*args, expected=False).stdout)
        assert (
            bool(plan.get("uuid_store")) == uuid_store and plan["download_bytes"] == 0
        )
        run(*args, "--approve-plan", plan["approval"])

    def configure(deployment):
        run("pkg", "configure", pin, "--service", "native", deployment=deployment)
        saved_config = home / "data/isos/state/package-config" / deployment
        named_file = saved_config / pkg["id"] / pkg["version"] / "package.toml"
        uuid_file = (
            saved_config / ".identity-v1" / uuid / pkg["version"] / "package.toml"
        )
        note = f"\n# Preserve {deployment} operator notes verbatim.\n".encode()
        named_file.write_bytes(named_file.read_bytes() + note)
        saved = named_file.read_bytes()
        named_content = run("pkg", "config", "show", pin, deployment=deployment).stdout
        assert (
            named_content
            != run("pkg", "config", "show", uuid_pin, deployment=deployment).stdout
        )
        return named_file, uuid_file, saved, named_content

    def exact(obj):
        if isinstance(obj, dict):
            if obj.get("id") == pkg["id"] and obj.get("version") == "source":
                obj["version"] = pkg["version"]
            for value in obj.values():
                exact(value)
        elif isinstance(obj, list):
            for value in obj:
                exact(value)

    graph = json.loads((stage / "native-mujoco.nodes.json").read_text())
    exact(graph)
    graph["requirements"]["packages"][pkg["id"]] = pkg["version"]
    if named_profile:
        old_path.write_text(json.dumps(graph, indent=2) + "\n")
        run("pkg", "sync", "--graph", old_path)
    configured = {"default": configure("default")}
    if named_profile:
        configured["aux"] = configure("aux")
    named_file, uuid_file, named_bytes, named_content = configured["default"]
    for path, extra in (
        (old_path, []),
        (new_path, ["--uuid-store", "--center", "fixture"]),
    ):
        path.write_text(json.dumps(graph, indent=2) + "\n")
        bind = ["pkg", "bind-lineage", "--graph", path, *extra]
        binding = json.loads(run(*bind).stdout)
        run(*bind, "--revision", binding["previous_revision"])
        shutil.copyfile(path, evidence / path.name)
    old_bytes = old_path.read_bytes()
    candidate_bytes = new_path.read_bytes()
    aux_new = "aux-uuid"
    if named_profile:
        (new_path.parent / f"{aux_new}.nodes.json").write_bytes(candidate_bytes)
    old_revision = hashlib.sha256(old_bytes).hexdigest()
    candidate_revision = hashlib.sha256(candidate_bytes).hexdigest()
    center_config.unlink()
    shutil.rmtree(cache)
    run("pkg", "sync", "--graph", old_path)

    def exercise_run(
        phase, revision, expected_uuid, attempt_cutover=None, *, deployment="default"
    ):
        run("deployment", "start", timeout=100, deployment=deployment)
        status = json.loads(run("status", "--json", deployment=deployment).stdout)
        assert (
            status["state"] == "running" and status["manager"]["mode"] == "product"
        ), status
        assert status["active_revision"] == revision, status
        save(phase + "-running", status)
        owner_receipt = json.loads(
            (runtime / f"{deployment}.owner-run.json").read_text()
        )
        assert owner_receipt["revision"] == revision
        (inventory,) = owner_receipt["package_inventory"]
        assert inventory.get("package_uuid") == expected_uuid, inventory
        assert inventory["id"] == pkg["id"] and len(inventory["receipt_sha256"]) == 64
        save(phase + "-inventory", inventory)
        if attempt_cutover:
            attempt_cutover()
        for path, node in graph["nodes"].items():
            if (
                node.get("observation")
                and node.get("package", {}).get("id") == pkg["id"]
            ):
                owner_path = path.replace("eos/primary/", "eos/", 1)
                observe(owner_path, phase + "-observe-" + path.split("/")[-1], status)
        stopped = json.loads(
            run("deployment", "stop", timeout=90, deployment=deployment).stdout
        )
        assert stopped["terminal"]["outcome"] == "confirmed", stopped
        save(phase + "-stopped", stopped)
        assert (
            json.loads(run("status", "--json", deployment=deployment).stdout)["state"]
            == "stopped"
        )
        assert not proc_names({"eos-mujoco-sim", "aether-runtime"})
        return inventory

    guided = ["graph", "cutover", new_name]
    cutover = [*guided, "--revision", candidate_revision]
    binding_path = home / "config/deployments/default.graph.json"

    def start_manager(log):
        return subprocess.Popen(
            [command, *profile_args, "serve", "--no-ui"],
            cwd=stage / "neutral",
            env=env,
            stdout=log,
            stderr=log,
        )

    def wait_for_manager(manager, *, owners=True):
        sockets = ("manager.sock",)
        if owners:
            sockets += ("ei-owner.sock", "eos-primary-owner.sock")
        deadline = time.monotonic() + 35
        while time.monotonic() < deadline:
            assert manager.poll() is None, "manager exited during startup"
            if all((runtime / sock).exists() for sock in sockets):
                return
            time.sleep(0.1)
        raise RuntimeError("manager and owners did not start")

    def stop_manager(manager):
        if manager.poll() is None:
            manager.terminate()
            try:
                manager.wait(timeout=15)
            except subprocess.TimeoutExpired:
                manager.kill()
                manager.wait(timeout=5)
        clean_owners(runtime)
        assert not proc_names({"eos-mujoco-sim", "aether-runtime"})

    def exercise_profile_cutover(restart):
        deployments = ("default", "aux")
        targets = {"default": new_name, "aux": aux_new}
        bindings = {
            name: home / f"config/deployments/{name}.graph.json" for name in deployments
        }
        selection = home / "config/package-selections.json"
        journal = home / "config/profile-cutover.json"
        for name in deployments:
            run("graph", "check", old_name, deployment=name)
            run("graph", "apply", old_name, deployment=name)
        old_binding = {name: path.read_bytes() for name, path in bindings.items()}
        old_selection = selection.read_bytes()
        named_inventory = exercise_run("profile-named-default", old_revision, None)
        assert json.loads(old_selection)[pkg["id"]] == pkg["version"]

        omitted = run(*guided, expected=False)
        assert "aux" in omitted.stderr.lower(), omitted.stderr
        assert {
            name: path.read_bytes() for name, path in bindings.items()
        } == old_binding
        named_cutover = [*guided, "--also", f"aux={aux_new}"]
        preview = json.loads(run(*named_cutover).stdout)
        save("profile-cutover-preview", preview)
        assert preview["state"] == "preview" and preview["profile"] == "fixture", (
            preview
        )
        assert {item["plan"]["deployment"] for item in preview["deployments"]} == set(
            deployments
        )
        assert selection.read_bytes() == old_selection
        assert not journal.exists()
        assert all(not item[1].exists() for item in configured.values())

        approval = ["--approve-plan", preview["approval"]]
        approve_full = [*named_cutover, *approval]
        resume = [*guided, *approval]
        aux_path = new_path.parent / f"{aux_new}.nodes.json"
        aux_bytes = aux_path.read_bytes()
        aux_path.write_bytes(aux_bytes + b"\n")
        stale = run(*approve_full, expected=False)
        assert "approval" in stale.stderr.lower(), stale.stderr
        aux_path.write_bytes(aux_bytes)
        assert selection.read_bytes() == old_selection

        def reject_running_aux():
            running = run(*approve_full, expected=False)
            assert "stop" in running.stderr.lower(), running.stderr

        second_named = exercise_run(
            "profile-named-aux",
            old_revision,
            None,
            attempt_cutover=reject_running_aux,
            deployment="aux",
        )
        assert second_named == named_inventory
        assert selection.read_bytes() == old_selection
        assert {
            name: path.read_bytes() for name, path in bindings.items()
        } == old_binding

        def blocked_runs(phase):
            unchanged = selection.read_bytes()
            blocked_sync = run("pkg", "sync", "--graph", old_path, expected=False)
            assert "cutover" in blocked_sync.stderr.lower(), blocked_sync.stderr
            assert selection.read_bytes() == unchanged
            for name in deployments:
                blocked = run("deployment", "start", deployment=name, expected=False)
                assert "cutover" in blocked.stderr.lower(), blocked.stderr
                assert "approval" in blocked.stderr.lower(), blocked.stderr
                assert not (runtime / f"{name}.owner-run.json").exists()
                save(f"{phase}-{name}-blocked", {"message": blocked.stderr})

        if exercise_faults:
            partial = run(
                *approve_full, timeout=120, expected=False, fault="profile-selection"
            )
            assert "uncertain" in partial.stderr.lower(), partial.stderr
            after_selection = json.loads(selection.read_text())
            assert after_selection["packages"][pkg["id"]]["uuid"] == uuid, (
                after_selection
            )
            assert {
                name: path.read_bytes() for name, path in bindings.items()
            } == old_binding
            save("profile-selection-after-fault", after_selection)
            pending = json.loads(journal.read_text())
            assert pending["intent"]["approval"] == preview["approval"]
            assert {
                item["deployment"] for item in pending["intent"]["bindings"]
            } == set(deployments)
            save("profile-journal-after-selection-fault", pending)
            restart()
            blocked_runs("selection-fault")
            reminder = run(*guided, expected=False)
            assert f"--approve-plan {preview['approval']}" in reminder.stderr
            wrong = "0" * 64
            assert wrong != preview["approval"]
            mismatch = run(*guided, "--approve-plan", wrong, expected=False)
            assert (
                "approval" in mismatch.stderr.lower()
                or "--approve-plan" in mismatch.stderr
            ), mismatch.stderr
            assert {
                name: path.read_bytes() for name, path in bindings.items()
            } == old_binding

            interrupted = run(
                *resume,
                timeout=120,
                expected=False,
                fault="graph",
                fault_deployment="aux",
            )
            assert "uncertain" in interrupted.stderr.lower(), interrupted.stderr
            after_binding = {
                name: json.loads(path.read_text()) for name, path in bindings.items()
            }
            assert after_binding["aux"]["pool_name"] == aux_new, after_binding
            assert after_binding["aux"]["revision"] == candidate_revision, after_binding
            assert bindings["default"].read_bytes() == old_binding["default"]
            save("profile-bindings-after-fault", after_binding)
            assert json.loads(journal.read_text()) == pending
            restart()
            blocked_runs("binding-fault")
            command = resume
        else:
            command = approve_full

        result = json.loads(run(*command, timeout=120).stdout)
        assert result["state"] == "active", result
        assert not journal.exists()
        save("profile-cutover-activated", result)
        switched = json.loads(selection.read_text())["packages"][pkg["id"]]
        assert switched["version"] == pkg["version"] and switched["uuid"] == uuid
        assert switched["receipt_sha256"] != named_inventory["receipt_sha256"]
        for name in deployments:
            value = json.loads(bindings[name].read_text())
            assert value["pool_name"] == targets[name], value
            assert value["revision"] == candidate_revision, value
            old_file, new_file, saved, _ = configured[name]
            assert old_file.read_bytes() == new_file.read_bytes() == saved
            inventory = exercise_run(
                f"profile-uuid-{name}", candidate_revision, uuid, deployment=name
            )
            assert inventory["receipt_sha256"] == switched["receipt_sha256"], inventory
        assert configured["default"][2] != configured["aux"][2]
        assert old_path.read_bytes() == old_bytes
        save(
            "profile-selected-bindings",
            {name: json.loads(path.read_text()) for name, path in bindings.items()},
        )

    manager = None

    def restart_manager(log):
        nonlocal manager
        assert manager is not None
        stop_manager(manager)
        manager = start_manager(log)
        wait_for_manager(manager, owners=False)

    with (evidence / "manager.log").open("w") as log:
        manager = start_manager(log)
        try:
            wait_for_manager(manager)
            if named_profile:
                exercise_profile_cutover(lambda: restart_manager(log))
                return
            run("graph", "check", old_name)
            run("graph", "apply", old_name)
            original_binding = binding_path.read_bytes()
            exercise_run("named-original", old_revision, None)
            preview = json.loads(run(*guided).stdout)
            save("approval-preview", preview)
            assert preview["state"] == "preview"
            assert preview["source_revision"] == old_revision
            assert preview["target_revision"] == candidate_revision
            assert binding_path.read_bytes() == original_binding
            assert not uuid_file.exists()
            assert run("pkg", "config", "show", uuid_pin).stdout != named_content
            approval_args = ["--approve-plan", preview["approval"]]
            approved = [*cutover, *approval_args]
            approved_guided = [*guided, *approval_args]
            new_path.write_bytes(candidate_bytes + b"\n")
            stale = run(*approved, expected=False)
            assert "graph pool revision changed" in stale.stderr, stale.stderr
            stale_guided = run(*approved_guided, expected=False)
            assert "approval does not match" in stale_guided.stderr, stale_guided.stderr
            changed_graph = json.loads(candidate_bytes)
            first_robot = next(iter(changed_graph["robots"].values()))
            first_robot["name"] += " revised"
            new_path.write_text(json.dumps(changed_graph, indent=2) + "\n")
            changed_revision = hashlib.sha256(new_path.read_bytes()).hexdigest()
            changed = run(
                "graph",
                "cutover",
                new_name,
                "--revision",
                changed_revision,
                expected=False,
            )
            assert "identical graph content" in changed.stderr, changed.stderr
            new_path.write_bytes(candidate_bytes)
            assert binding_path.read_bytes() == original_binding

            def reject_active_cutover():
                active = run(*approved, expected=False)
                assert "complete Stop first" in active.stderr, active.stderr

            exercise_run(
                "named-after-rejection",
                old_revision,
                None,
                attempt_cutover=reject_active_cutover,
            )
            assert binding_path.read_bytes() == original_binding
            if exercise_faults:
                interrupted = run(
                    *approved, timeout=120, expected=False, fault="selection"
                )
                assert "uncertain" in interrupted.stderr.lower(), interrupted.stderr
                assert binding_path.read_bytes() == original_binding
                stop_manager(manager)
                manager = start_manager(log)
                wait_for_manager(manager)
                exercise_run("named-after-selection-fault", old_revision, None)
                interrupted = run(*approved, timeout=120, expected=False, fault="graph")
                assert "uncertain" in interrupted.stderr.lower(), interrupted.stderr
                after_replace = json.loads(binding_path.read_text())
                assert after_replace["pool_name"] == new_name, after_replace
                assert after_replace["revision"] == candidate_revision, after_replace
                save("binding-after-uncertain-cutover", after_replace)
                stop_manager(manager)
                manager = start_manager(log)
                wait_for_manager(manager)
            result = json.loads(run(*approved_guided, timeout=120).stdout)
            assert result["state"] == "active", result
            selected_binding = json.loads(binding_path.read_text())
            assert selected_binding["pool_name"] == new_name, selected_binding
            assert selected_binding["revision"] == candidate_revision, selected_binding
            assert old_path.read_bytes() == old_bytes
            assert run("pkg", "config", "show", pin).stdout == named_content
            assert run("pkg", "config", "show", uuid_pin).stdout == named_content
            assert uuid_file.read_bytes() == named_file.read_bytes() == named_bytes
            inventory = exercise_run("uuid-replacement", candidate_revision, uuid)
            assert (
                inventory["receipt_sha256"]
                != json.loads((evidence / "named-original-inventory.json").read_text())[
                    "receipt_sha256"
                ]
            )
            save("selected-binding", selected_binding)
        finally:
            try:
                if manager.poll() is None:
                    for deployment in configured:
                        run(
                            "deployment",
                            "stop",
                            expected=None,
                            timeout=45,
                            deployment=deployment,
                        )
            finally:
                stop_manager(manager)
                if (home / "data/log").exists():
                    shutil.copytree(
                        home / "data/log", evidence / "logs", dirs_exist_ok=True
                    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "stage", type=Path, help="disposable native package fixture stage"
    )
    parser.add_argument("launcher", type=Path, help="prebuilt IsOS product launcher")
    parser.add_argument(
        "--skip-faults", action="store_true", help="omit debug-only sync faults"
    )
    parser.add_argument(
        "--named-profile",
        action="store_true",
        help="exercise two registered deployments",
    )
    args = parser.parse_args()
    qualify(
        args.stage.resolve(),
        args.launcher.resolve(),
        exercise_faults=not args.skip_faults,
        named_profile=args.named_profile,
    )


if __name__ == "__main__":
    main()
