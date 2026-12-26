# Memory

<a id="direct-memory"></a><a id="直接调用记忆"></a><a id="doc-sdk-ei-library-direct-call-memory"></a><a id="memory-记忆引用载荷与行为"></a><a id="记忆引用载荷与行为"></a><a id="memory-memoryreferencev02-结构"></a><a id="memory_referencev02-结构"></a><a id="memory-调用载体与时序"></a><a id="调用载体与时序-2"></a>

[English][doc:node.ei-mission.memory:en] | [EI Mission][doc:nodes.ei.mission] > Memory | [声明](../../../../../ei/node/mission/memory/history.py)

`ei.mission.memory.history@v0.2` 从当前记录构建持久历史。将 Environment、Plan 和 Execute 的 `current` 输出连接到 Memory 的 `current` 输入，并将 Memory 的 `context` 输出连接到 Environment 的排队反馈输入 `memory`。两条连接均通过进程内事件传递 `mission_event@v0.1`。

Memory 按原文读取操作员的 UTF-8 Mission 文档，并保存所选 Context 记录、Plan 状态、Python 结果与错误以及执行结果。图像只记录引用，帧字节留在原始路径。已结束任务的记录会压缩，供上下文召回使用的摘要另外存储。当前 Plan 和恢复信息限定在本次 Run 内。新 Run 从持久目标和近期历史开始。

Memory 向 Environment 提供操作员最近一次指令和供模型使用的精简执行历史。历史合并重复错误，为每个已派发步骤保留一份结果，并保留任务结果与简短的 Python 发现。Dispatcher 投递和已验证的实际效果分别呈现。Environment 在每次请求中将这段历史与当前状态合并，完整日志仍可查阅。

收到 `mission_replace` 记录时，Memory 检查预期摘要并原子替换整份 Markdown 文档。操作员的并发编辑发生冲突时，保留其修改并将错误写入历史。Memory 在启动时和检测到文件变化时记录 Markdown 原文，包括操作员直接编辑的内容。归属方通过 `mission_memory_v1` 提供实时 `config/mission.md` 及部署专用的数据位置。Stop 关闭日志。

[持久历史设计][doc:design.ei.mission.memory] · [可复用的记忆库][doc:sdk.ei.library.memory-stores-recall]

## Skill

[`ei.mission.memory.skill@v0.2`](../../../../../ei/node/mission/memory/skill.py) 为一组 Environment 和 Decision 服务。节点通过 [SDK 图连接与资源路径][doc:sdk.ei.authoring.graph-connections-and-execution-settings]验证反馈回路并取得 Mission 文件位置。Skill 在启动时一次性读取同级的 [skills 目录][doc:sdk.ei.library.memory-stores-recall]。目录缺失或为空时返回空上下文并禁用工具。无效技能库会导致启动失败。Stop 释放快照和待处理标识。

三条进程内事件连线均使用 `mission_event@v0.1`，各有独立的 EI 端口契约，版本均为 1。

| 连线 | 契约 | 事件类型及数据 |
| --- | --- | --- |
| Environment.skill_query → Skill.query | `skill-query` | `context` 包含字符串 `operator_order_id`、`request_id` 和 `text`。指令标识为 null 时清空状态，不回复。 |
| Decision.skill_request → Skill.request | `skill-request` | `cell` 包含两个标识和有序的[技能操作][doc:node.ei-mission.decision]数组 `operations`。每项含 `op` 和适用的 `name` 或 `query`。 |
| Skill.context → Environment.skill_context | `skill-context` | `context` 包含两个标识、字符串 `next_request_id`、名称和文本对组成的 `candidates` 与 `active` 数组、字符串 `feedback` 和布尔值 `tools`。 |

初始查询保留请求标识。匹配的技能操作消耗该标识，并为下一帧生成新标识。过期或重复操作无法触发续轮。Skill 不向 Plan 或 History 发送操作。

检索最多返回 `candidate_limit` 项，列目录时考虑全部技能。`metadata_max_bytes` 和 `context_max_bytes` 分别限制候选和正文数组的紧凑 UTF-8 JSON 字节数。过大的候选会跳过并报告数量。正文超出预算或超过 `max_loaded` 时整批拒绝。连续查询达到 `max_rounds` 次后，回复禁用工具直至正常 Plan 恢复或收到新指令。被拒绝的批次也计入次数。

## 设置

**`ei.mission.memory.history@v0.2`**

Memory 默认延续当前历史。将 `start_fresh` 设为 true 可在每次 Launch 时为模型开始新的历史记录，并保留此前历史供查阅。当前 Mission 文档会延续到下次运行。将 `record_observations` 设为 false 后，新记录省去观测值和图像引用，继续保存操作员输入及执行历史。将 `model_history_bytes` 设为零，可从模型上下文省略近期日志。已提交的记录仍可查阅。

<!-- ei-node:ei.mission.memory.history@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `start_fresh` | boolean | `false` | false | — |
| `record_observations` | boolean | `true` | false | — |
| `model_history_bytes` | integer | `262144` | false | 0..262144 |

<!-- ei-node:ei.mission.memory.history@v0.2:settings:end -->

**`ei.mission.memory.skill@v0.2`**

<!-- ei-node:ei.mission.memory.skill@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `candidate_limit` | integer | `5` | false | 1..32 |
| `max_loaded` | integer | `3` | false | 1..8 |
| `max_rounds` | integer | `3` | false | 1..16 |
| `metadata_max_bytes` | integer | `8192` | false | 1..65536 |
| `context_max_bytes` | integer | `16384` | false | 1..65536 |

<!-- ei-node:ei.mission.memory.skill@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:design.ei.mission.memory]: <../../../core/ei/memory_cn.md>
[doc:node.ei-mission.decision]: <decision_cn.md>
[doc:node.ei-mission.memory:en]: <../../../../../docs/specs/node/ei/mission/memory.md>
[doc:nodes.ei.mission]: <../mission_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.library.memory-stores-recall]: <../../../core/ei/library_cn.md#doc-sdk-ei-library-memory-stores-recall>
<!-- doc-links:end -->
