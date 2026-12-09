<a id="ei-mission-节点"></a>

# 按优先级选择待处理任务

Mission 将选择下一项待办任务与规划执行方式分开。优先队列可在本地运行；规划器需要经过验证的模型软件包连接，当前不可在图中选用。

Core 中的 `MissionSession` 工作会话模型目前仍是内部实现。下方已实现的队列继续只负责优先级选择，规划器仍不可用。本次变更不为 Mission 生命周期、目标代际、Plan 历史或 Turn 历史增加图节点、路由或端口；这些值仍由 Core 拥有，尚未接入本节点边界。

Working Todo、Attention 和会话 Working Memory 同样只在 Core 内实现。通过 SDK 直接记忆节点召回或保存 `memory_reference@v0.2`，与 `MissionSession.working_memory` 是不同层次；当前没有新的图路由把 Todo 或 Attention 连接到规划器或 Bridge。

任务调度、规划与记忆的内部设计见[任务调度与生命周期][doc:design.ei.mission.missions]、[决策设计][doc:design.ei.mission.decision]和[记忆设计][doc:design.ei.mission.memory]。记忆节点的直接调用接口见 [EI SDK][doc:sdk.ei.library.direct-call-memory]。

## 本节节点

- [Mission 队列节点][doc:node.ei-mission.queue]
- [Mission 决策节点][doc:node.ei-mission.decision]

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [认知与任务执行][doc:nodes.ei]

**深入阅读：**

- [Mission 队列节点][doc:node.ei-mission.queue]
- [Mission 决策节点][doc:node.ei-mission.decision]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/ei</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [接收与转发 EI 观测和事件](bridge_cn.md)
  - [EI 认知节点](cognition_cn.md)
- 下级目录：
  - [bridge/](bridge/)
  - [cognition/](cognition/)
  - [mission/](mission/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.ei.mission.decision]: <../../core/ei/decision_cn.md>
[doc:design.ei.mission.memory]: <../../core/ei/memory_cn.md>
[doc:design.ei.mission.missions]: <../../core/ei/mission-queue_cn.md>
[doc:node.ei-mission.decision]: <mission/decision_cn.md>
[doc:node.ei-mission.queue]: <mission/queue_cn.md>
[doc:nodes.ei]: <../ei_cn.md>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.ei.library.direct-call-memory]: <../../core/ei/library_cn.md#doc-sdk-ei-library-direct-call-memory>
<!-- doc-links:end -->
