<a id="ei-core"></a>

# 上下文、推理与任务执行

具身智能（EI，Embodied Intelligence，节点命名空间为 `ei`）将观测与操作员目标转化为上下文、计划和动作请求。Cognition 组装上下文并执行推理，Mission 调度和跟踪任务，Bridge 与已配置的具身操作系统（EOS，Embodied OS）端点交换数据，System 监督运行时。执行器命令由 EOS 准入。

[架构][doc:system.overview.ei]定义系统边界，[首次使用][doc:ei.first-use]负责操作流程，[节点目录][doc:nodes.ei]负责具体端口和设置。

- **[上下文组装与排序][doc:design.ei.cognition.context]** 面向消费端的组装、来源归属、预算与排序。
- **[模型客户端与推理生命周期][doc:design.ei.cognition.model]** 注入模型客户端与推理生命周期。
- **[Mission 调度][doc:design.ei.mission.missions]** 准入、优先级、文档与生命周期。
- **[计划推进与执行][doc:design.ei.mission.decision]** Plan、执行推进与可选协调。
- **[记忆整合与召回][doc:design.ei.mission.memory]** 持久记录、整合、关键词及可选向量召回。
- **[外部服务发现与观测准入][doc:design.ei.runtime.bridge]** 外部发现、证据准入、操作协调恢复与投影。
- **[任务运行时的监督与恢复][doc:design.ei.runtime.runtime]** 组合、监督、就绪与恢复。
- **[Python 节点发现与本地路由][doc:design.ei.runtime.sdk]** 发现、本地路由、构造与关闭。
- **[EI 节点软件开发工具包（SDK）][doc:sdk.ei.authoring]** 节点声明、载荷、设置与编译定义。
- **[EI worker 接口][doc:sdk.ei.worker]** 软件包 worker、激活节点与直接阶段调用。
- **[EI 库][doc:sdk.ei.library]** 可复用服务与节点直接调用接口。

## 目标 demo 片段

**计划中的首个基准测试里程碑（M1）：** System 2 使用通用模型选择下一动作。System 1 通过现有有界执行器执行所选动作。Context 拥有 session，可在内部改变语义内容。新增 arm/result 绑定在实现和准入前仍属目标工作。下图使用四个契约标签：硬件能力与可用性（C1）、模型请求与结果（C2）、arm、决策与反馈（C3），以及命令、回执与 Stop（C4）。

```mermaid
flowchart TB
  Goal[操作员目标] --> Context[context.robot: 一个 session]
  Snapshot[EOS C1 快照与选定图像] --> Context
  Context -->|C2 请求与绑定图像| Model[model.llama: System 2 推理]
  Context -->|C3 arm| Bridge[bridge.command.dispatch: 验证决策]
  Context -->|当前 snapshot| Bridge
  Model -->|C3 决策文本| Bridge
  Model -->|C2 result 与终态| Context
  Bridge -->|C3 feedback| Context
  Context -->|合格 target| Execute[现有有界执行器: System 1]
  Execute -->|C4 内部 step| Bridge
  Bridge -->|C4 robot_command| EOS[EOS ingress 与 Dispatcher]
  EOS -->|C4 实际回执| Context
  EOS -->|C4 同一实际回执| Bridge
```

执行器是 context 拥有的实现 helper，不是额外图节点；直接命令模式跳过 helper。Bridge 仅从声明的 context 路径接受内部 step，模型文本不能冒充。返回边经过准入的有状态 context 边界。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [核心模块][doc:design.core]

**深入阅读：**

- [EI 节点编写与发现][doc:sdk.ei.authoring]
- [EI 库接口][doc:sdk.ei.library]
- [EI worker 与宿主接口][doc:sdk.ei.worker]
- [上下文与提示词组装][doc:design.ei.cognition.context]
- [模型客户端与推理生命周期][doc:design.ei.cognition.model]
- [决策：从 Mission 语义到原语执行][doc:design.ei.mission.decision]
- [记忆与召回][doc:design.ei.mission.memory]
- [任务调度与生命周期][doc:design.ei.mission.missions]
- [外部服务发现与观测准入][doc:design.ei.runtime.bridge]
- [任务运行时的监督与恢复][doc:design.ei.runtime.runtime]
- [Python 节点发现与本地路由][doc:design.ei.runtime.sdk]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [硬件资源与命令准入](eos_cn.md)
  - [图部署与进程监督](isos_cn.md)
- 下级目录：
  - [ei/](ei/)
  - [eos/](eos/)
  - [isos/](isos/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.core]: <../core_cn.md>
[doc:design.ei.cognition.context]: <ei/context_cn.md>
[doc:design.ei.cognition.model]: <ei/inference_cn.md>
[doc:design.ei.mission.decision]: <ei/decision_cn.md>
[doc:design.ei.mission.memory]: <ei/memory_cn.md>
[doc:design.ei.mission.missions]: <ei/mission-queue_cn.md>
[doc:design.ei.runtime.bridge]: <ei/bridge_cn.md>
[doc:design.ei.runtime.runtime]: <ei/supervision_cn.md>
[doc:design.ei.runtime.sdk]: <ei/node-host_cn.md>
[doc:ei.first-use]: <../../start/cli/ei_cn.md>
[doc:nodes.ei]: <../node/ei_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.ei.authoring]: <ei/node-sdk_cn.md>
[doc:sdk.ei.library]: <ei/library_cn.md>
[doc:sdk.ei.worker]: <ei/worker_cn.md>
[doc:system.overview.ei]: <../../architecture_cn.md#doc-system-overview-ei>
<!-- doc-links:end -->
