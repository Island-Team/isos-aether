# Memory

<a id="direct-memory"></a><a id="直接调用记忆"></a><a id="doc-sdk-ei-library-direct-call-memory"></a><a id="memory-记忆引用载荷与行为"></a><a id="记忆引用载荷与行为"></a><a id="memory-memoryreferencev02-结构"></a><a id="memory_referencev02-结构"></a><a id="memory-调用载体与时序"></a><a id="调用载体与时序-2"></a>

[English][doc:node.ei-mission.memory:en] | [EI Mission][doc:nodes.ei.mission] > Memory | [声明](../../../../../ei/node/mission/memory/history.py)

`ei.mission.memory.history@v0.2` 从当前记录构建持久历史。将 Environment、Plan 和 Execute 的 `current` 输出连接到 Memory 的 `current` 输入，并将 Memory 的 `context` 输出连接到 Environment 的排队反馈输入 `memory`。两条连接均通过进程内事件传递 `mission_event@v0.1`。

Memory 按原文读取操作员的 UTF-8 Mission 文档，并保存所选 Context 记录、Plan 状态、Python 结果与错误以及执行结果。图像只记录引用，帧字节留在原始路径。已结束任务的记录会压缩，供上下文召回使用的摘要另外存储。当前 Plan 和恢复信息限定在本次 Run 内。新 Run 从持久目标和近期历史开始。

Memory 向 Environment 提供操作员最近一次指令和供模型使用的精简执行历史。历史合并重复错误，为每个已派发步骤保留一份结果，并保留任务结果与简短的 Python 发现。Dispatcher 投递和已验证的实际效果分别呈现。Environment 在每次请求中将这段历史与当前状态合并，完整日志仍可查阅。

**临时查询。** Memory 将携带 `skill_requests` 的 Plan 单元作为 context 事件转发，保留请求和指令标识。该批次不写入日志，也不替换最新 Mission 上下文。[Environment][doc:nodes.ei.cognition.context] 校验标识后在本地处理请求。

收到 `mission_replace` 记录时，Memory 检查预期摘要并原子替换整份 Markdown 文档。操作员的并发编辑发生冲突时，保留其修改并将错误写入历史。Memory 在启动时和检测到文件变化时记录 Markdown 原文，包括操作员直接编辑的内容。归属方通过 `mission_memory_v1` 提供实时 `config/mission.md` 及部署专用的数据位置。Stop 关闭日志。

[持久历史设计][doc:design.ei.mission.memory] · [可复用的记忆库][doc:sdk.ei.library.memory-stores-recall]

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

<!-- doc-links:start -->
[doc:design.ei.mission.memory]: <../../../core/ei/memory_cn.md>
[doc:node.ei-mission.memory:en]: <../../../../../docs/specs/node/ei/mission/memory.md>
[doc:nodes.ei.cognition.context]: <../cognition/context_cn.md>
[doc:nodes.ei.mission]: <../mission_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.library.memory-stores-recall]: <../../../core/ei/library_cn.md#doc-sdk-ei-library-memory-stores-recall>
<!-- doc-links:end -->
