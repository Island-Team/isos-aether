<a id="bridge-命令转换"></a>

# 转换模型答案并提交机器人命令

[English][doc:nodes.ei.bridge.command:en] | [接收与转发 EI 观测和事件][doc:nodes.ei.bridge] > 转换模型答案并提交机器人命令

**节点声明** [`parse`](../../../../../ei/node/cognition/model/parse.py)、[`execute`](../../../../../ei/node/mission/command/execute/__init__.py)、[`translator`](../../../../../ei/node/mission/command/translator/__init__.py)

Parse 分离语音文本和可执行计划。Execute 校验计划并向 EOS 提交命令。独立的 translator 将匹配的推理结果转换为原语提案。

## ei.cognition.model.parse@v0.2

Parse 接收同一模型的结果。当前运行和修订的事件原样转发给 Speak 与模型监控。只有明确请求对应的完整计划才从 `decision` 发往 Execute。空闲观测、澄清消息、空计划和解析失败均不会触发执行。此节点不保留状态，Stop 关闭发布。

**决策格式。** [提示配置](../../../../../config/prompt.md) 定义紧凑的 `robot_task/2` 记录。[决策解析器](../../../../../ei/node/cognition/model/decision.py) 解析决策，执行时必须匹配 `request_id` 和 `snapshot_id`。回复包含观测（1–2,048 个字符）、消息（1–1,024 个字符）和类型。只有 `plan` 包含 1–16 个动作。每个动作指定控制项、类型化载荷和最多八个实测检查。检查通过成员和 JSON 指针选值，支持 `equals`、`near`、`at_least` 和 `at_most`。其余三种类型 `clarify`、`unsupported` 和 `done` 均不携带动作。

<!-- ei-node:ei.cognition.model.parse@v0.2:ports:start -->

| 方向 | 端口 | 数据类型 | 数据类 | 载体 / 交付 | 连接 / 必需 |
| --- | --- | --- | --- | --- | --- |
| 输入 | `result` | `model_result@v0.2` | event | `in_process` / `event` | one / true |
| 输出 | `result` | `model_result@v0.2` | event | `in_process` / `event` | many / false |
| 输出 | `decision` | `model_result@v0.2` | event | `in_process` / `event` | many / false |

<!-- ei-node:ei.cognition.model.parse@v0.2:ports:end -->

<!-- ei-node:ei.cognition.model.parse@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.model.parse@v0.2:settings:end -->

## ei.mission.command.execute@v0.2

Execute 从模型的 `decision` 接收完整计划，也支持已有图通过 Parse 提供计划。它通过归属进程提供的 `system2_state_v1` 按请求 ID 一次性取出 [Environment][doc:nodes.ei.cognition.context] 对应的用户目标和冻结快照，并校验 Run、修订、请求和快照标识。空闲观测和聊天文本不能触发命令。执行过程中收到的新计划会被拒绝，不排队。

将 `snapshot` 接到与观测池相同的 EOS 状态快照源，`command` 连接该 EOS 实例中一个 `eos.dispatcher.parts.control_remote@v0.2` 节点的 `request` 端口。已有图可继续通过命令入口连接。快照中的控制项须指向同一个本地 Dispatcher。执行前检查完整计划的控制项、载荷、租期和前置条件，并在提交每个动作前重新读取观测。Execute 通过 EOS 的 `/v1/observe` 读取该 Dispatcher 的回执，只接受匹配的事件 ID。无需回执反向连线。

默认启用 `task_verify_effects`。收到成功回执后，必须有新测量满足动作的效果检查，才能继续。设备声明的检查优先于模型给出的条件。关闭验证时只允许一个动作，并将结果记为已接受，效果未经验证。后续上下文可从运行状态中读取最近一次执行记录。已提交命令失败、结果不确定或效果未验证时，本次 Run 禁止继续提交，命令不重放。Stop 取消等待并阻止后续发布。物理停止由 EOS 负责确认。

<!-- ei-node:ei.mission.command.execute@v0.2:ports:start -->

| 方向 | 端口 | 数据类型 | 数据类 | 载体 / 交付 | 连接 / 必需 |
| --- | --- | --- | --- | --- | --- |
| 输入 | `result` | `model_result@v0.2` | event | `in_process` / `event` | one / true |
| 输入 | `snapshot` | `robot_snapshot@v0.1` | observation | `unix_socket` / `event` | one / true |
| 输出 | `command` | `robot_command@v0.2` | event | `unix_socket` / `event` | many / false |

<!-- ei-node:ei.mission.command.execute@v0.2:ports:end -->

<!-- ei-node:ei.mission.command.execute@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `task_verify_effects` | boolean | `true` | false | — |
| `task_verification_seconds` | number | `5` | false | 0.1..60 |
| `observation_timeout_seconds` | number | `5` | false | 0.1..60 |
| `max_snapshot_age_ms` | integer | `5000` | false | 1..60000 |
| `max_lease_ms` | integer | `1000` | false | 1..60000 |
| `retained_commands` | integer | `4096` | false | 1..4096 |
| `stop_timeout_seconds` | number | `3` | false | 0.1..30 |
| `feedback_timeout_seconds` | number | `90` | false | 0.1..600 |
| `poll_interval_seconds` | number | `0.05` | false | 0.01..1 |

<!-- ei-node:ei.mission.command.execute@v0.2:settings:end -->

## ei.mission.command.translator@v0.2

此已实现的 EI 软件节点将严格模型输出转换成一个显式配置的原语提案，位于 `ei/mission/command/<id>`。节点不进行网络 I/O、能力发现、规划或执行器提交。运动仍须通过 EOS Dispatcher 准入；当前内置节点尚无可执行的 translator 到 gateway 路由。

声明位于 [`translator/__init__.py`](../../../../../ei/node/mission/command/translator/__init__.py)，也在同一文件中声明节点设置。`translator/runtime.py` 拥有确定性转换行为。

### 端口、载体与可用性

<!-- ei-node:ei.mission.command.translator@v0.2:ports:start -->

| 方向 | 端口 | 数据类型 | 数据类 | 载体 / 交付 | 连接 / 必需 |
| --- | --- | --- | --- | --- | --- |
| 输入 | `request` | `model_request@v0.2` | event | `in_process` / `event` | many / true |
| 输入 | `result` | `model_result@v0.2` | event | `in_process` / `event` | many / true |
| 输出 | `proposal` | `primitive_proposal@v0.2` | event | `in_process` / `event` | many / false |

<!-- ei-node:ei.mission.command.translator@v0.2:ports:end -->

```mermaid
flowchart LR
    C[上下文编译器] -->|request| T[转换器]
    C -->|request| M[模型推理]
    M -->|result| T
```

[上下文编译器][doc:nodes.ei.cognition.context] 将请求同时发给转换器和[模型推理][doc:nodes.ei.cognition.model]。模型推理将结果送回转换器。

转换器的 `request` 输入设置唯一当前推理请求，并启动本地单调时钟期限。`running` 快照不产生输出，包括请求分发尚未设置当前请求时。其他结果必须匹配当前请求、运行标识和应用修订。只有显式输入驱动发布，无计时器或固定输出频率。就绪表示本地准入开放。

### 设置

<!-- ei-node:ei.mission.command.translator@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `target` | string | — | true | — |
| `primitive` | string | — | true | — |
| `version` | string | — | true | — |
| `backend` | string | — | true | — |
| `device` | string | — | true | — |
| `argument_schema` | object | — | true | — |
| `deadline_ms` | integer | `60000` | false | 1..300000 |
| `proposal_ttl_ms` | integer | `1000` | false | 1..30000 |
| `max_requests` | integer | `256` | false | 1..4096 |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.mission.command.translator@v0.2:settings:end -->

所有绑定字段必填。`target`、`primitive`、`version` 必须与语义动作完全一致。`backend`、`device` 仅取自操作者配置。标识字符串使用共享 ASCII 标识格式，最多 128 字符；`version` 是最多 32 字符的非空字符串。未知设置拒绝。

`argument_schema` 必填，是对象 JSON Schema，仅支持 `type`、`properties`、`items`、`required`、`additionalProperties`、`minimum`、`maximum`、`enum`、`minItems`、`maxItems`、`minLength`、`maxLength`、`minProperties`、`maxProperties`、`description` 和 `title`。根类型必须为 `object`；每个显式对象类型必须设置 `additionalProperties:false`。引用、正则表达式和组合关键字拒绝。紧凑 schema 最多 8192 UTF-8 字节，嵌套 schema 最多八层。应选择符合原语的数值与集合边界。此 schema 验证参数，不证明硬件能力存在。

`deadline_ms` 限制从请求准入到接收结果的时间。`proposal_ttl_ms` 从接收时刻计算提案的 UTC 过期时间。`max_requests` 限制节点生命周期内全部已准入请求标识。过期、被替换和已完成标识仍保留，不逐出；耗尽后需要新节点/运行。这些是本地非持久围栏，不是 EOS 操作去重。

### 载荷与行为

[共享认知类型][doc:types.cognition] 和规范[语义动作 schema](../../../../../contract/foundation/schemas/node/semantic_action.v0.1.schema.json) 拥有复用载荷字段。推理文本必须恰为一个符合 `semantic_action@v0.1` 的 JSON 对象，不允许 Markdown 围栏、额外字段、重复键或非有限数。动作的 `request_id`、`context_id` 都必须等于当前请求 ID。`action_id` 是模型提供的标识，不授予执行权限，也不替代请求围栏。只有 `completed`、`finish_reason:"stop"` 且无错误的推理可产生提案。参数必须符合配置 schema。

新准入的唯一请求替换原当前请求。相同请求重放为空操作，包括完成或替换后；它不会重新设置当前请求或刷新期限。已准入请求 ID 的内容发生变化则拒绝。不同请求/运行/修订、超时、不完整或失败推理以及未支持的目标/原语/版本均拒绝，不产生提案。接收成功后先消耗当前请求再发布。完全相同的已接收结果重放为空操作；同一 ID 的结果内容变化则拒绝。重复轮询和相同编译重放都不能重复提案。错误通过 owner 输入失败边界呈现。

owner 图分发同步且不具事务性。推理忙碌时，新编译可能在转换器已经设置新 ID 后失败，也可能在设置前失败，取决于图遍历顺序。未提交的请求不会产生提案。部分分发失败后应先完成或取消已有推理，再使用新的编译 ID。请求围栏检查身份和本地请求期限，不在执行时重新检查上下文片段的源新鲜度。此提案边界不提供自动迭代或事务提交保证。

提案沿用 `primitive_proposal@v0.2`：配置的 backend、device、primitive、version、`target_id`，验证后的 arguments，以及带时区的 UTC `expires_at`。这是需要下游执行记账和 EOS 准入的本地提案，不是可执行硬件命令。本切片不提供 Mission 调度或自动迭代。

### Stop

Stop 在节点锁下关闭准入并清除当前请求，无阻塞 I/O。Stop 后输入拒绝，就绪变为 false。已发布提案由下游处理生命周期；本地 Stop 不代表 EOS 物理 Stop。

<!-- doc-links:start -->
[doc:nodes.ei.bridge]: <../composition_cn.md>
[doc:nodes.ei.bridge.command:en]: <../../../../../docs/specs/node/ei/mission/command.md>
[doc:nodes.ei.cognition.context]: <../cognition/context_cn.md>
[doc:nodes.ei.cognition.model]: <../cognition/model_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.cognition]: <../../../../api/type/cognition_cn.md>
<!-- doc-links:end -->
