"""Real EI StageRuntime delivery case using the generic measurement harness."""

from __future__ import annotations

import argparse
import json
from datetime import UTC, datetime
from pathlib import Path

from ei.core.system.stages import StagePayload, StageRuntime, StageValue, compose_stages

from tests.benchmarks.ei_q03 import _graph
from tests.benchmarks.harness import Lane, environment, measure


class StageFlow:
  """Gateway-resource to perception callback; no EOS, model, or actuator."""

  def __init__(self):
    self.runtime = StageRuntime(compose_stages(_graph(contended=False)), "bench")
    for path in self.runtime.composition.instances:
      self.runtime.bind_owner(path, object())
    self.edge = next(
      e for e in self.runtime.composition.edges if e.output == "resource"
    )
    self.seen: list[str] = []
    self.runtime.bind(
      self.edge.target, self.edge.input, lambda value: self.seen.append(value.event_id)
    )
    self.runtime.start()

  def __call__(self, sequence: int) -> None:
    identity = f"sample-{sequence}"
    now = datetime.now(UTC)
    self.runtime.publish(
      "resource",
      StageValue(
        "resource",
        identity,
        "bench",
        self.edge.source,
        now,
        StagePayload(
          "resource",
          {
            "backend": "robot-a",
            "reference": "robot",
            "sample": {"text": "ready", "eos_robot_id": "robot-a"},
          },
        ),
        received_at=now,
      ),
    )
    if not self.seen or self.seen.pop() != identity:
      raise RuntimeError("stage did not deliver exact identity")

  def close(self) -> None:
    self.runtime.stop()
    if self.runtime.drain_ready(limit=1) or self.runtime._pending:
      raise RuntimeError("stage delivered after Stop")


def main() -> None:
  parser = argparse.ArgumentParser(__doc__)
  parser.add_argument("--output", type=Path, required=True)
  parser.add_argument("--items", type=int, default=2000)
  parser.add_argument("--rate", type=float, default=1000)
  args = parser.parse_args()
  case = StageFlow()
  try:
    result = measure(
      Lane(case, None), items=args.items, rate_hz=args.rate, deadline_us=2000, raw=True
    )
  finally:
    case.close()
  args.output.parent.mkdir(parents=True, exist_ok=True)
  args.output.write_text(
    json.dumps(
      {"environment": environment(), "case": "stage-resource-delivery", **result},
      indent=2,
    )
    + "\n"
  )
  print(
    json.dumps(
      {key: value for key, value in result.items() if key not in {"offers", "receipts"}}
    )
  )


if __name__ == "__main__":
  main()
