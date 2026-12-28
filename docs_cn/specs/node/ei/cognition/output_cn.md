# Cognition 输出

[English][doc:node.ei-cognition.output:en] | [EI Cognition 节点][doc:node.ei-cognition] > Cognition 输出

`ei.cognition.output.translator@v0.2` 将显式语义动作的推理结果转换为带类型的原语提案。

| 端口 | 方向 | 数据类型 | 用途 |
| --- | --- | --- | --- |
| `request` | 输入 | `model_request@v0.2` | 登记推理标识及其截止时间。 |
| `result` | 输入 | `model_result@v0.2` | 接收匹配的语义动作结果。 |
| `proposal` | 输出 | `primitive_proposal@v0.2` | 发布带类型的提案，供下游准入。 |

## Translator

此已实现的 EI 软件节点将严格模型输出转换成一个显式配置的原语提案，位于 `ei/cognition/output/<id>`。节点不进行网络 I/O、能力发现、规划或执行器提交。运动仍须通过 EOS Dispatcher 准入；当前内置节点尚无可执行的 translator 到 gateway 路由。

声明位于 [`translator/__init__.py`](../../../../../ei/node/cognition/output/translator/__init__.py)，也在同一文件中声明节点设置。`translator/runtime.py` 拥有确定性转换行为。

```mermaid
flowchart LR
    C[上下文编译器] -->|request| T[转换器]
    C -->|model_input| M[OpenAI]
    M -->|result| T
```

[上下文编译器][doc:nodes.ei.cognition.context] 将 `request` 发给转换器，将 `model_input` 发给 [OpenAI][doc:nodes.ei.cognition.model]。OpenAI 将结果送回转换器。

转换器的 `request` 输入设置唯一当前推理请求，并启动本地单调时钟期限。`running` 快照不产生输出，包括请求分发尚未设置当前请求时。其他结果必须匹配当前请求、运行标识和应用修订。只有显式输入驱动发布，无计时器或固定输出频率。就绪表示本地准入开放。

所有绑定字段必填。`target`、`primitive`、`version` 必须与语义动作完全一致。`backend`、`device` 仅取自操作者配置。标识字符串使用共享 ASCII 标识格式，最多 128 字符；`version` 是最多 32 字符的非空字符串。未知设置拒绝。

`argument_schema` 必填，是对象 JSON Schema，仅支持 `type`、`properties`、`items`、`required`、`additionalProperties`、`minimum`、`maximum`、`enum`、`minItems`、`maxItems`、`minLength`、`maxLength`、`minProperties`、`maxProperties`、`description` 和 `title`。根类型必须为 `object`；每个显式对象类型必须设置 `additionalProperties:false`。引用、正则表达式和组合关键字拒绝。紧凑 schema 最多 8192 UTF-8 字节，嵌套 schema 最多八层。应选择符合原语的数值与集合边界。此 schema 验证参数，不证明硬件能力存在。

`deadline_ms` 限制从请求准入到接收结果的时间。`proposal_ttl_ms` 从接收时刻计算提案的 UTC 过期时间。`max_requests` 限制节点生命周期内全部已准入请求标识。过期、被替换和已完成标识仍保留，不逐出；耗尽后需要新节点/运行。这些是本地非持久围栏，不是 EOS 操作去重。

### 载荷与行为

[共享认知类型][doc:types.cognition] 和规范[语义动作 schema](../../../../../contract/foundation/schemas/node/semantic_action.v0.1.schema.json) 拥有复用载荷字段。推理文本必须恰为一个符合 `semantic_action@v0.1` 的 JSON 对象，不允许 Markdown 围栏、额外字段、重复键或非有限数。动作的 `request_id`、`context_id` 都必须等于当前请求 ID。`action_id` 是模型提供的标识，不授予执行权限，也不替代请求围栏。只有 `completed`、`finish_reason:"stop"` 且无错误的推理可产生提案。参数必须符合配置 schema。

新准入的唯一请求替换原当前请求。相同请求重放为空操作，包括完成或替换后；它不会重新设置当前请求或刷新期限。已准入请求 ID 的内容发生变化则拒绝。不同请求/运行/修订、超时、不完整或失败推理以及未支持的目标/原语/版本均拒绝，不产生提案。接收成功后先消耗当前请求再发布。完全相同的已接收结果重放为空操作；同一 ID 的结果内容变化则拒绝。重复结果和相同编译重放都不能重复提案。错误通过 owner 输入失败边界呈现。

owner 图分发同步且不具事务性。推理忙碌时，新编译可能在转换器已经设置新 ID 后失败，也可能在设置前失败，取决于图遍历顺序。未提交的请求不会产生提案。部分分发失败后应先完成或取消已有推理，再使用新的编译 ID。请求围栏检查身份和本地请求期限，不在执行时重新检查上下文片段的源新鲜度。此提案边界不提供自动迭代或事务提交保证。

提案沿用 `primitive_proposal@v0.2`：配置的 backend、device、primitive、version、`target_id`，验证后的 arguments，以及带时区的 UTC `expires_at`。这是需要下游执行记账和 EOS 准入的本地提案，不是可执行硬件命令。本切片不提供 Mission 调度或自动迭代。

### Stop

Stop 在节点锁下关闭准入并清除当前请求，无阻塞 I/O。Stop 后输入拒绝，就绪变为 false。已发布提案由下游处理生命周期；本地 Stop 不代表 EOS 物理 Stop。

## 设置

<!-- ei-node:ei.cognition.output.translator@v0.2:settings:start -->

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

<!-- ei-node:ei.cognition.output.translator@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-cognition]: <../cognition_cn.md>
[doc:node.ei-cognition.output:en]: <../../../../../docs/specs/node/ei/cognition/output.md>
[doc:nodes.ei.cognition.context]: <context_cn.md>
[doc:nodes.ei.cognition.model]: <model_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.cognition]: <../../../../api/type/cognition_cn.md>
<!-- doc-links:end -->
