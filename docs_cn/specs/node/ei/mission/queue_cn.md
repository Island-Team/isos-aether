# Plan

<a id="mission_queue_cn"></a><a id="mission_queue_cn--cognition--missions"></a><a id="mission--queue"></a><a id="mission_queue_cn--queue"></a><a id="queue"></a><a id="mission_queue_cn--eimissionqueuepriorityv02"></a><a id="eimissionqueuepriorityv02"></a><a id="目录端口与默认设置"></a>

[English][doc:node.ei-mission.queue:en] | [EI Mission][doc:nodes.ei.mission] > Plan | [声明](../../../../../ei/node/mission/plan/plan.py)

`ei.mission.plan.plan@v0.2` 应用成功 Python 单元的有序编辑，并选择当前任务的下一待执行步骤。

| 端口 | 方向 | 数据类型 | 用途 |
| --- | --- | --- | --- |
| `cell` | 输入，单一来源 | `mission_event@v0.1` | 接收 Mission 单元结果。 |
| `execution` | 动作绑定，单一来源 | `mission_event@v0.1` | 选定 Execute 的 `result` 端口。Plan 通过同一次动作提交步骤并读取结果。 |
| `current` | 输出 | `mission_event@v0.1` | 将当前任务与步骤、单元输出、拟议 Mission 文件替换及已完成任务结果发送给 Memory。 |

**技能查询。** 收到[技能请求][doc:node.ei-mission.decision]时，Plan 将单元的 `skill_requests`、请求标识及指令标识转发给 Memory，不修改任务、不发布 Plan 恢复标识，也不调度待执行步骤。

步骤保留插入顺序。设置任务会将它移到列表首位，设为当前任务。可以替换和移除待执行的步骤。待执行步骤运行结束或被移除后，任务可结束。若编辑批次无效，则保留当前任务列表并将错误送往 Memory。Mission 文件替换携带单元所见版本的摘要，供 Memory 检查。

Plan 随 Python 单元结果发送已接受的编辑，并在每份快照中明确记录任务和步骤顺序。任务实例 ID 在任务结束前保持不变。Plan 在提交步骤前发送所请求的动作，Memory 可以显示该请求，并通过下发 ID 关联之后收到的回执。

已连接执行动作时，Plan 每次提交一个步骤。关联操作员指令的单元只能执行归属于该指令的当前任务。打开任务或编辑其步骤时为任务关联指令标识。任务结束后较早的任务可能成为当前任务，其待执行步骤仍留在队列中，等待符合条件的轮次。定时器根据关联的终结结果更新当前步骤后发布下一轮的恢复标识。模型先看到结果，Plan 再发布新的步骤。Stop 结束本次 Run 的 Plan，并隔离尚在处理的工作。[Plan 设计][doc:design.ei.mission.missions]

## 设置

**`ei.mission.plan.plan@v0.2`**

<!-- ei-node:ei.mission.plan.plan@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.mission.plan.plan@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:design.ei.mission.missions]: <../../../core/ei/mission-queue_cn.md>
[doc:node.ei-mission.decision]: <decision_cn.md>
[doc:node.ei-mission.queue:en]: <../../../../../docs/specs/node/ei/mission/queue.md>
[doc:nodes.ei.mission]: <../mission_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
