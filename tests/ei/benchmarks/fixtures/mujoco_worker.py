"""Test adapter preserving MuJoCo simulation timestamps as source provenance.

Context freshness uses explicitly labeled EI receive UTC because the native
package supplies simulation time. Source-to-host latency is unavailable.
"""

from __future__ import annotations

import asyncio
import json
import time
from datetime import UTC, datetime
from typing import Any

import context_worker


class JointConsumer(context_worker.ContextConsumer):
  def input(self, payload: dict[str, Any]) -> None:
    received = time.monotonic_ns()
    received_utc = datetime.now(UTC).isoformat()
    sample = payload["sample"]
    if sample["clock"] != "simulation":
      raise ValueError("expected native MuJoCo simulation source clock")
    sequence = sample["sequence"]
    if type(sequence) is not int or sequence <= self.previous:
      raise ValueError("duplicate or reordered source sequence")
    if not payload["joint_names"] or len(payload["joint_names"]) != len(
      payload["position_rad"]
    ):
      raise ValueError("invalid joint observation")
    self.row = {
      "source_id": self.source_id,
      "consumer_id": self.consumer_id,
      "sequence": sequence,
      "source_clock": sample["clock"],
      "source_time_ns": sample["source_time_ns"],
      "received_monotonic_ns": received,
      "received_utc": received_utc,
      "freshness_basis": "EI receive UTC; source simulation freshness unavailable",
      "source_to_ei_ns": None,
      "source_to_context_ns": None,
    }
    raw = json.dumps(payload, sort_keys=True, separators=(",", ":"))
    admitted = asyncio.run(
      self.admission.enqueue_latest(
        kind="mujoco_joint",
        source=self.source_id,
        text=raw,
        metadata={
          "source_clock": "simulation",
          "source_time_ns": str(sample["source_time_ns"]),
          "sequence": str(sequence),
        },
      )
    )
    if admitted is None:
      raise ValueError("observation admission rejected")
    self.row["admitted_monotonic_ns"] = time.monotonic_ns()
    self.expected_status = {
      "sequence": sequence,
      "source_sample": sample,
      "joint_names": payload["joint_names"],
      "position_rad": payload["position_rad"],
      "velocity_rad_s": payload["velocity_rad_s"],
      "freshness_basis": "EI receive UTC",
    }
    base = {
      "message_id": f"mujoco-{sequence}",
      "source_id": self.source_id,
      "source_time": received_utc,
      "sequence": sequence,
    }
    self.part.input(
      {
        "port": "status",
        "payload": {**base, "part_id": self.source_id, "status": self.expected_status},
      }
    )
    if (
      self.compiled < 256
      and received - self.last_compile_ns >= self.compile_interval_ns
    ):
      self.compiler.input(
        {
          "port": "goal",
          "payload": {**base, "text": "Describe the observed MuJoCo arm."},
        }
      )
      self.compiler.input(
        {"port": "compile", "payload": {"request_id": f"mujoco-{sequence}"}}
      )
      self.last_compile_ns = received
    self.previous = sequence
    self.count += 1
    if self.count <= self.limit:
      self.receipts.write(json.dumps(self.row, separators=(",", ":")) + "\n")


if __name__ == "__main__":
  context_worker.ContextConsumer = JointConsumer
  context_worker.main()
