"""Production Python/Rust framing qualification (bounded synchronous RTT).

Run from ei/: python -m tests.ei.benchmarks.infra --seconds 30 --output RESULT.
This is round-trip echo, not pipelined one-way streaming or EOS admission.
Each SHM sample creates/seals a new immutable buffer in both directions.
"""

from __future__ import annotations

import argparse
import json
import os
import resource
import socket
import subprocess
import tempfile
import time
from collections import deque
from pathlib import Path

from isos_foundation.transport import Channel
from tests.ei.benchmarks.harness import distribution, environment
from tests.ei.benchmarks.streaming import workload


def measure_peer(peer: Path, name: str, shared: bool, seconds: float) -> dict:
  payload, rate, layout = workload(name)
  samples: deque[int] = deque(maxlen=10000)
  fd_before = len(os.listdir("/proc/self/fd"))
  with tempfile.TemporaryDirectory(prefix="isos-infra-") as temporary:
    address = str(Path(temporary) / "peer.sock")
    process = subprocess.Popen(
      [str(peer), address], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True
    )
    try:
      assert process.stdout is not None
      if process.stdout.readline().strip() != "ready":
        raise RuntimeError("Rust peer did not become ready")
      sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
      sock.settimeout(10)
      sock.connect(address)
      count = 0
      missed_periods = 0
      cpu_start = time.process_time()
      with Channel(sock, expected_uid=os.getuid(), frame_timeout=10) as channel:
        with channel.handshake({"schema_version": 1, "memory_backend": "cpu"}):
          pass
        start = time.monotonic()
        due = start
        finish = start + seconds
        while time.monotonic() < finish:
          now = time.monotonic()
          if now < due:
            time.sleep(due - now)
          sent = time.monotonic()
          with channel.request(
            layout, payload, shm_threshold=1 if shared else None
          ) as reply:
            if reply.payload[:] != payload or reply.metadata_object() != layout:
              raise AssertionError("cross-language payload or metadata corruption")
          elapsed = time.monotonic() - sent
          samples.append(round(elapsed * 1e9))
          count += 1
          due += 1 / rate
          if time.monotonic() > due:
            missed_periods += 1
        elapsed = time.monotonic() - start
        channel.finish()
      cpu = time.process_time() - cpu_start
    finally:
      if process.poll() is None:
        try:
          process.wait(timeout=2)
        except subprocess.TimeoutExpired:
          process.terminate()
          process.wait(timeout=10)
      if process.stdout is not None:
        process.stdout.close()
      if process.stderr is not None:
        process.stderr.close()
  fd_after = len(os.listdir("/proc/self/fd"))
  return {
    "workload": name,
    "method": "sealed_shm" if shared else "inline_socket",
    "payload_bytes": len(payload),
    "requested_hz": rate,
    "seconds": elapsed,
    "delivered": count,
    "delivered_hz": count / elapsed,
    "missed_next_period": missed_periods,
    "rtt_us_last_10000": distribution(list(samples)),
    "python_cpu_seconds": cpu,
    "python_max_rss_kib": resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
    "fd_before": fd_before,
    "fd_after": fd_after,
    "integrity": "all echoed payloads and metadata checked",
  }


def main() -> None:
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument(
    "--peer", type=Path, default=Path("../target/debug/examples/bridge_peer")
  )
  parser.add_argument("--seconds", type=float, default=10)
  parser.add_argument(
    "--workloads",
    nargs="+",
    choices=["control", "tensor", "cloud", "image"],
    default=["control", "tensor", "cloud", "image"],
  )
  parser.add_argument("--output", type=Path, required=True)
  args = parser.parse_args()
  if args.seconds <= 0:
    parser.error("--seconds must be positive")
  results = [
    measure_peer(args.peer.resolve(), name, shared, args.seconds)
    for name in args.workloads
    for shared in (False, True)
  ]
  args.output.parent.mkdir(parents=True, exist_ok=True)
  args.output.write_text(
    json.dumps({"environment": environment(), "results": results}, indent=2) + "\n"
  )


if __name__ == "__main__":
  main()
