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

## 目标 demo 片段

```mermaid
flowchart TB
  Goal[目标] --> Context[上下文]
  Snapshot[EOS 快照] --> Context
  Context -->|C2 请求与绑定图像| Model[模型]
  Context -->|C3 arm| Bridge[命令桥接]
  Context -->|当前 snapshot| Bridge
  Model -->|C3 决策文本| Bridge
  Model -->|C2 result 与终态| Context
  Bridge -->|C3 feedback| Context
  Context -->|合格 target| Execute[执行器]
  Execute -->|C4 内部 step| Bridge
  Bridge -->|C4 robot_command| EOS[EOS]
  EOS -->|C4 回执| Context
  EOS -->|C4 回执| Bridge
```

**计划。** 首个基准测试里程碑（M1）中，System 2 使用通用模型选择下一动作。System 1 通过现有有界执行器执行所选动作。Context 拥有 session，可在内部改变语义内容。新增 arm/result 绑定在实现和准入前仍属目标工作。下图使用四个契约标签：硬件能力与可用性（C1）、模型请求与结果（C2）、arm、决策与反馈（C3），以及命令、回执与 Stop（C4）。

`context.robot` 持有一个会话，并汇总操作员目标、C1 快照和选定图像。`model.llama` 执行 System 2 推理。`bridge.command.dispatch` 验证决策并将命令送往 EOS 入口和 Dispatcher。EOS 将同一实际回执返回上下文和命令桥接。

执行器是 context 拥有的实现 helper，不是额外图节点；直接命令模式跳过 helper。Bridge 仅从声明的 context 路径接受内部 step，模型文本不能冒充。返回边经过准入的有状态 context 边界。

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
[doc:ei.first-use]: <../../start/ei_cn.md>
[doc:sdk.ei.authoring]: <ei/node-sdk_cn.md>
[doc:sdk.ei.library]: <ei/library_cn.md>
[doc:sdk.ei.worker]: <ei/worker_cn.md>
[doc:system.overview]: <../../architecture_cn.md>
[doc:system.overview.ei]: <../../architecture_cn.md#doc-system-overview-ei>
<!-- doc-links:end -->
