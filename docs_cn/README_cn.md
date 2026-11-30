<a id="文档"></a>

# 文档地图

项目介绍与首次运行从[仓库 README][doc:project]开始。本页作为辅助地图，先按任务定位所属指南，再查找对应源码。

[仓库][doc:project] · [English][doc:docs:en]

## 按任务阅读

按任务选择指南。每项功能只保留一处所属说明，其余页面链接到该处。

**理解职责及跨核心数据流：** [架构][doc:system.overview]

**安装、配置、运行与恢复：** [IsOS][doc:isos.first-use]、[EI][doc:ei.first-use]、[EOS][doc:eos.first-use]

**安装及管理软件包：** [软件包管理][doc:packages]

**编写节点、库或软件包：** [SDK][doc:sdk]

**集成 HTTP、WebSocket、RPC 或所有者客户端：** [服务器][doc:interfaces.servers]

**查阅复用载荷字段：** [共享类型][doc:types]

**配置仓库提供的节点：** [内置参考][doc:nodes]

**理解算法、并发与存储：** [Core 设计][doc:design]

**修改源码或文档：** [贡献指南][doc:contributing]

**查找版本与迁移：** [变更记录][doc:versions.current-version-identities]

**定位编写模式与生成消费者：** [契约源码地图][doc:contracts]

**归属：** 架构说明系统；SDK／服务器／类型参考定义公开接口；节点参考定义具体内置节点；Core 说明实现；首次使用给出操作流程。[贡献指南][doc:contributing.documentation-ownership]定义编辑与合并规则。

**名称：** 图路径、节点类型、软件包身份、端口和源码模块具有不同作用域，见[命名契约][doc:sdk.node.namespaces]。

**导航：** [仓库 README][doc:project]是项目入口，本页是其辅助文档地图。目录导航由工具生成，两种语言遵循相同阅读路径。保留资源文件位置。

## 仓库布局

以下目录分别承载部署管理、认知、硬件执行、用户界面及共享契约。每个条目说明内容归属，并链接到详细指南。

**`crates/isos/`：** Rust 部署管理器与本地 API 服务端，负责读取保存图、验证选定软件包、应用部署及监督归属方进程。部署生命周期或服务端改动从此处开始，见 [IsOS Core][doc:design.isos]。

**`crates/isos-node/`：** IsOS 内置节点的声明及具体行为，包括 UI 输入和监控节点。节点端口与设置随声明维护，共通编写机制来自 [IsOS SDK][doc:sdk.isos]。

**`crates/isos-node-sdk/`：** IsOS 节点的编写与外部工作进程 SDK，将共享节点声明连接到 IsOS 归属的工作进程宿主，让包作者与内置节点使用同一接口，见 [IsOS SDK][doc:sdk.isos]。

**`crates/node-sdk/`：** 通过 IsOS 与 EOS SDK 使用的共享 Rust 节点基础，提供声明、数据类型注册与验证，以及本地生命周期和投递机制。可复用载荷定义来自 `contract/`，公开规则由[节点契约][doc:sdk.node]维护。

**`ei/`：** Python 认知与执行记账组件。`ei/node/` 保存具体节点，`ei/lib/node/` 提供节点 SDK，`ei/core/` 承载可复用的 Cognition、Mission、Bridge 和生命周期服务。节点特有行为留在节点旁，共享算法及归属方服务属于 [EI Core][doc:design.ei]。

**`eos/`：** Rust 硬件与执行组件，包括设备适配器和执行器命令的 Dispatcher 准入。`eos/node/` 保存具体节点，`eos/lib/node/` 提供 EOS SDK 门面，`eos/core/` 拥有可复用的运行时、验证和资源服务，见 [EOS Core][doc:design.eos]。

**`ui/`：** React 浏览器工作台、Ink 终端界面及其共享客户端服务。客户端通过服务端 API 检查和操作部署，部署与执行器准入仍由各归属方负责，见[工作台设计][doc:design.isos.ui.webui]。

**`contract/`：** 共享的机器可读接口，包括载荷模式、协议、原生头文件、一致性夹具和生成绑定。仓库拥有的可复用公开数据类型在此定义，并由 SDK 暴露；外部软件包通过同一注册表提供自己的命名空间描述符。仅供单个节点或 Core 模块使用的私有类型留在其归属旁。[契约源码地图][doc:contracts]区分编写源与生成消费者。

**`config/`：** 随附配置默认值与图模板，包括演示图及其 UI 组合。这些文件提供受支持的配置起点；配置如何进入部署由[首次使用指南][doc:isos.first-use]说明。

**`examples/`：** 聚焦图组合、节点和软件包编写的示例。每个示例说明准备步骤与支持范围，并链接所演示的接口，见[示例][doc:examples]。

**`scripts/`、`tests/`：** 仓库级生成器、格式化与检查工具，以及跨组件测试和夹具。组件特有测试也保留在所属 Rust crate 或 Python 包旁。根据[开发检查][doc:contributing.verify-the-changed-boundary]选择所改边界需要的验证。

**`docs/`、`docs_cn/`：** 英文文档及中文镜像。API 页定义公开契约，节点参考描述内置节点，Core 页解释实现，首次使用指南说明操作；[文档归属规则][doc:contributing.documentation-ownership]解释修改应放在哪里。

**`docs/assets/`：** 文档页面共用的图片及其他资源。两种语言引用同一资源；调整正文组织时保留资源路径。

**`data/`：** 被忽略的本地工作数据，包括运行状态、用户内容、缓存和验证日志。这些是机器或运行特定的输出，不属于提交源码；开发验证证据保存在 `data/test/<run-id>/` 下。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project]

**深入阅读：**

- [贡献者][doc:contributors]
- [API 阅读入口][doc:interfaces]
- [共享数据类型][doc:types]
- [仓库变更记录][doc:versions]
- [共享契约与源码资源][doc:contracts]
- [Core 运行机制][doc:design]
- [内置节点][doc:nodes]
- [IsOS 软件包管理器][doc:packages]
- [示例][doc:examples]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：docs_cn</summary>

浏览本目录的文档及下级目录。

- [仓库](../README_cn.md)
- 同级文档：
  - [系统架构](architecture_cn.md)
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
[doc:contributing]: <contributing_cn.md>
[doc:contributing.documentation-ownership]: <contributing_cn.md#doc-contributing-documentation-ownership>
[doc:contributing.verify-the-changed-boundary]: <contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:contributors]: <../CONTRIBUTORS_cn.md>
[doc:design]: <core/README_cn.md>
[doc:design.ei]: <core/ei/README.md>
[doc:design.eos]: <core/eos/README_cn.md>
[doc:design.isos]: <core/isos/README_cn.md>
[doc:design.isos.ui.webui]: <core/isos/ui/webui_cn.md>
[doc:docs:en]: <../docs/README.md>
[doc:ei.first-use]: <start/ei_cn.md>
[doc:eos.first-use]: <start/eos_cn.md>
[doc:examples]: <../examples/README_cn.md>
[doc:interfaces]: <api/README_cn.md>
[doc:interfaces.servers]: <api/server_cn.md>
[doc:isos.first-use]: <start/isos_cn.md>
[doc:nodes]: <node/README_cn.md>
[doc:packages]: <package_cn.md>
[doc:project]: <../README_cn.md>
[doc:sdk]: <api/sdk_cn.md>
[doc:sdk.isos]: <api/sdk/isos_cn.md>
[doc:sdk.node]: <api/sdk/node_cn.md>
[doc:sdk.node.namespaces]: <api/sdk/node_cn.md#doc-sdk-node-namespaces>
[doc:system.overview]: <architecture_cn.md>
[doc:types]: <api/type_cn.md>
[doc:versions]: <changelog_cn.md>
[doc:versions.current-version-identities]: <changelog_cn.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
