<a id="文档"></a>

# 文档地图

项目介绍与首次运行从[仓库 README][doc:project]开始。本页作为辅助地图，先按任务定位所属指南，再查找对应源码。

[English][doc:docs:en]

<a id="按任务阅读"></a><a id="文档树"></a>

以下主要分支从仓库介绍出发，引向操作说明、公开契约与实现细节。

- **[仓库 README][doc:project]。** 先了解平台并运行自带演示。
  - **[架构][doc:system.overview]。** 了解归属边界、数据流和实现状态。
  - **[首次使用][doc:isos.first-use]。** 安装、配置、运行和停止部署。
    - [GUI][doc:start.gui]、[CLI][doc:isos.commands]和 [TUI][doc:start.tui]介绍三个操作客户端。[软件包操作][doc:packages]介绍安装与更新。
  - **[API][doc:interfaces]。** 查阅公开契约。
    - [节点][doc:sdk.node]介绍声明、实例、连接与检查。
    - [软件包][doc:sdk.package]介绍清单、贡献、验证与资格检查。
    - [数据类型][doc:types]介绍描述符、载荷含义、注册及共享契约源码。
    - [服务器][doc:interfaces.servers]介绍 IsOS、EI 和 EOS 的服务接口。
  - **[运行时规格][doc:design]。** 按归属方查找实现细节。
    - [核心模块][doc:design.core]介绍 IsOS 部署、EI 认知与执行、EOS 硬件与准入。
    - [内置节点][doc:nodes]按核心、层和组记录自带节点的行为。
  - **项目开发。** [贡献指南][doc:contributing]介绍变更与检查，[示例][doc:examples]展示图组合与编写。
  - **交付。** 根目录的 `roadmap_cn.md` 记录里程碑及验收标准。[发行指南][doc:release]介绍发布，[变更记录][doc:versions.current-version-identities]记录版本与已完成变更。

**归属：** 架构说明系统设计和实现状态，`api/` 定义公开接口，`specs/node/` 记录内置节点，`specs/core/` 说明各归属方的实现，`start/` 给出操作流程。[贡献指南][doc:contributing.documentation-ownership]定义编辑与合并规则。

**名称：** 图路径、节点类型、软件包身份、端口和源码模块具有不同作用域，见[命名契约][doc:sdk.node.namespaces]。

**导航：** [仓库 README][doc:project]是项目入口，本页是其辅助文档地图。目录导航由工具生成，两种语言遵循相同阅读路径。保留资源文件位置。

## 仓库布局

以下目录分别承载部署管理、认知、硬件执行、用户界面及共享契约。每个条目说明内容归属，并链接到详细指南。

**`crates/isos/`：** Rust 部署管理器与本地 API 服务端，负责读取保存图、验证选定软件包、应用部署及监督归属方进程。部署生命周期或服务端改动从此处开始，见 [图部署与进程监督][doc:design.isos]。

**`crates/isos-node/`：** IsOS 内置节点的声明及具体行为，包括 UI 输入和监控节点。节点端口与设置随声明维护，共通编写机制来自 [IsOS SDK][doc:sdk.isos]。

**`crates/isos-node-sdk/`：** IsOS 节点的编写与外部工作进程 SDK，将共享节点声明连接到 IsOS 归属的工作进程宿主，让包作者与内置节点使用同一接口，见 [IsOS SDK][doc:sdk.isos]。

**`crates/node-sdk/`：** 通过 IsOS 与 EOS SDK 使用的共享 Rust 节点基础，提供声明、数据类型注册与验证，以及本地生命周期和投递机制。可复用载荷定义来自 `contract/`，公开规则由[节点契约][doc:sdk.node]维护。

**`ei/`：** Python 认知与执行记账组件。`ei/node/` 保存具体节点，`ei/lib/node/` 提供节点 SDK，`ei/core/` 承载可复用的 Cognition、Mission、Bridge 和生命周期服务。节点特有行为留在节点旁，共享算法及归属方服务属于 [上下文、推理与任务执行][doc:design.ei]。

**[`eos/`][doc:eos]。** Rust 硬件与执行组件，包括设备适配器和执行器命令的 Dispatcher 准入。`eos/node/` 保存具体节点，`eos/lib/node/` 提供 EOS SDK 门面，`eos/core/` 拥有可复用的运行时、验证和资源服务，见 [硬件资源与命令准入][doc:design.eos]。

**`ui/`：** React 浏览器工作台、Ink 终端界面及其共享客户端服务。客户端通过服务端 API 检查和操作部署，部署与执行器准入仍由各归属方负责，见[工作台设计][doc:design.isos.ui.webui]。

**`contract/`：** 共享的机器可读接口，包括载荷模式、协议、原生头文件、一致性夹具和生成绑定。仓库拥有的可复用公开数据类型在此定义，并由 SDK 暴露；外部软件包通过同一注册表提供自己的命名空间描述符。仅供单个节点或 Core 模块使用的私有类型留在其归属旁。[契约源码地图][doc:contracts]区分编写源与生成消费者。

**`config/`：** 随附配置默认值与图模板，包括演示图及其 UI 组合。这些文件提供受支持的配置起点；配置如何进入部署由[首次使用指南][doc:isos.first-use]说明。

**`examples/`：** 聚焦图组合、节点和软件包编写的示例。每个示例说明准备步骤与支持范围，并链接所演示的接口，见[示例][doc:examples]。

**`scripts/`、`tests/`：** 仓库级生成器、格式化与检查工具，以及跨组件测试和夹具。组件特有测试也保留在所属 Rust crate 或 Python 包旁。根据[开发检查][doc:contributing.verify-the-changed-boundary]选择所改边界需要的验证。

**`docs/`、`docs_cn/`：** 英文文档及中文镜像。API 页定义公开契约，节点参考描述内置节点，Core 页解释实现，首次使用指南说明操作；[文档归属规则][doc:contributing.documentation-ownership]解释修改应放在哪里。

**`docs/assets/`：** 文档页面共用的图片及其他资源。两种语言引用同一资源；调整正文组织时保留资源路径。

**`data/`：** 被忽略的本地工作数据，包括运行状态、用户内容、缓存和验证日志。这些是机器或运行特定的输出，不属于提交源码；开发验证证据保存在 `data/test/<run-id>/` 下。

<!-- doc-navigation:start -->
<details>
<summary>目录：docs_cn</summary>

浏览本目录的文档及下级目录。

- [仓库](../README_cn.md)
- 同级文档：
  - [API](api_cn.md)
  - [系统架构](architecture_cn.md)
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
[doc:contracts]: <api/type/descriptors_cn.md#doc-contract-sources>
[doc:contributing]: <contributing_cn.md>
[doc:contributing.documentation-ownership]: <contributing_cn.md#doc-contributing-documentation-ownership>
[doc:contributing.verify-the-changed-boundary]: <contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design]: <specs_cn.md>
[doc:design.core]: <specs_cn.md#doc-specs-core>
[doc:design.ei]: <specs/core/ei_cn.md>
[doc:design.eos]: <specs/core/eos_cn.md>
[doc:design.isos]: <specs/core/isos_cn.md>
[doc:design.isos.ui.webui]: <specs/core/isos/workbench_cn.md>
[doc:docs:en]: <../docs/README.md>
[doc:eos]: <../eos/README_cn.md>
[doc:examples]: <../examples/README_cn.md>
[doc:interfaces]: <api_cn.md>
[doc:interfaces.servers]: <api_cn.md#doc-api-servers>
[doc:isos.commands]: <start_cn.md#doc-start-cli>
[doc:isos.first-use]: <start_cn.md>
[doc:nodes]: <specs_cn.md#doc-specs-nodes>
[doc:packages]: <start/cli/packages_cn.md>
[doc:project]: <../README_cn.md>
[doc:release]: <release_cn.md>
[doc:sdk.isos]: <specs/core/isos/node-sdk_cn.md>
[doc:sdk.node]: <api_cn.md#doc-api-nodes>
[doc:sdk.node.namespaces]: <api/node/declaration_cn.md#doc-sdk-node-namespaces>
[doc:sdk.package]: <api_cn.md#doc-api-packages>
[doc:start.gui]: <start_cn.md#doc-start-gui>
[doc:start.tui]: <start_cn.md#doc-start-tui>
[doc:system.overview]: <architecture_cn.md>
[doc:types]: <api_cn.md#doc-api-datatypes>
[doc:versions.current-version-identities]: <../README_cn.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
