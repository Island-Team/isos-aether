<a id="api-阅读入口"></a>

# API

IsOS API 说明调用方如何声明、部署和使用图组件。

<a id="接口模块"></a>

## 接口之间的关系

保存图包含节点实例。每个实例选择一个节点类型，由该类型声明执行核心以及输入和输出端口。每个端口引用其接收或发出载荷的精确数据类型。

```mermaid
flowchart TD
    BuiltIns["内置 SDK 声明"] -->|由核心发现| Catalog["选定节点目录"]
    Package["外部软件包发行版"] -->|按精确锁定验证贡献| Catalog
    Catalog -->|提供| NodeType["节点类型"]
    Graph["保存图"] -->|包含| Node["节点实例"]
    Node -->|选择| NodeType
    NodeType -->|声明输入和输出| Port["端口"]
    Port -->|引用| DataType["数据类型描述符"]
    NodeType -->|声明执行核心| Core["IsOS、EI 或 EOS"]
```

内置类型与外部软件包类型通过不同的入口进入同一个选定目录。实例按类型 ID 选择内置类型，选择外部类型时还需锁定精确软件包版本。IsOS 管理器验证所选软件包并应用保存图。各执行核心托管其已准入的节点。数据类型匹配是端口连接的条件之一，归属方还会检查投递契约和路由。

**软件包。** [外部软件包][doc:sdk.package]提供带版本的声明与实现。IsOS 验证图选用的发行版。

**节点。** [节点类型][doc:sdk.node]声明行为、设置与端口。图选用类型并记录各实例的配置。

**数据类型。** [数据类型描述符][doc:types]定义载荷含义、编码、模式与大小上限。

**服务器。** [服务器接口][doc:interfaces.servers]向客户端提供目录和部署操作，并定义 IsOS、EI 和 EOS 之间的交互。

统一贡献流程的目标与实现状态见[系统架构][doc:system.overview.unified-extensions]。当前支持的归属方绑定及内置实现见[运行时规格][doc:design]。

[English][doc:interfaces:en]

<a id="doc-api-packages"></a><a id="软件包接口"></a><a id="软件包编写与注册契约"></a>

## 软件包

外部软件包以精确发行版交付节点、数据类型、运行服务和资源。这一节先介绍如何创建、构建、检查和发布软件包，再说明源码入口与发行清单的结构。

<a id="软件包功能"></a>

### 标准软件包流程

从 SDK 脚手架开始，按需添加声明、配置和运行服务，再交付一个经过检查的精确发行版。

```mermaid
flowchart LR
    Scaffold["脚手架"] --> Declare["声明"] --> Configure["配置"] --> Launch["启动声明"]
    Launch --> Build["构建"] --> Check["资格检查"] --> Publish["发布"] --> Deploy["部署"]
```

**脚手架**。运行 `isos pkg new` 创建包目录和 `isos-package.json`。在源码入口中填写软件包身份、版本、UUID 和构建目标。

**声明**。用节点声明指定执行核心、端口、设置和实现。端口可复用内置数据类型，也可引用包内的数据类型描述符。经过验证的发行版将贡献交给选定节点目录。

**配置**。按需添加操作员表单、TOML 模板和检查器。包也可以携带资源文件、可复用节点集及可导入的完整图。

**启动声明**。需要受管工作进程或服务时，声明入口文件、启动依赖和资源要求。管理器或执行归属方负责启动、就绪和 Stop。

**构建**。运行 `isos pkg build` 生成归档与 `release.json`。发行清单记录来源、资产摘要、兼容条件和精确依赖。

**资格检查**。运行 `isos pkg check`，使用干净的源码检出重建候选归档，并用候选图检查这一精确归档。保留归档和检查证据。

**发布**。使用 `isos pkg release --checked` 发布已检查候选版本。GitHub 提供归档，IsOS 软件包中心受理对应的发行清单。

**部署**。中心批准后，安装精确发行版并在保存图中选择它。对保存图执行 Check 和 Apply，然后运行、检查和 Stop。图 Check 验证部署选择。

`vendor/custom` 等软件包 ID 由发布者和包名组成；`{id,version}` 标识准确发行。此命名空间独立于节点的 `core.layer.group.type` 位置。已声明的库和资源路径按契约规定的包根目录解释；发行资产 URL 表示下载位置。两者都不是图引用。选择贡献名称前请阅读[命名空间作用域][doc:sdk.node.namespaces]。

### 软件包源码与发行清单结构

`isos-package.json` 是 SDK 构建的可编辑入口。`release.json` 随构建归档生成，用于发布和安装验证。以下结构示意列出常用字段，`...` 表示省略的内容。

**源码入口。** 结构与缺省规则见[软件包源码与脚手架][doc:sdk.package.scaffolds]。

```text
{
  package: { id: string, version: string, uuid: string, ... }
  nodes: [{ language: string, target: string, ... }, ...]
  contributions: string
  launch: string
  files: [string, ...]
  package_config: { ... }
  compatibility: { ... }
  dependencies: [{ id: string, version: string, uuid: string }, ...]
}
```

`package`。声明包 ID、发行版本、UUID 及发布元数据。

`nodes`。选择 SDK 语言和构建目标。

`contributions`。指向额外的[贡献声明][doc:sdk.package.contributions] JSON 文件。

`launch`。指向[运行服务声明][doc:sdk.package.runtime-service-fields] JSON 文件。

`files`。列出要纳入归档的其他包内相对路径。

`package_config`。选择[配置表单、模板和可选检查器][doc:sdk.package.configuration]。

`compatibility`。声明产品版本范围和所需的归属方能力。

`dependencies`。声明精确的软件包依赖，包含可用的已验证 UUID。

**发行清单。** 完整字段及其版本规则见[发行清单契约][doc:sdk.package.manifest]。

```text
{
  contract: "isos.package@v1"
  schema_version: string
  id: string
  version: string
  kind: string
  source_commit: string
  contracts: [string, ...]
  compatibility: { ... }
  node_contributions: { node_types: [...], data_types: [...], runtime_services: [...], ... }
  package_config: { ... }
  adapters: [...]
  graphs: [...]
  dependencies: [{ id: string, version: string, ... }, ...]
  assets: [{ os: string, arch: string, url: string, size_bytes: integer, sha256: string, ... }, ...]
  ...
}
```

`contract`。标识发行清单契约。

`schema_version`。选择清单字段及验证规则。

`id`。标识发行版所属的软件包。

`version`。标识该软件包的精确发行版。

`kind`。是用于发现的目录类别。

`source_commit`。记录构建来源的 Git 提交。

`contracts`。列出声明的契约标识，包括适用的谱系标识。

`compatibility`。记录产品版本范围及所需的归属方能力。

`node_contributions`。包含[节点类型、数据类型、运行服务及其他贡献][doc:sdk.package.contributions]的经过构建整理的声明。

`package_config`。使用摘要绑定包内的配置描述符和模板。

`adapters`。列出[硬件适配器][doc:sdk.eos.hardware]系列及其库文件。

`graphs`。列出可作为草稿导入的完整图。

`dependencies`。记录精确的发行版依赖，UUID 规则由清单模式版本决定。

`assets`。列出按主机匹配的归档，并通过下载地址、字节数和 SHA-256 标识待验证的文件。

<a id="release"></a><a id="release--软件包发行契约"></a><a id="doc-sdk-package-package-release-contract"></a>

**[软件包发行清单][doc:sdk.package.manifest].** 查看构建生成的发行清单，了解精确版本、资产、来源和依赖。

<a id="release--软件包自带的配置表单"></a><a id="release--package-owned-configuration-form"></a>

**[软件包配置与检查器][doc:sdk.package.configuration].** 声明配置表单、验证输入与检查器协议。

<a id="contribution-fields"></a><a id="resources"></a><a id="resources--通用软件包资源"></a><a id="doc-sdk-package-generic-package-resources"></a><a id="process"></a><a id="process--通用进程贡献"></a><a id="doc-sdk-package-generic-process-contribution"></a><a id="process--通用技能选择"></a><a id="release--运行服务字段021"></a>

**[软件包贡献][doc:sdk.package.contributions].** 声明节点贡献、资源文件、进程与运行服务。

<a id="verification"></a><a id="verification--已验证软件包准入"></a><a id="doc-sdk-package-verified-package-admission"></a><a id="verification--读取器与功能预检"></a><a id="doc-sdk-package-reader-and-feature-preflight"></a><a id="verification--读取器身份字段"></a><a id="verification--诊断字段"></a>

**[已验证软件包准入][doc:sdk.package.verification].** 了解 IsOS 如何验证已安装的字节、读取器能力与回执。

<a id="source-build"></a>

**[源码构建与检查发布][doc:sdk.package.qualification].** 从源码构建，经实际归属方运行时验证精确归档，并准备检查发布。

**[软件包源码与脚手架][doc:sdk.package.scaffolds].** 创建并自定义软件包脚手架，包括检查器和发行元数据。

<a id="doc-sdk-package-generated-payload-bindings"></a>

**[软件包载荷绑定][doc:sdk.package.bindings].** 使用官方 SDK 绑定，或为软件包自有数据类型生成绑定。

<a id="minimal-native-release-example"></a><a id="doc-sdk-package-minimal-native-release-example"></a>

**[最小原生发行示例][doc:sdk.package.native-example].** 查看最小原生贡献所需的文件和图条目。

<a id="doc-sdk-package-authoring"></a><a id="开发外部软件包"></a>

### 编写外部软件包

外部软件包向所选运行时提供节点声明和实现。本流程涵盖软件包开发、图集成与发布验证。

1. **实现并检查节点。** 将载荷类型及上限、端口、设置和默认值、验证、生命周期与 Stop 行为一起声明。检查和导出声明时无需启动设备或模型服务。在本地运行并验证行为。
2. <a id="构建一个软件包"></a>**构建发行版本。** 根据导出的清单准备[最小原生发行包][doc:sdk.package.minimal-native-release-example]。在[发行清单][doc:sdk.package.package-release-contract]中声明实现入口、宿主资产与摘要、资源、依赖、所需能力及支持的路由。发布前填写真实的发行来源。
3. <a id="添加通信和配置"></a>**在图中选择软件包。** [安装或链接软件包][doc:packages]。在[保存的节点实例][doc:sdk.node.saved-node-instance]中固定精确版本，然后配置[设置][doc:sdk.node.settings-and-selectors]和[有类型的连线][doc:sdk.node.graph-edges]。刷新依赖、验证并 Apply 保存的修订，再[运行部署][doc:isos.first-use]。
4. <a id="验证运行与演进"></a>**在所属核心的边界上验证。** 覆盖类型正确的成功调用、无效设置或载荷被拒绝、依赖或回调失败、运行或修订过期被拒绝，以及 Stop。使用就绪与失败证据[验证软件包的准入资格][doc:sdk.package.verified-package-admission]。修改 IsOS 仓库时，遵循[源码验证流程][doc:contributing.verify-the-changed-boundary]。

<a id="doc-api-nodes"></a><a id="节点编写概览"></a>

## 节点

节点类型声明执行归属方实现的行为。保存图中的节点配置选择该类型，并记录实例的设置与连接。具体节点的行为见[内置节点参考][doc:nodes]。

### 内置节点流程

内置节点随 IsOS 产品交付。声明和实现放在仓库的归属核心目录中，并通过归属方的 SDK 提供。内置节点与外部包节点使用共同的节点、端口和数据类型契约，也通过同一个选定目录进行图准入。

```mermaid
flowchart LR
    Place["归属目录"] --> Declare["SDK 声明"] --> Discover["发现"] --> Verify["验证"]
```

**归属目录**。将声明和实现放在对应核心的节点目录下，即 `crates/isos-node/`、`ei/node/` 或 `eos/node/`。外部包则采用自己的检出布局，并通过已验证发行版声明包内实现。

**SDK 声明**。使用归属方 SDK 声明类型、端口、设置与生命周期，并绑定规范的数据类型。

**发现**。IsOS 和 EOS 在构建时生成内置注册表和绑定，EI 在运行时发现随产品交付的声明。保存图通过类型 ID 选择内置节点。

**验证**。使用选定目录和实际归属方运行时检查图准入、节点行为和 Stop。验证步骤见[变更验证指南][doc:contributing.verify-the-changed-boundary]。

<a id="profile"></a><a id="profile--保存图中的节点配置"></a><a id="doc-sdk-node-node-profile-in-the-saved-graph"></a>

### 保存图中的节点配置

**节点。** 节点是部署图中一个已配置的实例，由可复用的节点类型定义。

**节点类型。** [注册类型][doc:sdk.node.type]定义行为、设置、端口，以及可选的服务或动作端点。

**核心、层和组。** [类型命名空间][doc:sdk.node.namespaces]标识执行归属方、功能领域和相关类型的分组。在 `isos.ui.button.trigger@v0.2` 中，三者依次为 `isos`、`ui` 和 `button`，后接局部类型名 `trigger` 和接口版本 `v0.2`。

**节点配置。** 节点配置是保存图 `nodes` 映射中以实例路径为键的条目，例如 `isos/ui/button/trigger`。它选用注册类型，并记录实例的设置和连接。

以下结构示意列出常用的图配置字段。`...` 表示省略的内容。必填规则与归属方扩展见[保存的节点实例][doc:sdk.node.saved-instances]。

```text
nodes: {
  "<instance-path>": {
    node_type: string
    label: string
    description: string
    settings: { ... }
    inputs: { "<input>": { node: string, output: string }, ... }
    package: { id: string, version: string }
    resources: { ... }
    service_bindings: { ... }
    debug_inputs: [string, ...]
    debug_endpoints: [string, ...]
    hardware_id: string
    adapter: { ... }
    ...
  }
}
```

`nodes`。的键是节点实例的[完整路径][doc:sdk.node.saved-node-instance]。

`node_type`。是实例选择的[已注册节点类型][doc:sdk.node.declaration]。

`label`。是界面显示名称。

`description`。是可选的实例说明。

`settings`。保存所选类型声明的[设置值][doc:sdk.node.settings-and-selectors]。

`inputs`。将目标输入名映射到来源实例路径 `node` 和来源端口名 `output`。其他形式见[端口连接][doc:sdk.node.data-and-connections]。

`package`。为外部类型选择软件包 ID 和版本。内置实例省略此字段。

`resources`。将声明的依赖绑定到归属方支持的资源，例如 EOS 数据池。

`service_bindings`。将声明的依赖绑定到归属方支持的服务接口及其版本。

`debug_inputs`。列出允许调试发布的输入。

`debug_endpoints`。列出允许调试调用的服务和动作端点。两种列表都受[调试准入][doc:sdk.node.debug-input-admission]约束。

`hardware_id`。引用机器人内的[硬件绑定][doc:sdk.eos.hardware]。

`adapter`。配置所选 EOS 硬件适配器。由软件包提供适配器时，`adapter.package` 选择该适配器的包版本。

**连接示例。** 以下两个条目取自 [纯软件演示图](../config/graph-pool/demo.nodes.json)，节选中省略了图的外层字段和其他节点。

```json
{
  "nodes": {
    "isos/ui/button/trigger": {
      "description": "Send a sample activation to the EI input",
      "label": "Send activation",
      "node_type": "isos.ui.button.trigger@v0.2"
    },
    "ei/bridge/input/trigger": {
      "description": "Receive button activation",
      "inputs": {
        "activation": {
          "node": "isos/ui/button/trigger",
          "output": "activation"
        }
      },
      "label": "EI input",
      "node_type": "ei.bridge.input.trigger@v0.2"
    }
  }
}
```

先读接收方。`ei/bridge/input/trigger` 的 `inputs.activation` 给出来源实例和输出端口。[按钮声明](../crates/isos-node/ui/button/trigger.rs)与 [EI 输入声明](../ei/node/bridge/input/trigger.py)都将 `button_activation@v0.2` 绑定到 `unix_socket` 载体及协议 `{owner:"isos", id:"button-activation", version:"1"}`。EI 声明还指定按钮类型及其输出作为入口。Run 期间，按钮通过已准入的连接发布[激活值][doc:types.button-activation]。事件处理及 Stop 行为见[按钮参考][doc:nodes.isos.ui.input.button-group-interface]。

<a id="namespaces"></a><a id="doc-sdk-node-namespaces"></a><a id="doc-sdk-node-type"></a><a id="type"></a><a id="type--注册节点类型"></a><a id="ports"></a><a id="ports--节点端口"></a><a id="doc-sdk-node-node-ports"></a><a id="selectors"></a><a id="selectors--设置与选择器"></a><a id="doc-sdk-node-settings-and-selectors"></a><a id="extensions"></a><a id="doc-sdk-node-versioned-node-extensions"></a><a id="authoring"></a><a id="authoring--节点声明规则"></a><a id="doc-sdk-node-node-declaration-rules"></a><a id="data_types"></a><a id="data_types--节点数据类型"></a><a id="doc-sdk-node-node-data-types"></a><a id="doc-sdk-node-unified-datatype-registration"></a><a id="data_types--隔离节点库与场景描述符身份"></a><a id="edges"></a><a id="edges--图连接"></a><a id="doc-sdk-node-graph-edges"></a><a id="publication-multiplicity"></a><a id="doc-sdk-node-publication-multiplicity"></a><a id="registry"></a><a id="registry--自定义节点注册表v023"></a><a id="doc-sdk-node-custom-node-registry-v023"></a><a id="registry--软件包与核心注册边界"></a><a id="registry--实现形式"></a><a id="registry--数据和载体"></a><a id="doc-sdk-node-inspection"></a><a id="doc-sdk-node-debug-input-admission"></a><a id="instance"></a><a id="instance--保存的节点实例"></a><a id="doc-sdk-node-saved-node-instance"></a><a id="requirements"></a><a id="doc-sdk-node-requirements"></a><a id="robot-bound-graph"></a><a id="doc-sdk-node-robot-bound-graph-031"></a><a id="migration"></a><a id="doc-sdk-node-migrate-a-saved-profile-or-package-implementation"></a><a id="选择所需契约"></a>

**节点模块**

- [节点声明][doc:sdk.node.declaration]定义设置、端口、通信角色、服务或动作端点及实现。
- [保存的节点实例][doc:sdk.node.saved-instances]说明路径、类型、所选设置、连接和所需的软件包版本锁定。
- [节点数据类型与连接][doc:sdk.node.data-and-connections]说明如何匹配载荷类型与交付契约。
- [节点注册表与检查][doc:sdk.node.registry-and-inspection]说明注册表如何汇总已验证的软件包和归属方目录声明。Apply 检查确切修订和路由。
- [节点检查][doc:sdk.node.inspection]报告保存修订、活动修订、归属方状态和调试能力。

<a id="doc-api-datatypes"></a><a id="数据类型接口"></a>

## 数据类型

数据类型是内置节点与外部软件包共用的载荷契约。描述符给出精确的版本化 ID、含义、编码、结构和字节上限。端口通过 ID 引用描述符。

<a id="查找类型"></a>

[数据类型契约指南][doc:types.descriptors]汇集注册规则、内置描述符目录，以及对应的手写模式和生成资源。载荷字段与单位见[认知][doc:types.cognition]、[硬件][doc:types.hardware]或[场景][doc:types.scene]参考。随软件包交付新描述符时，遵循[贡献清单][doc:sdk.package.contributions]与[绑定流程][doc:sdk.package.bindings]。

### 在节点端口之间使用类型

1. **选用或定义。** 复用语义相符的现有描述符。新类型按注册规则使用精确的版本化 ID。外部软件包通过 `node_contributions.data_types` 提供描述符。
2. **声明端口。** 输出端口与接收它的输入端口在 `data_type` 中声明同一个精确 ID。端口另外声明各自的传输与交付契约。
3. **连接并检查。** 在保存图中将目标输入指向源节点的输出。IsOS 按[连接规则][doc:sdk.node.graph-edges]检查端口兼容性和路由可用性。运行时，接收归属方按描述符和自身准入规则校验载荷。

例如，IsOS 按钮在 `activation` 输出发布 [`button_activation@v0.2`][doc:types.button-activation]，演示图将它连接到 EI 触发节点的 `activation` 输入。共享 ID 约束两端对载荷的理解，实际交付仍依赖该路由支持的传输与归属方准入。参见[保存图示例][doc:sdk.node.node-profile-in-the-saved-graph]。

<a id="doc-api-servers"></a><a id="服务器接口"></a>

## 服务器

IsOS 管理器为操作客户端提供接口并协调部署。EI 和 EOS 提供生命周期和运行时数据的归属方接口。

| 服务器 | 客户端及传输 | 契约 |
| --- | --- | --- |
| [IsOS][doc:interfaces.server.isos] | Web／TUI／CLI 使用本地 HTTP／WebSocket，私有管理器 IPC | 图、目录、包、部署控制、所有者交接、状态、日志及监控 |
| [EI][doc:interfaces.server.ei] | 私有所有者 Unix HTTP，北向 WebSocket | 配置、生命周期、节点交付、操作员输入、任务及快照 |
| [EOS][doc:interfaces.server.eos] | 私有所有者 HTTP、资源／服务交换及兼容传输 | 配置、命令准入、结果、观测及 Stop |

<a id="identity-admission-and-failure"></a>
**身份与准入：** 遵循接收服务器规定的公开或所有者局部路径形式及传输检查。[图命名][doc:sdk.node.namespaces]定义身份，[架构][doc:system.overview]定义协作。共享载荷不建立可执行路由。

<a id="doc-interfaces-servers-versions-and-compatibility"></a><a id="versions-and-compatibility"></a>
**兼容性：** 各接口说明接受的协议与能力要求。[版本身份][doc:versions.current-version-identities]相互独立，产品升级不会选择新包固定版本或隐式迁移保存图。

[共用归属方契约][doc:interfaces.server.isos.owner-session]涵盖会话隔离、设置身份与启动清单。[归属方调试契约][doc:interfaces.servers.owner-node-debugging]涵盖限定运行的读取和软件输入。[部署与数据追踪][doc:system.overview.time-trace]说明运行与发布标识的关系。

<!-- doc-navigation:start -->
<details>
<summary>目录：docs_cn</summary>

浏览本目录的文档及下级目录。

- [仓库](../README_cn.md)
- 同级文档：
  - [文档地图](README_cn.md)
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
[doc:contributing.verify-the-changed-boundary]: <contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:design]: <specs_cn.md>
[doc:interfaces.server.ei]: <api/server/ei_cn.md>
[doc:interfaces.server.eos]: <api/server/eos_cn.md>
[doc:interfaces.server.isos]: <api/server/isos_cn.md>
[doc:interfaces.server.isos.owner-session]: <api/server/isos_cn.md#doc-interfaces-server-isos-owner-session>
[doc:interfaces.servers]: <#服务器>
[doc:interfaces.servers.owner-node-debugging]: <api/server/isos_cn.md#doc-interfaces-servers-owner-node-debugging>
[doc:interfaces:en]: <../docs/api.md>
[doc:isos.first-use]: <start_cn.md>
[doc:nodes]: <specs_cn.md#doc-specs-nodes>
[doc:nodes.isos.ui.input.button-group-interface]: <specs/node/isos/ui/button_cn.md#doc-nodes-isos-ui-input-button-group-interface>
[doc:packages]: <start/cli/packages_cn.md>
[doc:sdk.eos.hardware]: <specs/core/eos/adapters_cn.md>
[doc:sdk.node]: <#节点>
[doc:sdk.node.data-and-connections]: <api/node/data-and-connections_cn.md>
[doc:sdk.node.debug-input-admission]: <api/node/registry-and-inspection_cn.md#doc-sdk-node-debug-input-admission>
[doc:sdk.node.declaration]: <api/node/declaration_cn.md>
[doc:sdk.node.graph-edges]: <api/node/data-and-connections_cn.md#doc-sdk-node-graph-edges>
[doc:sdk.node.inspection]: <api/node/registry-and-inspection_cn.md#doc-sdk-node-inspection>
[doc:sdk.node.namespaces]: <api/node/declaration_cn.md#doc-sdk-node-namespaces>
[doc:sdk.node.node-profile-in-the-saved-graph]: <#保存图中的节点配置>
[doc:sdk.node.registry-and-inspection]: <api/node/registry-and-inspection_cn.md>
[doc:sdk.node.saved-instances]: <api/node/saved-instances_cn.md>
[doc:sdk.node.saved-node-instance]: <api/node/saved-instances_cn.md#doc-sdk-node-saved-node-instance>
[doc:sdk.node.settings-and-selectors]: <api/node/declaration_cn.md#doc-sdk-node-settings-and-selectors>
[doc:sdk.node.type]: <api/node/declaration_cn.md#doc-sdk-node-type>
[doc:sdk.package]: <#软件包>
[doc:sdk.package.bindings]: <api/package/bindings_cn.md>
[doc:sdk.package.configuration]: <api/package/configuration_cn.md>
[doc:sdk.package.contributions]: <api/package/contributions_cn.md>
[doc:sdk.package.manifest]: <api/package/manifest_cn.md>
[doc:sdk.package.minimal-native-release-example]: <api/package/native-example_cn.md#doc-sdk-package-minimal-native-release-example>
[doc:sdk.package.native-example]: <api/package/native-example_cn.md>
[doc:sdk.package.package-release-contract]: <api/package/manifest_cn.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.qualification]: <api/package/qualification_cn.md>
[doc:sdk.package.runtime-service-fields]: <api/package/contributions_cn.md#doc-sdk-package-runtime-service-fields>
[doc:sdk.package.scaffolds]: <api/package/scaffolds_cn.md>
[doc:sdk.package.verification]: <api/server/package-admission_cn.md>
[doc:sdk.package.verified-package-admission]: <api/server/package-admission_cn.md#doc-sdk-package-verified-package-admission>
[doc:system.overview]: <architecture_cn.md>
[doc:system.overview.time-trace]: <architecture_cn.md#doc-system-overview-time-trace>
[doc:system.overview.unified-extensions]: <architecture_cn.md#doc-system-overview-unified-extensions>
[doc:types]: <#数据类型>
[doc:types.button-activation]: <api/type/descriptors_cn.md#doc-types-button-activation>
[doc:types.cognition]: <api/type/cognition_cn.md>
[doc:types.descriptors]: <api/type/descriptors_cn.md>
[doc:types.hardware]: <api/type/hardware_cn.md>
[doc:types.scene]: <api/type/scene_cn.md>
[doc:versions.current-version-identities]: <../README_cn.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
