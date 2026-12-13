<a id="系统边界与执行路径"></a><a id="共享运行基础设施"></a><a id="当前实现与目标的读法"></a>

# 系统架构

[English][doc:system.overview:en] | [IsOS][doc:project] > 系统架构

同一份保存的图连接[部署生命周期][doc:project.deployment-lifecycle]的两个阶段。初始化阶段先构建可执行产物，再应用图修订以准备配置，最后启动选定的归属方和服务。部署就绪后进入运行阶段，由具身智能（EI）根据目标和观测提出动作，具身操作系统（EOS）观测设备并准入执行器命令，IsOS 管理器监督本次运行。

<a id="系统职责"></a><a id="部署与数据流"></a>

## 初始化阶段

初始化各步骤依次交接。构建提供产物，应用根据保存的图准备归属方配置，启动使用这些配置建立就绪的部署。

```mermaid
flowchart LR
    Source["IsOS 与软件包源码"] --> Build["构建产物"]
    Release["已验证发行版"] --> Artifacts["可用产物"]
    Build --> Artifacts
    Artifacts --> Apply["应用保存的图"]
    Graph["保存的图修订"] --> Apply
    Apply --> Launch["启动归属方与服务"]
    Launch --> Ready["部署就绪"]
```

<a id="构建器应用器和启动器"></a><a id="doc-system-overview-builder"></a>

**构建（Build，构建器负责）。** 从源码准备 IsOS 程序、UI 和运行依赖，也可使用已验证的发行包。对于外部软件包，构建器读取 `isos-package.toml`，生成待验证的发行清单和归档。[软件包构建与登记][doc:design.isos.pkg.build-registration]

<a id="doc-system-overview-applier"></a>

**应用（Apply，应用器负责）。** Check 通过后，IsOS 管理器依据已验证软件包、配置和归属方能力解析保存图的精确修订。Apply 记录已准入的部署并为归属方准备只读输入。[图准入][doc:interfaces.server.isos]

<a id="doc-system-overview-launcher"></a>

**启动（Launch，启动器负责）。** 管理器复核已应用的绑定与修订，启动选定的归属方和受管理服务，并等待就绪后准入本次运行。工作台将此操作标为 **Run**。各归属方负责自身路由准入并监督直属工作进程。[运行配置与启动][doc:design.isos.runtime.config-layout]

## 运行阶段

```mermaid
flowchart LR
    Client["操作客户端"] -->|查看与停止| Manager["IsOS 管理器"]
    Manager -->|监督| EI["EI"]
    Manager -->|监督| EOS["EOS"]
    Device["设备或仿真器"] -->|观测样本| EOS
    EOS -->|观测与回执| EI
    EI -->|命令请求| EOS
    EOS -->|Dispatcher 准入| Device
```

部署就绪后，EOS 向 EI 提供观测和回执。EI 向 EOS 发送命令请求，EOS 经 Dispatcher 准入后才向设备或仿真器释放命令。客户端可读取受支持的 EOS 图像和状态用于监控。

各核心监督自己的直属工作进程。IsOS 管理器监督选定的归属方和 EOS 硬件节点所绑定的软件包服务，追踪运行标识并协调 Stop。

<a id="扩展接口"></a><a id="doc-system-overview-unified-extensions"></a>

## 图与共享接口

图描述运行哪些实例，以及数据如何在实例间传递。选定的目录提供解释这张图所需的声明。

**节点与节点类型**。类型声明执行核心、端口、设置和实现。图中的节点是该类型的实例，有独立路径和配置。

**端口与数据类型**。输入和输出端口引用版本化的数据类型，确定载荷的格式和含义。图中的边连接来源输出与接收输入。归属方依据投递契约和支持的路由决定能否准入。

**软件包**。外部软件包以精确发行版提供额外的节点类型、数据类型或实现。已验证的包贡献与内置声明进入同一选定目录。图通过类型 ID 选择内置类型。选择外部类型时还提供软件包锁定，由 IsOS 解析为精确的已验证发行版。

[API 概览][doc:interfaces]定义节点、端口、数据类型和软件包的公开契约。

<a id="doc-system-overview-package-execution"></a>

### 软件包注册与执行

**已实现。** 从源码构建的 IsOS 管理器与兼容发行包中的管理器使用同一套 `isos pkg` 流程。`pkg add-path` 授权构建软件包源码目录并验证产出的归档。`pkg install` 获取发行版，也可接收给定的清单和归档。两条路径进入同一验证存储，回执保留软件包身份和来源。图选择精确的存储槽位。Check 和 Apply 解析选中的声明及归属方能力。Run 在归属方加载或启动实现前复核已应用的绑定。解析与交接机制见[构建、注册与宿主选择][doc:design.isos.pkg.build-registration]。

同一份发行清单可以提供多种实现。每项贡献的执行方式由其声明的归属方及版本化接口决定。

| 归属方 | 已实现的软件包接口 | 执行位置 |
| --- | --- | --- |
| [EI](#doc-system-overview-ei) | Linux C ABI（`isos_node_v1`）或外部阶段工作进程（`ei.owner.stage.v1`） | EI 在归属进程内加载已验证的库，或将可执行文件或 Python 阶段作为子进程启动，通过 Unix 套接字同步调用。 |
| [EOS](#doc-system-overview-eos) | Linux 原生插件或归属方管理的进程 | EOS 运行时在准入的路由上调用已验证的 C ABI 库以运行软件、硬件或媒体实现。EOS 归属方使用已声明的生命周期适配器启动受支持的软件包进程。 |
| 由软件包服务提供后端的 EOS 硬件 | 已验证的原生适配器与声明的 `runtime_services` 条目 | IsOS 监管服务进程。EOS 通过所选适配器使用私有端点，并保留 Dispatcher 准入与设备 Stop 权限。 |

IsOS 和 EOS 使用共享 Rust 节点 SDK。EI 通过共享 Rust 验证器登记数据类型，并在自身运行时承载 Python 节点。Foundation 提供通用原语。参见[注册与运行时承载][doc:design.isos.pkg.shared-registration]。

**计划。** 将源码和已安装发行版的验收扩展到每个受支持的软件包执行接口。发行门禁已重放随发行版运行的 EI 工作进程，软件包 Check 还支持其他归属方重放路径。要验证两种产品形式的一致性，每类接口都需要可复现的候选归档，并在两种产品形式中通过相同的软件包和图命令进行重放。在获得这些证据前，应分别说明运行时或源码构建器的支持范围，以及特定发行包的验收范围。

<a id="isos"></a><a id="核心整体目的与当前基础"></a><a id="预期系统结构"></a><a id="目标架构尚未实现"></a><a id="从图到执行的统一类型化计划"></a><a id="可移植性与开放软件包生态"></a><a id="可追踪性实验与仿真到实体迁移"></a><a id="ui-重点"></a><a id="跨所有者契约"></a><a id="doc-system-overview-isos"></a>

## IsOS

IsOS 管理器是整个部署的配置中心。它展示共享节点目录，管理保存图和部署身份，并将已验证软件包与图设置组合成各核心的运行输入。**UI 层**接收操作员输入并呈现部署状态。[IsOS 设计规格][doc:design.isos]

<a id="初始化到运行的交接"></a><a id="部署交接"></a>

Apply 将保存图绑定到已验证的输入并生成归属方配置。Run 复核这一绑定后启动所选组件。[配置文件布局][doc:design.isos.runtime.config-layout]

<a id="ei"></a><a id="核心整体结构"></a><a id="已实现的执行路径"></a><a id="算法限制与故障隔离"></a><a id="目标架构与交付顺序"></a><a id="doc-system-overview-ei"></a>

## EI

EI 聚焦通用决策系统运行框架和模型推理框架。决策框架连接 **Bridge** 的观测与对外 I/O、**Cognition** 的上下文与模型调用，以及 **Mission** 的任务、计划、记忆和执行状态。**System** 组合并监管这些层。[EI 设计规格][doc:design.ei]

**推理框架目标。** 在 EI 的推理图中，节点表示模型权重及使用这些权重的计算，边在节点之间传递张量。推理图位于 EI 的推理实现内部，部署图声明推理能力及其公开端口。目标是用 Rust 实现决策框架与推理框架的共享基础设施，并将可复用的模型执行机制放在 `crates/island-infra/`。当前已实现的推理节点调用外部 HTTP 模型服务，由该服务持有模型权重。[当前推理运行时][doc:design.ei.cognition.model]

<a id="eos"></a><a id="全核心组成"></a><a id="已实现基础"></a><a id="未来重点"></a><a id="机器人控制图"></a><a id="doc-system-overview-eos"></a>

## EOS

EOS 负责硬件驱动、安全，以及部署需要时的低层反射。**Hardware** 接入设备或模拟器，**Pool** 保留类型化样本，**Interface** 暴露网关定义的观测和请求路由。网关路由和准入由 EOS 代码实现。**Inference** 处理受支持的传感输入，**Skill** 准备受约束的控制目标，**Dispatcher** 决定是否释放执行器命令。[EOS 设计规格][doc:design.eos]

<a id="doc-system-overview-time-trace"></a><a id="以时间为主线的部署与数据追踪"></a>

[运行设计规格](#doc-specs-core)解释各核心如何实现这些边界，包括[部署与数据追踪][doc:system.overview.time-trace]。

<a id="doc-documentation-map"></a><a id="文档"></a>

## 文档地图

[仓库 README][doc:project]介绍 IsOS，并引导读者完成首次部署。按任务从本页进入对应指南，包括安装发行版、运行图、实现接口和验证变更。

<a id="按任务阅读"></a><a id="文档树"></a>

以下主要分支从仓库介绍出发，引向操作说明、公开契约与实现细节。

- **[首次使用][doc:isos.first-use]。** 安装、配置、运行和停止部署。
- **[API][doc:interfaces]。** 查阅公开契约。
- **[运行时规格](#doc-runtime-specifications)。** 按归属方查找实现细节。
- **项目开发。** [贡献指南][doc:contributing]介绍变更与检查，[示例][doc:examples]展示图组合与编写。
- **交付。** 根目录的 `roadmap_cn.md` 记录里程碑及验收标准。[发行指南][doc:release]介绍发布，变更记录记录版本与已完成变更。

**归属：** 架构说明系统设计和实现状态，`api/` 定义公开接口，`specs/node/` 记录内置节点，`specs/core/` 说明各归属方的实现，`start/` 给出操作流程。[贡献指南][doc:contributing.documentation-ownership]定义编辑与合并规则。

**名称：** 图路径、节点类型、软件包身份、端口和源码模块具有不同作用域，见[命名契约][doc:sdk.node.namespaces]。

### 仓库布局

Rust 工作区位于 `crates/`。共享平台 crate 以 `island-` 开头，管理器及其接口以 `isos-` 开头，硬件归属方以 `eos-` 开头。

**`crates/isos-server/`。** Rust 部署管理器与本地 API 服务端构建 `isos` 命令。它负责读取保存图、验证选定软件包、应用部署及监督归属方进程。见[图部署与进程监督][doc:design.isos]。

**CLI 源码。** `crates/isos-server/src/app/cli/package/` 负责软件包参数、编写、获取及配置命令。CLI 与 Web API 共用 Core 的软件包和图操作。

**`crates/isos-builtin-nodes/`。** IsOS 内置节点的声明及行为，包括 UI 输入和监控节点。节点端口与设置随声明维护。

**`crates/isos-node-interface/`。** IsOS Rust 编写 SDK 编译类型化节点声明。IsOS 服务器拥有选中的节点实例。见 [IsOS SDK][doc:sdk.isos]。

**共享 Rust crate。** `crates/island-node-sdk/` 为 IsOS 和 EOS SDK 提供声明、数据类型注册、验证及本地生命周期与投递。`crates/island-foundation/` 提供共享时钟、身份、诊断及传输原语。`crates/island-infra/` 为机器学习基础设施保留。

**`ei/`：** Python 认知与执行记账组件。`ei/node/` 保存具体节点，`ei/lib/node/` 提供节点 SDK，`ei/core/` 承载可复用的 Cognition、Mission、Bridge 和生命周期服务。节点特有行为留在节点旁，共享算法及归属方服务属于 上下文、推理与任务执行。

**EOS。** `crates/eos-builtin-nodes/` 保存具体节点，`crates/eos-node-interface/` 提供 EOS SDK，`crates/eos-profile/` 验证图及选定软件包。`crates/eos-owner/` 负责监督、运行时机制与 Dispatcher 准入，`crates/eos-runtime/` 提供安装版本的运行时入口。其他 crate 见 [EOS 源码地图][doc:eos]。

**`ui/`。** `isos-ui` 包包含 React 浏览器工作台、Ink 终端界面及其共享客户端服务。客户端通过服务端 API 检查和操作部署，部署与执行器准入仍由各归属方负责，见[工作台设计][doc:design.isos.ui.webui]。

**`contract/`：** 共享的机器可读接口，包括载荷模式、协议、原生头文件、一致性夹具和生成绑定。仓库拥有的可复用公开数据类型在此定义，并由 SDK 暴露；外部软件包通过同一注册表提供自己的命名空间描述符。仅供单个节点或 Core 模块使用的私有类型留在其归属旁。[契约源码地图][doc:contracts]区分编写源与生成消费者。

**`config/`：** 随附配置默认值与图模板，包括演示图及其 UI 组合。这些文件提供受支持的配置起点。

**`examples/`：** 聚焦图组合、节点和软件包编写的示例。每个示例说明准备步骤与支持范围，并链接所演示的接口。

**`scripts/`、`tests/`：** 仓库级生成器、格式化与检查工具，以及跨组件测试和夹具。组件特有测试也保留在所属 Rust crate 或 Python 包旁。根据开发检查选择所改边界需要的验证。

**`docs/`、`docs_cn/`：** 英文文档及中文镜像。API 页定义公开契约，节点参考描述内置节点，Core 页解释实现，首次使用指南说明操作。

**`docs/assets/`：** 文档页面共用的图片及其他资源。两种语言引用同一资源；调整正文组织时保留资源路径。

**`data/`：** 被忽略的本地工作数据，包括运行状态、用户内容、缓存和验证日志。这些是机器或运行特定的输出，不属于提交源码；开发验证证据保存在 `data/test/<run-id>/` 下。

<a id="doc-runtime-specifications"></a><a id="core-运行机制"></a>

## 运行时实现规格

运行时规格沿部署准备、认知、设备执行和 Stop 追踪图的运行过程。核心指南说明各归属方运行的机制，节点指南说明图可以选用的具体行为。

<a id="规格模块"></a>

各核心负责可复用的运行机制。内置节点将具体行为提供给图，供其选用和连接。

**核心模块。** 按[归属方指南][doc:design.core]追踪部署、认知与任务执行，或硬件与命令准入的运行机制。

**共享类型与软件包节点。** 参阅软件包节点设置，了解从载荷注册、软件包选择到原生节点或工作进程启动的流程。

**内置节点。** 按核心、层与组在[节点目录][doc:nodes]中查找随附组件。各节点参考说明端口、设置、可用性和 Stop 行为。

<a id="doc-specs-core"></a><a id="核心模块"></a>

### 核心模块

节点类型 ID 的第一段是核心命名空间，用来标识执行归属方。各归属方的指南将运行机制和开发接口对应到具体模块。

**Island OS（IsOS）管理器。** `isos` 核心验证软件包，将保存的图转化为受监督的部署。

**具身智能（EI，Embodied Intelligence）。** `ei` 核心将观测和操作员目标转化为上下文、计划与动作请求。

**具身操作系统（EOS，Embodied OS）。** `eos` 核心将图连接到设备和模拟器，保留观测并负责执行器命令准入。

<a id="doc-specs-nodes"></a><a id="内置节点"></a>

### 内置节点

内置节点是 IsOS 随附的图组件。先按用途选择节点，再查阅可用性、输入输出、设置和 Stop 行为，最后连线。下列目录分别说明哪些节点由哪个组件托管。

- [工作台控件与监视器](#doc-specs-nodes-isos)涵盖操作员触发、文本目标、相机画面和模型结果。
- [认知与任务执行](#doc-specs-nodes-ei)涵盖上下文组装、模型推理、任务选择，以及将结果转换为命令提案。
- [硬件、观测与命令分发](#doc-specs-nodes-eos)涵盖模拟硬件、资源池、传感数据处理与执行器准入。

要将节点加入图，请先了解[保存的实例如何选择类型和输入][doc:sdk.node.saved-node-instance]。共享载荷参考定义端口传输的数据。按节点参考确认所支持的路由后，即可[验证并运行图][doc:isos.first-use]。要提供新的实现，请从[软件包与节点开发][doc:sdk]开始。

<a id="doc-specs-nodes-isos"></a><a id="工作台控件与监视器"></a>

#### IsOS 节点

<a id="isos-内置节点"></a>

IsOS 管理器托管的图节点将操作员工作台连接到部署。按操作员要发送或查看的内容选择参考页。

<a id="节点层"></a>

**[UI][doc:node.isos-ui]。** [操作员输入][doc:nodes.isos.ui.input]发送激活事件并保留文本目标。[监视器与相机控制][doc:nodes.isos.ui.monitor]显示相机流和模型结果，并控制虚拟相机。

发往物理执行器的命令由 [EOS Dispatcher 准入][doc:nodes.eos.dispatcher]。

<a id="doc-specs-nodes-ei"></a><a id="认知与任务执行"></a>

#### EI 节点

<a id="ei-内置节点"></a><a id="readme--bridge"></a><a id="readme--cognition"></a><a id="readme--mission"></a>

EI 托管接收观测与目标、准备模型上下文及处理任务的节点。下面的参考页沿用注册声明中的层名 Bridge、Cognition 和 Mission。

<a id="节点层-1"></a>

**[Bridge][doc:nodes.ei.bridge]。** 接收激活事件与机械臂状态，监测健康并转发结果。[转换器][doc:nodes.ei.bridge.command]将模型结果转换为命令提案。执行器命令由 EOS Dispatcher 准入。

**[Cognition][doc:node.ei-cognition]。** [上下文节点][doc:nodes.ei.cognition.context]组装观测和目标。[模型节点][doc:nodes.ei.cognition.model]运行推理并报告提供方的可用性，包括 llama 和兼容 OpenAI 的接口。

**[Mission][doc:nodes.ei.mission]。** 按优先级选择待处理任务，并报告规划器的可用性。

需要从代码直接调用时，请使用 [Cognition 与 Mission 库接口][doc:sdk.ei.library]。更新旧图时，请查阅[节点替换与迁移记录][doc:versions]。已移除的 ID 没有别名。

<a id="doc-specs-nodes-eos"></a><a id="硬件观测与命令分发"></a>

#### EOS 节点

<a id="eos-内置节点"></a>

EOS 托管观测硬件和准入执行器命令的节点。在命令路径上，接口接收输入，可选的技能准备目标，Dispatcher 决定是否将命令交给硬件。

<a id="节点层-2"></a>

**[接口][doc:nodes.eos.interface]。** 接收命令，导出只读的相机和状态数据。

**[技能][doc:nodes.eos.skill]。** 通过演示技能生成关节位置目标。

**[Dispatcher][doc:nodes.eos.dispatcher]。** 检查执行器命令，通过部件和控制节点分发已准入的操作。

**[硬件][doc:nodes.eos.hardware]。** 观测内置模拟机械臂，并提供最近状态。

**[池][doc:nodes.eos.pool]。** 写入样本并导出只读资源。

**[推理][doc:nodes.eos.inference]。** 通过配置的提供方处理视觉和音频请求。

**[EOS 感知][doc:nodes.eos.perception]。** 从调用方提供的关节样本推导物理事件。

**[EOS 设备安全][doc:nodes.eos.safety]。** 检查实测关节状态，并委托注入的服务执行停止。

**[EOS 证据][doc:nodes.eos.evidence]。** 在归属方提供的本地存储中记录有界运行元数据。

**[EOS 数据集][doc:nodes.eos.dataset]。** 根据授权的 Episode 引用生成清单。

由软件包提供的相机、底盘、机械臂、夹爪、躯干与云台，请参阅[硬件适配器扩展接口][doc:sdk.eos.hardware]。

继续阅读 [贡献者][doc:contributors]。

<!-- doc-links:start -->
[doc:contracts]: <api/type/descriptors_cn.md#doc-contract-sources>
[doc:contributing]: <contributing_cn.md>
[doc:contributing.documentation-ownership]: <contributing_cn.md#doc-contributing-documentation-ownership>
[doc:contributors]: <../CONTRIBUTORS_cn.md>
[doc:design.core]: <#核心模块>
[doc:design.ei]: <specs/core/ei_cn.md>
[doc:design.ei.cognition.model]: <specs/core/ei/inference_cn.md>
[doc:design.eos]: <specs/core/eos_cn.md>
[doc:design.isos]: <specs/core/isos_cn.md>
[doc:design.isos.pkg.build-registration]: <specs/core/isos/packages_cn.md#doc-design-isos-pkg-build-registration>
[doc:design.isos.pkg.shared-registration]: <specs/core/isos/packages_cn.md#doc-design-isos-pkg-shared-registration>
[doc:design.isos.runtime.config-layout]: <specs/core/isos/deployment_cn.md#doc-design-isos-runtime-config-layout>
[doc:design.isos.ui.webui]: <specs/core/isos/workbench_cn.md>
[doc:eos]: <../eos/README_cn.md>
[doc:examples]: <../examples/README_cn.md>
[doc:interfaces]: <api_cn.md>
[doc:interfaces.server.isos]: <api/server/isos_cn.md>
[doc:isos.first-use]: <start_cn.md>
[doc:node.ei-cognition]: <specs/node/ei/cognition_cn.md>
[doc:node.isos-ui]: <specs/node/isos/ui_cn.md>
[doc:nodes]: <#内置节点>
[doc:nodes.ei.bridge]: <specs/node/ei/bridge_cn.md>
[doc:nodes.ei.bridge.command]: <specs/node/ei/bridge/command_cn.md>
[doc:nodes.ei.cognition.context]: <specs/node/ei/cognition/context_cn.md>
[doc:nodes.ei.cognition.model]: <specs/node/ei/cognition/model_cn.md>
[doc:nodes.ei.mission]: <specs/node/ei/mission_cn.md>
[doc:nodes.eos.dataset]: <specs/node/eos/dataset/export_cn.md#doc-nodes-eos-dataset>
[doc:nodes.eos.dispatcher]: <specs/node/eos/dispatcher/parts_cn.md#doc-nodes-eos-dispatcher>
[doc:nodes.eos.evidence]: <specs/node/eos/evidence/episode_cn.md#doc-nodes-eos-evidence>
[doc:nodes.eos.hardware]: <specs/node/eos/hardware_cn.md>
[doc:nodes.eos.inference]: <specs/node/eos/inference_cn.md>
[doc:nodes.eos.interface]: <specs/node/eos/interface_cn.md>
[doc:nodes.eos.perception]: <specs/node/eos/perception/physical_cn.md#doc-nodes-eos-perception>
[doc:nodes.eos.pool]: <specs/node/eos/pool_cn.md>
[doc:nodes.eos.safety]: <specs/node/eos/safety/device_cn.md#doc-nodes-eos-safety>
[doc:nodes.eos.skill]: <specs/node/eos/skill/demo_cn.md#doc-nodes-eos-skill>
[doc:nodes.isos.ui.input]: <specs/node/isos/ui/button_cn.md>
[doc:nodes.isos.ui.monitor]: <specs/node/isos/ui/monitor_cn.md>
[doc:project]: <../README_cn.md>
[doc:project.deployment-lifecycle]: <../README_cn.md#doc-project-deployment-lifecycle>
[doc:release]: <release_cn.md>
[doc:sdk]: <api/node/authoring_cn.md>
[doc:sdk.ei.library]: <specs/core/ei/library_cn.md>
[doc:sdk.eos.hardware]: <specs/core/eos/adapters_cn.md>
[doc:sdk.isos]: <specs/core/isos/node-sdk_cn.md>
[doc:sdk.node.namespaces]: <api/node/declaration_cn.md#doc-sdk-node-namespaces>
[doc:sdk.node.saved-node-instance]: <api/node/saved-instances_cn.md#doc-sdk-node-saved-node-instance>
[doc:system.overview.time-trace]: <specs/core/isos/deployment_cn.md#doc-system-overview-time-trace>
[doc:system.overview:en]: <../docs/architecture.md>
[doc:versions]: <changelog_cn.md>
<!-- doc-links:end -->
