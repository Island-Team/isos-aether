"""Run reusable handler benchmarks against temporary transport probes."""

from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
from pathlib import Path

from tests.ei.benchmarks.harness import Lane, environment, measure
from tests.ei.benchmarks.probes import (
  Codec,
  RustProbe,
  SharedProbe,
  SocketProbe,
  local_handler,
)


def main() -> None:
  parser = argparse.ArgumentParser(__doc__)
  parser.add_argument("--output", type=Path, required=True)
  parser.add_argument("--items", type=int, default=2000)
  parser.add_argument("--runs", type=int, default=3)
  parser.add_argument("--rates", type=float, nargs="+", default=[100, 1000, 0])
  parser.add_argument("--padding", type=int, nargs="+", default=[0, 4096])
  parser.add_argument("--capacity", type=int, default=64)
  parser.add_argument("--policy", choices=("fifo", "latest"), default="fifo")
  parser.add_argument("--deadline-us", type=float, default=2000)
  parser.add_argument("--raw", action="store_true")
  parser.add_argument("--rust-peer", type=str)
  args = parser.parse_args()
  if args.items < 1 or args.runs < 1 or any(n < 0 or n > 65536 for n in args.padding):
    parser.error("positive items/runs; padding within 0..65536 required")
  cases = [
    ("inline-json", "json", "inline"),
    ("queue-json", "json", "queue"),
    ("queue-packed", "packed", "queue"),
    ("unix-stream-json", "json", "stream"),
    ("unix-stream-packed", "packed", "stream"),
    ("unix-packet-packed", "packed", "packet"),
    ("shared-slot-packed", "packed", "shared"),
  ]
  if args.rust_peer:
    cases.append(("unix-stream-rust-packed", "packed", "rust"))
  args.output.parent.mkdir(parents=True, exist_ok=True)
  results = []
  summary = {
    "schema_version": 1,
    "environment": environment(),
    "git_commit": subprocess.check_output(
      ["git", "rev-parse", "HEAD"], text=True
    ).strip(),
    "git_status": subprocess.check_output(["git", "status", "--short"], text=True),
    "configuration": {**vars(args), "output": str(args.output)},
    "limits": [
      "synthetic vector probes, not production owner or actuator qualification",
      "socket/shared probes use one outstanding acknowledged transfer per lane",
      "parent CPU excludes peer CPU; memory and copy counts are not measured",
      "shared slot copies under a condition lock; not zero-copy or lock-free",
      "packed versus JSON changes encoding; same semantic vector and padding",
      "saturation probes can reject offers; delivered latency is conditional on admission",
    ],
    "results": results,
  }
  # Fixed rotation changes first-case bias without sacrificing reproducibility.
  for run in range(args.runs):
    ordered = cases[run % len(cases) :] + cases[: run % len(cases)]
    for padding in args.padding:
      for rate in args.rates:
        for name, kind, transport in ordered:
          codec = Codec(kind, padding)
          probe = None
          if transport in {"stream", "packet"}:
            probe = SocketProbe(codec, packet=transport == "packet")
          elif transport == "shared":
            probe = SharedProbe(codec)
          elif transport == "rust":
            probe = RustProbe(codec, args.rust_peer)
          handler = probe if probe is not None else local_handler(codec)
          try:
            for warmup_sequence in range(100):
              handler(warmup_sequence)
            result = measure(
              Lane(
                handler,
                None
                if transport == "inline"
                else (1 if args.policy == "latest" else args.capacity),
                policy=args.policy if transport != "inline" else "fifo",
              ),
              items=args.items,
              rate_hz=rate,
              deadline_us=args.deadline_us,
              raw=args.raw,
            )
          finally:
            if probe is not None:
              probe.close()
          if result["failed"]:
            raise RuntimeError(f"probe failed: {name}: {result['errors']}")
          row = {
            "case": name,
            "run": run,
            "padding_bytes": padding,
            "wire_payload_bytes_at_sequence_zero": len(codec.encode(0)),
            "payload_sha256_at_sequence_zero": hashlib.sha256(
              codec.encode(0)
            ).hexdigest(),
            "rate_hz": rate,
            **result,
          }
          results.append(row)
          args.output.write_text(json.dumps(summary, indent=2) + "\n")
          print(
            json.dumps(
              {
                key: row[key]
                for key in (
                  "case",
                  "run",
                  "padding_bytes",
                  "rate_hz",
                  "completed",
                  "rejected_full",
                  "completion_from_offer",
                  "completion_from_schedule",
                )
              }
            ),
            flush=True,
          )


if __name__ == "__main__":
  main()
