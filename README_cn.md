<a id="islandos--isos"></a>

# IsOS

IsOS（Island OS）是用于构建具身 AI harness 的开源平台。保存的图描述模型、设备适配器和操作控件如何在同一部署中协作。部署分为两个阶段。初始化依次完成构建 → 应用 → 启动，启动确认就绪后进入运行阶段。

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/isos-lockup-dark.png"><img src="docs/assets/isos-lockup.png" width="480" alt="IsOS"></picture></p>

[![源码版本](https://img.shields.io/badge/source-0.2.2-175c79)](Cargo.toml) [![发布状态](https://img.shields.io/badge/status-release%20qualification-e8a33d)][doc:versions.current-version-identities] [![图格式](https://img.shields.io/badge/graph-0.2.2-467b65)][doc:versions.current-version-identities] [![许可证](https://img.shields.io/badge/license-Apache--2.0-465a75)](LICENSE)

[English][doc:project:en] | [文档][doc:docs]

<a id="doc-project-deployment-lifecycle"></a><a id="初始化阶段"></a>

## 部署生命周期

**初始化。** 构建（Build）准备程序和所需软件包，也可使用已验证的发行版。应用（Apply）验证所选图的修订，并根据这些输入准备配置。启动（Launch）启动已应用的部署，等待归属方及受管理服务就绪。

<a id="运行时"></a><a id="运行阶段"></a>

**运行。** 启动确认就绪后，归属方执行图，管理器跟踪本次运行。操作者查看状态和日志，并通过 Stop 结束部署。[系统架构][doc:system.overview]

<a id="构建apply-与启动"></a>

## 开始使用

使用随附的 `demo` 图实践[部署生命周期][doc:project.deployment-lifecycle]。此演示无需硬件、仿真器、外部软件包或软件包中心账号。[首次部署指南][doc:isos.first-deployment]提供详细步骤。

<a id="构建"></a>

**支持的构建配置。** x86_64 与 aarch64 上的 Ubuntu 22.04–26.10 与 CPython 3.10–3.14。已发布归档要求精确的已验证配置；macOS 为占位配置。参见[发行支持][doc:release]。

<a id="setup-from-release"></a><a id="生产模式使用发布版"></a>

### 从发行版安装

日常使用请选择与系统、架构和 Python 版本匹配的发行归档。按[发布版安装指南][doc:isos.production]下载、验证并安装归档，然后在终端检查安装。

```sh
export PATH="$HOME/.local/isos/bin:$PATH"
isos doctor
```

<a id="setup-from-source"></a><a id="开发模式从源码运行"></a>

### 从源码安装

开发时请使用完整仓库，按[源码构建指南][doc:isos.development]准备依赖，在仓库根目录运行以下命令。

```sh
./install_dev.sh
./isos doctor
```

修改组件后先重新构建，再重启管理器。

<a id="run-the-demo"></a><a id="配置并运行演示"></a>

### 应用并启动演示

安装完成后运行以下命令。Build 列出每张图所需的精确软件包版本，估算额外磁盘空间，并在输入 `y` 后安装缺失的发行版。每次修改已保存的图或软件包需求后重新 Build。Workbench 使用当前打开的图对应的软件包档案。[软件包准备][doc:packages]

**发行版。**

```sh
isos build &&
  isos apply demo &&
  isos launch
```

**源码目录。**

```sh
./isos build &&
  ./isos apply demo &&
  ./isos launch
```

也可使用 `isos web`（源码目录中使用 `./isos web`）打开工作台，选择已保存的图，选择 **Apply** 保存并检查草稿，再选择 **Launch** 启动。

### 在运行阶段监控和停止

在工作台中，部署就绪后打开 **Monitor**，体验结束后选择 **Stop**。在终端中可查看部署状态和当前运行日志。 源码目录中的下列命令使用 `./isos`。

```sh
isos status
isos logs --current
```

体验结束后停止部署。

```sh
isos deployment stop
```

快速开始使用随附设置，无需创建 `.env`。覆盖方式见首次使用。

运行 `isos tui` 可通过终端客户端进行监控。在开发检出目录中，使用 `./isos stop` 紧急关闭工作区。[命令行指南][doc:isos.commands]

## 组件和图

<a id="isos-是什么"></a><a id="什么是-isos"></a><a id="平台组件"></a>

**IsOS 管理器。** 准备并监督部署。

**EI。** 具身智能主要使用 Python，负责较慢、计算量较大的模型推理与任务规划（System 2）。

**EOS。** 具身操作系统主要使用 Rust，负责低延迟观测、轻量设备技能和执行器控制（System 1），并负责执行器命令准入。

<a id="图节点与命名"></a><a id="图、节点与命名"></a>

**图（graph）**是保存的部署定义，选择节点实例、实例设置以及端口之间的连接。**节点类型（node type）**声明可复用的行为及其接口。**节点（node）**是图中该类型的一个实例，拥有自己的标识和设置。**端口（port）**是节点上有名称的输入或输出，并声明数据类型。图中的连接分别指明源节点及输出端口、目标节点及输入端口。[节点编写概览][doc:sdk.node]

节点类型 ID 的格式为 `<core>.<layer>.<group>.<type>@<version>`。以 `isos.ui.button.trigger@v0.2` 为例：

| 部分 | 示例 | 含义 |
| --- | --- | --- |
| **核心（core）** | `isos` | 执行归属方。`isos` 是管理器侧核心，`ei` 负责认知与执行流程，`eos` 负责硬件集成与执行器命令准入。 |
| **层（layer）** | `ui` | 核心内的功能领域，例如 IsOS 的用户界面、EI 的认知层或 EOS 的硬件层。 |
| **组（group）** | `button` | 同一层内的一组相关节点类型。 |
| **类型与版本** | `trigger@v0.2` | 本地类型名及其接口版本。 |

示例图中，`isos/ui/button/trigger` 是实例路径，其 `activation` 输出端口发布 `button_activation@v0.2`。类型 ID 使用点号，实例路径使用斜杠。采用具名 EOS 实例的图会在路径中包含实例键，例如 `eos/primary/hardware/manipulator/arm`。

**Island Team** 自 **2026 年 7 月 6 日**起开发 IsOS。

<a id="当前聚焦"></a><a id="当前基础"></a><a id="doc-versions-current-version-identities"></a>

## 版本

IsOS 独立管理各类版本。检查兼容性时，分别核对所安装的产品、保存图格式、选中的软件包和所用接口。

| 身份 | 当前源码值 | 权威与含义 |
| --- | --- | --- |
| 统一产品/源码 | `0.2.2` | 产品发布时 Rust 工作区、EI／foundation Python 分发和 UI 源码版本一同更新。 |
| 保存图目标 | `0.2.2` | 扁平节点、一个机器人、已声明的 EOS 实例及图需求。 |
| 归属方本地 profile | 当前读取器 `0.2.1` | IsOS 将选中归属方/实例投影为其接受的运行时表示。 |
| 节点类型后缀 | `@v0.2` | 完整注册类型身份；后缀相同不证明支持执行。 |
| IsOS HTTP schema | `0.1.0` | 本地客户端信封；不同于 schema-1 归属方套接字信封及 schema-3 配置操作。 |
| 外部包版本 | 精确 `{id,version}` 加摘要 | 独立不可变版本；安装不改变图引用。 |
| 原生插件 ABI | 显式 `isos_node_v1` 或 `isos_node_v2` | 回调兼容性；v2 不能通用替代 v1 软件输入。 |
| 共享基础 ABI | `1` | 原生 Rust/Python 基础；独立于节点插件 ABI、产品版本及图格式。 |
| 载荷与服务协议 | 各自精确注册 ID/版本 | 独立拥有模式/语义与线兼容性。 |
| 图修订/源码提交 | 保存字节 SHA-256/Git 提交 | 并发与运行隔离/源码来源；两者都不是语义版本。 |

**软件包兼容性。** 当前清单为 `isos.package@v1` 模式 `0.2.4`。官方软件包中心的在线目录、签名索引及检查发布均要求该模式。某个精确发行版被拒绝时，以服务器返回的诊断为准。本地验证和独立来源仍可使用模式为 `0.2.0` 至 `0.2.3` 的精确引用，前提是所选归属方和贡献受支持。这些较早模式无法通过官方中心的发行准入。

**签名索引兼容性。** 管理器要求所有软件包中心来源使用 v2 签名快照，包括镜像和离线导入。保留的已验证 v1 快照用于延续签名信任。首个官方 v2 快照的修订号必须高于本地保留且已验证的 v1 修订号。

**检查发布。** 从 `0.2.0` 开始，使用软件包仓库中下一个连续的规范 `0.2.x` 版本，对应标签为 `v0.2.x`，且精确目录引用须尚未使用。当前清单声明配置或运行时服务时，Check 要求部署本地软件包配置。对较早的输入，模式 `0.2.1` 始终要求该配置，`0.2.2` 和 `0.2.3` 遵循当前规则，`0.2.0` 则拒绝该配置。软件包发行版本独立于 IsOS 产品版本。

## 其他

其他图、真实设备和自定义行为同样遵循[初始化和运行两个阶段][doc:project.deployment-lifecycle]。

<a id="setup-simulator"></a><a id="model-controlled-robot-example"></a><a id="doc-isos-first-use-vision-model-robot-graph"></a><a id="视觉模型机器人图"></a>

### 演示模板

图池提供随附的软件演示和外部仿真器集成图。默认的 [`demo`](data/graph-pool/demo.nodes.json) 无需硬件或外部软件包即可运行。[`demo-mujoco`](data/graph-pool/demo-mujoco.nodes.json) 使用 OpenAI 推理，集成外部安装的 MuJoCo 软件包及服务。[图设置与限制][doc:start.graph-pool]

**构建。** 从软件包中心安装仿真软件包。

```sh
isos pkg install island/mujoco-sim
```

请选择支持 IsOS 0.2.2 且提供图中节点和端口声明的目录发行版或源码。使用兼容源码运行随附图时，按[软件包操作指南][doc:packages]准备 `source` 引用。资源与配置见[仿真器部署指南](https://github.com/Island-Team/isos-mujoco-sim/blob/HEAD/docs_cn/start_cn.mdx#managed-deployment)。

**应用和启动。** 如果安装数字版本，请在 Apply 前，将图的本地副本中的所有该软件包引用更新为该精确版本。启动已应用的图，再按[首次部署指南][doc:isos.first-deployment]检查运行状态并确认 Stop。

### 接入自己的硬件

构建阶段安装 EOS 适配器包。配置适配器并连接已声明的观测和命令端口，再执行 Apply。启动后检查设备健康并确认 Stop。

新设备通过 EOS 适配器接入，明确单位、限制和 Stop 行为。每条执行器命令都由 EOS Dispatcher 准入；端口匹配本身不授予运动权限。

### 构建自己的规划与反射行为

**EI 规划：** 使用 EI 架构指南介绍的工具实现任务选择、模型推理和执行记账。

**EOS 反射：** 通过软件节点和受代理的 Rust 技能将观测转为有界动作决策。参阅 EOS 内置节点概览。

MuJoCo 图在 Memory 和观测就绪后运行 [Mission][doc:nodes.ei.mission]。Launch 前可在 `config/mission.md` 设置实时目标，并配置所选模型和仿真服务。

### 理解与扩展

阅读[系统架构][doc:system.overview]了解初始化与运行的职责，使用[首次使用指南][doc:isos.first-use]操作部署，或通过[公开接口][doc:interfaces]扩展部署。

### 参与贡献

遵循[贡献指南][doc:contributing]，保持中英文指南一致。

<!-- doc-links:start -->
[doc:contributing]: <docs_cn/contributing_cn.mdx>
[doc:docs]: <docs_cn/architecture_cn.mdx#doc-documentation-map>
[doc:interfaces]: <docs_cn/api_cn.mdx>
[doc:isos.commands]: <docs_cn/start_cn.mdx#doc-start-cli>
[doc:isos.development]: <docs_cn/start_cn.mdx#doc-isos-development>
[doc:isos.first-deployment]: <docs_cn/start_cn.mdx#doc-isos-first-deployment>
[doc:isos.first-use]: <docs_cn/start_cn.mdx>
[doc:isos.production]: <docs_cn/start_cn.mdx#doc-isos-production>
[doc:nodes.ei.mission]: <docs_cn/specs/node/ei/mission_cn.mdx>
[doc:packages]: <docs_cn/start/packages_cn.mdx>
[doc:project.deployment-lifecycle]: <#部署生命周期>
[doc:project:en]: <README.md>
[doc:release]: <docs_cn/release_cn.mdx>
[doc:sdk.node]: <docs_cn/api_cn.mdx#doc-api-nodes>
[doc:start.graph-pool]: <data/graph-pool/README_cn.md>
[doc:system.overview]: <docs_cn/architecture_cn.mdx>
[doc:versions.current-version-identities]: <#版本>
<!-- doc-links:end -->
