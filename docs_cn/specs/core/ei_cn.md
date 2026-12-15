<a id="ei-core"></a>

# 上下文、推理与任务执行

[English][doc:design.ei:en] | [系统架构][doc:system.overview] > 上下文、推理与任务执行

具身智能（EI）将已准入的观测和操作员目标转化为动作请求。Cognition 组织上下文并执行推理，Mission 调度和跟踪任务，Bridge 与已配置的具身操作系统（EOS）端点交换数据，System 监督运行时。EI 使用 `ei` 节点命名空间，其执行器请求由 EOS 准入。

[架构][doc:system.overview.ei]定义系统边界，[首次使用][doc:ei.first-use]负责操作流程，节点目录负责具体端口和设置。

**Cognition。** 上下文与模型模块准备输入并运行推理。

- **[上下文组装与排序][doc:design.ei.cognition.context]。** 面向消费端的组装、来源归属、预算与排序。
- **[模型客户端与推理生命周期][doc:design.ei.cognition.model]。** 注入模型客户端与推理生命周期。

**Mission。** 调度、决策和记忆模块跟踪任务及其结果。

- **[Mission 调度][doc:design.ei.mission.missions]。** 准入、优先级、文档与生命周期。
- **[计划推进与执行][doc:design.ei.mission.decision]。** Plan、执行推进与可选协调。
- **[记忆整合与召回][doc:design.ei.mission.memory]。** 持久记录、整合、关键词及可选向量召回。

**Bridge。** 外部边界负责发现、观测和操作交换。

- **[外部服务发现与观测准入][doc:design.ei.runtime.bridge]。** 外部发现、证据准入、操作协调恢复与投影。

**System 与 SDK。** EI 从管理器的已验证清单读取贡献声明。System 根据声明选择进程内 C ABI 适配器或直属阶段工作进程。阶段工作进程通过私有套接字同步回复。异步工作进程发布及任务调度需要另行扩展协议。

- **[任务运行时的监督与恢复][doc:design.ei.runtime.runtime]。** 组合、监督、就绪与恢复。
- **[Python 节点发现与本地路由][doc:design.ei.runtime.sdk]。** 发现、本地路由、构造与关闭。
- **[EI 节点软件开发工具包（SDK）][doc:sdk.ei.authoring]。** 节点声明、载荷、设置与编译定义。
- **[EI worker 接口][doc:sdk.ei.worker]。** 软件包 worker、激活节点与直接阶段调用。
- **[EI 库][doc:sdk.ei.library]。** 可复用服务与节点直接调用接口。

## MuJoCo 图

[Observations 与 Environment][doc:nodes.ei.cognition.context] 将 EOS 池、Memory 和操作员文本组合为模型输入。[Mission][doc:nodes.ei.mission] 运行模型的 Python 单元、应用计划编辑，并通过 Execute 提交所选步骤。EOS Dispatcher 负责命令准入。System Transfer 将当前记录传给 Memory，供下一轮使用。[图与数据流][doc:design.isos.robot]

<!-- doc-links:start -->
[doc:design.ei.cognition.context]: <ei/context_cn.md>
[doc:design.ei.cognition.model]: <ei/inference_cn.md>
[doc:design.ei.mission.decision]: <ei/decision_cn.md>
[doc:design.ei.mission.memory]: <ei/memory_cn.md>
[doc:design.ei.mission.missions]: <ei/mission-queue_cn.md>
[doc:design.ei.runtime.bridge]: <ei/bridge_cn.md>
[doc:design.ei.runtime.runtime]: <ei/supervision_cn.md>
[doc:design.ei.runtime.sdk]: <ei/node-host_cn.md>
[doc:design.ei:en]: <../../../docs/specs/core/ei.md>
[doc:design.isos.robot]: <isos/robot_cn.md>
[doc:ei.first-use]: <../../start/ei_cn.md>
[doc:node.ei-mission.decision]: <../node/ei/mission/decision_cn.md>
[doc:nodes.ei.bridge.command]: <../node/ei/mission/command_cn.md>
[doc:nodes.ei.cognition.context]: <../node/ei/cognition/context_cn.md>
[doc:sdk.ei.authoring]: <ei/node-sdk_cn.md>
[doc:sdk.ei.library]: <ei/library_cn.md>
[doc:sdk.ei.worker]: <ei/worker_cn.md>
[doc:system.overview]: <../../architecture_cn.md>
[doc:system.overview.ei]: <../../architecture_cn.md#doc-system-overview-ei>
<!-- doc-links:end -->
