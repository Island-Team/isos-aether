<a id="ei-mission-节点"></a>

# 按优先级选择待处理任务

[English][doc:nodes.ei.mission:en] | [系统架构][doc:system.overview] > 按优先级选择待处理任务

Mission 记录当前 Run 的模型结果。本地优先级队列选择下一个待处理任务；规划器需要模型软件包连线通过验证后才能在图中选择。

Core 中的 `MissionSession` 工作会话模型目前仍是内部实现。下方已实现的队列继续只负责优先级选择，规划器仍不可用。本次变更不为 Mission 生命周期、目标代际、Plan 历史或 Turn 历史增加图节点、路由或端口；这些值仍由 Core 拥有，尚未接入本节点边界。

Working Todo、Attention 和会话 Working Memory 同样只在 Core 内实现。通过 SDK 直接记忆节点召回或保存 `memory_reference@v0.2`，与 `MissionSession.working_memory` 是不同层次；当前没有新的图路由把 Todo 或 Attention 连接到规划器或 Bridge。

任务调度、规划与记忆的内部设计见[任务调度与生命周期][doc:design.ei.mission.missions]、[决策设计][doc:design.ei.mission.decision]和[记忆设计][doc:design.ei.mission.memory]。记忆节点的直接调用接口见 [EI SDK][doc:sdk.ei.library.direct-call-memory]。

## 本节节点

**[Mission 队列节点][doc:node.ei-mission.queue]。** 按优先级选择待处理任务。

**[Mission 决策节点][doc:node.ei-mission.decision]。** 记录已完成的回复，查看近期历史和提议的命令。

**[直接调用记忆][doc:node.ei-mission.memory]**。

<!-- doc-links:start -->
[doc:design.ei.mission.decision]: <../../core/ei/decision_cn.md>
[doc:design.ei.mission.memory]: <../../core/ei/memory_cn.md>
[doc:design.ei.mission.missions]: <../../core/ei/mission-queue_cn.md>
[doc:node.ei-mission.decision]: <mission/decision_cn.md>
[doc:node.ei-mission.memory]: <mission/memory_cn.md>
[doc:node.ei-mission.queue]: <mission/queue_cn.md>
[doc:nodes.ei.mission:en]: <../../../../docs/specs/node/ei/mission.md>
[doc:sdk.ei.library.direct-call-memory]: <mission/memory_cn.md#doc-sdk-ei-library-direct-call-memory>
[doc:system.overview]: <../../../architecture_cn.md>
<!-- doc-links:end -->
