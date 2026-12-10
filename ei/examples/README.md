# EI SDK examples

[中文][doc:ei.examples:zh] | [Examples][doc:examples] > EI SDK examples

[SDK architecture and reading order][doc:sdk.ei.authoring] · [Authoring guide][doc:sdk.ei.authoring.node-authoring] · [Library reference][doc:sdk.ei.library.foundation]

Build on three executable examples to write a single-file EI node, connect a context chain, and use the SDK libraries for HTTP, clocks, and diagnostics. Run them in a prepared EI environment from a source checkout.

All three complete examples are shown below as Python code blocks. They require a source checkout and the prepared EI Python environment. They add no registered nodes or saved graphs. Tests extract and execute these blocks and check that the English and Chinese code stays identical.

Examples: [one-file node](#single-file) · [context chain](#context-chain) · [HTTP, clocks and diagnostics](#library-usage).

From repository root, create `data/test/sdk-examples/` and save each code block with the filename shown in its heading. This directory is ignored by Git. Run all commands below from repository root:

```sh
mkdir -p data/test/sdk-examples
# Save the three Python code blocks below into this directory first.
PYTHONPATH=. ei/.venv/bin/python data/test/sdk-examples/single_file.py
PYTHONPATH=.:data/test/sdk-examples ei/.venv/bin/python -m ei.lib.node inspect single_file
PYTHONPATH=. ei/.venv/bin/python data/test/sdk-examples/context_chain.py
PYTHONPATH=. ei/.venv/bin/python data/test/sdk-examples/library_usage.py
ei/.venv/bin/python -m pytest ei/tests/ei/test_sdk_definition.py ei/tests/ei/test_sdk_context_example.py ei/tests/ei/test_sdk_library_example.py -q
```

<a id="single-file"></a><a id="doc-ei-examples-singlefilepy"></a>

## single_file.py

Payloads, settings, ports and behavior share one file; the SDK generates schemas and catalog metadata. The example starts a supervised local node, supplies a synthetic angle, prints its formatted output and stops the node.

```python
"""Payloads, settings, setup and behavior in one local example."""

from __future__ import annotations

import json

from ei.lib.node import Field, Node, Payload, Settings, Setup, node, payload, start


@payload("sdk.example.arm_state@v0.1", max_bytes=1024)
class ArmState(Payload):
  position: float = Field(ge=-3.14, le=3.14)


@payload("sdk.example.context_text@v0.1", max_bytes=4096)
class ContextText(Payload):
  text: str = Field(max_length=1024)


class Config(Settings):
  part_name: str = "arm"


@node("ei.cognition.context.sdk_example@v0.2", documentation="cognition/context.md")
class ArmContext(Node[Config]):
  """Format a synthetic angle; no hardware or model execution."""

  def setup(self, setup: Setup) -> None:
    self.context_output = setup.output("context", ContextText)
    setup.input("status", ArmState, self.on_status)

  def on_status(self, status: ArmState) -> None:
    self.context_output.publish(
      ContextText(text=f"{self.settings.part_name}: {status.position}")
    )


def main() -> None:
  outputs = []
  runtime = start(ArmContext, settings={"part_name": "left_arm"}, emit=outputs.append)
  try:
    runtime.input({"port": "status", "payload": {"position": 0.5}})
  finally:
    runtime.stop()
  print(json.dumps({"outputs": outputs, "stopped": not runtime.ready()}, indent=2))


if __name__ == "__main__":
  main()
```

<a id="context-chain"></a><a id="doc-ei-examples-contextchainpy"></a>

## context_chain.py

This example reads the existing demo part/compiler declarations and section binding, supplies attributed synthetic status, explicitly compiles one model request and cleans up both nodes on success or failure. It prints the request without executing inference, contacting EOS, or starting an owner or Apply. `Path.cwd()` requires running from repository root.

```python
"""Compose the demo's real built-ins locally; no owner, model or hardware I/O.

This source-checkout example demonstrates factory and lifecycle calls. Its
explicit callback is local composition, not IsOS Apply or cross-owner routing.
"""

from __future__ import annotations

import copy
import json
from contextlib import ExitStack
from pathlib import Path
from typing import Any

from ei.core.system.builtins import create, definitions
from ei.lib.clock import utc_timestamp
from ei.lib.node.types import NodeContext

ROOT = Path.cwd()
DEMO = ROOT / "tests/fixtures/graph/mock-control.nodes.json"
PART = "ei/cognition/context/part"
COMPILER = "ei/cognition/context/compiler"


def run_demo() -> dict[str, Any]:
  """Use unchanged demo declarations and release both nodes on every exit."""
  graph = json.loads(DEMO.read_text())
  part_instance = graph["nodes"][PART]
  compiler_instance = graph["nodes"][COMPILER]
  binding = compiler_instance["inputs"]["section"]
  if binding != {"node": PART, "output": "section"}:
    raise ValueError("demo context binding changed; update this example explicitly")
  inventory = definitions()
  requests: list[dict[str, Any]] = []
  run_id, revision = "sdk-local-example", "a" * 64

  def receive_request(value: dict[str, Any]) -> None:
    if value["port"] != "request":
      raise ValueError("unexpected compiler output")
    requests.append(copy.deepcopy(value["payload"]))

  with ExitStack() as resources:
    compiler = create(
      inventory[compiler_instance["node_type"]],
      NodeContext(compiler_instance, run_id, revision),
      receive_request,
    )
    resources.callback(compiler.stop)
    if not compiler.ready():
      raise RuntimeError("compiler unavailable")

    def deliver_section(value: dict[str, Any]) -> None:
      if value["port"] != binding["output"]:
        raise ValueError("unexpected part output")
      # Emission invokes this callback synchronously. No hidden queue is added.
      compiler.input({"port": "section", "payload": value["payload"]})

    part = create(
      inventory[part_instance["node_type"]],
      NodeContext(part_instance, run_id, revision),
      deliver_section,
    )
    resources.callback(part.stop)
    if not part.ready():
      raise RuntimeError("part unavailable")
    settings = part_instance["settings"]
    stamp = utc_timestamp()
    part.input(
      {
        "port": "status",
        "payload": {
          "message_id": "status-1",
          "source_id": settings["source_id"],
          "source_time": stamp,
          "sequence": 1,
          "part_id": settings["part_id"],
          "status": {"joint_positions_rad": [0.1, 0.2], "state": "ready"},
        },
      }
    )
    compiler.input(
      {
        "port": "goal",
        "payload": {
          "message_id": "goal-1",
          "source_id": "operator",
          "source_time": stamp,
          "sequence": 1,
          "text": "Describe the supplied arm status.",
        },
      }
    )
    if requests:
      raise RuntimeError("status/goal updates unexpectedly compiled a request")
    compiler.input({"port": "compile", "payload": {"request_id": "sdk-example-1"}})
    if len(requests) != 1:
      raise RuntimeError("expected exactly one compiled request")
  return {
    "scope": "local built-in composition; no IsOS Apply, EOS or model execution",
    "demo": str(DEMO.relative_to(ROOT)),
    "nodes": [PART, COMPILER],
    "stopped": not part.ready() and not compiler.ready(),
    "request": requests[0],
  }


if __name__ == "__main__":
  print(json.dumps(run_demo(), indent=2, ensure_ascii=False))
```

<a id="library-usage"></a><a id="doc-ei-examples-libraryusagepy"></a>

## library_usage.py

This example owns a temporary loopback HTTP service, reads health through a bounded client, uses an injected clock and correlation context, then closes the listener and serving thread. It starts no graph runtime. Synthetic diagnostics default to `data/test/sdk-library/log/`; `--log-dir` overrides the location.

```python
"""Bounded HTTP, clocks and diagnostics with owned cleanup.

This standalone example owns a local HTTP service and one bounded client call.
It does not start an EI owner, register a graph node, or contact a model server.
"""

from __future__ import annotations

import argparse
import json
import threading
from collections.abc import Iterator
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from typing import Any

from ei.lib.clock import SYSTEM_CLOCK, Clock, utc_timestamp
from ei.lib.http import HttpCall, HttpLimits
from ei.lib.observability.context import bind_correlation_id, current_context
from ei.lib.observability.logging import configure_logging, get_logger

HEALTH_LIMITS = HttpLimits(
  timeout_seconds=2,
  connect_timeout_seconds=1,
  max_request_bytes=1024,
  max_response_bytes=1024,
  max_line_bytes=1024,
)


@contextmanager
def local_health_service() -> Iterator[str]:
  """Own the loopback listener and its serving thread until context exit."""
  body = b'{"ready":true,"service":"sdk-example"}'

  class Handler(BaseHTTPRequestHandler):
    def do_GET(self) -> None:
      self.send_response(200 if self.path == "/health" else 404)
      self.send_header("Content-Type", "application/json")
      self.send_header("Content-Length", str(len(body)))
      self.send_header("Connection", "close")
      self.end_headers()
      self.wfile.write(body)

    def log_message(self, format: str, *args: Any) -> None:
      # Protocol metadata is summarized by the caller, not dumped by the server.
      return

  server = HTTPServer(("127.0.0.1", 0), Handler)
  worker = threading.Thread(
    target=lambda: server.serve_forever(poll_interval=0.01), name="sdk-health-service"
  )
  worker.start()
  try:
    yield f"http://127.0.0.1:{server.server_port}"
  finally:
    try:
      server.shutdown()
    finally:
      server.server_close()
      worker.join(timeout=3)
    if worker.is_alive():
      raise RuntimeError("local HTTP service did not quiesce")


def fetch_health(
  endpoint: str,
  *,
  clock: Clock = SYSTEM_CLOCK,
  limits: HttpLimits = HEALTH_LIMITS,
) -> dict[str, Any]:
  """Interpret health JSON while the leaf transport owns HTTP mechanics."""
  started = clock.monotonic_ns()
  with (
    HttpCall(limits, clock=clock) as call,
    call.open(endpoint + "/health") as response,
  ):
    if response.status != 200:
      raise ValueError(f"health status rejected: {response.status}")
    health = json.loads(response.read())
  if not isinstance(health, dict) or health.get("ready") is not True:
    raise ValueError("service is not ready")
  return {
    "timestamp": utc_timestamp(clock),
    "elapsed_ns": clock.monotonic_ns() - started,
    "health": health,
    "context": current_context(),
  }


def main() -> None:
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("--log-dir", type=Path, default=Path("data/test/sdk-library/log"))
  args = parser.parse_args()
  # Configure once at the application boundary; reusable library functions do not
  # reconfigure process-wide sinks. replay_dir is a required legacy argument.
  configure_logging(args.log_dir, replay_dir=args.log_dir, run_id="sdk-library-example")
  logger = get_logger("ei.examples.sdk.library_usage")
  with bind_correlation_id("sdk-health-example"), local_health_service() as endpoint:
    result = fetch_health(endpoint)
    # Log reviewed metadata only; avoid endpoint credentials and raw JSON bodies.
    logger.info("sdk_health_checked", ready=True, elapsed_ns=result["elapsed_ns"])
  print(json.dumps(result, indent=2))


if __name__ == "__main__":
  main()
```

<!-- doc-links:start -->
[doc:ei.examples:zh]: <README_cn.md>
[doc:examples]: <../../examples/README.md>
[doc:sdk.ei.authoring]: <../../docs/specs/core/ei/node-sdk.md>
[doc:sdk.ei.authoring.node-authoring]: <../../docs/specs/core/ei/node-sdk.md#doc-sdk-ei-authoring-node-authoring>
[doc:sdk.ei.library.foundation]: <../../docs/specs/core/ei/library.md#doc-sdk-ei-library-foundation>
<!-- doc-links:end -->
