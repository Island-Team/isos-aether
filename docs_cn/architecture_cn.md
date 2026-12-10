<a id="系统边界与执行路径"></a><a id="共享运行基础设施"></a><a id="当前实现与目标的读法"></a>

# 系统架构

IsOS 平台通过保存图协调部署、认知与硬件执行。Island OS（IsOS）管理器准备和监督部署。具身智能（Embodied Intelligence，EI）根据目标与观测提出动作。具身操作系统（Embodied OS，EOS）负责设备观测和执行器命令准入。

<a id="系统职责"></a>

[English][doc:system.overview:en]

## 部署与数据流

操作员通过 CLI、TUI 或工作台选择图。IsOS 管理器验证包、Apply 保存的修订，并为 EI 和 EOS 准备只读配置。运行时，EOS 向 EI 提供观测和回执，EI 向 EOS 提交命令请求，EOS 经 Dispatcher 准入后才向设备释放命令。

```mermaid
flowchart TD
    Operator["操作员"] --> Manager["IsOS 管理器"]
    Manager -->|应用配置| EI["EI"]
    Manager -->|应用配置| EOS["EOS"]
    EOS -->|观测与回执| EI
    EI -->|命令请求| EOS
    EOS -->|Dispatcher 准入| Device["设备或模拟器"]
    Device -->|观测样本| EOS
```

管理器协调 Run 和 Stop。各核心监督自己的直属工作进程，IsOS 管理器还监督选定 EOS 硬件节点绑定的软件包服务。客户端可读取支持的 EOS 图像和状态，用于显示和诊断。

<a id="扩展接口"></a><a id="doc-system-overview-unified-extensions"></a>

## 图与共享接口

**节点与节点类型**。类型声明执行核心、端口、设置和实现。图中的节点是该类型的实例，有独立路径和配置。

**端口与数据类型**。输入和输出端口引用版本化的数据类型，确定载荷的格式和含义。图中的边连接来源输出与接收输入。归属方依据投递契约和支持的路由决定能否准入。

**软件包**。外部软件包以精确发行版提供额外的节点类型、数据类型或实现。已验证的包贡献与内置声明进入同一选定目录。图通过类型 ID 选择内置类型。选择外部类型时还提供软件包锁定，由 IsOS 解析为精确的已验证发行版。

[API 概览][doc:interfaces]定义节点、端口、数据类型和软件包的公开契约。

<a id="isos"></a><a id="核心整体目的与当前基础"></a><a id="预期系统结构"></a><a id="目标架构尚未实现"></a><a id="从图到执行的统一类型化计划"></a><a id="可移植性与开放软件包生态"></a><a id="可追踪性实验与仿真到实体迁移"></a><a id="ui-重点"></a><a id="跨所有者契约"></a><a id="doc-system-overview-isos"></a>

## IsOS

IsOS 管理器拥有保存图、软件包验证及部署身份。它的图节点集中在 **UI 层**，负责接收操作员输入并呈现部署状态。应用、领域与运行时模块承接客户端请求、图与软件包准入，以及进程监管。[IsOS 设计规格][doc:design.isos]

<a id="初始化到运行的交接"></a><a id="部署交接"></a>

Apply 将保存图绑定到已验证的输入并生成归属方配置。Run 复核这一绑定后启动所选组件。[部署设计][doc:design.isos.runtime]

<a id="ei"></a><a id="核心整体结构"></a><a id="已实现的执行路径"></a><a id="算法限制与故障隔离"></a><a id="目标架构与交付顺序"></a><a id="doc-system-overview-ei"></a>

## EI

EI 拥有认知与执行记账。**Bridge** 负责观测准入与对外交换。**Cognition** 整理上下文并调用模型。**Mission** 管理任务、计划、记忆与执行状态。**System** 负责组合与监管，为这些层提供生命周期支持。[EI 设计规格][doc:design.ei]

<a id="eos"></a><a id="全核心组成"></a><a id="已实现基础"></a><a id="未来重点"></a><a id="机器人控制图"></a><a id="doc-system-overview-eos"></a>

## EOS

EOS 拥有设备接入、观测资源与执行器命令准入。**Hardware** 接入设备或模拟器，**Pool** 保留类型化样本，**Interface** 对外提供观测与请求入口。**Inference** 处理受支持的传感输入，**Skill** 准备控制目标，**Dispatcher** 决定是否释放执行器命令。[EOS 设计规格][doc:design.eos]

<a id="doc-system-overview-time-trace"></a><a id="以时间为主线的部署与数据追踪"></a>

[运行设计规格][doc:design.core]解释各核心如何实现这些边界，包括[部署与数据追踪][doc:system.overview.time-trace]。

<!-- doc-navigation:start -->
<details>
<summary>目录：docs_cn</summary>

浏览本目录的文档及下级目录。

- [仓库](../README_cn.md)
- 同级文档：
  - [文档地图](README_cn.md)
  - [API](api_cn.md)
  - [仓库变更记录](changelog_cn.md)
  - [贡献指南](contributing_cn.md)
  - [代码与文档规范](conventions.v2.0.3_cn.md)
  - [IsOS 统一发布](release_cn.md)
  - [运行时实现规格](specs_cn.md)
  - [IsOS 首次使用](start_cn.md)
- 下级目录：
  - [api/](api/)
  - [specs/](specs/)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.core]: <specs_cn.md#doc-specs-core>
[doc:design.ei]: <specs/core/ei_cn.md>
[doc:design.eos]: <specs/core/eos_cn.md>
[doc:design.isos]: <specs/core/isos_cn.md>
[doc:design.isos.runtime]: <specs/core/isos/deployment_cn.md>
[doc:interfaces]: <api_cn.md>
[doc:system.overview.time-trace]: <specs/core/isos/deployment_cn.md#doc-system-overview-time-trace>
[doc:system.overview:en]: <../docs/architecture.md>
<!-- doc-links:end -->
