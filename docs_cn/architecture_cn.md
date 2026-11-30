<a id="系统边界与执行路径"></a><a id="共享运行基础设施"></a><a id="当前实现与目标的读法"></a>

# 系统架构

从[仓库介绍][doc:project]进入本页。配置操作见[首次使用][doc:isos.first-use]，扩展契约见 [SDK][doc:sdk]。

[文档][doc:docs] · [English][doc:system.overview:en]

**名称：** CLI 命令与归属方契约中的 IsOS 指管理器；项目介绍定义平台名称。

## 系统职责

| 所有者 | 职责 | 实现详情 |
| --- | --- | --- |
| IsOS 管理器 | 保存图、已验证软件包、Apply、部署身份及本地操作员 API | [IsOS Core][doc:design.isos] |
| EI | 认知、Mission 流程、观测准入及执行记账 | [EI Core][doc:design.ei] |
| EOS | 硬件、观测资源、健康及最终执行器准入 | [EOS Core][doc:design.eos] |

**共享基础：** `isos-foundation` 为 IsOS、EI、EOS 提供通用时间、诊断、有界 I/O 和 CPU 传输机制。它由各 owner 加载，不是另一 owner，也不是本地日志必须依赖的中央服务。[基础契约][doc:sdk.foundation] 定义 Rust/Python 边界。准入、资源预算、生命周期策略及 Stop 证明仍由所属 owner 拥有。`isos-infra` 保留给 ML 基础设施；此预留不表示已经实现 ML provider。

```mermaid
flowchart LR
  Operator[操作者: Web / TUI / CLI] --> IsOS[IsOS: 保存图与准入运行]
  IsOS -->|只读已应用投影| EI[EI: 上下文与执行记账]
  IsOS -->|只读已应用投影| EOS[EOS: 资源与 Dispatcher]
  EOS -->|观测与回执| EI
  EI -->|已准入命令| EOS
  EOS -->|Dispatcher 准入| Hardware[硬件或模拟器]
  Hardware -->|样本| EOS
  IsOS -->|选定服务生命周期| Services[已验证包服务]
```

**生命周期与权限：** IsOS 发布保存图和不可变已应用投影。各进程监督直属工作进程，IsOS 还监督选定包服务。图选择能力与连接，所有者准入每个代次及受支持路由。模型回答、声明或兼容载荷不授予执行器路由；Dispatcher 保留最终命令准入。

**当前路径：** 已支持受管所有者执行、兼容本地发布及选定跨所有者路由。参见[模拟器组合][doc:design.isos.robot]和[配置][doc:isos.first-use.vision-model-robot-graph]。直接库调用及进程内组合不代表额外图路由获得资格。

**共享契约：** 各所有者共用契约及选定传输，保持独立状态和权限。[模式／生成器][doc:contracts]、[SDK][doc:sdk]、[服务器][doc:interfaces.servers]和[类型][doc:types]定义接口、名称及独立版本，源码目录不定义这些内容。

<a id="isos"></a><a id="核心整体目的与当前基础"></a><a id="预期系统结构"></a><a id="目标架构尚未实现"></a><a id="从图到执行的统一类型化计划"></a><a id="可移植性与开放软件包生态"></a><a id="可追踪性实验与仿真到实体迁移"></a><a id="ui-重点"></a><a id="跨所有者契约"></a><a id="doc-system-overview-isos"></a>

## IsOS

**部署：** 验证选定图及包内容，创建已应用代次，协调 Run 与 Stop。安装、图准入与执行是不同操作。

**客户端：** 编辑草稿并展示所有者投影；管理器拥有保存字节、修订校验和运行身份。

**证据：** 状态、日志和样本各有含义，不能替代所有者的命令或 Stop 终态。

**机制：** [运行时][doc:design.isos.runtime]、[包准入][doc:design.isos.pkg]、[日志][doc:design.isos.logger]、[节点宿主][doc:design.isos.sdk]、[UI][doc:design.isos.ui.webui]：**操作：** [软件包][doc:packages]、[首次使用][doc:isos.first-use]。

<a id="ei"></a><a id="核心整体结构"></a><a id="已实现的执行路径"></a><a id="算法限制与故障隔离"></a><a id="目标架构与交付顺序"></a><a id="doc-system-overview-ei"></a>

## EI

**领域：** Cognition 拥有模型及模型上下文；Mission 拥有调度、计划、记忆及执行状态；Bridge 拥有外部 I/O 与观测准入；System 组合生命周期。复用领域依赖受支持接口，节点和 System 拥有具体图组合。

**当前执行：** EI 准入具有来源的观测，构建有界上下文并记录结果；它连接配置的外部 EOS 端点。上下文／推理／转换及已验证机器人会话可运行，Mission 编排和直接库组合保持各自可用边界。参见[算法][doc:design.ei]及[图可用性][doc:nodes.ei]。

<a id="eos"></a><a id="全核心组成"></a><a id="已实现基础"></a><a id="未来重点"></a><a id="机器人控制图"></a><a id="doc-system-overview-eos"></a>

## EOS

**运行时：** 验证选定实例，构造硬件／软件节点，管理有界观测及准入交换。

**Dispatcher：** 在释放前检查权限和硬件条件，保留结果身份并隔离不确定执行。

**适配器与网关：** 通过现有执行器准入路径提供设备行为和传输。

**参考：** [运行机制][doc:design.eos]、[内置端口／设置][doc:nodes.eos]、[硬件扩展契约][doc:sdk.eos.hardware]。

> **Tip：** 图无法运行时，按[首次使用][doc:isos.first-use]检查选定包及部署，并通过 [EI][doc:nodes.ei] 和 [EOS][doc:nodes.eos] 参考确认具体节点可用性；仅端口兼容不代表路由受支持。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：docs_cn</summary>

浏览本目录的文档及下级目录。

- [仓库](../README_cn.md)
- 同级文档：
  - [文档地图](README_cn.md)
  - [仓库变更记录](changelog_cn.md)
  - [共享契约与源码资源](contract_cn.md)
  - [贡献指南](contributing_cn.md)
  - [代码与文档规范](conventions.v2.0.1_cn.md)
  - [IsOS 软件包管理器](package_cn.md)
  - [测试与基准结果](testing_cn.md)
- 下级目录：
  - [api/](api/README_cn.md)
  - [core/](core/README_cn.md)
  - [node/](node/README_cn.md)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contracts]: <contract_cn.md>
[doc:design.ei]: <core/ei/README.md>
[doc:design.eos]: <core/eos/README_cn.md>
[doc:design.isos]: <core/isos/README_cn.md>
[doc:design.isos.logger]: <core/isos/logger_cn.md>
[doc:design.isos.pkg]: <core/isos/pkg_cn.md>
[doc:design.isos.robot]: <core/isos/robot_cn.md>
[doc:design.isos.runtime]: <core/isos/runtime_cn.md>
[doc:design.isos.sdk]: <core/isos/sdk_cn.md>
[doc:design.isos.ui.webui]: <core/isos/ui/webui_cn.md>
[doc:docs]: <README_cn.md>
[doc:interfaces.servers]: <api/server_cn.md>
[doc:isos.first-use]: <start/isos_cn.md>
[doc:isos.first-use.vision-model-robot-graph]: <start/isos_cn.md#doc-isos-first-use-vision-model-robot-graph>
[doc:nodes.ei]: <node/ei/README_cn.md>
[doc:nodes.eos]: <node/eos/README_cn.md>
[doc:packages]: <package_cn.md>
[doc:project]: <../README_cn.md>
[doc:sdk]: <api/sdk_cn.md>
[doc:sdk.eos.hardware]: <api/sdk/eos/hardware_cn.md>
[doc:sdk.foundation]: <api/sdk/foundation_cn.md>
[doc:system.overview:en]: <../docs/architecture.md>
[doc:types]: <api/type_cn.md>
<!-- doc-links:end -->
