# 队列

[English][doc:node.ei-mission.queue:en] | [EI Mission][doc:nodes.ei.mission] | [`priority`](../../../../../ei/node/mission/queue/priority.py)

内置节点 `ei.mission.queue.priority@v0.2` 按优先级选择待处理任务，同优先级按插入顺序选择。演示图中 `ei/mission/queue/pending` 的可选连接保持断开。

<a id="mission_queue_cn"></a><a id="mission_queue_cn--cognition--missions"></a><a id="mission--queue"></a><a id="mission_queue_cn--queue"></a><a id="queue"></a><a id="mission_queue_cn--eimissionqueuepriorityv02"></a><a id="eimissionqueuepriorityv02"></a><a id="目录端口与默认设置"></a>

## 端口

队列接受任务意图后才开始处理。端口使用进程内事件，通向规划器的路由受规划器可用性约束。

**`intent`**，输入，仅所有者注入，`mission_intent@v0.2`\
向本地队列添加待处理任务。

**`result`**，输入，可选连接，`operation_result@v0.2`\
报告待处理任务的终态结果。

**`selected`**，输出，可选连接，`selected_mission@v0.2`\
在准入或重新选择后发布选中的任务。

**`lifecycle`**，输出，可选连接，`mission_lifecycle@v0.2`\
发布已接受的操作终态结果。

## 类型

链接中的契约定义 JSON 序列化。示例用 protobuf 文本记法展示对应字段。

**`intent`**，`mission_intent@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
mission_id: "mission-1"
text: "Observe the workspace."
priority: 0
```

**`result`**，`operation_result@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
mission_id: "mission-1"
state: "completed"
```

**`selected`**，`selected_mission@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
mission_id: "mission-1"
text: "Observe the workspace."
priority: 0
```

**`lifecycle`**，`mission_lifecycle@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
mission_id: "mission-1"
state: "completed"
```

## 限制与安全

Stop 清空待处理任务及当前选择，并关闭输入。

**`intent`**。队列最多容纳八个任务。拒绝重复 ID、长度不在 1–128 个字符内的 ID、长度不在 1–4,096 个字符内的文本，以及非整数或超出 −100 至 100 的优先级。默认优先级为 0。

**`result`**。任务必须在队列中。接受的终态为 `completed`、`failed` 和 `cancelled`。

**`selected`**。空队列不发布选择。

**`lifecycle`**。拒绝结果时不发布生命周期事件。

### 设置

**`ei.mission.queue.priority@v0.2`**

<!-- ei-node:ei.mission.queue.priority@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.mission.queue.priority@v0.2:settings:end -->

## 链接与验证

通过 [EI 直接调用 SDK][doc:sdk.ei.worker.direct-stage-calls] 核对所有者调用的准入与校验。

<!-- doc-links:start -->
[doc:node.ei-mission.queue:en]: <../../../../../docs/specs/node/ei/mission/queue.md>
[doc:nodes.ei.mission]: <../mission_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker_cn.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
