# EI Mission 节点

<a id="mission_queue_cn"></a><a id="mission_queue_cn--cognition--missions"></a><a id="mission--queue"></a>

## Mission / queue

<a id="mission_queue_cn--queue"></a><a id="queue"></a><a id="mission_queue_cn--eimissionqueuepriorityv02"></a><a id="eimissionqueuepriorityv02"></a>

### ei.mission.queue.priority@v0.2

演示图在 `ei/mission/queue/pending` 包含该已实现队列，其可选端口未连接。收到显式输入前保持空闲，不编排上下文/推理分支。

<a id="目录端口与默认设置"></a>
**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `intent` | `mission_intent@v0.2` | `in_process` / `event` | 可选; `one` |
| 输入 | `result` | `operation_result@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `selected` | `selected_mission@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `lifecycle` | `mission_lifecycle@v0.2` | `in_process` / `event` | 可选; `one` |

简要模式：`selected_mission@v0.2` 当前只要求 JSON object，`json_v1` / `application/json`，上限 65,536 字节。

队列按优先级选择显式输入的任务，同优先级保持插入顺序。Stop 清空本地队列并关闭输入。直接调用的参数与校验见 [SDK][doc:sdk.ei.worker.direct-stage-calls]。

<a id="mission_decision_cn"></a><a id="mission_decision_cn--cognition--decision"></a><a id="mission--decision"></a>

## Mission / decision

<a id="mission_decision_cn--planner"></a><a id="planner"></a><a id="mission_decision_cn--eimissiondecisionplannerv02"></a><a id="eimissiondecisionplannerv02"></a><a id="doc-nodes-ei-mission-eimissiondecisionplannerv02"></a>

### ei.mission.decision.planner@v0.2

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `selected` | `selected_mission@v0.2` | `in_process` / `event` | 可选; `one` |
| 输入 | `snapshot` | `context_snapshot@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `proposal` | `primitive_proposal@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `plan_state` | `plan_state@v0.2` | `in_process` / `event` | 可选; `one` |

简要模式：`context_snapshot@v0.2`, `primitive_proposal@v0.2`, `selected_mission@v0.2` 当前只要求 JSON object，`json_v1` / `application/json`，上限 65,536 字节。

**可用性：** 图选择以 missing_model_package 拒绝，未提供已验证模型包接线。直接调用无模型时输出 abstained / missing_model，不产生运动。Stop 关闭输入；直接调用契约见 [SDK][doc:sdk.ei.worker.direct-stage-calls]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [EI 内置节点][doc:nodes.ei]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：node/ei</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [EI 内置节点](README_cn.md)
  - [EI Bridge 节点](bridge_cn.md)
- 下级目录：
  - [bridge/](bridge/)
  - [cognition/](cognition/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.ei]: <README_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.ei.worker.direct-stage-calls]: <../../api/sdk/ei/worker_cn.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
