# EI 库接口

[English][doc:sdk.ei.library:en] | [上下文、推理与任务执行][doc:design.ei] > EI 库接口

可复用的 `ei.lib` 接口服务于显式 Python 调用方。调用方负责构建和清理所用服务。图归属方不启动已退役的流水线，也不自动连接其中的模型、记忆、队列或操作服务。

<a id="doc-sdk-ei-library-foundation"></a><a id="foundation"></a>

`ei.lib` 提供 EI SDK、上下文及 owner 适配接口；跨项目机制归[共享基础][doc:sdk.foundation]所有，禁止导入 `ei.core` 或私有扩展，由 import-linter 强制校验。可复用领域值、协议客户端和语义解释直接归所属 Core 模块，图专属行为归 `ei/node/`。这些 Python 接口按源码版本演进，不是独立版本化线协议 SDK。节点编写及生命周期支持归 `ei.lib.node`，公共所有者值归 `ei.lib.node.types`。`ei.lib.contracts` 合并通用源与载荷读取器，`ei.lib.contract_integrity` 负责 EI 共享资源校验。可复用领域 DTO 及校验器与所属 Core 模块同置；节点专属设置、值及处理器归 `ei/node/` 下的声明旁。二者均与公共基础库分开。

节点组合、文件放置与注册参见[编写实践][doc:sdk.ei.authoring.node-authoring]；本页拥有基础库 API 及其使用边界。

节点作者也可从 `ei.lib.node.services` 导入现有 HTTP、时钟和诊断工具：`HttpCall`、`HttpLimits`、`HttpResponse`、`HttpError`、`Clock`、`SYSTEM_CLOCK`、`utc_timestamp`、作用域关联工具及日志函数。它们直接别名引用下方所属叶模块，限制与资源所有权保持相同，不引入第二套传输或日志实现。运行时初始化后，`Node.clock`、`Node.logger` 提供注入的本地时间及节点 logger；应用仍只初始化一次日志输出。有关有界 `spawn` 与 Stop，见单文件 SDK；每个任务必须取消并关闭自有 `HttpCall`。

<a id="foundation-选择基础模块"></a><a id="选择基础模块"></a><a id="doc-sdk-ei-library-settings"></a>

## 显式 EI 配置

`ei.toml` 读取器为显式 Python 调用方解析以下产品预设。读取过程不会打开监听地址或启动流水线。托管 EI 使用已验证的部署投影及其选定的图节点。独立的模块和模式 TOML 文件覆盖主文件中对应的值。`[decision]` 表见[决策设计][doc:design.ei.mission.decision]。

```toml
default = "live"

[launch]
backend = true
memory = false

[server]
host = "127.0.0.1"
port = 17001
status_frequency_hz = 2.0

[perception]
capacity = 64
history_per_kind = 8

[memory]
vector_recall = true
docs_corpus = "."

[monitor]
heartbeat_interval_s = 5.0
failure_threshold = 3
stall_timeout_s = 150.0

[logging]
level = "INFO"
detail = "standard"
flow_interval_ms = 1000
max_bytes = 8388608
backups = 5
dedup = true
dedup_window_s = 30.0
dedup_capacity = 4096

[logging.console]
enabled = true
```

**诊断。** 省略 `logging.console.level` 时继承 `logging.level`。托管归属方从 IsOS 接收诊断策略。

**模型绑定。** 预设提供两个本地模型通道。`api_key_env` 为空时不提供凭证。需要凭证时将其设为环境变量名，再将密钥写入该变量。

```toml
[model]
name = "gemma4-fast"

[models]

[models.gemma4-fast]
endpoint = "http://127.0.0.1:18011/v1"
model = "Gemma4-26B"
api_key_env = ""
timeout_seconds = 120.0
connect_timeout_seconds = 2.0
max_request_bytes = 16777216
max_response_bytes = 16777216
max_line_bytes = 1048576
context_window_tokens = 262144
max_tokens = 512
send_max_tokens = true
send_temperature = true
reasoning_effort = "none"
reasoning_options = ["none"]

[models.gemma4-reasoning]
endpoint = "http://127.0.0.1:18011/v1"
model = "Gemma4-26B"
api_key_env = ""
timeout_seconds = 120.0
connect_timeout_seconds = 2.0
max_request_bytes = 16777216
max_response_bytes = 16777216
max_line_bytes = 1048576
context_window_tokens = 262144
max_tokens = 8192
send_max_tokens = true
send_temperature = true
reasoning_effort = "high"
reasoning_options = ["high"]
```

**外部 EOS 配置。** 这些预设为库调用方描述显式选择的 gRPC 端点与稳定别名。live 的后端列表为空时从其 gateway 生成 `default` 别名，fleet 使用列出的两个端点。托管 EOS 使用归属方 Unix 套接字。

```toml
[modes]

[modes.live]
backends = []

[modes.live.gateway]
transport = "tcp"
host = "127.0.0.1"
grpc_port = 17002

[modes.live.admission]
parts_poll_frequency_hz = 10.0

[modes.live.primitives]
expose_operator = false

[modes.fleet]

[modes.fleet.gateway]
transport = "tcp"
host = "127.0.0.1"
grpc_port = 17002

[modes.fleet.admission]
parts_poll_frequency_hz = 10.0

[modes.fleet.primitives]
expose_operator = false

[[modes.fleet.backends]]
id = "robot-1"
gateway = { transport = "tcp", host = "127.0.0.1", grpc_port = 17013 }
name = "robot 1"

[[modes.fleet.backends]]
id = "robot-2"
gateway = { transport = "tcp", host = "127.0.0.1", grpc_port = 17023 }
name = "robot 2"
```

## 选择基础模块

显式导入所属模块；`ei.lib` 本身不重新导出通用 HTTP 客户端或 SDK 门面。

| 模块 | 用途 | 仍由调用者负责 |
| --- | --- | --- |
| `ei.lib.http` | 有界 HTTP 字节、socket 取消和截止时间 | 状态码/JSON 解释、认证策略和重试决策 |
| `ei.lib.clock` | 共享原生时钟的兼容门面 | 来源时钟身份及已建立的时钟映射 |
| `ei.lib.observability.context` | 作用域内的运行/关联身份 | 选择真实运行与操作身份 |
| `ei.lib.observability.logging` | 基于共享记录处理的 EI logger 适配器 | 进程级日志初始化和实用元数据选择 |
| `ei.lib.observability.events` | 经过审核的类型化 EI 生命周期事件 | 拥有生命周期转换及其证据 |
| `isos_foundation.transport` | CPU Unix 帧协议和共享不可变缓冲区 | 协商、已准入路由和 owner/worker 生命周期 |

<a id="foundation-运行基础库示例"></a><a id="运行基础库示例"></a>

## 运行基础库示例

将[示例 README][doc:ei.examples.libraryusagepy] 中完整 `library_usage.py` 代码块复制到忽略目录 `data/test/sdk-examples/library_usage.py`，再从仓库根目录使用已有 EI 环境：

```bash
PYTHONPATH=. ei/.venv/bin/python data/test/sdk-examples/library_usage.py --log-dir data/test/sdk-library/log
PYTHONPATH=. ei/.venv/bin/python -m pytest tests/ei/ei/test_sdk_library_example.py -q
```

可运行示例 在动态分配的本地回环端口启动 HTTP 健康服务，通过 `HttpCall` 读取，在 `fetch_health` 内验证 JSON，并输出解析后的健康状态、UTC 时间戳、本地纳秒耗时和关联上下文。成功与异常路径都会关闭监听、释放 socket 并等待服务线程退出。示例不启动 owner 或图节点，不需要外部端点或模型。[示例测试](../../../../tests/ei/ei/test_sdk_library_example.py) 验证时钟注入、上下文恢复，以及 HTTP 响应预算拒绝后的清理。

`main()` 只配置一次日志，并仅记录就绪状态与耗时。`fetch_health(endpoint, *, clock=SYSTEM_CLOCK, limits=HEALTH_LIMITS)` 接受依赖，不重新配置日志。示例选择两秒截止时间与 1 KiB 字节上限，这是应用自己的决策；下表描述传输默认值。

<a id="foundation-有界-http-传输"></a><a id="有界-http-传输"></a>

## 有界 HTTP 传输

`ei.lib.http` 导出 `HttpLimits`、`DEFAULT_HTTP_LIMITS`、`HttpCall`、`HttpResponse` 和 `HttpError`。支持正常证书验证的 HTTP/HTTPS、显式正文/请求头与调用者拥有的生命周期。不自动重试、跳转、使用环境代理、选择模型、解析 JSON、决定认证策略或解释状态码。请求头可携带凭据，但传输层不记录或回显其内容。

| HttpLimits 字段 | 类型 / 单位 | 默认 | 校验 |
| --- | --- | --- | --- |
| `timeout_seconds` | number / s | `60` | 有限正数；整个调用截止时间，包含连续交换。 |
| `connect_timeout_seconds` | number / s | `2` | 有限正数；同时受剩余调用时间限制。 |
| `max_request_bytes` | integer / 字节 | `16777216` | 正数；每个编码请求正文。 |
| `max_response_bytes` | integer / 字节 | `16777216` | 正数；每个响应累计读取。 |
| `max_line_bytes` | integer / 字节 | `1048576` | 正数；迭代时每行上限，也计入响应总预算。 |

`HttpCall(limits=DEFAULT_HTTP_LIMITS, *, clock=SYSTEM_CLOCK)` 记录一个本地单调时钟截止时间。I/O 前必须且只能进入一次上下文。`open(url, *, method="GET", body=None, headers=None)` 返回带 `status`、`headers`、有界 `read(size=-1)` 与有界字节行迭代的 `HttpResponse`。响应上下文只关闭响应，外层调用上下文清理 watchdog 与连接。连续 `open` 关闭前个响应并共享最初截止时间。调用/读取顺序执行，仅取消设计为可从另一线程调用。

```python
import json
from ei.lib.http import HttpCall, HttpLimits

limits = HttpLimits(timeout_seconds=10, max_response_bytes=65536)
with HttpCall(limits) as call:
  with call.open(endpoint + "/health") as response:
    if response.status != 200:
      raise RuntimeError("backend unavailable")
    health = json.loads(response.read())
```

`cancel(reason="cancelled")` 中断活动 socket，原因只支持 `cancelled` 与 `timeout`，首个原因保留于 `reason`。截止时间使用同一路径。连接建立期间取消会在发送请求前再次检查。只有关闭并等待调用线程退出后才能声明本地静默；socket 关闭不能证明远程计算停止。需要有界解析器生命周期时使用 IP 字面量，因为操作系统 DNS 解析无法由 socket shutdown 中断。HTTPS 握手受连接超时约束，已建立连接 I/O 与缓慢响应同时受整个调用 watchdog 限制。

`HttpError.code` 为 `invalid_url`、`invalid_request`、`request_too_large`、`response_too_large`、`line_too_large`、`transport_unavailable`、`timeout`、`cancelled` 或生命周期误用 `call_not_started`、`call_already_used`、`call_closed`。拒绝 userinfo、不支持的协议和 URL fragment。非 200 状态仍为普通响应，由协议客户端解释。错误文本不包含 URL、请求头值或响应正文。

<a id="foundation-共享模型客户端"></a><a id="共享模型客户端"></a>

## 共享模型客户端

`ei.node.cognition.model.infer_client.LlamaClient` 是推理节点拥有的同步 llama.cpp 协议适配器，`LlamaClientError` 与其同置；通用异步 `VLMClient` 保留在 `ei.core.cognition.model.client`。构造 `LlamaClient` 时显式提供 `endpoint`、可选 `model`、`max_tokens`、`temperature`、`enable_thinking`，在受监督工作线程和已进入的 `HttpCall` 下调用 `complete(call, messages)`。返回包含最终内容、精确模型身份、结束原因和 token 用量的 `ModelResponse`。未指定别名时发现唯一已加载模型，没有或多个候选均拒绝。不以思考内容替代最终答案，也不执行工具。`LlamaClientError` 提供有界协议错误码及可选后端 HTTP 状态。

异步 `VLMClient` 保留现有规划器注入协议与流式支持，底层使用同一 HTTP 基础。配置在已有请求超时之外新增 `connect_timeout_seconds`、`max_request_bytes`、`max_response_bytes`、`max_line_bytes`。取消会中断并等待本地 HTTP 线程退出再返回。节点准入、请求保留、轮询和 Stop 仍归推理节点；通用 HTTP 属于 `lib`，模型语义属于 Cognition/model。

<a id="foundation-注入本地时间保留来源时间"></a><a id="注入本地时间保留来源时间"></a>

## 注入本地时间，保留来源时间

`ei.lib.clock` 从共享时钟契约重新导出 `Clock`、`SystemClock`、`SYSTEM_CLOCK` 和 `utc_timestamp`。原有 EI 导入继续有效，但只有一个原生实现，不再保留 EI 专属系统时钟；仍支持注入测试时钟。

向组件及其拥有的 HTTP 调用传入同一个时钟。仅在该单调时钟域内相减计算本地间隔，用 UTC 格式记录持久事件。测试可提供独立控制的时钟，验证截止时间与时间戳而不修改主机时钟。注入时钟不会将 EOS 仿真时间转换为主机单调时间。保留来源时钟与原始时间戳；入口接收时间只能说明接收新鲜度。参见[时钟基础][doc:design.ei.runtime.runtime.local-clock-foundation]。

<a id="foundation-在所属边界关联诊断"></a><a id="在所属边界关联诊断"></a>

## 在所属边界关联诊断

`bind_correlation_id(correlation_id=None)` 是上下文管理器，返回提供的 ID，或新生成的 UUID 十六进制字符串。`bind_log_context(**fields)` 在作用域内绑定 `run_id`、`correlation_id`、`mission_id`、`step_id`、`backend`、`command_id` 和 `execution_id`；未知字段名抛出 `ValueError`，`None` 在嵌套作用域内移除对应字段。`current_context()` 返回独立快照，即使工作抛出异常也会恢复先前作用域。值属于当前任务；启动独立线程或进程时，应显式传递选定身份。设置诊断上下文不会授予运行或命令权限。

```python
from ei.lib.observability.context import bind_correlation_id, bind_log_context
from ei.lib.observability.logging import get_logger

logger = get_logger("ei.example.health")  # after application logging setup
with bind_log_context(backend="local"), bind_correlation_id("health-check"):
  logger.info("health_checked", ready=True, elapsed_ns=250000)
```

应用入口在获取 `get_logger(name)` 前只调用一次 `configure_logging(log_dir, config, *, level=None, run_id=None, managed=False, clock=SYSTEM_CLOCK)`。配置是进程级的，后续调用不生效。受管调用者应提供已校验的运行身份。可复用节点与库使用已有配置，不另选日志输出。EI 适配器将通用清理和格式化委托给基础库；EI 保留审核过的事件策略和更严格的元数据排除规则。优先记录有用的标量元数据，不应依靠自动清理使原始响应适合记录。`log_once(logger, level, event, *, key=None, **kwargs)` 会按进程与去重 key 抑制重复诊断，因此不适合逐请求计数。

除非显式填写 `logging.console.level`，控制台严重性继承已解析日志级别。因此主级别设为 DEBUG 即启用蓝色调试状态，无需再次覆盖控制台；显式更严格的控制台级别仍可收窄显示。

`EventSink(run_id, stream, *, clock=SYSTEM_CLOCK)` 是独立的类型化生命周期写入器。`emit(code, *, fields=None, node_path=None, correlation_id=None, admitted_nodes=None, now=None) -> bool` 只接受 `ei.lib.observability.policy` 审核过的事件代码与字段结构，非法候选返回 `False`。节点路径必须已被该 sink 准入。拥有生命周期的运行时通过该接口报告真实转换；普通 HTTP 客户端应使用诊断日志，不应创造生命周期代码或宣布 EI 就绪。`flush()` 写出待处理的抑制汇总。关闭 HTTP 调用并不构成成功的生命周期 Stop 事件。

<a id="foundation-拥有取消与-stop"></a><a id="拥有取消与-stop"></a>

## 拥有取消与 Stop

同步调用通过 `HttpCall` 与响应的嵌套上下文完整管理本地 I/O 生命周期。若工作运行在另一个线程，owner 必须保留活动调用与 worker 句柄。应使用同一同步机制发布句柄与封闭 Stop，使刚启动的调用不能逃过取消。

1. 封闭新请求，并设置 worker 的停止信号。
2. 若有活动调用，由监督线程执行 `active_call.cancel()`。
3. 让 I/O worker 退出响应与调用上下文，然后在组件的有限 Stop 预算内等待线程退出。
4. 只有 worker 已退出才能确认本地静默。若等待超时，保留未确认结果与句柄继续监督。

本地连接取消不证明远程操作已停止。重试必须遵守所属协议的幂等与结果规则。可运行示例的本地 HTTP 服务线程遵守同样的所有权规则：清理完成后示例才返回。

<a id="foundation-在实际边界使用-cpu-基础设施"></a><a id="在实际边界使用-cpu-基础设施"></a>

## 在实际边界使用 CPU 基础设施

`isos_foundation.transport` 导出 `Channel`、`Frame`、`Kind`、`ProtocolError`、`recv_frame` 和 `send_frame`，会话元数据工具位于 `isos_foundation.transport.session`。帧、所有权、配额与会话协商由[共享 CPU bridge 契约][doc:sdk.infra]定义；owner 集成见 [EI bridge 运行时][doc:design.ei.runtime.bridge.cpu-owner-data-lane]。Channel 是传输资源，不是节点注册表、调度器或 EOS 硬件适配器。

当前 CPU owner 通道采用经过协商的 Linux Unix socket 与共享不可变缓冲区。节点输入集成在准入路由与字节预算内传输 JSON。独立帧协议可用，不代表任意原始图像/张量图输入或通用 package→内置 context 边已完成资格验证。路由不可用时，应报告该边界，不应把直接库调用视为成功的图投递。模型语义归 Cognition，任务所有权归 Mission，外部准入归 Bridge。

<a id="domain-services"></a><a id="services-命名空间与归属"></a><a id="命名空间与归属"></a>

## 命名空间与归属

| 位置 | 内容归属 | 编写建议 |
| --- | --- | --- |
| [`contract/`](../../../../contract) | 共享公共 schema、载荷描述符、ABI 和传输定义的唯一来源 | 可复用公共载荷定义放在这里；遵循所属[类型][doc:types]和[节点][doc:sdk.node]契约，不在 Python 指南重复线缆字段。 |
| [`ei/lib/node/`](../../../../ei/lib/node) | 公共源码级节点编写、类型化编解码、有界运行时及元数据导出 | 从 `Node`、`Setup`、`Payload`、`Settings`、`@node` 和本地 `start` 开始；包 worker 模式支持直接同步交付。 |
| [`ei/node/`](../../../../ei/node) | 随包图声明及节点专属行为 | 使用 `<layer>/<group>/<node>.py`、`<node>_<module>.py` 辅助文件及 `<group>.py` / `<layer>.py` 复用文件，组合可复用 Core 服务。 |
| [`ei/lib/node/types.py`](../../../../ei/lib/node/types.py) | 公共节点定义、上下文和生命周期值 | `NodeDefinition`、`NodeContext` 及生命周期协议支持编译后的所有者接口。 |
| [`ei/lib/contracts.py`](../../../../ei/lib/contracts.py) | 通用规范契约源及载荷描述符读取器 | 通过统一公共读取器访问根 `contract/`，定义仍归规范资源。 |
| [`ei/lib/contract_integrity.py`](../../../../ei/lib/contract_integrity.py) | 可复用共享资源完整性校验 | 校验源资源，不依赖 EI 领域 DTO。 |
| [`ei/core/cognition/`](../../../../ei/core/cognition) | 可复用模型客户端、提供者绑定和上下文构建器 | 机器人 I/O 与任务调度放在各自所属层。 |
| [`ei/core/mission/`](../../../../ei/core/mission) | 任务生命周期、规划、记忆和执行协调 | 尚未实现的占位模块必须保持显式不可用。 |
| [`ei/core/bridge/`](../../../../ei/core/bridge) | 外部 I/O、观测和执行交换 | 保留源归属及 EOS 执行器准入。 |
| [`ei/core/system/`](../../../../ei/core/system) | 内置描述符发现、工厂、包注册、owner 运行时及生命周期组合 | 这是源码级节点集成边界；节点实现通过统一节点接口提供行为。 |
| [`ei/lib/`](../../../../ei/lib) | 公共节点编写和可复用契约读取、时钟、可观测性、配置及传输基础 | 实际导入、所有权和限制见[基础库指南](#foundation)；图声明及节点行为归 `ei/node/`，可复用领域及所有者服务归 Core。 |

<a id="services-已实现路径与剩余闭环"></a><a id="已实现路径与剩余闭环"></a>

## 已实现路径与剩余闭环

当前源码实现内置发现与生命周期、部件渲染、显式上下文编译、外部模型推理和确定性语义命令转换；现有 demo 包含部件到编译器的绑定。Mission 调度及直接记忆接口各自有明确实现范围；SDK 调用不会使计划中的工具、学习技能和评估变为可用。当前状态以[节点可用性][doc:nodes.ei]为准。

完整编写图的 EOS 硬件→EI 内置上下文→模型→Mission→Bridge→EOS 执行器闭环仍未完成。现有 pool export、跨 owner 载体声明，以及内置 ingress/egress 运行时路径，不能仅通过声明 bridge 自动组合成完整闭环。[运行时桥接指南][doc:design.ei.runtime.bridge.cpu-owner-data-lane]和 [pool 编写契约][doc:sdk.eos.pools]分别描述已实现边界。报告证据时，区分直接上下文示例、包 owner smoke 和完整 Apply/运行时验证。

<a id="services-python-调用入口"></a><a id="python-调用入口"></a>

## Python 调用入口

`ei.node.cognition.context.part` 与 `.compiler` 拥有各自设置及直接调用适配器 `PartContextNode` / `ContextCompilerNode`。`ei.node.cognition.model.infer` 拥有 HTTP 节点，`infer_types.py` 拥有设置，`infer_runtime.py` 拥有准入及工作线程生命周期，`model.py` 在组内共享推理请求、控制与结果值。`ei.node.bridge.command.translator`、`translator_types.py` 和 `translator_runtime.py` 分别拥有声明、设置及转换行为。这些图专属模块组合可复用 Core 客户端和构建器。

| 模块 | 调用与职责 |
| --- | --- |
| `ei.lib.node` | `Node`、`Setup`、`Payload`、`Settings`、`Field`、`node`、`payload`、`shared_payload`、`Reject`、`start`；见单文件编写。 |
| `ei.node.node` | `validate_value`, `IsolatedNode`; 仅直接调用，不提供图执行路由 |
| `ei.core.mission.queue` | `MissionQueue`, `MissionStore`, 文档类型与类型化变更错误 |
| `ei.core.mission.memory` | `EpisodicStore`, `WorkingStore`, `ReferenceStore`, `LocalMemoryStore`, `RecallService`, 延迟导入的 `SqliteVecIndex` |
| `ei.lib.config` | `load_launch_config`, `load_mode_config`, `load_model_bindings` |
| `ei.core.cognition.model_types` / `ei.core.mission.recall` | `DecisionModel`, `RecallIndex` 提供者协议 |

现有配置提供方适配器与客户端归属 `ei.core.cognition.model.binding` 和 `.client`，模型提供者值位于 `ei.core.cognition.model_types` 与 `ei.core.cognition.model_io`，召回协议位于 `ei.core.mission.recall`，Bridge 状态与 EOS 技能值位于 `ei.core.bridge.status` 与 `ei.core.bridge.skill_types`。可复用 Core Cognition、Mission 及 Bridge 服务禁止导入 `ei.node`，由 import-linter 强制检查。可复用领域 DTO 与所属 Core 模块放在一起。节点设置、推理值和转换记录与声明同置于 `ei/node/`，规范公共 schema 仍归根 `contract/`。这些迁移不代表计划中的共享神经网络模型管理器已实现。时钟与可观测性注入是内部基础，详见[运行时设计][doc:design.ei.runtime.runtime.local-clock-foundation]。

<a id="operation-recovery"></a><a id="services-所有者私有操作恢复"></a><a id="所有者私有操作恢复"></a>

## 所有者私有操作恢复

`core/bridge/operations/execution.py` 提供 `ActionExecutor`；`core/bridge/execution_types.py` 定义 `ActionInvocation`、`StepContext` 和 `ExecutionResult`。规划器、协调器和操作员调用共用精确目标解析、原语可见性、参数验证与操作记账。这些是内部 Python 接口，不承诺跨源码版本兼容。

`OperationLedger` 在 EOS Submit 前持久预留操作。`operations-history.json` 记录单调预留计数，每个操作具有索引与检查点。索引序号必须完整，记录缺失或畸形时启动失败。预留绑定后端别名、EOS 机器人身份、图修订、原语、目标及可选任务。终态检查点不可重写。恢复以原 operation ID 查询 `GetOperation`，只接受匹配的终态凭据。未知结果保持未决，绝不自动重新提交。受管启动保留未完成 Mission 检查点。

EI 安全配置、锁存／重置状态与重置授权已移除。旧安全文件不授予执行权限，也不属于当前恢复契约。

所有者使用EI 状态根目录下中性的 `runtime/runtime.lock` 排除持久运行状态的并发访问。启动时核对待决原语操作与原生技能执行检查点；凭据未决时阻止新执行，不重放命令。

<a id="cognition-missions-api"></a><a id="services-missionqueue--missionstore"></a><a id="missionqueue--missionstore"></a><a id="doc-sdk-ei-library-missionqueue-missionstore"></a>

## MissionQueue / MissionStore

`ei.core.mission.queue.queue` 拥有实现，`ei.core.mission.queue` 保持显式导出。`ei.core.mission.decision.decision.decision_entry` 拥有受监督串行循环，纯计划编辑／依赖准入位于 `decision.plan`，面向模型的渲染位于 `decision.context`。上下文发布入口为 `ei.core.cognition.context.runtime.context_entry`，持久变化排序计数归 `context.order`。这些可复用所有者／操作员服务留在 Core；同步推理协议归节点的 `ei.node.cognition.model.infer_client`。

准入与生命周期：

**准入任务。** `await submit(order, *, source, correlation_id=None, origin="operator", priority_band=MissionPriorityBand.NORMAL, urgency=0.5, value=0.5, est_cost_s=None, template=None)` → `MissionRecord | None`。待处理表已满时返回 `None`，记录 WARNING `mission_rejected`，不保留任务记录。`origin="self"` 只改变优先类别。普通准入创建空的可编辑文档；选中 `MissionTemplateConfig` 时使用规范 Mission，记录模板 ID/版本并建立受保护初始 Plan。

**选择待处理工作。** `await wait_pending(stop)` → `MissionRecord | None`。等待任务后弹出表头，立即从 `_pending` 移除；`stop` 获胜时返回 `None`。调用 `mark_running` 前记录仍为 `pending`。

**开始与结束。** `mark_running(record)` 设置 `RUNNING` 和 `started_at`；`finish(record, *, state, result=|error=)` 只接受 `SUCCEEDED` 或 `FAILED`，其他状态抛出 `ValueError`。

**抢占后恢复。** `resubmit(record)` → `ResubmitOutcome`。被抢占任务重新入表并增加 `preempted_count`。超过 `max_preemptions` 返回 `PREEMPTION_CAP`（错误 `"preempted too often"`），表满返回 `TABLE_FULL`（错误 `"preempted: mission table full"`）；两者均由调用方 `decision_entry` 结束为 `FAILED`。拒绝本身不修改仍为 running 的记录。

**检查抢占。** `check_preemption(running)` → `MissionRecord | None`，返回应让出的待处理任务；`best_pending()` 返回刷新后的表头而不移除。

**恢复工作。** `restore_checkpoints(checkpoints)` → `dict[str, PlanRecord]`。非终结持久任务恢复为待处理，保留身份和文档修订，返回最新 Plan 供规划器续接；恢复积压超过容量时失败。

**检查任务。** `get(mission_id)` → `MissionRecord | None`，返回按身份查询的完整深拷贝。

**编辑指令。** `update_order(mission_id, order, *, expected_revision)` → `MissionRecord`。对实际仍在待处理表、普通且从未开始的任务执行比较交换编辑，增加修订并原子同步 `MissionRecord.order`、`MissionDocument.order` 和安全草稿计划标题。模板任务或已开始工作拒绝修改。

**调整优先级。** `reprioritize(mission_id, priority_band, *, expected_revision)` → `MissionRecord`。对任何实际待处理任务（含抢占后重新入表者）修改优先带，增加修订并同步记录与文档。

**取消待处理工作。** `cancel(mission_id, *, expected_revision, reason="cancelled")` → `MissionRecord`。对实际待处理任务执行比较交换取消；`CANCELLED` 检查点持久化后才移出调度、记录历史、调用正常结束/归档回调并通知监听者。取消检查点不恢复执行。

变更错误有稳定类型与 `code`：`MissionNotFoundError`（`mission_not_found`）、`MissionConflictError`（`mission_revision_conflict`）、`MissionNotPendingError`（`mission_not_pending`）、`MissionProtectedError`（`mission_protected`）、`MissionStartedError`（`mission_started`）。其他变更验证使用 `MissionMutationError`（`mission_mutation_failed`）。持久化先于实时状态、审计历史、回调和通知；存储失败不改变这些状态。

可观测接口包括 `pending()`（待处理表快照）、`records()`（按准入顺序含终态的全部任务）、`history()`（有界生命周期日志）、`self_pending_count()`（提议者 `max_self_pending` 上限）、`add_listener(callback)`（返回取消订阅函数，表或任务文档成功变化时同步调用）、`running_mission`（唯一 `RUNNING` 任务或空）、`capacity` 和 `priority_config`。

INFO 日志报告提交、选择、开始、紧凑计划进度变化、结束、挂起、重新提交和恢复。`mission_progress` 包含计划/文档修订、决策模式、步骤状态计数、当前步骤、完成屏障数和最新结果，仅紧凑进度签名变化时发出。DEBUG 记录文档变更、原始计划同步以及步骤/动作状态转移。事件只含标识、状态、修订、索引、计数、优先元数据和布尔值；任务文本、计划、原语参数、证据和结果载荷不进入日志。

文档接口均返回独立深拷贝，不暴露实时状态：

**读取文档。** `document(mission_id)` → `MissionDocument | None`，返回当前修订。

**读取规划步骤。** `plan_steps(mission_id)` → `list[PlanStep]`，把根 Plan 投影为规划 API 记录，也是模板 Mission 的初始计划接缝。

**持久化计划。** `sync_plan(plan)` 用规划器最新状态、结果、证据、依赖和保护元数据替换根 Plan，持久化并通知。

**读取修订。** `revisions(mission_id)` → `list[MissionRevision]`，按最早优先返回已接受修订。

**修订未开始工作。** `revise(document)` → `MissionDocument`。先 `validate_edit`（未知任务抛 `KeyError`），再替换当前文档、增加 `MissionRevision` 并通知；只接受尚未开始工作的编辑。

**记录动作结果。** `complete_action(mission_id, step_index, action_index, *, result=None, reason=None)` → `MissionDocument`。有 reason 时动作 `FAILED`，否则 `DONE`；步骤最后动作完成时聚合结果，任一动作失败则步骤失败；所有步骤终结后文档聚合为 `SUCCEEDED` 或 `FAILED`。

**执行下一屏障。** `await execute_next(mission_id, executor)` → `MissionDocument | None`。运行下个合格屏障：先 `begin_step`，用 `asyncio.gather` 并发执行各动作的 `await executor(action_snapshot)`，再逐一 `complete_action`。没有待处理步骤时返回 `None`。`executor` 是执行边界，接收独立的 `MissionAction` 快照，返回值成为结果，异常成为失败原因；每次都重新调用，因此接受修订不能绕过执行验证。

`MissionStore(root)` 每个任务保存一份 `<mission-id>.mission.json`。`clear` 为全新启动删除检查点历史；`save_mission` 保存生命周期/文档变化并保留最新计划；`save_plan` 保存计划进度及执行阶段；`load` 读单份检查点；`load_active` 严格验证全部文件并按提交顺序返回待处理/运行记录。未知模式、身份不符、无效修订链、无效 UTF-8 或文件名不符均抛出 `MissionStoreError`，不会静默丢弃。写入和清理执行目录 `fsync`；写入还使用同目录临时文件、文件 `fsync` 和 `os.replace`。

软件包重新导出队列、存储和文档类型供调用者使用。最小调用片段展示一次操作员准入和交接：

```python
missions = MissionQueue(8)
record = await missions.submit("patrol the north dock", source="decision.proposer")
# record is None when the pending table is full.
head = missions.best_pending()
mission = await missions.wait_pending(stop)
# The record stays pending until the caller explicitly marks it running.
missions.mark_running(mission)
```

<a id="cognition-memory-api"></a><a id="services-记忆存储与召回"></a><a id="记忆存储与召回"></a><a id="doc-sdk-ei-library-memory-stores-recall"></a>

## 记忆存储与召回

<a id="services-episodicstore-storepy"></a><a id="episodicstore-storepy"></a>

### EpisodicStore (store.py)

`EpisodicStore(path)` 打开或创建 SQLite 文件。`append(ObservationRecord)` 按记录 ID 插入，重复时返回 `False`，因此重复排空队列具有幂等性。`count()` 和 `recent(limit)`（最新优先的 `(ts, kind, text)` 行）用于审计和召回。`save_plan(PlanRecord)` 同样幂等，存储关闭时也返回 `False`，避免关闭期间任务中断使流水线崩溃；计划可在下次从工作存储恢复。`get_plan(plan_id)`、`list_plans(limit)`（最新优先）和 `search_plans(query, limit)` 提供读取；后者按命令文本执行不区分大小写子串查询（`LIKE ? COLLATE NOCASE`），是可选向量召回的基础。`close()` 释放文件。

<a id="services-workingstore-workingpy"></a><a id="workingstore-workingpy"></a>

### WorkingStore (working.py)

`WorkingStore` 为每个运行任务保留一条可替换计划。版本化 Mission 检查点仍是恢复权威。

<a id="services-referencestore-referencepy"></a><a id="referencestore-referencepy"></a>

### ReferenceStore (reference.py)

`ReferenceStore` 保存操作员审核后的结束计划子集，含评价和可选审核说明。

<a id="services-recallservice-recallpy"></a><a id="recallservice-recallpy"></a>

### RecallService (recall.py)

`RecallService(episodic, reference, index=None, docs=None)` 是规划器的统一召回入口。`search_plans(order, limit)` 合并两个存储的关键词命中和可选 `RecallIndex` 的向量命中，并通过存储的 `get_plan` 重载记录。参考计划始终优先于情景计划，按首次出现去重后截断至 `limit`。`index` 属性返回实际索引或降级配置的 `None`。`search_docs(query, limit)` 返回最相近语料片段的 `(doc_id, excerpt)`；摘要约 200 字符，从最早匹配查询词前最多 50 字符开始，无匹配时从文件头开始。没有索引或已加载语料时返回 `[]`；同时缺少两者时保留关键词计划召回并关闭文档检索，不破坏导入。

`index_plan(record)` 为结束计划文本建向量索引，无索引时不操作。文本包含命令和每步的动作名（用 `"; "` 连接，无动作为 `final`）以及结果，与规划器召回摘要一致。规划器加入用户消息的摘要示例（预算见[记忆设计][doc:design.ei.mission.memory.design]）：

```text
Prior similar plans:
- "dock the robot at the station" -> effective
  steps: base.velocity -> succeeded; final -> succeeded
  review note: worked in low light
Relevant docs:
```

<a id="services-文档语料-docspy"></a><a id="文档语料-docspy"></a>

### 文档语料 (docs.py)

`load_docs_corpus(corpus_dir)` 递归读取扩展名不区分大小写的 `*.md`/`*.txt`，返回 `{relative_posix_path: text}`。显式配置非空路径但目录缺失时记录 `docs_corpus_missing`；缺失或空目录均返回 `{}`，关闭文档检索而不导致启动失败。`index_docs_corpus(index, docs)` 建索引并返回文档数，非空语料记录 `docs_corpus_indexed`。显式调用方提供语料与索引；图 owner 不自动执行这两个函数。

<a id="services-memoryconsolidationentry-consolidatepy"></a><a id="memory_consolidation_entry-consolidatepy"></a>

### memory_consolidation_entry (consolidate.py)

`memory_consolidation_entry(queue, store, working, ready, stop, *, active_mission)` 是 `memory` 监督入口，循环前设置 `ready`，`finally` 中关闭情景与工作存储。参考存储无独立循环，在监督器停止后由 调用方 关闭。

<a id="optional-memory-api"></a><a id="services-sqlitevecindex--embedtext"></a><a id="sqlitevecindex--embed_text"></a><a id="doc-sdk-ei-library-sqlitevecindex-embedtext"></a>

## SqliteVecIndex / embed_text

`SqliteVecIndex(path, *, dim=256)` 打开或创建数据库并加载 sqlite-vec 扩展。接口五个方法为：

**建立内容索引。** `index_plan(plan_id, text)` / `index_document(doc_id, text)`：按字符串 ID 添加或替换文本嵌入。

**检索相关内容。** `search_plans(query, limit)` / `search_documents(query, limit)`：按距离返回前 `limit` 个 ID；`limit <= 0` 返回 `[]`。

**释放存储。** `close()`：释放连接，是 `RecallIndex` 协议的一部分。

数据库通过 `plans_ids`、`documents_ids` 将字符串 ID 映射为整数 rowid，`plans_vec`、`documents_vec` 使用 `vec0(embedding float[dim])` 虚拟表。`embed_text(text, dim=256)` 是导出供测试和复用的确定性嵌入函数，`EMBEDDING_DIM = 256` 为默认维度。缺少 sqlite-vec 时该模块导入抛 `ImportError`，错误说明 `vec` extra 和降级方式。

```python
index.index_plan("p-1", "dock the robot at the station")
# plans_ids maps "p-1" to a rowid used by plans_vec.
index.search_plans("dock at the station", 2)
index.close()
```

<a id="eos-client"></a><a id="services-eos-客户端调用"></a><a id="eos-客户端调用"></a><a id="doc-sdk-ei-library-eos-client-calls"></a>

## EOS 客户端调用

<a id="services-接口分组"></a><a id="接口分组"></a>

### 接口分组

**[Body](#body)。** 覆盖机器人/设备身份、状态、健康、绑定作用域、重新发现和状态查询。

**[World](#world)。** 覆盖类型化世界状态、检测、语音、资源监听与相机采集。

**[Primitives](#primitives)。** 覆盖动作版本、持久操作身份、终态、显式取消和不确定结果。

**[Skills](#skills)。** 覆盖专用技能服务的描述符和异步执行。

<a id="body"></a><a id="body-1"></a>

### Body

机器人描述符携带 `id`、`name`、`model`、`description`、运行 `state`、`health`、急停状态、可选电量百分比及机器人作用域原语绑定。`robot.stop`、`safety.estop` 等机器人作用域绑定以空设备 ID 调用。设备描述符携带 `id`、`class`、`part`、`description`、`state`、`health` 及设备作用域绑定。后端名称、驱动版本、端点、原始遥测、配置内部信息和媒体不跨越边界。

发现失败不替换上一份完整代；成功重新发现会同步移除消失的设备、资源、技能和原语目标。监控器以 `GetStatus.started_at` 标识 EOS 进程代，并进行有界重新发现，避免健康与绑定长期陈旧。

<a id="world"></a><a id="world-1"></a>

### World

世界、检测与语音的资源路径和版本化载荷定义见 [EOS 服务端交换][doc:interfaces.server.eos.eos-grpc-and-owner-ipc]。客户端保留世界状态与单次检测的区别：前者可跨时间融合观测，后者保留生产设备/模型来源和 `source_sequence`。检测属性是受模式约束的语义事实；原始张量、掩码、检测框、关键点、嵌入、音频及供应商载荷留在 EOS 内部。

<a id="primitives"></a><a id="primitives-1"></a>

### Primitives

能力通过机器人 ID、原语、精确版本和设备 ID 与 Gateway 发现结果关联。模式描述合法参数，不独立授予动作权限。设备作用域调用必须使用准确发现设备；运行时作用域动作使用空设备 ID。操作执行、恢复及不确定结果处理见 EOS 操作处理、执行边界和[任务恢复][doc:design.ei.mission.missions]。

<a id="skills"></a><a id="skills-1"></a>

### Skills

生成的传输绑定含异步执行 RPC；本集成阶段仅使用目录发现，受控执行另行引入。软件包不能因存在生成方法就假设该运行路径已接通。

<a id="services-原生宿主调用"></a><a id="原生宿主调用"></a>

## 原生宿主调用

EI Linux 宿主消费导出 `isos_node_v1` 的 `.so`，函数表含 `create`、`start`、`input`、`health`、`stop`、`destroy`；宿主提供 `emit` 和 `log`。这不授予任意核心内部查询权限。[公开头文件](../../../../contract/node/isos_node_v1.h)定义布局与生命周期，[原生 ABI][doc:sdk.native]说明归属规则，[阶段与工作进程契约][doc:sdk.ei.authoring]定义当前宿主协议。具体内置节点的端口与默认设置见[节点目录][doc:nodes.ei]。

<a id="direct-only"></a><a id="cognition_isolated_library_cn"></a><a id="cognition_isolated_library_cn--ei-独立认知节点库"></a><a id="hosting-ei-独立认知节点"></a><a id="ei-独立认知节点"></a><a id="doc-sdk-ei-library-isolated-ei-cognition-nodes"></a>

## EI 独立认知节点

`ei.node.node.IsolatedNode` 拥有共享直接宿主的准入及生命周期。逐节点声明与处理器位于 `ei/node/cognition/{policy,world}/` 及 `ei/node/mission/memory/`；policy 组内复用归 `policy/policy.py`，记忆组内复用归 `memory/memory.py`。原生加载仍是通用所有者服务，`core/system/` 不再保存直接处理器。

EI 注册六个可直接调用的 `@v0.2` 策略/世界与 Mission 记忆节点类型。它们没有 `port_routes`、桥接适配器、跨核心投递或图执行路线。`ei-config catalog` 描述这些类型；图校验以 `isolated_node_only` 拒绝实例。这些直接调用类型不出现在当前起始图中。直接调用按精确类型解析受信任的 SDK 声明，由声明提供处理器和端口类型。直接调用宿主在执行处理器前校验配置和类型化输入。

| 节点组 | 类型 ID | 载荷、配置与行为 |
| --- | --- | --- |
| [策略](#direct-policy) | `ei.cognition.policy.system1_python@v0.2`、`ei.cognition.policy.system1_native@v0.2`、`ei.cognition.policy.vla@v0.2` | 目标和提议输入输出、VLA 图像及机器人状态引用、模型可用性。 |
| [世界](#direct-predictor) | `ei.cognition.world.predictor@v0.2` | 候选提议输入和影子预测输出。 |
| [记忆](#direct-memory) | `ei.mission.memory.remember@v0.2`、`ei.mission.memory.recall@v0.2` | 类型化引用及有界认知存储。 |

[共享认知类型][doc:types.cognition]定义这些组复用的溯源字段和值。之前的六个流水线数据 ID（`resource_bundle`、`observation_set`、`context_snapshot`、`selected_mission`、`primitive_proposal`、`health_update`，均为 `@v0.2`）仍使用宽泛对象模式。现有阶段输出采用不同的旧载荷形状；只有处理器和直接测试统一输出带来源信息且有界的传输值后，才能注册严格描述符。直接认知验证器不验证这些值。

内置节点现在使用统一描述符发现与延迟工厂，可复用传输见[基础库 SDK](#foundation)。owner 不再维护独立的内置构造条件分支。

<a id="hosting-验证"></a><a id="验证"></a>

## 验证

`tests/ei/ei/test_isolated.py` 是直接调用的夹具单元测试，覆盖模式准入、模型可用性、两个 System 1 类型的等价行为、VLA 输出拒绝、影子预测、记忆策略、健康状态和 Stop。`tests/ei/ei/test_isolated_native.py` 编译夹具 `isos_node_v1` 库，并经 EI 宿主检查原生输入、输出与 Stop。从仓库根目录运行 `PYTHONPATH=ei ei/.venv/bin/python -m pytest tests/ei/ei/test_isolated.py tests/ei/ei/test_isolated_native.py -q`。测试使用固定时钟，不需要物理设备或模型权重。

<a id="direct-policy"></a><a id="直接调用策略"></a><a id="doc-sdk-ei-library-direct-call-policies"></a>

## 直接调用策略

这些直接调用节点没有图路线。`ei-config catalog` 描述它们，但图校验以 `isolated_node_only` 拒绝实例。它们不调用执行器。

| 节点类型 | 输入端口及类型 | 输出类型 | 可用性 |
| --- | --- | --- | --- |
| `ei.cognition.policy.system1_python@v0.2` | `input`：`grounded_goal@v0.2` | `motion_proposal@v0.2` | 需要已验证模型提供者。 |
| `ei.cognition.policy.system1_native@v0.2` | `input`：`grounded_goal@v0.2` | `motion_proposal@v0.2` | 需要已验证模型提供者；`isos_node_v1` 原生夹具测试输入、输出及 Stop，但不证明安装包合格或延迟界限。 |
| `ei.cognition.policy.vla@v0.2` | `input`：`vla_input@v0.2` | `grounded_goal@v0.2` | 需要已验证模型提供者。 |

模型节点要求 `model_resource_id`，即不超过 128 字符的非空资源选择器。提供者只有在资源 ID、精确资源文件及 SHA-256 摘要匹配时才可注入；构造及每次输入时检查文件字节。缺少提供者时，`health` 返回 `unavailable`、原因 `missing_model`，`input` 拒绝。Python 与原生 System 1 共用输入、输出和拒绝夹具。`deadline_ms` 默认 1000（1–30000）；超时回复被拒绝。`max_output_bytes` 默认 65,536（1–65,536）。`max_rate_hz` 默认 20（正有限值，最大 100 Hz）。`max_input_age_ms` 默认 5000（1–60000）；`frame_id` 约束输入坐标系。未知配置、错误类型、非有限值、过期或未来来源时间、已过期目标或提议、超大载荷均被拒绝。`read` 返回上次类型化输出而不执行工作；`health` 包含代次与源时间；`stop` 关闭输入并确认本地静止。

<a id="invocation-carrier-and-timing"></a><a id="policy-vla-输入载荷"></a><a id="vla-输入载荷"></a>

### VLA 输入载荷

`vla_input@v0.2` 使用共享溯源字段，并要求 `image`、`language`、`robot_state` 对象。`image` 包含资源 ID、SHA-256 摘要、源时间、坐标系、1–8192 像素的宽高、`jpeg` 或 `rgb8` 编码及标定 ID。`language` 包含 `text`（1–4096 字符）及 `language`（2–16 字符）；这两个字段也定义 `language_instruction@v0.2`。`robot_state` 包含源时间、坐标系、1–64 个不重复关节名、等量且在 ±12.57 内的有限 `position_rad` 值和模型版本。图像与机器人状态各自必须新鲜，坐标系必须匹配外层。图像不内嵌字节：直接验证器检查引用元数据及摘要格式，但不读取字节，也不验证其摘要或标定。

<a id="policy-vlainputv02-结构"></a><a id="vla_inputv02-结构"></a>

#### `vla_input@v0.2` 结构

权威可执行描述符位于 [`node/node.py` 中的 `DATA_TYPES`](../../../../ei/node/node.py)。外层对象还需要共享溯源字段. 以下字段全部必填；嵌套对象拒绝额外字段。

| 字段 | JSON 类型 / 单位 | 用途 | 缺省 / 校验 |
| --- | --- | --- | --- |
| `image.resource_id` | 字符串 / — | 图像引用。 | 必填； 1–128 字符。 |
| `image.digest` | 字符串 / — | 声明的图像 SHA-256。 | 必填； 64 个小写十六进制字符。 |
| `image.source_time` | 日期时间字符串 / UTC 偏移 | 图像采集时间。 | 必填； 必须在 `max_input_age_ms` 内， 最多比当前时间晚 1 秒。 |
| `image.frame_id` | 字符串 / — | 图像坐标系。 | 必填； 1–128 characters; 必须等于外层 `frame_id`。 |
| `image.width_px`, `image.height_px` | 整数 / 像素 | 图像尺寸。 | 必填； 每项 1–8192。 |
| `image.encoding` | 字符串 / — | 图像编码。 | 必填； `jpeg` 或 `rgb8`。 |
| `image.calibration_id` | 字符串 / — | 声明的标定。 | 必填； 1–128 字符。 |
| `language.text` | 字符串 / — | 指令。 | 必填； 1–4096 字符。 |
| `language.language` | 字符串 / — | 语言标识。 | 必填； 2–16 字符。 |
| `robot_state.source_time` | 日期时间字符串 / UTC 偏移 | 关节采样时间。 | 必填； 必须在 `max_input_age_ms` 内， 最多比当前时间晚 1 秒。 |
| `robot_state.frame_id` | 字符串 / — | 关节坐标系。 | 必填； 1–128 characters; 必须等于外层 `frame_id`。 |
| `robot_state.joint_names` | 字符串数组 / — | 关节顺序。 | 必填； 1–64 个不重复名称，每个 1–128 字符。 |
| `robot_state.position_rad` | 数值数组 / 弧度 | 对应顺序的关节位置。 | 必填； 长度须与名称数组一致， 1–64 个有限数值，每个 −12.57 to 12.57. |
| `robot_state.model_version` | 字符串 / — | 机器人模型版本。 | 必填； 1–128 字符。 |

以下[夹具输入](../../../../tests/ei/ei/test_isolated.py) 在夹具时间有效： `2026-01-01T00:00:00+00:00`:

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "image": {
    "resource_id": "camera-frame-4",
    "digest": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    "source_time": "2026-01-01T00:00:00+00:00",
    "frame_id": "base_link",
    "width_px": 640,
    "height_px": 480,
    "encoding": "jpeg",
    "calibration_id": "camera-cal-1"
  },
  "language": {
    "text": "point to cup",
    "language": "en"
  },
  "robot_state": {
    "source_time": "2026-01-01T00:00:00+00:00",
    "frame_id": "base_link",
    "joint_names": ["joint-1"],
    "position_rad": [0.1],
    "model_version": "robot-v1"
  }
}
```

`language_instruction@v0.2`是独立的带溯源数据类型，包含共享字段以及必需的 `text` 和 `language` 字段；界限同上。

独立的 `language_instruction@v0.2` 数据类型在夹具时间的有效示例如下：

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "text": "point to cup",
  "language": "en"
}
```

<a id="policy-调用载体与时序"></a><a id="调用载体与时序"></a>

### 调用载体与时序

这些类型只接受进程内直接调用；没有已声明的图载体或跨核心路由。输入对象由 `IsolatedNode.input` 校验，`read` 返回最近输出；原生策略夹具通过 `isos_node_v1` C ABI 接收序列化 JSON。调用事件驱动，不固定发布 Hz；`max_rate_hz` 默认 20 Hz，上限 100 Hz，超额调用拒绝。通用默认值为 `deadline_ms=1000`、`max_output_bytes=65536`、`max_input_age_ms=5000`；`frame_id` 未设置时不额外固定帧。每个类型的特有必填值及限制见上述契约。

<a id="direct-predictor"></a><a id="直接调用预测器"></a><a id="doc-sdk-ei-library-direct-call-prediction"></a>

## 直接调用预测器

`ei.cognition.world.predictor@v0.2` 接受 `candidate`：`motion_proposal@v0.2`，输出 `prediction@v0.2`。它是仅供直接单节点调用的确定性影子基线；图校验以 `isolated_node_only` 拒绝实例。

<a id="predictor-预测载荷与行为"></a><a id="预测载荷与行为"></a>

### 预测载荷与行为

`prediction@v0.2` 使用共享溯源字段，另含 `target_id`、有限的 `predicted_value`、`unit:"rad"`、非负 `uncertainty_rad` 和 `shadow_mode:true`。它绝不替代 EOS 实测状态，也不发出执行器命令。`shadow_mode` 默认为 true 且必须保持 true。`max_input_age_ms` 默认 5000（1–60000）；`frame_id` 约束输入坐标系。未知配置、错误类型、过期或未来来源时间、过期提议、非有限值及超过 65,536 字节的载荷均被拒绝。端口声明为可选；直接调用方选择 `candidate` 端口和值。`read` 返回上次预测而不执行工作；`health` 包含代次和源时间；`stop` 关闭输入。

例如，预测器接受以下候选值：

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "proposal_id": "proposal-1",
  "target_id": "arm-1",
  "resource_id": "joint-1",
  "horizon_ms": 100,
  "delta_rad": [0.1],
  "expires_at": "2026-01-01T00:00:02+00:00",
  "model_version": "fixture-v1"
}
```

输出保留相同来源身份的影子预测：

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "target_id": "arm-1",
  "predicted_value": 0.1,
  "unit": "rad",
  "uncertainty_rad": 0.25,
  "shadow_mode": true
}
```

<a id="predictor-predictionv02-结构"></a><a id="predictionv02-结构"></a>

#### `prediction@v0.2` 结构

可执行描述符位于 [`node/node.py` 中的 `DATA_TYPES`](../../../../ei/node/node.py)。共享溯源字段 及以下全部字段均必填；未知字段被拒绝。

| 字段 | JSON 类型 / 单位 | 用途 | 缺省 / 校验 |
| --- | --- | --- | --- |
| `target_id` | 字符串 / — | 预测目标。 | 必填； 1–128 字符。 |
| `predicted_value` | 数值 / 弧度 | 预测值。 | 必填； 必须是有限数值。 |
| `unit` | 字符串 / — | 数值单位。 | 必填； 仅允许 `rad`。 |
| `uncertainty_rad` | 数值 / 弧度 | 预测不确定度。 | 必填； 必须为不小于 0 的有限数值。 |
| `shadow_mode` | 布尔值 / — | 标记非执行预测。 | 必填； 仅允许 `true`。 |

> **提示：** 候选值及预测示例使用固定的[测试夹具](../../../../tests/ei/ei/test_isolated.py)时间。实际调用前更新源时间和过期时间，避免过期输入拒绝。

<a id="predictor-调用载体与时序"></a><a id="调用载体与时序-1"></a>
调用与时序约束见[共同规则](#invocation-carrier-and-timing)。

<a id="direct-memory"></a><a id="直接调用记忆"></a><a id="doc-sdk-ei-library-direct-call-memory"></a>

## 直接调用记忆

| 节点类型 | 输入端口 | 输出类型 | 可用性 |
| --- | --- | --- | --- |
| `ei.mission.memory.remember@v0.2` | `record`：`memory_reference@v0.2` | `memory_reference@v0.2` | 有界的注入式认知存储。 |
| `ei.mission.memory.recall@v0.2` | `query`：`memory_reference@v0.2` | `memory_reference@v0.2` | 有界的注入式认知存储。 |

两个节点都只能直接调用；图校验以 `isolated_node_only` 拒绝实例。它们不发出执行器命令。

<a id="memory-记忆引用载荷与行为"></a><a id="记忆引用载荷与行为"></a>

### 记忆引用载荷与行为

`memory_reference@v0.2` 使用共享溯源字段，另含 `record_id` 和 `policy_id`（各 1–128 字符）及小写 SHA-256 `digest`。查询必须与存储的策略 ID 匹配。此存储属于 EI 认知状态，与 EOS 物理数据集分离。`max_records` 默认 32（1–256）。`max_input_age_ms` 默认 5000（1–60000）；`frame_id` 约束输入坐标系。未知配置、错误类型、过期或未来来源时间及超过 65,536 字节的载荷均被拒绝。`read` 返回上次类型化输出而不执行工作；`health` 包含代次和源时间；`stop` 关闭输入并确认本地静止。

<a id="memory-memoryreferencev02-结构"></a><a id="memory_referencev02-结构"></a>

#### `memory_reference@v0.2` 结构

| 字段 | JSON 类型 / 单位 | 用途 | 缺省 / 校验 |
| --- | --- | --- | --- |
| `record_id` | 字符串 / — | 记录身份。 | 必填； 1–128 字符。 |
| `policy_id` | 字符串 / — | 召回的策略范围。 | 必填； 1–128 characters; 查询时须匹配已存记录。 |
| `digest` | 字符串 / — | 声明的内容 SHA-256。 | 必填； exactly 64 个小写十六进制字符。 |

在[夹具](../../../../tests/ei/ei/test_isolated.py) time `2026-01-01T00:00:00+00:00`, 时，`record` 和匹配的 `query` 均使用：

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "record_id": "m1",
  "policy_id": "public",
  "digest": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

<a id="memory-调用载体与时序"></a><a id="调用载体与时序-2"></a>
调用与时序约束见[共同规则](#invocation-carrier-and-timing)。

<!-- doc-links:start -->
[doc:design.ei]: <../ei_cn.md>
[doc:design.ei.mission.decision]: <decision_cn.md>
[doc:design.ei.mission.memory.design]: <memory_cn.md#doc-design-ei-mission-memory-design>
[doc:design.ei.mission.missions]: <mission-queue_cn.md>
[doc:design.ei.runtime.bridge.cpu-owner-data-lane]: <bridge_cn.md#doc-design-ei-runtime-bridge-cpu-owner-data-lane>
[doc:design.ei.runtime.runtime.local-clock-foundation]: <supervision_cn.md#doc-design-ei-runtime-runtime-local-clock-foundation>
[doc:ei.examples.libraryusagepy]: <../../../../ei/examples/README_cn.md#doc-ei-examples-libraryusagepy>
[doc:interfaces.server.eos.eos-grpc-and-owner-ipc]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-grpc-and-owner-ipc>
[doc:nodes.ei]: <../../../architecture_cn.md#doc-specs-nodes-ei>
[doc:sdk.ei.authoring]: <node-sdk_cn.md>
[doc:sdk.ei.authoring.node-authoring]: <node-sdk_cn.md#doc-sdk-ei-authoring-node-authoring>
[doc:sdk.ei.library:en]: <../../../../docs/specs/core/ei/library.md>
[doc:sdk.eos.pools]: <../eos/pool-sdk_cn.md>
[doc:sdk.foundation]: <../../../api/node/foundation_cn.md>
[doc:sdk.infra]: <../../../api/node/infra_cn.md>
[doc:sdk.native]: <../../../api/node/native_cn.md>
[doc:sdk.node]: <../../../api_cn.md#doc-api-nodes>
[doc:types]: <../../../api_cn.md#doc-api-datatypes>
[doc:types.cognition]: <../../../api/type/cognition_cn.md>
<!-- doc-links:end -->
