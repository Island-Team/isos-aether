"""Exercise the documented software demo and bundled Web launcher on Linux."""

import json
import os
import select
import signal
import socket
import struct
import subprocess
import tempfile
import time
import unittest
from pathlib import Path
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parents[3]


def free_port():
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return str(listener.getsockname()[1])


def stop_test_processes(home):
    """Terminate only the listeners on this test home's private sockets."""
    for name in ("manager.sock", "ei-owner.sock", "eos-primary-owner.sock"):
        try:
            with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as peer:
                peer.settimeout(2)
                peer.connect(str(home / "data/isos/run" / name))
                credentials = peer.getsockopt(
                    socket.SOL_SOCKET, socket.SO_PEERCRED, struct.calcsize("3i")
                )
                pid, _, _ = struct.unpack("3i", credentials)
                descriptor = os.pidfd_open(pid)
            try:
                exited = select.poll()
                exited.register(descriptor, select.POLLIN)
                signal.pidfd_send_signal(descriptor, signal.SIGTERM)
                if not exited.poll(15000):
                    raise TimeoutError(f"{name} did not exit before test cleanup")
            finally:
                os.close(descriptor)
        except (FileNotFoundError, ConnectionRefusedError, ProcessLookupError):
            continue


class FirstDeployment(unittest.TestCase):
    def test_default_launch_opens_web_and_reuses_the_manager(self):
        with tempfile.TemporaryDirectory(prefix="isos-web-") as directory:
            root = Path(directory)
            home = root / "home"
            opened = root / "browser-urls"
            opener = root / "xdg-open"
            opener.write_text(
                '#!/bin/sh\nprintf "%s\\n" "$1" >> "$TEST_BROWSER_URLS"\n'
            )
            opener.chmod(0o700)
            env = dict(
                os.environ,
                ISOS_HOME=str(home),
                ISOS_MODE="dev",
                ISOS_HTTP_PORT=free_port(),
                ISOSUI_DEFAULT_INTERFACE="web",
                ISOSUI_LOCALE="cn",
                TEST_BROWSER_URLS=str(opened),
                PATH=str(root) + os.pathsep + os.environ["PATH"],
            )
            env.pop("ISOS_PROFILE", None)
            env.pop("ISOSUI_PORT", None)
            try:
                runtime = home / "data/isos/run"
                for count in (1, 2):
                    result = subprocess.run(
                        [ROOT / "isos"],
                        cwd=ROOT,
                        env=env,
                        capture_output=True,
                        text=True,
                        timeout=45,
                        check=False,
                    )
                    self.assertEqual(result.returncode, 0, result.stderr)
                    deadline = time.monotonic() + 5
                    while (
                        not opened.exists()
                        or len(opened.read_text().splitlines()) < count
                    ):
                        self.assertLess(
                            time.monotonic(), deadline, "browser was not opened"
                        )
                        time.sleep(0.02)
                    url = opened.read_text().splitlines()[-1]
                    origin = f"http://127.0.0.1:{env['ISOS_HTTP_PORT']}"
                    self.assertEqual(url, f"{origin}/cn/isos")
                    self.assertEqual(result.stdout.strip(), url)
                    with urlopen(url, timeout=5) as page:
                        self.assertEqual(page.headers.get_content_type(), "text/html")
                    with urlopen(f"{origin}/isosui-runtime.json", timeout=5) as info:
                        self.assertEqual(json.load(info), {"api_origin": origin})
                    with urlopen(f"{origin}/api/isos/v1/graph", timeout=5) as graph:
                        self.assertEqual(
                            graph.headers.get_content_type(), "application/json"
                        )
                    status = subprocess.run(
                        [ROOT / "isos", "status", "--json"],
                        cwd=ROOT,
                        env=env,
                        capture_output=True,
                        text=True,
                        timeout=15,
                        check=True,
                    )
                    self.assertIsNone(json.loads(status.stdout)["run_id"])
                    inode = (runtime / "manager.sock").stat().st_ino
                    if count == 1:
                        first_inode = inode
                    else:
                        self.assertEqual(inode, first_inode)
            finally:
                stop_test_processes(home)

    def test_inspect_check_start_and_stop(self):
        with tempfile.TemporaryDirectory(prefix="isos-first-") as directory:
            home = Path(directory) / "home"
            env = dict(
                os.environ,
                ISOS_HOME=str(home),
                ISOS_MODE="dev",
                ISOS_HTTP_PORT=free_port(),
            )
            env.pop("ISOS_PROFILE", None)
            env.pop("ISOSUI_PORT", None)

            def run(*args, success=True):
                result = subprocess.run(
                    [ROOT / "isos", *args],
                    cwd=ROOT,
                    env=env,
                    capture_output=True,
                    text=True,
                    timeout=90,
                    check=False,
                )
                self.assertEqual(
                    result.returncode == 0,
                    success,
                    (args, result.returncode, result.stdout, result.stderr),
                )
                return result.stdout

            try:
                run("status")
                self.assertFalse(home.exists())
                run("graph", "new", "first-run")
                run("graph", "check", "first-run")
                graph = home / "config/graph-pool/first-run.nodes.json"
                graph.write_bytes(graph.read_bytes() + b"\n")
                run("graph", "apply", "first-run", success=False)
                run("graph", "check", "first-run")
                run("graph", "apply", "first-run")

                # Captured stdout/stderr must reach EOF while the manager keeps running.
                run("deployment", "start")
                active = json.loads(run("status", "--json"))
                self.assertEqual(active["state"], "running")
                self.assertTrue(active["run_id"])
                run("deployment", "start", success=False)
                run("logs", "--current")
                stopped = json.loads(run("deployment", "stop"))["terminal"]
                self.assertEqual(stopped["run_id"], active["run_id"])
                self.assertEqual(stopped["outcome"], "confirmed")
                self.assertEqual(
                    {item["id"] for item in stopped["processes"]}, {"ei"}
                )
                self.assertEqual(
                    json.loads(run("status", "--json"))["terminal"], stopped
                )
            finally:
                stop_test_processes(home)


if __name__ == "__main__":
    unittest.main()
