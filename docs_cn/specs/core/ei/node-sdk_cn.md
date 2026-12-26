# EI 节点编写与发现

[English][doc:sdk.ei.authoring:en] | [上下文、推理与任务执行][doc:design.ei] > EI 节点编写与发现

<a id="doc-sdk-ei-authoring-node-authoring"></a><a id="node-authoring"></a>

使用 `ei.lib.node` 在一个文件中定义 Python 节点。把设置与带装饰器的 `Node` 类放在一起。已有共享数据类型能表达端口载荷时，直接绑定该类型；仅在需要不同的传输契约时才定义新的载荷模型。在 `setup()` 中声明端口和回调，通过生命周期钩子管理运行时资源。SDK 将声明编译为节点 IDL，并负责发现和构建，因此无需单独的 `NODES` 元组、目录构建器或运行时工厂字符串。随附内置节点均使用此编译器，受限和仅供直接调用的条目仍保留执行限制。

这是已实现、随源码版本演进的 Python SDK，不是独立稳定的二进制 ABI 或部署能力。本地启动的节点拥有自身资源，但不会执行 IsOS Apply，也不获得 EOS 执行器权限。独立分发仍遵循[软件包][doc:sdk.package]和[节点][doc:sdk.node]契约。

EI Build 从 EOS 线协议源码生成 Python Protobuf 绑定，写入 `data/generated/contracts/ei/python/`。源码运行读取已准备的绑定，构建出的平台 wheel 包含这些绑定，在检出目录不可见时也能导入。

声明和组合所需的 SDK 类型由 `ei.lib.node` 提供。`Node` 是编写节点的基类，`NodeLifecycle` 是宿主调用输入、就绪检查和 Stop 的协议。`Emit`、`NodeContext` 和 `Runtime` 也从同一入口导入。

1. [运行并检查单文件示例](#运行并检查一个文件)。
2. [声明节点](#最小编写结构)，并选择运行宿主。
3. [在该宿主边界验证行为和 Stop](#完成检查)。

<a id="运行并检查一个文件"></a><a id="运行并检查一个文件-1"></a>

## 运行并检查一个文件

使用[贡献指南][doc:contributing.verify-the-changed-boundary]所述的 Python 3.10–3.14 环境。先将[示例 README][doc:ei.examples.singlefilepy] 中完整 `single_file.py` 代码块复制到忽略目录 `data/test/sdk-examples/single_file.py`，再从仓库根目录运行：

```sh
PYTHONPATH=. ei/.venv/bin/python data/test/sdk-examples/single_file.py
PYTHONPATH=.:data/test/sdk-examples ei/.venv/bin/python -m ei.lib.node inspect single_file
PYTHONPATH=.:data/test/sdk-examples ei/.venv/bin/python -m ei.lib.node export single_file --output data/test/sdk-single-file/export
```

单文件示例是可运行的起点。[上下文示例][doc:ei.examples.contextchainpy]还读取现有 demo 的部件/编译器声明及原样 section 连接，提供带来源的合成状态、显式编译模型请求，并停止本地节点。两者都不执行推理、不连接 EOS、不创建保存图。基础库示例分别演示有界 HTTP、时钟和诊断。

`inspect` 导入明确选择的可信模块，打印确定性元数据，不调用 `on_start`。模块导入和声明仍执行 Python，所以不得在其中进行 I/O。`export` 将可审阅的目录、设置 schema、节点配置、内联载荷 schema 和带哈希清单写入指定本地目录，绝不写入根 `contract/`。重复相同导出不修改文件；已存在 SDK 管理导出有变化时，需要审阅后使用 `--update`。非托管文件和带符号链接的输出路径会被拒绝。导出不安装或发布软件包、不注册图实例，也不发布共享契约。

使用已安装的 IsOS 发行包和 已选定的 CPython 3.10–3.14 解释器，生成独立打包的 EI 工作进程模板。从源码运行 IsOS 时，请先在同一检出目录准备 EI 环境。

```sh
isos pkg new example/echo --interface ei.owner.stage.v1
isos pkg build --source echo --output echo/dist
```

每个目标记录模块名。构建通过 EI SDK 启动器加载源码根目录的 `<target>.py`，导出一个经装饰器声明的节点，并生成含已验证发行清单的主机归档。默认源码清单可以在已准备 SDK 的构建主机之间移动。每项自定义设置都需要非空描述。包内工作进程公开作者设置，并使用 SDK 的默认执行配置。

若要选择独立的开发环境，可在生成模板时传入 `--sdk-source /absolute/ei-env/bin/python`，也可将目标的 `python` 字段设为该解释器的绝对路径。解释器应已安装 EI SDK，或能在作者的开发环境中加载该 SDK。显式路径保留在源码清单。部署时，选定的 EI 所属方通过[软件包工作进程接口][doc:sdk.ei.worker.package-contributed-ei-nodes]使用自己的运行环境。

<a id="最小编写结构"></a><a id="最小编写结构-1"></a>

## 最小编写结构

```python
from ei.lib.node import Field, Node, Payload, Settings, Setup, node, start

class Config(Settings):
  gain: float = Field(default=2.0, ge=0.0, le=10.0)

class Reading(Payload):
  value: float

@node("ei.cognition.example.scale@v0.2")
class Scale(Node[Config]):
  def setup(self, setup: Setup) -> None:
    self.result = setup.output("result", Reading)
    setup.input("reading", Reading, self.receive)

  def receive(self, value: Reading) -> None:
    self.result.publish(Reading(value=value.value * self.settings.gain))

runtime = start(Scale, settings={"gain": 3.0}, emit=print)
try:
  runtime.input({"port": "reading", "payload": {"value": 0.5}})
finally:
  runtime.stop()
```

`Node[Config]` 选择设置模型；显式写成 `@node(..., settings=Config)` 也等价。不要定义 `__init__`，运行时资源在 `on_start` 中初始化。`start()` 返回已启动的运行时，按上例使用 `try/finally`。预备态 `Runtime(...)` 也支持 `with runtime:`，进入时启动、退出时停止。

运行时注入已验证的 `settings`、`context`（`instance`、`run_id`、`revision`）、`clock` 和 `logger`。发现阶段不能访问设置/上下文/时间或发布。`setup()` 在发现和运行时构造阶段必须产生相同静态声明；结构变化会拒绝。源时间戳保持源语义，本机单调时钟测量不等于 EOS 时钟转换。

**节点诊断。** 使用 `self.logger.info("node_calibrated", samples=16)`、`debug`、`warning` 或 `error` 记录简短运行状态。`bind` 可添加标量上下文。托管 EI 所属服务为记录标注运行与节点路径，并写入轮转诊断文件。使用简短的小写事件代码和标量字段，避免记录输入、输出、模型服务文本以及凭据。运行时记录启动、就绪、回调拒绝或故障、恢复和 Stop，合并短时间内重复出现的可恢复回调告警。

**可恢复操作。** 输入处理器抛出 `Reject` 后，节点保持可用，可处理新的输入。后台任务仅在可安全重试时抛出 `Retry`。SDK 依次等待 100、200、400 毫秒，最多重试三次。Stop 或取消任务可中断等待。重试用尽或发生意外异常时，节点进入失败状态。输入和发布回调发生拒绝或交付结果不确定时，运行时不会回放该回调。

<a id="公共编写-api"></a><a id="公共编写-api-1"></a>

## 公共编写 API

| API | 已实现行为 |
| --- | --- |
| `Settings`、`Field` | 严格 Pydantic 设置及普通字段约束/默认值；设置准入与生成元数据共用同一模型。不支持的目录设置形状会拒绝。 |
| `Payload` | 严格类型化 JSON 对象载荷；接收回调得到已验证模型，发布前验证并编码，再调用 owner。 |
| `@payload(id, max_bytes=65536)` | 可选的本地载荷显式身份及编码字节上限；不指定时按 Python 模块和类派生身份。 |
| `shared_payload(id)` | 复用根 `contract/` 中精确 canonical 描述符，回调接收验证后的字典；不能用本地模型重定义 canonical 身份。 |
| `@node(id, settings=None, documentation=None, stop_timeout=3, task_limit=4, ...)` | 编译类声明，省略设置模型时从 `Node[Config]` 推断。身份决定层/组位置；Stop 超时是有界协作截止时间，可写秒数或数值设置字段名；任务上限约束同时存在的自有任务。可用性选项见下文。 |
| `setup.input(name, model_or_codec, handler, ...)` | 声明接收一个类型化值的同步绑定方法；未绑定独立输入默认直接交付；图绑定输入使用 FIFO 准入，其他端口选项见下文。 |
| `setup.output(name, model_or_codec, ...)` | 返回 `Publisher`，调用 `.publish(value)` 或直接调用发布句柄。Setup 阶段和 Stop 后发布会拒绝。 |
| `setup.endpoint(name, role, input, output, handler, *, feedback=None)` | 将服务或动作处理器绑定到已声明的输入和结果端口。动作还可指定反馈输出端口。 |
| `setup.timer(name, hz=..., callback=self.method)` | 声明零参数同步回调，通过节点有界串行 worker 调度。 |
| `setup.route(output, target_type, input)` | 从已声明输出的载荷、契约和载体建立精确出站路由；跨 owner 使用 `unix_socket`，同 owner 使用 `in_process`，仍受已有 owner 准入约束；普通兼容 EI 本地 SDK 发布无需精确路由。 |
| `setup.ingress(input, source_type, output)` | 按图可连接输入的载荷、契约和载体声明精确入站路由，沿用相同 owner/载体规则。 |
| `setup.owner_input(name, model_or_codec, handler)` | 声明 owner 注入输入，不出现在图目录中，不能作为手写边目标。 |
| `start(Class, settings=..., emit=..., run_id=..., revision=..., clock=...)` | 启动本地拥有的实例并返回运行时，不建立部署权限。 |
| `runtime.input`、`ready`、`stop` | 既有 owner 生命周期边界；输入使用 `{port,payload}`。`failure`、`statistics` 提供故障及有界工作诊断。 |

端口选项包括 `delivery="direct"|"queue"|"latest"`、`capacity=1`、`required`、`cardinality="one"|"many"`、`data_class`、`description`、`transport="in_process"|"unix_socket"`、`owner_only=False` 和显式 `contract`。`owner_only=True` 保留目录输入，但禁止手写图连接；`setup.owner_input()` 还从目录隐藏 owner 注入端口。这些声明不认证任意直接调用者。Unix 传输元数据仅发布既有桥接声明，不实现新载体。Direct 回调同步执行，与排队/定时回调串行；慢回调会延迟该节点。Queue 容量约束该输入的待处理值，满队列拒绝。Latest 替换同一输入已等待的值，不取消当前活动回调。Timer 合并待处理通知，不累计错过的 tick。这些直接调用队列策略不改变导出的图载体，也不建立跨 owner 路由。图绑定交付使用下文独立的 FIFO 准入设置。

内联载荷适用于私有或独立打包的值。新增或修改公共复用身份时，先遵循根[契约治理][doc:contracts]，再用 `shared_payload` 引用。SDK 在 setup 生命周期准备可复用验证器，不在数据处理时重写公共 schema 目录。

装饰器支持 `graph_error=None`、`availability=None`、`package_required=None` 和 `implementation="external"`。非空 `graph_error` 生成没有运行时工厂的声明，图准入、owner 构造及本地 `start()` 均以该代码拒绝。可用性与软件包标志只描述已有准入门，不提供缺失模型。`implementation="built_in"` 保留直接库目录元数据，必须显式设置图拒绝码。七个受限随包条目使用这些选项，不启用图执行。字符串 `stop_timeout` 必须命名数值设置字段，验证后的有效超时必须有限、大于零且不超过 60 秒。

**服务与动作处理器。** EI owner 将每个获准的操作作为受监督的 SDK 任务运行。同步绑定方法 `handler(self, value, context)` 返回类型化结果。SDK 按端口编解码器验证输入、结果及可选的 `context.feedback(sample)`。处理器与其他任务和回调共享节点状态，并发写入需要同步。使用 `context.deadline` 作为主机单调时钟截止时间。处理取消时，检查 `context.cancel`，完成清理后抛出 `ei.lib.node.Cancelled`。Stop 触发同一取消标记，并在已配置的 Stop 时限内等待自有任务结束。

每个节点在一次运行中最多保留 1,024 个操作 ID。以相同端点、载荷和截止时长重复提交可取得已保留的操作，冲突的 ID 复用会被拒绝。最多可同时运行 16 个操作，实际并发还受节点有效任务上限约束。在保存的实例中配置 `debug_endpoints` 并 Apply 后，才可调试服务或动作。Owner 按就绪节点报告当前可执行的操作。原生宿主与同步外部 worker v1 无法执行这些处理器。端点声明和操作语义见共享节点接口。

## 声明私有设置

从 `ei.lib.node` 导入 `PrivateSettings` 编写支持[私有配置][doc:sdk.node.private-settings]的设置模型。可用 `Field(json_schema_extra={"private": True})` 标记适用的标量字段；秘密字段同时标记 `private` 和 `secret`。使用 Pydantic 的 `SecretStr` 等秘密类型可减少处理有效值时意外显示的可能性。

```python
from ei.lib.node import PrivateSettings
from pydantic import Field, SecretStr


class ServiceSettings(PrivateSettings):
  endpoint: str = Field(
    default="http://127.0.0.1:8080",
    json_schema_extra={"private": True},
  )
  token: SecretStr | None = Field(
    default=None,
    json_schema_extra={"private": True, "secret": True},
  )
```

SDK 将注解编译到节点设置目录。图校验检查选择器与声明的公开设置；Runtime 在回调前解析所选私有配置一次，并验证完整的有效模型，包括通常的跨字段校验器。通过 `self.settings` 读取有效字段，原始图选择保留在运行上下文。不要将私有值写入配置检查、诊断或编写产物，不得发布秘密值。声明的输出契约可按需要携带非秘密有效值。配置解析或有效值校验失败时以有界诊断拒绝启动。[私有配置契约][doc:sdk.node.private-settings]定义存储与文件限制。

<a id="execution-settings"></a><a id="图连接与执行设置"></a><a id="doc-sdk-ei-authoring-graph-connections-and-execution-settings"></a>

## 图连接与执行设置

**已应用图与归属方资源。** 在托管运行中，内置节点通过 `NodeContext.path` 取得当前 EI 实例路径。向 `NodeContext.inputs_for(path)` 传入 EI 实例路径即可查看其已应用的输入绑定，供节点验证连线。发布经过已声明的端口和归属方准入。直接调用节点的宿主可以省略拓扑信息。

要使用已有的归属方资源，在节点的 `owner_dependencies` 中声明依赖标识。归属方通过 `NodeContext.resource_paths` 提供可用路径，先按依赖标识、再按路径名称索引。对于 `mission_memory_v1`，`config_file` 指向已配置的 Mission 文件；有部署数据目录时，`data_dir` 指向该目录。节点在启动时检查所需路径。

**归属方回调。** 受信任的内置节点声明可通过类属性 `owner_handlers` 提供回调。EI 为固定的文本输入、模型监视、激活和结果操作，以及激活端点选择调用这些回调。发现机制会拒绝重复的操作名及不可调用的处理器。归属方仍负责路由与准入检查。只有随产品提供的本地 Python 内置声明可以提供这类回调。

新增 Mission 节点时，可在节点模块中声明依赖和端口，并通过 `event_codec()` 复用共享的 `mission_event@v0.1` 数据类型。每个端口仍须声明对端需要匹配的协议。例如 Skill 的查询、请求和上下文端口使用同一数据类型，各有对应协议。

EI 本地 SDK `in_process` 事件端点可直接在图中连接兼容端口，无需声明 `setup.route()` 或 `setup.ingress()`。两端类型均声明 `publication_router_v1`，仍要求精确载荷、协议、投递及载体兼容。已支持的旧路径／跨核心边界仍需显式路由。载荷与节点版本相互独立：节点 ID 中 `@v0.2` 是当前节点契约身份，不是软件包发行版或载荷版本。

一个输出向全部已连接输入广播相同逻辑值，消费者各自获得隔离值。声明 `cardinality="many"`（SDK 输入默认值）的一个输入把所有连接生产者合并到一个有界 FIFO 队列；可显式选择 `one` 限制连接数。回调只接收载荷；应用需要来源时应在载荷中声明。[共享连接契约][doc:sdk.node.graph-edges]拥有顺序、部分扇出及准入语义。通用 FIFO 路径在 Apply 时拒绝非零连接优先级及交付限速请求，期望最小速率仍为建议值。

每个 SDK 设置模型包含保留的 `execution: ExecutionSettings`，作者使用其他 Pydantic 模型时也会补充。用户可为每个节点实例配置这些值，节点代码不应硬编码运行预算。任务／Stop 可选覆盖项省略或为 null 时保留已有装饰器声明。Python 构造时从 `ei.lib.node` 导入 `ExecutionSettings` 和 `InputExecutionSettings`。覆盖项只能引用已声明的输入。

| 设置 | 类型／单位 | 默认值及校验 |
| --- | --- | --- |
| `execution.queue_capacity` | integer／每输入待处理值数 | `64`；1–4096。该输入所有生产者共享，不包含活动回调；也限制来源实例暂存的启动发布数量。 |
| `execution.queue_bytes` | integer／每输入编码 JSON 字节 | `4194304`（4 MiB）；1–1073741824。限制待处理载荷字节总和及来源实例暂存的启动发布字节；单值超过上限立即拒绝。 |
| `execution.publish_timeout_s` | number／秒 | `5.0`；有限、大于零且不超过 60。来源实例的图发布准入截止时间。 |
| `execution.task_limit` | integer 或 null／同时存在的自有任务数 | `null` 保留装饰器的 `task_limit`（默认 4）；数值在 1–64 内覆盖它。 |
| `execution.stop_timeout_s` | number 或 null／秒 | `null` 保留装饰器的 `stop_timeout` 或其指定设置字段（默认 3 秒）；有限、大于零且不超过 60 的数值覆盖它。 |
| `execution.inputs` | object／输入名覆盖项 | `{}`。各已声明输入可用上述范围覆盖 `capacity`、`max_bytes`；缺省／null 字段继承节点默认值。未知输入名拒绝。 |

例如，以下实例设置增大 `reading` 全部生产者共享的队列，并调整来源发布截止时间：

```json
{
  "gain": 3.0,
  "execution": {
    "queue_capacity": 64,
    "queue_bytes": 4194304,
    "publish_timeout_s": 2.0,
    "inputs": {
      "reading": {
        "capacity": 128,
        "max_bytes": 8388608
      }
    }
  }
}
```

图交付通过 owner 绑定调用 `Runtime.admit()`，队列准入与处理器执行分开。满队列使用有界反压，不静默丢弃；取消、失败及 Stop 会中断等待中的发布。发布成功仅确认全部已连接输入队列接受，不表示回调已完成。后续消费者失败不撤销先前准入，运行时也不重发已准入消费者。不要自动重试结果不确定的扇出。

节点可声明静态方法 `validate_input_binding(settings, port, sources)`。EI Setup 在校验设置并规范化来源后，对每个已声明绑定的输入调用它，此时尚未启动运行时。参数包含带默认值的生效设置和来源绑定列表。校验方法应无副作用，抛出 `ValueError` 时 Setup 会在对应输入路径报告拒绝。节点代码可通过 SDK 函数 `input_sources(binding)` 解析同一种输入绑定。

owner 通过 `Runtime.bind_input()` 编译输入绑定后，即使显式 `Runtime.input()` 调用该输入，也使用 FIFO 准入。只有未绑定的独立输入保留 direct/queue/latest 行为。其 `setup.input(..., delivery=..., capacity=...)` 选项不替代图执行设置。图绑定始终使用 FIFO 准入路径，包括直接调用策略为 `direct` 或 `latest` 的端口。EI 不建立第二份硬件状态池：EOS 仍拥有观测池，这些队列只交付已准入节点消息。

<a id="生命周期拒绝与自有工作"></a><a id="生命周期拒绝与自有工作-1"></a><a id="节点的两个生命周期"></a>

## 生命周期、拒绝与自有工作

`on_start()` 打开自有资源。输入和定时回调是同步的；协程处理器和异步回调返回值会拒绝。长时间工作使用 `self.spawn("name", callback)`，并受并发上限约束；回调接收 `threading.Event`，必须配合取消。返回的任务句柄提供 `cancel()` 和 `finished`；重复使用活动名称或超出 `task_limit` 会拒绝。任务错误受到监督，并使 readiness 为 false。Spawn 任务与节点回调并发执行，作者必须同步共享的可变领域状态。

对于可恢复的领域输入拒绝，例如重放序号或缺少前置条件，抛出 `Reject`。Direct 交付向调用者抛出，queued 交付记录拒绝后继续后续工作。启动阶段 `Reject` 为致命故障；其他回调异常记录失败、取消自有工作并关闭 readiness。进入回调前的 schema 拒绝不执行处理器。诊断记录故障类型，不记录可能携带任意载荷的异常文本。

`stop()` 先关闭新输入/发布准入，取消待处理工作并发出任务取消信号；调用 `on_stop()` 中断自有 I/O，随后在 Stop 截止时间内等待活动回调、任务和 scheduler/worker 线程静止。工作或 Stop 钩子仍阻塞时，Stop 抛出未确认结果；不会强制杀死 Python 线程。`on_stop()` 必须安全处理部分启动。成功 Stop 可重复调用，不证明远端模型或物理执行器已停止。

<a id="可信内置节点与包-worker"></a><a id="可信内置节点与包-worker-1"></a>

## 可信内置节点与包 worker

随 EI 发布的简单节点将声明和算法放在同一个 `ei/node/<layer>/<group>/<node>.py` 文件中。复杂节点在 `<node>/__init__.py` 中声明接口，并将实现模块放在 `<node>/` 目录中。组内复用放在 `<group>/<group>.py`，层内复用放在 `<layer>/<layer>.py`。发现递归按确定顺序导入已安装的可信 `ei.node` 包，将装饰类编译为面向 owner 的 `NodeDefinition` 清单，这是随包内置节点唯一的声明来源。按需要新增所属中英文节点文档、测试及 demo 绑定，不需要中央工厂条件分支或手写描述符元组。导入和 `setup()` 不得打开 socket、加载模型或启动工作。已安装可信模块不是任意环境路径插件，也不支持运行时热插拔。

独立分发的直接同步节点，可以在显式软件包入口运行：

```sh
PYTHONPATH=.:data/test/sdk-examples ei/.venv/bin/python -m ei.lib.node worker single_file --node ei.cognition.context.sdk_example@v0.2
```

Owner 提供私有 worker socket 和运行身份。此命令实现现有[外部节点生命周期][doc:sdk.ei.worker.package-contributed-ei-nodes]，不引入新传输。当前 worker 协议在每次输入响应中返回输出，没有异步推送，因此 worker 模式拒绝 timer、queue/latest 交付、仅 owner 输入（包括隐藏注入）和后台 `spawn`。仅 owner 图准入是本地 owner 功能，包 worker 目录无法保留此限制。不可用声明在打开 worker socket 前拒绝。启动保持同步，不发送未经请求的启动输出。内置/本地运行时支持这些有界功能；包 worker 的交付范围较窄。软件包验证、精确端口声明和 IsOS 准入仍与元数据导出分开。

完整 EOS 硬件→EI 内置上下文→模型→Mission→Bridge→EOS 闭环仍未完成。本地 SDK 示例不填补已知的载体和内置 ingress/egress 缺口。已实现路径与可用性以[当前 demo 指南][doc:ei.first-use]、[运行时桥接指南][doc:design.ei.runtime.bridge]和所属[节点参考][doc:nodes.ei]为准。

<a id="完成检查"></a><a id="完成检查-1"></a><a id="definitions-编写与完成流程"></a><a id="编写与完成流程"></a>

## 完成检查

在目标宿主边界验证类型化成功、畸形/过大输入、可恢复拒绝、依赖不可用、回调故障、有界过载、任务/定时取消及 Stop。`tests/ei/ei/test_sdk_runtime.py` 测试本地运行时；worker 和 owner 集成需要各自真实边界证据。运行[贡献指南][doc:contributing]对应检查，然后执行 `ei/.venv/bin/python scripts/format.py --scope ei` 及其 `--check` 形式。生成表格/导航来自编译元数据，不手改生成块。

未显式指定时，端口契约由载荷身份和版本派生，因此同类型的不同名称端口能够匹配。已有内置契约保留其明确声明。[运行时设计][doc:design.ei.runtime.sdk] 说明发现、并发和所有者围栏。

成功清理不会重复执行。后续显式 Stop 会重试已完成但失败的 `on_stop()` 钩子；清理必须能容忍已部分释放的资源。

<a id="doc-sdk-ei-authoring-ei-and-eos-authoring-shape"></a><a id="ei-与-eos-的编写形式"></a>
**EI 与 EOS 的编写形式：**

EI 与 [EOS][doc:sdk.eos] 共享相同的编写边界：一个叶子文件声明类型化设置、载荷、端口和行为，共享 SDK 基础设施编译元数据、验证值并托管生命周期回调。新增内置 EI 节点时，在 `ei/node/<layer>/<group>/<node>.py` 添加装饰后的类。新 Python 层或组还需要普通包 `__init__.py` 文件，并将其保持为显式导出面，无需修改中央目录或工厂。共享公开载荷还需遵循根目录 `contract/` 的定义治理；私有辅助文件放在节点旁。

运行时能力仍有区别：EI 图发布使用有界 FIFO 准入、定时器与协作任务；EOS 所有者 SDK 回调同步执行，并使用已准入的原生投递路径。复用载荷或端口名称不会增加跨所有者路由、池绑定或硬件权限。复制声明前应先选择所有者及受支持载体。

[IsOS SDK][doc:sdk.isos] 遵循相同叶文件形式。IsOS 与 EOS 共享 Rust 节点基础设施；IsOS 服务器通过已准入事件调用编译后的 UI 节点。

<a id="doc-sdk-ei-authoring-compiled-definitions"></a><a id="compiled-definitions"></a>

这是已实现的 EI 随包内置节点 Python 接口。一个 `NodeDefinition` 提供身份、位置、目录、设置校验、可用性、精确路由/结构声明与延迟运行时构造。公开类型 ID 和图格式与此源码级 Python 接口独立演进。已验证贡献包继续使用既有清单和 ABI/worker 契约；任意目录新增文件不会自动注册可执行代码。

文件结构、可运行的 demo 节点组合、库用法和新增节点步骤见[编写实践](#node-authoring)。本页拥有描述符字段和生命周期接口参考。

<a id="definitions-描述符发现"></a><a id="描述符发现"></a>

## 描述符发现

System 发现返回按类型 ID 排序、缓存且只读的统一映射。

发现阶段拒绝重复/无效 ID、目录身份或位置不符、图可用节点缺少工厂、工厂引用无效及未声明的获准输入名。缺少实现必须通过明确图拒绝码表达，不能静默跳过。这些失败阻止发布不完整内置清单。

<a id="definitions-nodedefinition"></a><a id="nodedefinition"></a>

## NodeDefinition

`ei.lib.node.types.NodeDefinition` 是 frozen 兼容描述符。SDK 作者通常通过编译声明得到它；下表说明其面向 owner 的编译结果。`ei.core.system.builtins.definitions()` 返回已校验映射，`claims()` 返回精确路由和负载声明的独立副本。`node_registry.load_registry(packages)` 仅与 IsOS 提供的已验证包存储合并，并拒绝身份冲突。

| 字段 | 类型 | 含义 / 默认 |
| --- | --- | --- |
| `id` | string | 必填精确 `ei.<layer>.<group>.<name>@v0.2`，由它派生位置。 |
| `catalog_factory` | callable `(id, layer, group) -> dict` | 必填纯元数据构造器，返回既有 owner stage 描述。 |
| `runtime_factory` | string 或 null | 编译后图可用节点必填可信 `ei.lib.node.runtime:factory`，仅构造时导入；不可用/仅直接调用节点可为 null。 |
| `documentation` | string | 必填所属文档相对 `docs/api/node/built-ins/ei/` 的路径，供生成目录链接。 |
| `settings_model` | Pydantic 模型类或 null | 旧式 null 要求设置为 `{}`。编译后的 SDK 节点始终有包含保留 `execution` 设置的模型；从 JSON Schema 发布字段／默认／边界，并通过相同模型校验有效运行时设置。 |
| `graph_error` | string 或 null | 默认 null 表示图可用；否则是精确拒绝码，构造同样拒绝。 |
| `graph_inputs` | frozen set 或 null | 默认 null 表示目录输入名；集合可排除 owner 注入端口，但不授权边。 |
| `bridge` | boolean | 默认 false；仅已实现桥接才发布现有 Unix adapter 声明。 |
| `routes` | tuple of objects | 默认空；精确旧路径／跨核心 `port_routes`。SDK 本地发布连接通过声明的 `publication_router_v1` 能力及端点兼容性准入，无需逐对路由；其他宿主保留精确路由准入。 |
| `data_types` | tuple of objects | 默认空；共享负载描述，同 ID 冲突结构拒绝。 |

SDK 编译器从 `@node`、Pydantic 模型和 `Setup` 声明生成节点 IDL 元数据。设置模型支持 string、integer、number、boolean、array、object 及可选 nullable scalar；不支持的结构明确拒绝。默认值、必需标志、数值边界、描述及可选 `unit` schema 注解从同一模型派生，专用校验保留在模型 validators 中。新增描述符不需要修改中央位置字典、setup 条件分支或 owner 工厂分支。

<a id="definitions-运行时工厂与生命周期"></a><a id="运行时工厂与生命周期"></a>

## 运行时工厂与生命周期

工厂接受 `(context: NodeContext, emit: Emit)` 并返回 `Node`。`NodeContext` 携带已校验并补默认设置的图实例、精确 `run_id` 和 `revision`；`Emit` 接受既有 `{port,payload}` 对象。`Node` 协议要求 `input(dict) -> None`、`ready() -> bool`、`stop() -> None`。`create(definition, context, emit)` 拒绝不可用定义、校验设置、导入选定工厂并验证生命周期方法。SDK 适配器先构造预备态 `Runtime`；owner 安装全部本地绑定后再启动 SDK 生命周期并检查 readiness。普通 `create()` 默认启动 SDK 运行时，owner 使用显式预备路径。全部可执行内置节点使用 SDK 运行时工厂；可复用领域服务保留各自的直接库接口。

构造在返回前失败时必须清理已获取资源。返回的节点即使就绪失败也必须支持 Stop；[生命周期规则](#生命周期拒绝与自有工作)定义取消与静止要求。只能通过 owner 回调发布已校验、有界且归属当前运行的输出。

<a id="definitions-当前发现清单"></a><a id="当前发现清单"></a>

## 当前发现清单

<!-- ei-builtins:start -->

| 类型 | 层 / 组 | 图执行 |
| --- | --- | --- |
| [ei.cognition.context.compiler@v0.2](../../node/ei/cognition/context_cn.md) | cognition/context | 可用 |
| ei.cognition.context.environment@v0.2 | cognition/context | 可用 |
| ei.cognition.context.observations@v0.2 | cognition/context | 可用 |
| ei.cognition.context.part@v0.2 | cognition/context | 可用 |
| [ei.cognition.input.arm_status@v0.2](../../node/ei/cognition/input_cn.md) | cognition/input | 可用 |
| [ei.cognition.link.gateway@v0.2](../../node/ei/cognition/link_cn.md) | cognition/link | 可用 |
| [ei.cognition.model.anthropic@v0.2](../../node/ei/cognition/model_cn.md) | cognition/model | 可用 |
| ei.cognition.model.infer@v0.2 | cognition/model | 可用 |
| ei.cognition.model.llama@v0.2 | cognition/model | 可用 |
| ei.cognition.model.openai@v0.2 | cognition/model | 可用 |
| [ei.cognition.monitor.arm_status@v0.2](../../node/ei/cognition/monitor_cn.md) | cognition/monitor | 可用 |
| ei.cognition.monitor.health@v0.2 | cognition/monitor | 可用 |
| [ei.cognition.output.translator@v0.2](../../node/ei/cognition/output_cn.md) | cognition/output | 可用 |
| [ei.cognition.policy.system1_native@v0.2](../../node/ei/cognition/policy_cn.md) | cognition/policy | isolated_node_only |
| ei.cognition.policy.system1_python@v0.2 | cognition/policy | isolated_node_only |
| ei.cognition.policy.vla@v0.2 | cognition/policy | isolated_node_only |
| [ei.cognition.world.predictor@v0.2](../../node/ei/cognition/world_cn.md) | cognition/world | isolated_node_only |
| [ei.mission.command.execute@v0.2](../../node/ei/mission/command_cn.md) | mission/command | 可用 |
| [ei.mission.decision.mission@v0.2](../../node/ei/mission/decision_cn.md) | mission/decision | 可用 |
| [ei.mission.memory.history@v0.2](../../node/ei/mission/memory_cn.md) | mission/memory | 可用 |
| ei.mission.memory.skill@v0.2 | mission/memory | 可用 |
| [ei.mission.plan.plan@v0.2](../../node/ei/mission/queue_cn.md) | mission/plan | 可用 |
| [ei.system.transfer.model_monitor@v0.2](../../node/ei/system/transfer_cn.md) | system/transfer | 可用 |
| [ei.system.transfer.trigger@v0.2](../../node/ei/system/transfer/trigger_cn.md) | system/transfer | 可用 |

<!-- ei-builtins:end -->

自动生成清单区分图可用性与模型/后端健康。规划器和直接调用节点保留既有明确准入门，发现不会启用尚未实现能力。

<a id="有状态反馈输入"></a>

## 有状态反馈输入

`setup.input(..., feedback=True)` 声明可复用状态锁存器，不创建新的传输类型。它要求排队的进程内投递，并在 SDK 目录发布 `stateful_feedback_v1:<input>` 能力。载荷类型、契约和数据类别保持不变，因此兼容文本端口仍可互连。所有者仅从依赖环检查排除已声明的锁存边，普通循环仍被拒绝。

反馈回调可更新有界状态、唤醒已有受监督任务；SDK 拒绝在该回调栈上发布输出。独立任务依据有界迭代、截止时间和 Stop 决定何时消费状态，锁存器本身不自动重试或调度。投递沿用可见的执行队列容量、字节预算和发布期限。Stop 隔离后续输入并唤醒阻塞发布者。

SDK 输出如需由图连接直接驱动跨所有者投递，使用 `setup.route(output, target_type, input, owner_delivery=True)`。输出必须采用 `unix_socket`；SDK 发布 `owner_bridge_output_v1:<output>`，EI 所有者通过有运行围栏的 EOS 输入通道投递已准入发布。此显式选项同样支持内置 SDK 节点，旧激活链仍保留原有所有者投递路径。声明能力不绕过图路由资格、运行身份、EOS 入口验证或 Dispatcher 准入。

<a id="选择执行边界"></a>
**兼容性。** SDK 是当前 Python 源码级接口；EI 没有单独发行的 Rust SDK，内部领域库不承诺跨源码版本兼容。

<!-- doc-links:start -->
[doc:contracts]: <../../../api/type/descriptors_cn.md#doc-contract-sources>
[doc:contributing]: <../../../contributing_cn.md>
[doc:contributing.verify-the-changed-boundary]: <../../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei]: <../ei_cn.md>
[doc:design.ei.runtime.bridge]: <bridge_cn.md>
[doc:design.ei.runtime.sdk]: <node-host_cn.md>
[doc:ei.examples.contextchainpy]: <../../../../ei/examples/README_cn.md#doc-ei-examples-contextchainpy>
[doc:ei.examples.singlefilepy]: <../../../../ei/examples/README_cn.md#doc-ei-examples-singlefilepy>
[doc:ei.first-use]: <../../../start/ei_cn.md>
[doc:nodes.ei]: <../../../architecture_cn.md#doc-specs-nodes-ei>
[doc:sdk.ei.authoring:en]: <../../../../docs/specs/core/ei/node-sdk.md>
[doc:sdk.ei.worker.package-contributed-ei-nodes]: <worker_cn.md#doc-sdk-ei-worker-package-contributed-ei-nodes>
[doc:sdk.eos]: <../eos/node-sdk_cn.md>
[doc:sdk.isos]: <../isos/node-sdk_cn.md>
[doc:sdk.node]: <../../../api_cn.md#doc-api-nodes>
[doc:sdk.node.graph-edges]: <../../../api/node/data-and-connections_cn.md#doc-sdk-node-graph-edges>
[doc:sdk.node.private-settings]: <../../../api/node/declaration_cn.md#doc-sdk-node-private-settings>
[doc:sdk.package]: <../../../api_cn.md#doc-api-packages>
<!-- doc-links:end -->
