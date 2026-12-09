<a id="ei-运行时设计"></a>

# 任务运行时的监督与恢复

[English][doc:design.ei.runtime.runtime:en]

## EGI Agent 术语

**EGI** 是 **Embodied General Intelligence**（具身通用智能）的缩写：**EGI Agent** 是本仓库中的 EI 运行时，负责协调已配置模型、感知、上下文、规划、记忆、任务、原语执行和恢复。

```mermaid
flowchart LR
  model["已配置模型"] --> ei["EI 运行时"] --> eos["EOS 能力与安全准入"] --> action["设备动作"]
```

EI 负责认知与执行记账。EOS 负责设备集成、最终命令准入和物理安全。IsOS 负责保存图和监督进程生命周期。公开命令和配置使用 [EI 总览][doc:design.ei]中的 `ei` 包及路径。

EI 具有 Cognition（`core/cognition`）、Mission（`core/mission`）与 Bridge（`core/bridge`）三个领域，System（`core/system`）提供组合与生命周期支撑。模型推理及上下文准备属于 Cognition；任务流程、规划及记忆属于 Mission；外部传输及有界观测保留属于 Bridge。

## 运行时组合与模块边界

目标图层级和各类节点的操作员行为从节点目录开始阅读。本页记录**当前 Python 模块实现**及算法，不重复定义阶段负载契约。

```mermaid
flowchart LR
  eos["EOS resources"] --> link["Link：校验传输数据"]
  link --> perception["Perception：接纳并保留证据"]
  perception --> context["Context：渲染有界模型状态"]
  memory[("Memory")] <--> context
  context --> decision["Decision：推进任务与计划"]
  missions[("Mission table")] <--> decision
  decision --> execution["Execution：解析与操作记账"]
  execution --> link --> eos
  health["后端健康"] --> perception
  supervisor["Supervisor"] --> link
  supervisor --> perception
  supervisor --> decision
```

## 所有权映射

| 模块 | 所有权 | 不负责 | 详细文档 |
|---|---|---|---|
| `core/bridge/eos` | EOS 通道、已校验发现代际、resource 与调用传输 | 规划和动作策略 | [Link][doc:design.ei.runtime.bridge.discovery-and-registry] |
| `core/bridge/observations` | 接纳队列、有界观测历史和可替换的当前证据 | 来源事实或提示词措辞 | [Perception][doc:design.ei.runtime.bridge.observation-admission] |
| `core/cognition/context` | 确定性提示词区段与动态消息总预算 | 观测存储和模型调用 | [Context][doc:design.ei.cognition.context] |
| `core/bridge/eos/primitives.py` | 已解析 primitive 目录与规划器签名 | 传输和 native skill 执行 | [Registry][doc:design.ei.runtime.bridge.discovery-and-registry] |
| `core/mission/queue` | 任务接纳、优先级、文档、检查点与生命周期 | 计划推理和 primitive 执行 | [Missions][doc:design.ei.mission.missions] |
| `core/mission/decision` | 模型通道、语义计划、步骤推进与结果 | primitive 放行权限 | [Decision][doc:design.ei.mission.decision] |
| `core/mission/decision` | 可选 profile DAG 市场、设备 bidder、zone lease | 虚构能力或绕过执行记账 | [Coordination][doc:design.ei.mission.decision] |
| `core/bridge/operations/execution.py` | 精确调用解析、参数验证及操作记账 | 物理安全策略 | [执行][doc:design.ei.runtime.bridge.operation-identity-and-reconciliation] |
| `core/mission/memory` | working、episodic、已审核 reference 记录，以及可用时的向量回忆 | 任务权威状态 | [Memory][doc:design.ei.mission.memory] |
| `core/system/supervisor` | 任务启动、就绪、重启观测、停止信号 | 领域状态 | [Supervisor](supervision_cn.md#supervisor) |
| `core/system/composition.py` | 组合依赖、注册入口、关闭资源 | 子系统算法 | 本页 |

`core/system/` 还包含 EI 启动、配置、owner 控制、节点注册表、native 节点生命周期及本地阶段投递的实现。根目录只保留启动与配置命令入口；`reader_features.py` 留在根目录，保证能力探测不会导入运行时。

Core 包初始化文件显式导出服务。单模块边界使用普通文件：`core/system/builtins.py` 负责内置节点发现与构造，`core/mission/{evaluation,skills,state,tools}.py` 在实现就绪前保留明确不可用的工厂，Python 导入路径不变。上下文发布与持久区段排序分别位于 `core/cognition/context/{runtime,order}.py`；Mission 队列及串行决策实现位于 `core/mission/queue/queue.py` 和 `core/mission/decision/decision.py`。纯计划编辑／依赖准入归 `decision/plan.py`，可复用模型侧渲染归 `decision/context.py`。通用不可用工厂辅助函数归 `core/_planned.py`。这些是可复用所有者／操作员服务，不是内置节点声明。

未来模型管理器、工具、学习式 EI 技能、通用状态构建器及评估器仅在 `core/cognition/model` 与 `core/mission/{tools,skills,state,evaluation}` 提供源码工厂，调用抛出 `NotImplementedError`，不进入节点目录，也不作为回退执行器。管理器实现前继续使用现有模型提供方协议与绑定。

## 端到端数据生命周期

1. 组合层解析配置与共享 schema，为每个稳定 backend alias 创建客户端，并在已解析 state/cache 根下创建存储。
2. Link 执行强制发现；只有完整且校验成功的代际才能原子替换旧快照。
3. EOS resource 与操作员 hearing 变为带来源的 `ObservationRecord`；事件保持顺序， 可替换状态按身份合并。
4. Context 读取快照并在一个总预算内渲染区段；舍入和摘要不修改 typed 原始状态。
5. 普通路径从有界 mission table 选取一个任务；显式启用 coordination 时可接纳多个 profile job。模型输出始终只是提议。
6. 普通调用必须指明 backend/device，经当前 registry 解析，通过调用者可见性与任务范围检查后到 Link 验证线协议；EOS acknowledgement 作为证据返回。
7. 结果经 perception 回流，更新 plan/mission 并写 working checkpoint；结束计划写入 episodic，只有操作员提升才能进入 reference memory。
8. 独立受监督的后端健康任务刷新发现与状态，报告连接降级，不执行物理边界检查或紧急锁存。

## 生命周期与降级

`launch()` 只组合已配置子系统，由 supervisor 启动并等待就绪，运行中提供健康状态， 随后设置共享 stop 并关闭非托管资源。skill/model 发现、向量回忆、文档检索、proposer 和 coordination 可选降级，但不会改变权限链。强制发现、schema、配置或存储失败会被 显式暴露，不会用虚构数据替代。

空观测省略对应区段，空任务表等待；未知目标和畸形模型动作 fail closed。超大集合带 精确省略数。有身份语义的重复项幂等忽略，要求唯一处则拒绝。超时和取消绝不合成成功。 重新启动的受监督任务获得新的就绪事件；持久任务与记忆恢复遵循各自专门文档。Raster map 目前仅保留 contract 类型，没有 source、存储、提示词区段或北向 producer。

## 架构不变量

**路由身份：** backend alias 是路由身份；EOS UUID 只标识进程代际。

**状态归属：** Bridge 只投影状态并提交 typed request，不拥有核心状态。

**存储：** 可变数据只写入已解析的 `data/` 角色。

**依赖：** `pyproject.toml` 中的依赖契约使 Core 通过注入协议隔离提供方 SDK 与北向处理器。

## 内部协议与交接

<a id="架构"></a>

**架构：**

```mermaid
flowchart LR
  Seams --> Consumers["注入的 core consumer"]
  Backend["Backend session"] --> Handoff["BackendSessionHandoff"]
  Handoff --> Consumers
  Notify["WaitSet"] --> Consumers
```

<a id="所属模块"></a>

**所属模块：** `core/system/backend_handoff.py` 定义 `BackendSessionHandoff`，在 backend rebind 期间进程内交接已准入 Mission、active Plan 与有界 Observation state。`core/bridge/execution_types.py` 定义 `ActionInvocation`、`StepContext` 与 `ExecutionResult`，它们把一个请求 action 经执行验证与操作记账传到可选 backend acknowledgement。

`core/cognition/model_types.py` 定义 planning 使用的 `DecisionModel` protocol，使 core 不耦合单一 provider。`core/mission/recall.py` 定义 memory 使用的 `RecallIndex` protocol，可由可选 vector index 或其他实现提供。`lib/notify.py` 定义 `WaitSet`，供 replaceable store 使用的轻量 broadcast notification primitive。`core/bridge/skill_types.py` 保存叶层技能协议值。这些位置移除了原来的 `internal` 包，同时保持叶层基础依赖。

<a id="数据流"></a>

**数据流：** Producer 从已经校验的 domain data 构造 internal value，并跨注入 protocol 传递。Action invocation 保留 primitive name、稳定 robot/device target、argument 与 intent；step context 添加 Mission origin 与 execution context；执行器返回区分本地验证、拒绝、后端确认及出口失败的结果。

在替换 backend-owned client、watcher 与 registry 前，composition 将已准入 Mission、active Plan 与有界 Observation state 深拷贝进 handoff。下一 session 消费隔离副本并清空 pending value；单调递增 revision 标识一次新 capture。Model 与 recall call 将 protocol result 返回给 decision 或 memory owner，由后者决定 persistence 与 operator projection。`WaitSet.notify_all` 在 store version 改变后唤醒当前 waiter；consumer 唤醒后必须重新读取 owner state。

<a id="运行条件"></a>

**运行条件：** 正常调用保留类型化 value，不添加 policy。空的可选 target 与 acknowledgement 必须保持显式：验证通过的结果可携带 backend rejection acknowledgement；验证通过的结果没有 acknowledgement 则表示 egress failure，不能视为成功。

Malformed data 应在所属 boundary 被拒绝；protocol implementation 仍可抛出其文档规定的 provider、storage 或 transport failure。缺少 implementation 时由 composition 禁用依赖 feature，不进行隐藏 fallback。`WaitSet.wait` timeout 时返回 `False`，notification 时返回 `True`；caller 必须允许唤醒后 state 未变或已被替换。

Restart 创建新 protocol implementation 与新 backend handoff；本 package 没有 durable object。Cancellation 与 shutdown 由所属 subsystem 控制。Recall implementation 必须关闭资源，model implementation 应在适用时释放 provider resource，waiter 必须能通过 owner 的 stop condition 退出。

<a id="相关文档"></a>

**相关文档：** 依赖方向见 [模块目录](supervision_cn.md)，backend session 见 [连接设计][doc:design.ei.runtime.bridge.discovery-and-registry]，model 与 action consumer 见 [决策设计][doc:design.ei.mission.decision]，execution result 见 [执行设计][doc:design.ei.runtime.bridge.operation-identity-and-reconciliation]，recall implementation 见 [记忆设计][doc:design.ei.mission.memory]。

## 源码基础与当前模型适配器

`core/cognition/model/binding.py` 拥有现有配置模型适配器，`core/cognition/model/client.py` 拥有其提供方客户端。提供方 DTO 与 `DecisionModel` 位于 `core/cognition/model_types.py`，`RecallIndex` 位于 `core/mission/recall.py`。计划中的管理器工厂仍不可用；迁移现有适配器不代表全局模型调度或权重生命周期已实现。

可复用上下文、提供者交换和提示记录位于所属 `core/cognition/` 模块；节点专属上下文设置／适配器及推理请求、控制、结果值归 `node/cognition/{context,model}/`；Mission、Plan 和召回值位于 `core/mission/{records,plans,recall}.py`；观测/感知及后端/生命周期值位于各自所属 `core/bridge/` 模块。`core/bridge/eos/primitives.py` 拥有发现的原语注册表，`core/bridge/skill_types.py` 拥有 EOS 技能协议值。动作执行与持久操作记录共同归属 `core/bridge/operations/{execution,ledger}.py`。System 导入并连接这些归属，不存放其领域模型或算法。

`lib/observability/logging.py`、`events.py` 和 `policy.py` 将[共享基础][doc:sdk.foundation]与 EI 上下文、审核过的事件发送及事件字段策略组合。领域模块使用这些叶模块，不维护竞争的输出或事件信封。既有线上事件含义仍由[事件接口][doc:interfaces.server.ei.ei-local-diagnostics]治理。

<a id="doc-design-ei-runtime-runtime-local-clock-foundation"></a>

## 本地时钟基础

`lib/clock.py` 是[共享原生时钟契约][doc:sdk.foundation]的 EI 兼容门面。它保留应用／测试时钟注入，默认系统时钟及 UTC 格式化使用共享实现。

UTC 用于本地事件时间戳、持久时间顺序及接收归因；单调时钟用于本地时长、期限、经过时间、冷却和重复抑制窗口。单调值属于一个声明的时钟域和 ID，不是可移植 UTC 时间戳；不相关的域、主机启动或仿真纪元不能直接比较，也不能通过相减转换成 UTC。测试可分别注入墙钟和单调时钟，证明墙钟调整不改变本地时间间隔。

可观测性日志与 `EventSink` 接受 `clock=`，重复抑制使用单调时间。感知准入可注入时钟记录本地接收时间，同时保留来源元数据。独立直接调用节点接受 `clock=`，用于本地期限／速率窗口及默认 UTC，并保留原有 `now=` 测试接口。所有者本地节点运行时也使用同一基础处理期限和时间戳。

规划器执行时长使用注入单调时钟，运行 Mission 的本地开始值不持久化；UTC 开始值只用于展示与历史。停滞监控依据该本地开始值和本地接收的结果年龄，其他时钟域的来源时间戳或墙钟跳变不会制造停滞。

定期直接控制的机器人上下文使用本地单调时钟记录请求开始时间，以确定下一次请求最早可开始的时刻。当前决策及其产生的命令结算后，再选取下一组证据。如果结算超过请求间隔，下一次请求可以立即开始，并从该次开始时间继续调度。错过的调度时点不排队。

Bridge 原样保留 EOS 样本时间戳、来源时钟及来源信息。不得将 EOS／来源单调读数与 EI 单调时钟相减，也不得推断跨主机映射。共享对齐库不会自动引入运行时同步服务或改变现有样本线契约；来源时间新鲜度仍遵循所属契约。

## 配置、日志与恢复

EI 在构建运行模块前从 `--etc` 或 `EI_ETC` 解析配置根目录；缺失时启动失败。`ei.toml` 合并模型绑定、模式覆盖和提示数据；旧分拆模型／模式／profile 覆盖仍兼容。`prompt.toml` 是模型提示来源。`missions.toml` 可以定义规范命名任务及受保护计划的严格白名单；`[decision] load_mission_templates` 默认 `false`。IsOS 选择组件启动路径，并通过 `EI_ETC` 将托管 EI 的配置根目录传入；EI 读取已声明的共享资源根目录以定位 EOS 契约和 schema。

dotenv 读取器把缺失文件当成空覆盖层，忽略注释、空行和格式错误的赋值，并保留已有进程变量。它只报告载入的变量名，不求值 shell 语法。秘密保留在环境查询中，不写入结构化配置输出。

## 日志与状态

一个经过清理的事件写入本地核心 JSONL 文件；独立运行时也可写入配置的控制台。未知日志键会被拒绝。在任何 sink 接收前，递归清理会遮蔽含秘密的键及 URL，排除原语参数、任意结果、提示、转录、提供商负载、图像和音频，并限制嵌套数据。关联和生命周期上下文仅在一次请求或执行期间有效。

源码检出中的单一核心文件为 `data/ei/log/<deployment>/ei.jsonl`（独立运行使用 `local`）。每行 JSON 包含时间、级别、来源、消息，以及可选事件码、run ID、关联 ID 和清理后的字段。来源使用 EI 节点 ID；系统代码使用 `ei.owner_service.py@aether-v0.2.3`。IsOS 直接读取该文件。本地文件默认记录 `DEBUG` 及以上；控制台通常从 `WARNING` 开始，在启动和关闭时显示 `INFO`。`--log-level` 与 `[logging]` 可调整详细程度。

模型客户端接收文本和支持的图像，将图像转为带 MIME 的数据 URL，并发送 chat-completions 请求。非流式回复必须有可用 choice；流式回复消费有效 SSE 增量并关闭响应。HTTP、URL、超时、解码、畸形 JSON、空 choice 与流中断失败都成为带有界详情的 `ModelClientError`。缺少用量字段不会改变返回文本。

<a id="doc-design-ei-runtime-runtime-event-mapping-and-durable-recovery"></a>

## 事件映射与持久恢复

[归属事件接口][doc:interfaces.server.ei.ei-local-diagnostics]定义对外记录；[JSONL 夹具][doc:ei.tests.fixtures.jsonl-events]展示代表性记录。

<a id="映射和顺序"></a>

**映射和顺序：** 归属方本地最多 256 键的单调表只对重复的非关键诊断在 60 秒内抑制，发出有界计数。启动、就绪、状态变化、首次警告／故障、未知结果、终结和 Stop 失败绕过抑制。当前 `_RepeatSuppressor` 对本地文件使用 4,096 项策略；封闭的生命周期发射器保留独立的类型字段与抑制规则。表淘汰和关闭时刷新安全计数，不阻塞停止。共享写失败增加有界归属计数；该失败不改变 EOS 致动状态。

<a id="持久操作恢复"></a>

**持久操作恢复：** `OperationLedger` 在 EOS Submit 前原子预留 ID，传输不确定时保留待决条目。恢复使用原 ID 查询 `GetOperation`，只根据匹配的终态凭据结算检查点。`operations-history.json` 与各 ID 索引先于操作负载写入，缺失检查点可被检测。预留保留 EOS 机器人身份和图修订，终态不可重写。受管启动在恢复前不清除未完成任务。EI 不再拥有锁存文件或重置授权。

## 监督与外部端点

`core/system/owner_service.py` 拥有生命周期 HTTP 分派及所有者状态；`owner_logs.py` 拥有有界诊断读写，`owner_bridge.py` 拥有独立数据监听器，`owner_transport.py` 拥有私有 Unix HTTP 交换。激活与结果路径策略归 `node/bridge/input/trigger_owner.py`，System 传入当前状态及传输／日志回调。Core 不含具体内置类型 ID；拆分保留现有运行围栏、结果核对及 Stop 边界。

EI 只连接明确配置的外部 EOS 端点，不启动内嵌设备 playground，不提供沙盒媒体代理，也不在连接失败后切换到模拟硬件。开发时运行使用 mock 硬件的 EOS，并选择该 EOS 端点；单测仍可注入替身，不产生生产运行时路由。端点选择与恢复属于 Bridge 配置，物理适配器及其生命周期仍由 EOS 拥有。

端点缺失或必需发现失败时，后端保持不可用并阻止执行；旧快照不能被标记为新鲜。Bridge 监控报告连接与进度。EI 启动、就绪和关闭仍负责自身模型客户端、存储、操作员监听器及受监督任务。[首次使用][doc:ei.first-use]拥有配置与命令，[Bridge 设计][doc:design.ei.runtime.bridge]拥有交换及操作核对。

<a id="supervisor"></a>

**Supervisor：**

<a id="注册与状态"></a>

**注册与状态：** `SubsystemSpec` 包含唯一名称和接收 `(ready, stop)` 的 async entry。entry 初始化后设置 `ready`，通常运行到 `stop`。`_Runtime` 保存 task、新 ready event、状态、首次 ready 时间、累计 restart/failure 与 last error。输入中的重复名称会在内部映射中折叠，因此 组合层必须保证唯一。

<a id="启动与就绪"></a>

**启动与就绪：** task 可能 set ready 后在 watchdog 下次采样前退出；readiness 可短暂成功，但 `is_healthy()` 还要求所有 task 存活。健康快照保持注册顺序，首次 ready 前 uptime 为零， 负值截为零，并包含 restart 次数和最后异常表示。

<a id="失败与重启"></a>

**失败与重启：** Watchdog 串行处理 restart，一个 task 的 backoff 会延迟发现其他已结束 task。没有最大 restart、依赖级联、jitter、状态 checkpoint 或可选失败分类；领域 entry 必须自行保证 初始化原子性并恢复持久状态。

<a id="停止与边界条件"></a>

**停止与边界条件：** 持久化 EI 所有者监督仅报告健康状态的工作进程及所选 EI 节点，不启动机械臂监测轮询线程。[所有者交换契约][doc:interfaces.server.ei.ei-setup-exchange]定义当前生命周期与节点输入路由。边界验证命令：`uv run --project ei --extra dev pytest ei/tests/ei/test_owner_service.py -q`。

`stop()` 将全部 runtime 标为 `STOPPING`，设置共享 event，取消 watchdog，并以 `return_exceptions=true` gather 子系统。内部没有 graceful timeout，也不会主动取消 entry， 所以不响应 stop 的 entry 会阻塞关闭；gather 异常被消费。backoff 中的 watchdog 会在 respawn 前观察 stop。

重复 `start()`/`stop()` 没有显式生命周期保护，组合层各调用一次。supervisor 本身不 强制 provider-before-consumer 启动或 dependent-before-provider 关闭；这些性质来自组合 方式、entry 的 readiness 协议、共享 stop 和 `core.launch` 的显式资源关闭。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [上下文、推理与任务执行][doc:design.ei]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/ei</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [外部服务发现与观测准入](bridge_cn.md)
  - [上下文与提示词组装](context_cn.md)
  - [决策：从 Mission 语义到原语执行](decision_cn.md)
  - [模型客户端与推理生命周期](inference_cn.md)
  - [EI 库接口](library_cn.md)
  - [记忆与召回](memory_cn.md)
  - [任务调度与生命周期](mission-queue_cn.md)
  - [Python 节点发现与本地路由](node-host_cn.md)
  - [EI 节点编写与发现](node-sdk_cn.md)
  - [EI worker 与宿主接口](worker_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.ei]: <../ei_cn.md>
[doc:design.ei.cognition.context]: <context_cn.md>
[doc:design.ei.mission.decision]: <decision_cn.md>
[doc:design.ei.mission.memory]: <memory_cn.md>
[doc:design.ei.mission.missions]: <mission-queue_cn.md>
[doc:design.ei.runtime.bridge]: <bridge_cn.md>
[doc:design.ei.runtime.bridge.discovery-and-registry]: <bridge_cn.md#doc-design-ei-runtime-bridge-discovery-and-registry>
[doc:design.ei.runtime.bridge.observation-admission]: <bridge_cn.md#doc-design-ei-runtime-bridge-observation-admission>
[doc:design.ei.runtime.bridge.operation-identity-and-reconciliation]: <bridge_cn.md#doc-design-ei-runtime-bridge-operation-identity-and-reconciliation>
[doc:design.ei.runtime.runtime:en]: <../../../../docs/specs/core/ei/supervision.md>
[doc:ei.first-use]: <../../../start/cli/ei_cn.md>
[doc:ei.tests.fixtures.jsonl-events]: <../../../../ei/tests/fixtures/jsonl_events/README_cn.md>
[doc:interfaces.server.ei.ei-local-diagnostics]: <../../../api/server/ei_cn.md#doc-interfaces-server-ei-ei-local-diagnostics>
[doc:interfaces.server.ei.ei-setup-exchange]: <../../../api/server/ei_cn.md#doc-interfaces-server-ei-ei-setup-exchange>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.foundation]: <../../../api/node/foundation_cn.md>
<!-- doc-links:end -->
