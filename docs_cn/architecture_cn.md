<a id="系统边界与执行路径"></a><a id="共享运行基础设施"></a><a id="当前实现与目标的读法"></a>

# 系统架构

IsOS 通过保存的图协调部署、认知和受控硬件执行。

<a id="系统职责"></a>

管理器准备并监督运行。EI 和 EOS 各自负责运行时及直属工作进程。EOS 向 EI 提供观测，并在命令请求到达设备前执行准入。

**IsOS 管理器。** [部署管理器][doc:design.isos]负责保存图、已验证软件包、Apply、部署标识和本地操作员 API。

**EI。** [认知与执行归属方][doc:design.ei]负责观测准入、上下文、Mission 工作及执行记账。

**EOS。** [硬件归属方][doc:design.eos]管理设备、健康状态与观测资源，其 Dispatcher 负责执行器命令准入。

[English][doc:system.overview:en]

## 部署与数据流

CLI 命令和归属方契约中的 IsOS 指管理器。平台发行包还包含 EI、EOS 和客户端。

外部软件包独立安装，由图显式选择，并在配置和运行时绑定到指定的归属方。系统自身可运行不含软件包依赖的图。

**共享基础：** `isos-foundation` 为 IsOS、EI、EOS 提供通用时间、诊断、有界 I/O 和 CPU 传输机制。它由各 owner 加载，不是另一 owner，也不是本地日志必须依赖的中央服务。[基础契约][doc:sdk.foundation] 定义 Rust/Python 边界。准入、资源预算、生命周期策略及 Stop 证明仍由所属 owner 拥有。`isos-infra` 保留给 ML 基础设施；此预留不表示已经实现 ML provider。

下图展示已支持的归属方路径，包括执行前的 EOS 准入。

```mermaid
flowchart LR
  Operator[操作者: Web / TUI / CLI] --> IsOS[IsOS: 保存图与准入运行]
  IsOS -->|只读已应用投影| EI[EI: 上下文与执行记账]
  IsOS -->|只读已应用投影| EOS[EOS: 资源与 Dispatcher]
  EOS -->|观测与回执| EI
  EI -->|命令请求| EOS
  EOS -->|Dispatcher 准入| Hardware[硬件或模拟器]
  Hardware -->|样本| EOS
  IsOS -->|选定服务生命周期| Services[已验证包服务]
```

引导式和高级工作流共用归属方接口。Web 软件包编辑器和 CLI 可通过 IsOS 校验同一份配置。工作台可引导操作者完成图准入和启动，集成者也可使用明确的修订逐步执行并检查结果。软件包作者可生成受支持的节点模板，也可直接使用同一套 SDK 声明和生命周期契约。[软件包操作][doc:packages] · [节点开发][doc:sdk.node] · [服务接口][doc:interfaces.servers]

**生命周期与权限：** IsOS 发布保存图和不可变已应用投影。各进程监督直属工作进程，IsOS 还监督选定包服务。图选择能力与连接，所有者准入每个代次及受支持路由。模型回答、声明或兼容载荷不授予执行器路由；Dispatcher 保留最终命令准入。

**当前路径：** 已支持受管所有者执行、兼容本地发布及选定跨所有者路由。参见[模拟器组合][doc:design.isos.robot]和[配置][doc:isos.first-use.vision-model-robot-graph]。直接库调用及进程内组合不代表额外图路由获得资格。

**共享契约：** 各所有者共用契约及选定传输，保持独立状态和权限。[数据类型指南][doc:types.descriptors]标明共享载荷与对应源码。[SDK][doc:sdk]和[服务器][doc:interfaces.servers]定义接口及各自的版本。

## 扩展接口

**当前基础。** 内置目录和已验证的软件包发行版共用[节点声明][doc:sdk.node]、[数据类型描述符][doc:types]和[软件包贡献契约][doc:sdk.package]。各归属方仍使用不同的实现适配器，部分图路由依赖具体内置节点 ID 或贡献来源。

**当前边界缺口。** 管理器的[节点事件路由][doc:interfaces.server.isos.node-events]会检查一条由具体演示节点类型组成的链。外部 IsOS UI 工作进程接收工作台请求，图准入拒绝与这些节点相连的边。EI 归属方拒绝会替代内置交付的包路由声明。这些是当前执行限制。[共享数据类型注册表][doc:sdk.node.unified-datatype-registration]已共用描述符身份与冲突规则。

<a id="doc-system-overview-unified-extensions"></a><a id="isos"></a><a id="核心整体目的与当前基础"></a><a id="预期系统结构"></a><a id="目标架构尚未实现"></a><a id="从图到执行的统一类型化计划"></a><a id="可移植性与开放软件包生态"></a><a id="可追踪性实验与仿真到实体迁移"></a><a id="ui-重点"></a><a id="跨所有者契约"></a><a id="doc-system-overview-isos"></a>

## IsOS

IsOS 管理部署生命周期，并向操作客户端提供部署状态。

**部署：** 验证选定图及包内容，创建已应用代次，协调 Run 与 Stop。安装、图准入与执行是不同操作。

**客户端：** 编辑草稿并展示所有者投影；管理器拥有保存字节、修订校验和运行身份。

**证据：** 状态、日志和样本各有含义，不能替代所有者的命令或 Stop 终态。

**机制：** [运行时][doc:design.isos.runtime]、[包准入][doc:design.isos.pkg]、[日志][doc:design.isos.logger]、[节点宿主][doc:design.isos.sdk]、[UI][doc:design.isos.ui.webui]：**操作：** [软件包][doc:packages]、[首次使用][doc:isos.first-use]。

<a id="初始化到运行的交接"></a>

### 部署交接

**部分实现。** Apply 验证并发布不可变配置。Run 复查已记录的输入，并启动选定的归属方和服务。Check 提前提供诊断。目标是补充绑定构建的清单，并通过 IsOS 统一设置入口。

```mermaid
flowchart LR
  subgraph Init["初始化"]
    B["目标 Build：生成产物与注册清单"]
    C["保存的图与部署配置"]
    A["Apply：验证并生成不可变配置"]
    B --> A
    C --> A
  end
  A --> P["已应用的部署"]
  P --> R["Run：复查身份并启动归属方与服务"]
  R --> T["运行时：现有 EI 与 EOS 执行路径"]
```

Build 输出绑定到产品或软件包构建的注册清单，包括节点与数据类型描述符及能力声明。Apply 使用已验证清单、精确软件包选择与保存配置，调用归属方验证并生成不可变部署配置。Run 复查已记录的修订与输入，按依赖顺序启动服务与归属方，等待其报告就绪。

<a id="ei"></a><a id="核心整体结构"></a><a id="已实现的执行路径"></a><a id="算法限制与故障隔离"></a><a id="目标架构与交付顺序"></a><a id="doc-system-overview-ei"></a>

## EI

EI 负责已准入任务的认知与执行记账。

**领域：** Cognition 拥有模型及模型上下文；Mission 拥有调度、计划、记忆及执行状态；Bridge 拥有外部 I/O 与观测准入；System 组合生命周期。复用领域依赖受支持接口，节点和 System 拥有具体图组合。

**当前执行：** EI 准入具有来源的观测，构建有界上下文并记录结果；它连接配置的外部 EOS 端点。上下文／推理／转换及已验证机器人会话可运行，Mission 编排和直接库组合保持各自可用边界。参见[算法][doc:design.ei]及[图可用性][doc:nodes.ei]。

<a id="eos"></a><a id="全核心组成"></a><a id="已实现基础"></a><a id="未来重点"></a><a id="机器人控制图"></a><a id="doc-system-overview-eos"></a>

## EOS

EOS 负责设备访问、观测资源与命令准入。

**运行时：** 验证选定实例，构造硬件／软件节点，管理有界观测及准入交换。

**Dispatcher：** 在释放前检查权限和硬件条件，保留结果身份并隔离不确定执行。

**适配器与网关：** 通过现有执行器准入路径提供设备行为和传输。

**参考：** [运行机制][doc:design.eos]、[内置端口／设置][doc:nodes.eos]、[硬件扩展契约][doc:sdk.eos.hardware]。

> **Tip：** 图无法运行时，按[首次使用][doc:isos.first-use]检查选定包及部署，并通过 [EI][doc:nodes.ei] 和 [EOS][doc:nodes.eos] 参考确认具体节点可用性；仅端口兼容不代表路由受支持。

<a id="doc-system-overview-time-trace"></a>

## 以时间为主线的部署与数据追踪

| 引用 | 作用域与含义 |
| --- | --- |
| 部署 | 管理器签发的带时间戳标识对应一次部署尝试。部署记录绑定图格式版本、精确图摘要和软件包锁定版本。 |
| 节点 | 图内已注册的节点类型和持久化实例索引。删除节点时保留其他实例的索引。运行中的节点由部署和节点引用共同确定。 |
| 端口 | 节点、方向、精确数据类型和稳定槽位。保留声明名称供操作者查询。 |
| 边 | 输出端口和输入端口引用组成的有序对。已部署的图定义传输与交付策略。 |
| 发布 | 部署、输出端口、生产者纪元和序号。边标识发往特定输入的交付。扇出时保留发布引用。 |

发布记录包含源时间和时钟域。生产者纪元用于区分序号重置。仅在时钟身份和纪元允许时比较源时间。本地单调时钟用于调度、延迟和截止时间，UTC 用于操作者查询。在启用追踪的处理边界，记录生成输出时实际使用的输入发布。周期输出可以没有输入引用，融合输出可以引用多个不同时间的输入。

在目标架构中，平台分配部署和节点两类标识。端口、边和发布使用作用域引用。节点内部记录保留在节点内，发布记录需要呈现关联时可携带相应引用。迁移期间现有图路径、所有者围栏、请求和命令契约继续有效。Dispatcher 继续负责持久化准入、重试和 Stop 决策。

当前落地范围包括带时间戳的管理器部署标识、已验证边引用中的节点路径和声明端口名，以及 EOS 池读取中的保留发布来源。持久化图索引、跨所有者发布引用及变换输出的来源关系仍属于目标工作。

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
[doc:design.ei]: <specs/core/ei_cn.md>
[doc:design.eos]: <specs/core/eos_cn.md>
[doc:design.isos]: <specs/core/isos_cn.md>
[doc:design.isos.logger]: <specs/core/isos/logs_cn.md>
[doc:design.isos.pkg]: <specs/core/isos/packages_cn.md>
[doc:design.isos.robot]: <specs/core/isos/robot_cn.md>
[doc:design.isos.runtime]: <specs/core/isos/deployment_cn.md>
[doc:design.isos.sdk]: <specs/core/isos/node-host_cn.md>
[doc:design.isos.ui.webui]: <specs/core/isos/workbench_cn.md>
[doc:interfaces.server.isos.node-events]: <api/server/isos_cn.md#doc-interfaces-server-isos-node-events>
[doc:interfaces.servers]: <api_cn.md#doc-api-servers>
[doc:isos.first-use]: <start_cn.md>
[doc:isos.first-use.vision-model-robot-graph]: <start/cli/mujoco_cn.md#doc-isos-first-use-vision-model-robot-graph>
[doc:nodes.ei]: <specs_cn.md#doc-specs-nodes-ei>
[doc:nodes.eos]: <specs_cn.md#doc-specs-nodes-eos>
[doc:packages]: <start/cli/packages_cn.md>
[doc:sdk]: <api/node/authoring_cn.md>
[doc:sdk.eos.hardware]: <specs/core/eos/adapters_cn.md>
[doc:sdk.foundation]: <api/node/foundation_cn.md>
[doc:sdk.node]: <api_cn.md#doc-api-nodes>
[doc:sdk.node.unified-datatype-registration]: <api/type/descriptors_cn.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.package]: <api_cn.md#doc-api-packages>
[doc:system.overview:en]: <../docs/architecture.md>
[doc:types]: <api_cn.md#doc-api-datatypes>
[doc:types.descriptors]: <api/type/descriptors_cn.md>
<!-- doc-links:end -->
