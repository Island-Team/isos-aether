# EI SDK 示例

[SDK 架构与阅读顺序][doc:sdk.ei.authoring] · [编写指南][doc:sdk.ei.authoring.node-authoring] · [基础库参考][doc:sdk.ei.library.foundation] · [English][doc:ei.examples:en]

以下三个完整示例直接写在本文的 Python 代码块中。它们需要源码检出和已准备的 EI Python 环境，不新增注册节点或保存图。测试提取并运行这里的代码，同时检查中英文代码块一致。

示例：[单文件节点](#single-file) · [上下文链](#context-chain) · [HTTP、时钟与诊断](#library-usage)。

从仓库根目录创建 `data/test/sdk-examples/`，将各代码块分别保存为标题所示的文件名。该目录被 Git 忽略。后续命令均从仓库根目录运行：

```sh
mkdir -p data/test/sdk-examples
# 先将以下三个 Python 代码块保存到该目录。
PYTHONPATH=. ei/.venv/bin/python data/test/sdk-examples/single_file.py
PYTHONPATH=.:data/test/sdk-examples ei/.venv/bin/python -m ei.lib.node inspect single_file
PYTHONPATH=. ei/.venv/bin/python data/test/sdk-examples/context_chain.py
PYTHONPATH=. ei/.venv/bin/python data/test/sdk-examples/library_usage.py
ei/.venv/bin/python -m pytest ei/tests/ei/test_sdk_definition.py ei/tests/ei/test_sdk_context_example.py ei/tests/ei/test_sdk_library_example.py -q
```

<a id="single-file"></a><a id="doc-ei-examples-singlefilepy"></a>

## single_file.py

载荷、设置、端口和行为放在同一文件中，SDK 自动生成 schema 和目录。示例启动本地受监督节点，输入合成角度并打印格式化输出，最后停止节点。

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

示例读取现有 demo 的部件与编译器声明及 section 连接，输入带来源的合成状态，显式编译一个模型请求，并在成功或失败时清理两个节点。它只打印请求，不提交模型推理，不连接 EOS，也不执行 owner 或 Apply。`Path.cwd()` 要求从仓库根目录运行。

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

示例拥有一个临时回环 HTTP 服务，通过有界客户端读取健康状态，使用注入的时钟及关联上下文，并关闭监听与服务线程。它不启动图运行时。合成诊断默认写入 `data/test/sdk-library/log/`，可用 `--log-dir` 修改。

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

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [示例][doc:examples]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:ei.examples:en]: <README.md>
[doc:examples]: <../../examples/README_cn.md>
[doc:project]: <../../README_cn.md>
[doc:sdk.ei.authoring]: <../../docs_cn/specs/core/ei/node-sdk_cn.md>
[doc:sdk.ei.authoring.node-authoring]: <../../docs_cn/specs/core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-node-authoring>
[doc:sdk.ei.library.foundation]: <../../docs_cn/specs/core/ei/library_cn.md#doc-sdk-ei-library-foundation>
<!-- doc-links:end -->
