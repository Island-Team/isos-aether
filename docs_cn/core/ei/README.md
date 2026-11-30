# EI Core

EI 机制按状态或计算的所有者组织。[架构][doc:system.overview.ei]定义系统边界，[首次使用][doc:ei.first-use]负责操作流程，[节点目录][doc:nodes.ei]负责具体端口和设置。

| 所有者 | 机制 |
| --- | --- |
| [Cognition 上下文][doc:design.ei.cognition.context] | 面向消费端的组装、来源归属、预算与排序。 |
| [Cognition 模型][doc:design.ei.cognition.model] | 注入模型客户端与推理生命周期。 |
| [Mission 调度][doc:design.ei.mission.missions] | 准入、优先级、文档与生命周期。 |
| [Decision][doc:design.ei.mission.decision] | Plan、执行推进与可选协调。 |
| [Memory][doc:design.ei.mission.memory] | 持久记录、整合、关键词及可选向量召回。 |
| [Bridge][doc:design.ei.runtime.bridge] | 外部发现、证据准入、操作协调恢复与投影。 |
| [System 运行时][doc:design.ei.runtime.runtime] | 组合、监督、就绪与恢复。 |
| [节点运行时][doc:design.ei.runtime.sdk] | 发现、本地路由、构造与关闭。 |

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [Core 运行机制][doc:design]

**深入阅读：**

- [上下文与提示词组装][doc:design.ei.cognition.context]
- [EI 模型推理运行时][doc:design.ei.cognition.model]
- [决策：从 Mission 语义到原语执行][doc:design.ei.mission.decision]
- [记忆与召回][doc:design.ei.mission.memory]
- [任务调度与生命周期][doc:design.ei.mission.missions]
- [EI Bridge 设计][doc:design.ei.runtime.bridge]
- [EI 运行时设计][doc:design.ei.runtime.runtime]
- [EI 单文件 SDK 运行时][doc:design.ei.runtime.sdk]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：core/ei</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 下级目录：
  - [cognition/](cognition/)
  - [mission/](mission/)
  - [runtime/](runtime/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design]: <../README_cn.md>
[doc:design.ei.cognition.context]: <cognition/context.md>
[doc:design.ei.cognition.model]: <cognition/model_cn.md>
[doc:design.ei.mission.decision]: <mission/decision.md>
[doc:design.ei.mission.memory]: <mission/memory.md>
[doc:design.ei.mission.missions]: <mission/missions.md>
[doc:design.ei.runtime.bridge]: <runtime/bridge.md>
[doc:design.ei.runtime.runtime]: <runtime/runtime.md>
[doc:design.ei.runtime.sdk]: <runtime/sdk_cn.md>
[doc:ei.first-use]: <../../start/ei_cn.md>
[doc:nodes.ei]: <../../node/ei/README_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:system.overview.ei]: <../../architecture_cn.md#doc-system-overview-ei>
<!-- doc-links:end -->
