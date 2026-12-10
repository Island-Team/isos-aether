<a id="islandos--isos"></a>

# IsOS

**IsOS（Island OS）** 由 **Island Team** 自 **2026 年 7 月 6 日**起开发，是一个开源平台，面向具身系统执行框架（harness），帮助开发者快速实现并部署可跨机器人、模型和运行环境复用的构想。

[![源码版本](https://img.shields.io/badge/source-0.2.3-175c79)](Cargo.toml) [![发布状态](https://img.shields.io/badge/status-release%20qualification-e8a33d)][doc:versions.current-version-identities] [![图格式](https://img.shields.io/badge/graph-0.2.1-467b65)][doc:versions.current-version-identities] [![许可证](https://img.shields.io/badge/license-Apache--2.0-465a75)](LICENSE)

[English][doc:project:en] · [文档][doc:docs]

<p align="center"><img src="docs/assets/island-team-hero.png" width="720" alt="IslandOS 连接感知、智能、受控执行与机械臂"></p>

<a id="isos-是什么"></a><a id="什么是-isos"></a><a id="平台组件"></a>

**IsOS 管理器。** 准备并监督部署。

**EI。** 具身智能主要使用 Python，负责较慢、计算量较大的模型推理与任务规划（System 2）。

**EOS。** 具身操作系统主要使用 Rust，负责低延迟观测、轻量设备技能和执行器控制（System 1），并负责执行器命令准入。

## 图、节点与命名

**图（graph）**是保存的部署定义，选择节点实例、实例设置以及端口之间的连接。**节点类型（node type）**声明可复用的行为及其接口。**节点（node）**是图中该类型的一个实例，拥有自己的标识和设置。**端口（port）**是节点上有名称的输入或输出，并声明数据类型。图中的连接分别指明源节点及输出端口、目标节点及输入端口。[节点编写概览][doc:sdk.node]

节点类型 ID 的格式为 `<core>.<layer>.<group>.<type>@<version>`。以 `isos.ui.button.trigger@v0.2` 为例：

| 部分 | 示例 | 含义 |
| --- | --- | --- |
| **核心（core）** | `isos` | 执行归属方。`isos` 是管理器侧核心，`ei` 负责认知与执行流程，`eos` 负责硬件集成与执行器命令准入。 |
| **层（layer）** | `ui` | 核心内的功能领域，例如 IsOS 的用户界面、EI 的认知层或 EOS 的硬件层。 |
| **组（group）** | `button` | 同一层内的一组相关节点类型。 |
| **类型与版本** | `trigger@v0.2` | 本地类型名及其接口版本。 |

示例图中，`isos/ui/button/trigger` 是实例路径，其 `activation` 输出端口发布 `button_activation@v0.2`。类型 ID 使用点号，实例路径使用斜杠。采用具名 EOS 实例的图会在路径中包含实例键，例如 `eos/primary/hardware/mock/arm`。[命名空间规则与示例][doc:sdk.node.namespaces]

## 部署准备与初始化

源码开发者先构建产品，生成所需可执行文件与内置注册产物。已安装发行版自带这些产物。下面从图配置开始。

1. **准备。** 选择或创建图，安装图引用的精确软件包版本，配置所需服务并保存图。
2. **Check。** 验证保存的图并记录其精确修订。若检查失败，按诊断修改后重新保存并检查。
3. **Apply。** 准入已检查的修订，准备供归属方读取的只读部署配置。修改保存的图后须重新 Check。
4. **Run。** 复查已应用的输入，分配运行 ID，并启动已配置的归属方和软件包服务。启动成功后进入运行时。

```mermaid
flowchart LR
  P["选择图、安装软件包并保存配置"] --> C{"Check：保存的修订有效？"}
  C -->|"失败，修正后重试"| P
  C -->|"通过"| A["Apply：准备已准入的部署"]
  A -->|"应用成功"| L["Run：复查输入并启动"]
  L -->|"启动成功"| R["运行时"]
```

CLI 对应命令为 `isos graph check <name>`、`isos graph apply <name>` 和 `isos deployment start`。声明配置检查器的软件包还可通过 `isos pkg config check <pin>` 单独检查。 操作步骤见[首次部署][doc:isos.first-deployment]。

## 运行时

EI 通过已配置的路由接收观测，并可向 EOS 发送命令请求。EOS 通过 Dispatcher 检查请求，只将已准入的命令交给机器人或仿真器。IsOS 管理器跟踪运行并协调 Stop。[系统架构][doc:system.overview]

```mermaid
flowchart LR
  M["IsOS 管理器"] -->|"Run 与 Stop"| EI["EI：上下文与决策"]
  M -->|"Run 与 Stop"| EOS["EOS：观测与 Dispatcher"]
  H["机器人或仿真器"] -->|"采样"| EOS
  EOS -->|"观测"| EI
  EI -->|"命令请求"| EOS
  EOS -->|"已准入命令"| H
```

<a id="当前聚焦"></a><a id="当前基础"></a><a id="doc-versions-current-version-identities"></a>

## 版本

IsOS 独立管理各类版本。检查兼容性时，分别核对所安装的产品、保存图格式、选中的软件包和所用接口。

| 身份 | 当前源码值 | 权威与含义 |
| --- | --- | --- |
| 统一产品/源码 | `0.2.3` | 产品发布时 Rust 工作区、EI／foundation Python 分发和 UI 源码版本一同更新。 |
| 保存图目标 | `0.2.1` | 扁平节点、机器人/EOS 实例绑定和图需求；旧保存格式需显式转换。 |
| 归属方本地 profile | 当前读取器 `0.2.1` | IsOS 将选中归属方/实例投影为其接受的运行时表示。 |
| 节点类型后缀 | `@v0.2` | 完整注册类型身份；后缀相同不证明支持执行。 |
| IsOS HTTP schema | `0.1.0` | 本地客户端信封；不同于 schema-1 归属方套接字信封及 schema-3 配置操作。 |
| 外部包版本 | 精确 `{id,version}` 加摘要 | 独立不可变版本；安装不改变图引用。 |
| 原生插件 ABI | 显式 `isos_node_v1` 或 `isos_node_v2` | 回调兼容性；v2 不能通用替代 v1 软件输入。 |
| 共享基础 ABI | `1` | [原生 Rust/Python 基础][doc:sdk.foundation]；独立于节点插件 ABI、产品版本及图格式。 |
| 载荷与服务协议 | 各自精确注册 ID/版本 | 独立拥有模式/语义与线兼容性。 |
| 图修订/源码提交 | 保存字节 SHA-256/Git 提交 | 并发与运行隔离/源码来源；两者都不是语义版本。 |

**软件包兼容性。** 当前清单为 `isos.package@v1` 模式 `0.2.4`。官方软件包中心的在线目录、签名索引及检查发布均要求该模式。某个精确发行版被拒绝时，以服务器返回的诊断为准。本地验证和独立来源仍可使用模式为 `0.2.3`、`0.2.2`、`0.2.1`、`0.2.0` 和 `0.1.0` 的精确引用，前提是所选归属方和贡献受支持。这些较早模式无法通过官方中心的发行准入。

**签名索引兼容性。** 官方中心使用 v2 签名索引，v1 路由已停用。独立来源可使用 v1 或 v2。镜像、签名包名历史和发行证明需要 v2。首个官方 v2 快照的修订号必须高于本地保留且已验证的 v1 修订号。

**检查发布。** 从 `0.2.0` 开始，使用软件包仓库中下一个连续的规范 `0.2.x` 版本，对应标签为 `v0.2.x`，且精确目录引用须尚未使用。当前清单声明配置或运行时服务时，Check 要求部署本地软件包配置。对较早的输入，模式 `0.2.1` 始终要求该配置，`0.2.2` 和 `0.2.3` 遵循当前规则，`0.2.0` 和 `0.1.0` 则拒绝该配置。软件包发行版本独立于 IsOS 产品版本。

## 开始使用

IsOS 随附管理器、EI、EOS 及 Web 和终端客户端。安装、启动和运行默认演示均无需外部 IsOS 软件包或软件包中心账号。外部软件包由选择它的图单独声明。

先运行 `demo` 体验 IsOS，无需准备硬件或仿真环境。

1. 安装 IsOS，选择[发布版安装](#setup-from-release)或[源码安装](#setup-from-source)。
2. [运行演示](#run-the-demo)。

<a id="setup-from-release"></a>

### 生产模式：使用发布版

按[发布版安装指南][doc:isos.production]验证并安装平台归档，然后启动 IsOS。

```sh
export PATH="$HOME/.local/isos/bin:$PATH"
isos doctor
isos
```

工作台和 API 共用 `127.0.0.1:17000`。

归档包含管理器、EI、EOS 和客户端。部署使用已取得资格的发布版；见[安装与升级][doc:isos.installation]。

<a id="setup-from-source"></a>

### 开发模式：从源码运行

准备[源码开发前提][doc:isos.development]，在仓库根目录运行：

```sh
./install_dev.sh
./isos doctor
./isos
```

> **说明：** 开发模式下，后续命令使用 `./isos`。修改组件后先重新构建，再重启管理器。

<a id="run-the-demo"></a>

### 配置并运行演示

**工作台：** `Home：就绪状态` → `Graph：配置、检查、保存、Apply` → `Run` → `Monitor` → `Stop`。配置与准确修订见[首次使用][doc:isos.first-deployment]。

```bash
isos graph check demo && isos graph apply demo
isos deployment start
isos status
isos logs --current
isos deployment stop
```

快速开始使用随附设置，无需创建 `.env`。覆盖方式见[首次使用][doc:isos.first-use]。

运行 `isos` 打开 Web 工作台，运行 `isos tui` 打开终端客户端，或使用 `isos stop` 紧急关闭工作区。[命令行参考][doc:isos.cli]

<a id="setup-simulator"></a><a id="model-controlled-robot-example"></a><a id="doc-isos-first-use-vision-model-robot-graph"></a><a id="视觉模型机器人图"></a>

### 演示模板

IsOS 维护两个随附演示模板。默认的 [`demo`](config/graph-pool/demo.nodes.json) 无需硬件或外部软件包即可运行。[`demo-mujoco`](config/graph-pool/demo-mujoco.nodes.json) 使用 MuJoCo 仿真器作为硬件。

通过软件包中心安装仿真软件包：

```sh
isos pkg install island/mujoco-sim
```

目录须有可用发行版。使用随附图时，按[软件包 CLI 的源码安装流程][doc:packages]准备 `source` 引用。资源与配置见[仿真器部署指南](https://github.com/Island-Team/isos-mujoco-sim/blob/HEAD/docs_cn/start_cn.md#managed-deployment)。如果安装数字版本，请在 Check 和 Apply 前，将图的本地副本中的所有该软件包引用更新为该精确版本。[机器人图设计][doc:design.isos.robot]介绍模型与硬件接线。

## 接入自己的硬件

选择 EOS 适配器包，安装并配置，在 Graph 中连接已声明的观测／命令端口，再验证、Apply、Run，检查健康与 Stop 结果。见[软件包配置][doc:packages.configure-and-compose]及 [EOS 首次使用][doc:eos.first-use]。

新设备通过 [EOS 适配器][doc:sdk.eos.hardware]接入，明确单位、限制和 Stop 行为。每条执行器命令都由 EOS Dispatcher 准入；端口匹配本身不授予运动权限。

## 构建自己的规划与反射行为

**EI 规划：** 通过[节点编写][doc:sdk.ei.authoring]与[认知／Mission 库][doc:sdk.ei.library]实现任务选择、模型推理和执行记账。

**EOS 反射：** 通过[软件节点][doc:sdk.eos.start-with-one-file]及[受代理的 Rust 技能][doc:sdk.eos.rust-skill-executable-contract]将观测转为有界动作决策。

> **说明：** 内置 [Mission 规划器][doc:nodes.ei.mission.eimissiondecisionplannerv02]缺少已验证模型包接线，拒绝图选择。自定义行为仍须具备已准入路由及 Stop 处理。

## 理解与扩展

[架构][doc:system.overview] · [操作指南][doc:isos.first-use] · [公开接口][doc:interfaces] · [运行时实现规格][doc:design] · [示例][doc:examples]。源码位置和延伸阅读见[文档地图][doc:docs]。

## 参与贡献

遵循[贡献指南][doc:contributing]及[文档规范][doc:conventions.documentation-structure-and-writing]，保持中英文指南一致。

<!-- doc-links:start -->
[doc:contributing]: <docs_cn/contributing_cn.md>
[doc:conventions.documentation-structure-and-writing]: <docs_cn/conventions.v2.0.3_cn.md#doc-conventions-documentation-structure-and-writing>
[doc:design]: <docs_cn/specs_cn.md>
[doc:design.isos.robot]: <docs_cn/specs/core/isos/robot_cn.md>
[doc:docs]: <docs_cn/README_cn.md>
[doc:eos.first-use]: <docs_cn/start/cli/eos_cn.md>
[doc:examples]: <examples/README_cn.md>
[doc:interfaces]: <docs_cn/api_cn.md>
[doc:isos.cli]: <docs_cn/start/cli/commands_cn.md#doc-isos-cli>
[doc:isos.development]: <docs_cn/start_cn.md#doc-isos-development>
[doc:isos.first-deployment]: <docs_cn/start_cn.md#doc-isos-first-deployment>
[doc:isos.first-use]: <docs_cn/start_cn.md>
[doc:isos.installation]: <docs_cn/start_cn.md#doc-isos-installation>
[doc:isos.production]: <docs_cn/start_cn.md#doc-isos-production>
[doc:nodes.ei.mission.eimissiondecisionplannerv02]: <docs_cn/specs/node/ei/mission/decision_cn.md#doc-nodes-ei-mission-eimissiondecisionplannerv02>
[doc:packages]: <docs_cn/start/cli/packages_cn.md>
[doc:packages.configure-and-compose]: <docs_cn/start/cli/packages_cn.md#doc-packages-configure-and-compose>
[doc:project:en]: <README.md>
[doc:sdk.ei.authoring]: <docs_cn/specs/core/ei/node-sdk_cn.md>
[doc:sdk.ei.library]: <docs_cn/specs/core/ei/library_cn.md>
[doc:sdk.eos.hardware]: <docs_cn/specs/core/eos/adapters_cn.md>
[doc:sdk.eos.rust-skill-executable-contract]: <docs_cn/specs/core/eos/node-sdk_cn.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.eos.start-with-one-file]: <docs_cn/specs/core/eos/node-sdk_cn.md#doc-sdk-eos-start-with-one-file>
[doc:sdk.foundation]: <docs_cn/api/node/foundation_cn.md>
[doc:sdk.node]: <docs_cn/api_cn.md#doc-api-nodes>
[doc:sdk.node.namespaces]: <docs_cn/api/node/declaration_cn.md#doc-sdk-node-namespaces>
[doc:system.overview]: <docs_cn/architecture_cn.md>
[doc:versions.current-version-identities]: <README_cn.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
