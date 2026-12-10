# Mission 队列节点

[English][doc:node.ei-mission.queue:en] | [按优先级选择待处理任务][doc:nodes.ei.mission] > Mission 队列节点

EI 使用 Mission 队列选择待处理任务。优先级节点为本地图执行该选择。

<a id="mission_queue_cn"></a><a id="mission_queue_cn--cognition--missions"></a><a id="mission--queue"></a><a id="mission_queue_cn--queue"></a><a id="queue"></a><a id="mission_queue_cn--eimissionqueuepriorityv02"></a><a id="eimissionqueuepriorityv02"></a>

## ei.mission.queue.priority@v0.2

队列按优先级选择显式输入的任务，同优先级保持插入顺序。演示图在 `ei/mission/queue/pending` 包含该已实现队列，其可选端口未连接。收到显式输入前保持空闲，不编排上下文/推理分支。

<a id="目录端口与默认设置"></a>
**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `intent` | `mission_intent@v0.2` | `in_process` / `event` | 可选; `one` |
| 输入 | `result` | `operation_result@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `selected` | `selected_mission@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `lifecycle` | `mission_lifecycle@v0.2` | `in_process` / `event` | 可选; `one` |

简要模式：`selected_mission@v0.2` 当前只要求 JSON object，`json_v1` / `application/json`，上限 65,536 字节。

Stop 清空本地队列并关闭输入。直接调用的参数与校验见 [SDK][doc:sdk.ei.worker.direct-stage-calls]。

<!-- doc-links:start -->
[doc:node.ei-mission.queue:en]: <../../../../../docs/specs/node/ei/mission/queue.md>
[doc:nodes.ei.mission]: <../mission_cn.md>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker_cn.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
