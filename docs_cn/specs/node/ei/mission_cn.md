<a id="ei-mission-节点"></a>

# EI Mission

[English][doc:nodes.ei.mission:en] | [系统架构][doc:system.overview] > EI Mission

EI Mission 记录操作员目标并执行与该目标对应的一份计划。Mission 是更通用的容器，当前运行中保留为空对象。

| 层级 | 当前职责 |
| --- | --- |
| Mission | 为未来的通用任务组织保留。 |
| 计划 | 绑定一个目标，包含一组顺序执行的步骤。 |
| 步骤 | 在同一 Dispatcher 内接纳一个或多个动作。前一步骤确认结果后，才进入下一步。 |
| 动作 | 调用一个经准入的机器人部件控制项。同一步骤中任意两个动作的硬件部件目标集合不得相交。 |

## 节点如何协作

模型以 `robot_task/3` 输出完整计划。Execute 使用 Environment 保留的目标和冻结快照，校验计划后将完整的步骤批次发给 EOS Dispatcher。Dispatcher 将步骤分发到选定硬件，Execute 读取回执，默认根据新鲜观测验证整个步骤的效果。[命令][doc:nodes.ei.bridge.command]、[Dispatcher 部件][doc:nodes.eos.dispatcher]

Environment 向下一次请求提供当前计划、当前步骤及简要目标历史。System 2 与 History 保留已完成的模型回复。操作员按钮通过独立的 Trigger 和 EOS 演示技能链路执行。[上下文][doc:nodes.ei.cognition.context]、[决策][doc:node.ei-mission.decision]、[输入][doc:node.ei-bridge.input]、[演示技能][doc:nodes.eos.skill]

优先队列为规划器选择待处理任务。内置规划器仍需验证模型包接线。Remember 和 Recall 通过直接调用运行。[队列][doc:node.ei-mission.queue]、[记忆][doc:node.ei-mission.memory]

<!-- doc-links:start -->
[doc:node.ei-bridge.input]: <system/transfer/trigger_cn.md>
[doc:node.ei-mission.decision]: <mission/decision_cn.md>
[doc:node.ei-mission.memory]: <mission/memory_cn.md>
[doc:node.ei-mission.queue]: <mission/queue_cn.md>
[doc:nodes.ei.bridge.command]: <mission/command_cn.md>
[doc:nodes.ei.cognition.context]: <cognition/context_cn.md>
[doc:nodes.ei.mission:en]: <../../../../docs/specs/node/ei/mission.md>
[doc:nodes.eos.dispatcher]: <../eos/dispatcher/parts_cn.md#doc-nodes-eos-dispatcher>
[doc:nodes.eos.skill]: <../eos/skill/demo_cn.md#doc-nodes-eos-skill>
[doc:system.overview]: <../../../architecture_cn.md>
<!-- doc-links:end -->
