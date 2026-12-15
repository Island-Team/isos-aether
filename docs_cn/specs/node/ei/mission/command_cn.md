# 命令

[English][doc:nodes.ei.bridge.command:en] | [接收与转发 EI 观测和事件][doc:nodes.ei.bridge] | [`execute`](../../../../../ei/node/mission/command/execute/__init__.py)、[`translator`](../../../../../ei/node/mission/command/translator/__init__.py)

Execute 为一个目标接收一份计划，核验其中的步骤并依次提交给 EOS Dispatcher。独立的 Translator 将匹配的严格推理结果转换为一个原语提案。

<a id="bridge-命令转换"></a>

## 端口

Translator 端口使用进程内事件。Execute 通过受运行标识约束的 Unix 套接字事件接收状态快照和提交步骤。Execute 经 EOS 读取匹配回执，无须反向图连线。

**`result`**（`execute`），输入，必需连接，`model_result@v0.2`\
接收来自模型或 Parse 的完整计划。

**`snapshot`**（`execute`），输入，必需连接，`robot_snapshot@v0.1`\
读取 Environment 观测链使用的状态快照来源。

**`request`**（`translator`），输入，必需连接，`model_request@v0.2`\
登记请求标识并启动单调时钟截止时间。

**`result`**（`translator`），输入，必需连接，`model_result@v0.2`\
接收与已登记请求匹配的语义动作结果。

**`step`**（`execute`），输出，必需连接，`robot_step@v0.1`\
向已准入的 Dispatcher 提交一个包含互不重叠硬件动作的步骤。

**`proposal`**（`translator`），输出，可选连接，`primitive_proposal@v0.2`\
输出一条已校验的原语提案，供下游准入。

## 类型

链接中的契约定义 JSON 序列化。示例用 protobuf 文本记法展示对应字段。

**`result`**（`execute`），`model_result@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "protocol=\"robot_task/3\"\nrequest_id=\"request-1\"\nsnapshot_id=\"snapshot-1\"\nkind=\"plan\"\nobservation=\"At rest.\"\nmessage=\"Maintain position.\"\nsteps=[{actions=[{control_id=\"lift\",payload={lift=0.0,lease_ms=50}}]}]"
finish_reason: "stop"
```

**`snapshot`**（`execute`），`robot_snapshot@v0.1`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
snapshot_id: "snapshot-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
robot_id: "robot"
members: []
diagnostics: []
capabilities {

}
```

**`request`**（`translator`），`model_request@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
messages {
  role: "user"
  content: "Observe the workspace."
}
```

**`result`**（`translator`），`model_result@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "{\"action_id\":\"action-1\",\"request_id\":\"request-1\",\"context_id\":\"request-1\",\"target\":\"arm\",\"primitive\":\"observe\",\"version\":\"1\",\"arguments\":{}}"
finish_reason: "stop"
```

**`step`**（`execute`），EOS `robot_step@v0.1`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
protocol: "robot_step/1"
step_id: "step-1"
dispatcher: "eos/dispatcher/parts/lift"
actions {
  op: "command"
  event_id: "action-1"
  dispatcher: "eos/dispatcher/parts/lift"
  part_port: "command"
  node: "eos/hardware/torso/lift"
  port: "command"
  payload {
    lift: 0.0
    lease_ms: 50
  }
}
```

**`proposal`**（`translator`），`primitive_proposal@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
backend: "mock"
device: "arm"
primitive: "observe"
version: "1"
target_id: "arm"
arguments {

}
expires_at: "2026-12-15T09:00:01+08:00"
```

## 限制与安全

本地 Stop 关闭准入并阻断后续发布。Execute 取消待处理等待。EOS 负责确认物理设备停止。

### ei.mission.command.execute@v0.2

Execute 接收已完成的 `robot_task/3` 计划，并从 `system2_state_v1` 一次性取得目标和冻结快照，核对运行、修订、请求及快照标识。一项当前目标只对应一份计划；执行过程中收到的新计划会被拒绝。

将 `snapshot` 与 Environment 的 Observations 配置在同一个 EOS 状态快照源，将 `step` 连接该 EOS 实例的 `eos.dispatcher.parts.control_remote@v0.2.step`。Execute 在提交前核验整个计划、载荷与租期，并在每个步骤前读取新鲜观测。一个步骤只能向同一 Dispatcher 提交；同一步骤内，动作的硬件节点和部件端口不得重叠。

Execute 通过 EOS `/v1/observe` 读取 `step_receipt`，核对步骤和各动作标识，并持续记录计划与当前步骤。默认启用 `task_verify_effects`，只有所有动作的效果检查均在同一份新鲜快照上通过，才推进到下一步。关闭效果验证时，每个目标仅允许运行一个步骤，并按回执记录接受结果。失败、中途取消或结果不确定时停止推进，不重放动作。EOS 负责物理停止确认。

### ei.mission.command.translator@v0.2

此已实现的 EI 软件节点将严格模型输出转换成一个显式配置的原语提案，位于 `ei/mission/command/<id>`。节点不进行网络 I/O、能力发现、规划或执行器提交。运动仍须通过 EOS Dispatcher 准入；当前内置节点尚无可执行的 translator 到 gateway 路由。

声明位于 [`translator/__init__.py`](../../../../../ei/node/mission/command/translator/__init__.py)，也在同一文件中声明节点设置。`translator/runtime.py` 拥有确定性转换行为。

```mermaid
flowchart LR
    C[上下文编译器] -->|request| T[转换器]
    C -->|request| M[模型推理]
    M -->|result| T
```

[上下文编译器][doc:nodes.ei.cognition.context] 将请求同时发给转换器和[模型推理][doc:nodes.ei.cognition.model]。模型推理将结果送回转换器。

转换器的 `request` 输入设置唯一当前推理请求，并启动本地单调时钟期限。`running` 快照不产生输出，包括请求分发尚未设置当前请求时。其他结果必须匹配当前请求、运行标识和应用修订。只有显式输入驱动发布，无计时器或固定输出频率。就绪表示本地准入开放。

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

### 设置

**`ei.mission.command.execute@v0.2`**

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

**`ei.mission.command.translator@v0.2`**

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

## 链接与验证

执行入口和回执边界见 [EOS 服务端契约][doc:interfaces.server.eos]。模型决策格式由 [Model][doc:nodes.ei.cognition.model] 定义。

<!-- doc-links:start -->
[doc:interfaces.server.eos]: <../../../../api/server/eos_cn.md>
[doc:nodes.ei.bridge]: <../composition_cn.md>
[doc:nodes.ei.bridge.command:en]: <../../../../../docs/specs/node/ei/mission/command.md>
[doc:nodes.ei.cognition.context]: <../cognition/context_cn.md>
[doc:nodes.ei.cognition.model]: <../cognition/model_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.cognition]: <../../../../api/type/cognition_cn.md>
<!-- doc-links:end -->
