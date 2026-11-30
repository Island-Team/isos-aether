<a id="islandos--isos"></a>

# IsOS

**面向具身系统的开源操作平台：**

[![源码版本](https://img.shields.io/badge/source-0.2.3-175c79)](Cargo.toml) [![发布状态](https://img.shields.io/badge/status-release%20qualification-e8a33d)][doc:versions.current-version-identities] [![图格式](https://img.shields.io/badge/graph-0.2.1-467b65)][doc:versions.current-version-identities] [![许可证](https://img.shields.io/badge/license-Apache--2.0-465a75)](LICENSE)

[English][doc:project:en] · [文档][doc:docs]

<p align="center"><img src="docs/assets/island-team-hero.png" width="720" alt="IslandOS 连接感知、智能、受控执行与机械臂"></p>

<a id="isos-是什么"></a>

## 什么是 IsOS

**IsOS = Island OS**，由 **Island Team** 自 **2026 年 7 月 6 日**起开发的具身系统平台：**IsOS 管理器**是其中的部署组件，与 EI、EOS 协作：

```mermaid
flowchart LR
  UI[CLI / Web / TUI] --> M[IsOS 管理器：图、软件包、Apply 与运行]
  M --> EI[EI：具身智能、模型与认知]
  M --> EOS[EOS：具身操作系统、硬件与运行时]
  EI -->|已准入命令| EOS
  EOS --> H[机器人或仿真器]
  H -->|采样| EOS
  EOS -->|观测| EI
```

EOS 与传统 ROS 并立，聚焦低层规划与运行进程；EI 聚焦高层神经网络模型。[系统架构][doc:system.overview]定义已准入的执行路径。

<a id="当前聚焦"></a><a id="当前基础"></a>

## 当前工作

当前聚焦跨场景、跨机器人的快速部署与适配。当前支持的组合能力见[节点可用范围][doc:nodes]。

> **状态：** 源码 `0.2.3` 正在进行发布资格验证，图格式为 `0.2.1`。[版本身份][doc:versions.current-version-identities]独立演进。

## 开始使用

### 生产模式：使用发布版

按[发布版安装指南][doc:isos.production]下载并验证平台归档及其 `.sha256` 文件。在匹配的源码工作区运行：

```sh
./install.sh --bundle /absolute/path/isos-release.tar.gz --prefix "$HOME/.local/isos"
export PATH="$HOME/.local/isos/bin:$PATH"
isos doctor
isos web
```

归档包含管理器、EI、EOS 和客户端。部署使用已取得资格的发布版；见[安装与升级][doc:isos.installation]。

### 开发模式：从源码运行

准备[源码开发前提][doc:isos.development]，在仓库根目录运行：

```sh
./install_dev.sh
./isos doctor
./isos web
```

> **说明：** 开发模式下，后续命令使用 `./isos`。修改组件后先重新构建，再重启管理器。

### 打开、配置与运行

默认[演示图](config/graph-pool/demo.nodes.json)需要 [MuJoCo 仿真器源码包](https://github.com/Island-Team/isos-mujoco-sim)：

```sh
isos pkg install --source /absolute/path/to/isos-mujoco-sim --version source --allow-source-build
```

审查安装计划，再按[演示设置][doc:isos.first-use.vision-model-robot-graph]配置 RoboCasa 资源、Python 与外部模型端点。节点、适配器及需求中的软件包引用均使用 `source`。

**工作台：** `Home：就绪状态` → `Graph：配置、检查、保存、Apply` → `Run` → `Monitor` → `Stop`。准确修订与无需软件包的 mock 路径见[首次使用][doc:isos.first-deployment]。

```sh
DEMO_GRAPH=/absolute/path/to/saved/demo.nodes.json # 设为所选主目录中已保存图的路径。
isos pkg install --graph "$DEMO_GRAPH"
isos config validate "$DEMO_GRAPH"
DEMO_REVISION="$(sha256sum "$DEMO_GRAPH" | cut -d ' ' -f 1)"
isos config apply "$DEMO_GRAPH" --revision "$DEMO_REVISION"
isos run
isos status --json
isos logs --current
isos deployment stop
```

Apply 使用保存文件的 SHA-256。打开 UI 不会启动工作进程。`isos tui` 打开终端客户端，`isos stop` 用于紧急关闭；见 [CLI 选项][doc:isos.cli]。

> **提示：** 软件包准备或 Apply 失败时，检查[图需求][doc:sdk.node.requirements]，并全程使用同一主目录或 [profile][doc:packages.profiles]。

## 接入自己的硬件

选择 EOS 适配器包，安装并配置，在 Graph 中连接已声明的观测／命令端口，再验证、Apply、Run，检查健康与 Stop 结果。见[软件包配置][doc:packages.configure-and-compose]及 [EOS 首次使用][doc:eos.first-use]。

新设备通过 [EOS 适配器][doc:sdk.eos.hardware]接入，明确单位、限制和 Stop 行为。每条执行器命令都由 EOS Dispatcher 准入；端口匹配本身不授予运动权限。

## 构建自己的规划与反射行为

**EI 规划：** 通过[节点编写][doc:sdk.ei.authoring]与[认知／Mission 库][doc:sdk.ei.library]实现任务选择、模型推理和执行记账。

**EOS 反射：** 通过[软件节点][doc:sdk.eos.start-with-one-file]及[受代理的 Rust 技能][doc:sdk.eos.rust-skill-executable-contract]将观测转为有界动作决策。

> **说明：** 内置 [Mission 规划器][doc:nodes.ei.mission.eimissiondecisionplannerv02]缺少已验证模型包接线，拒绝图选择。自定义行为仍须具备已准入路由及 Stop 处理。

## 理解与扩展

[系统架构][doc:system.overview] → [运行设计][doc:design] · [SDK][doc:sdk] · [服务端接口][doc:interfaces.servers] · [内置节点][doc:nodes] · [示例][doc:examples]。源码位置与深入阅读见[文档地图][doc:docs]。

## 参与贡献

遵循[贡献指南][doc:contributing]及[文档规范][doc:conventions.documentation-structure-and-writing]，保持中英文指南一致。

<!-- doc-links:start -->
[doc:contributing]: <docs_cn/contributing_cn.md>
[doc:conventions.documentation-structure-and-writing]: <docs_cn/conventions.v2.0.1_cn.md#doc-conventions-documentation-structure-and-writing>
[doc:design]: <docs_cn/core/README_cn.md>
[doc:docs]: <docs_cn/README_cn.md>
[doc:eos.first-use]: <docs_cn/start/eos_cn.md>
[doc:examples]: <examples/README_cn.md>
[doc:interfaces.servers]: <docs_cn/api/server_cn.md>
[doc:isos.cli]: <docs_cn/start/isos_cn.md#doc-isos-cli>
[doc:isos.development]: <docs_cn/start/isos_cn.md#doc-isos-development>
[doc:isos.first-deployment]: <docs_cn/start/isos_cn.md#doc-isos-first-deployment>
[doc:isos.first-use.vision-model-robot-graph]: <docs_cn/start/isos_cn.md#doc-isos-first-use-vision-model-robot-graph>
[doc:isos.installation]: <docs_cn/start/isos_cn.md#doc-isos-installation>
[doc:isos.production]: <docs_cn/start/isos_cn.md#doc-isos-production>
[doc:nodes]: <docs_cn/node/README_cn.md>
[doc:nodes.ei.mission.eimissiondecisionplannerv02]: <docs_cn/node/ei/mission_cn.md#doc-nodes-ei-mission-eimissiondecisionplannerv02>
[doc:packages.configure-and-compose]: <docs_cn/package_cn.md#doc-packages-configure-and-compose>
[doc:packages.profiles]: <docs_cn/package_cn.md#doc-packages-profiles>
[doc:project:en]: <README.md>
[doc:sdk]: <docs_cn/api/sdk_cn.md>
[doc:sdk.ei.authoring]: <docs_cn/api/sdk/ei/authoring_cn.md>
[doc:sdk.ei.library]: <docs_cn/api/sdk/ei/library_cn.md>
[doc:sdk.eos.hardware]: <docs_cn/api/sdk/eos/hardware_cn.md>
[doc:sdk.eos.rust-skill-executable-contract]: <docs_cn/api/sdk/eos_cn.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.eos.start-with-one-file]: <docs_cn/api/sdk/eos_cn.md#doc-sdk-eos-start-with-one-file>
[doc:sdk.node.requirements]: <docs_cn/api/sdk/node_cn.md#doc-sdk-node-requirements>
[doc:system.overview]: <docs_cn/architecture_cn.md>
[doc:versions.current-version-identities]: <docs_cn/changelog_cn.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
