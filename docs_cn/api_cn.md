<a id="api-阅读入口"></a>

# API

[English][doc:interfaces:en] | [系统架构][doc:system.overview] > API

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

**软件包。** [外部软件包](#doc-api-packages)提供带版本的声明与实现。IsOS 验证图选用的发行版。

**节点。** [节点类型](#doc-api-nodes)声明行为、设置与端口。图选用类型并记录各实例的配置。

**数据类型。** [数据类型描述符](#doc-api-datatypes)定义载荷含义、编码、模式与大小上限。

**服务器。** [服务器接口](#doc-api-servers)向客户端提供目录和部署操作，并定义 IsOS、EI 和 EOS 之间的交互。

软件包与内置节点如何在三个核心中共用图接口，见[系统架构][doc:system.overview.unified-extensions]。[配置文件布局][doc:design.isos.runtime.config-layout]说明共享配置、已验证软件包和生成的归属方输入在源码检出与预构建安装中的位置。当前支持的归属方绑定及内置实现见[运行时规格][doc:design]。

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

<a id="doc-sdk-package-authoring"></a><a id="开发外部软件包"></a><a id="构建一个软件包"></a><a id="验证运行与演进"></a><a id="编写外部软件包"></a><a id="软件包源码与发行清单结构"></a>

**脚手架**。运行 `isos pkg new` 创建包目录和 `isos-package.json`。此 SDK 源码入口记录软件包身份并选择构建输入。下列 JSON 节选使用 `"..."` 标记省略的字段或值。完整字段和缺省规则见[软件包源码与脚手架][doc:sdk.package.scaffolds]。

```json
{
  "package": {
    "id": "vendor/example",
    "version": "0.2.0",
    "uuid": "...",
    "...": "..."
  },
  "nodes": [{"interface": "isos.ui.external.v1", "target": "isos-worker", "...": "..."}],
  "contributions": "node.json",
  "launch": "launch.json",
  "files": ["bin/service", "..."],
  "package_config": {
    "...": "..."
  },
  "compatibility": {
    "...": "..."
  },
  "dependencies": [{"id": "vendor/shared", "version": "1.0.0", "uuid": "..."}]
}
```

`package` 标识正在构建的发行版。`nodes` 为每个 SDK 构建目标选择 `interface`，`target` 指定需要构建或打包的入口。包只负责把算法接到图和归属方生命周期上。算法代码自行管理内部状态和执行。

`contributions` 指向可选的 `node.json`，它是声明额外节点、数据类型或节点集的 JSON 对象。`launch` 指向可选的 `launch.json`，它是受管运行服务的 JSON 数组。文件名可自定，路径相对于包根目录。构建器将两者合并到发行清单的 `node_contributions` 中，`files` 则列出随归档交付的文件。

`package_config` 为包选择操作员可编辑的配置输入，`compatibility` 限定可运行的 IsOS 版本和归属方能力，`dependencies` 锁定可复现构建与安装所需的具体软件包发行版。

<a id="contribution-fields"></a><a id="doc-sdk-package-generated-payload-bindings"></a>

**声明**。软件包 ID 和版本标识发行版，[节点](#doc-api-nodes)的类型 ID 标识归属核心下的注册实现，[数据类型](#doc-api-datatypes)的 ID 标识端口使用的载荷契约。两类节点共用选定目录，包内文件名不构成任何一种注册身份。

<a id="release--软件包自带的配置表单"></a><a id="release--package-owned-configuration-form"></a><a id="resources"></a><a id="resources--通用软件包资源"></a><a id="doc-sdk-package-generic-package-resources"></a>

**配置**。按需提供[操作员表单、TOML 模板和检查器][doc:sdk.package.configuration]，也可携带资源文件、复用节点集和可导入的完整图。

<a id="process"></a><a id="process--通用进程贡献"></a><a id="doc-sdk-package-generic-process-contribution"></a><a id="process--通用技能选择"></a><a id="release--运行服务字段021"></a>

**启动声明**。包级服务在 `launch.json` 中声明入口、就绪依赖和资源，由图中选定的 EOS 硬件节点绑定这些服务后，由管理器启动和监督。需要 IsOS 管理生命周期的算法进程可提供工作进程入口，由选定归属方管理。进程内算法通过原生库及 ABI 接入，由归属方装载。运行时使用已验证发行版的这些声明。

<a id="release"></a><a id="release--软件包发行契约"></a><a id="doc-sdk-package-package-release-contract"></a><a id="source-build"></a><a id="minimal-native-release-example"></a><a id="doc-sdk-package-minimal-native-release-example"></a>

**构建**。运行 `isos pkg build` 生成归档和 `release.json`。以下 JSON 节选展示常用的构建输出字段。完整字段见[发行清单契约][doc:sdk.package.manifest]。使用原生库的发布者还可查看[最小原生发行示例][doc:sdk.package.native-example]。

```json
{
  "contract": "isos.package@v1",
  "schema_version": "0.2.4",
  "id": "vendor/example",
  "version": "0.2.0",
  "kind": "component",
  "source_commit": "...",
  "contracts": ["..."],
  "compatibility": {
    "...": "..."
  },
  "node_contributions": {
    "node_types": [{"...": "..."}],
    "data_types": [{"...": "..."}],
    "runtime_services": [{"...": "..."}],
    "...": "..."
  },
  "package_config": {
    "...": "..."
  },
  "adapters": [{"...": "..."}],
  "graphs": [{"...": "..."}],
  "dependencies": [{"id": "vendor/shared", "version": "1.0.0", "uuid": "..."}],
  "assets": [{"os": "linux", "arch": "x86_64", "url": "...", "size_bytes": 12345, "sha256": "...", "...": "..."}],
  "...": "..."
}
```

`contract` 与 `schema_version` 决定清单规则，`id` 与 `version` 锁定发行版，`kind` 用于发现，`source_commit` 记录构建来源。`contracts`、`compatibility` 和 `dependencies` 记录谱系、能力、版本及依赖要求。

`node_contributions` 记录构建整理后的声明，`package_config` 用摘要绑定配置文件，`adapters` 声明硬件适配器，`graphs` 提供可导入的草稿图。`assets` 按主机列出归档及其下载地址、字节数与 SHA-256。

<a id="verification"></a><a id="verification--已验证软件包准入"></a><a id="doc-sdk-package-verified-package-admission"></a><a id="verification--读取器与功能预检"></a><a id="doc-sdk-package-reader-and-feature-preflight"></a><a id="verification--读取器身份字段"></a><a id="verification--诊断字段"></a>

**资格检查**。运行 `isos pkg check` 从干净的源码检出重建候选归档，并用候选图检查该精确归档。保留归档和检查证据，参见[资格检查指南][doc:sdk.package.qualification]。

**发布**。使用 `isos pkg release --checked` 发布已检查候选版本。GitHub 提供归档，IsOS 软件包中心受理对应的清单。

<a id="添加通信和配置"></a>

**部署**。中心批准后，[安装精确发行版][doc:packages]并在保存图中选择它。管理器按[包准入规则][doc:sdk.package.verification]验证安装内容。对保存图执行 Check 和 Apply，然后运行、检查和 Stop。

<a id="doc-api-nodes"></a><a id="节点编写概览"></a>

## 节点

节点为算法或能力包一层轻量接口，也是数据图中的观察点。具名输入和输出说明这一步收到了什么数据、产出了什么结果。例如，可以沿设备观测追踪数据如何经过处理并形成决策，再打开相应实现了解具体工作方式。算法实现在所属核心或软件包中。

节点类型声明这层接口。保存图中的节点配置选定该类型的一个实例，并记录设置与连接。此契约用于读取配置、声明类型或确认所选归属方可执行的功能。具体节点的行为见[内置节点参考][doc:nodes]。

### 内置节点流程

内置节点随 IsOS 产品交付。声明和实现放在仓库的归属核心目录中，并通过归属方的 SDK 提供。内置节点与外部包节点使用共同的节点、端口和数据类型契约，也通过同一个选定目录进行图准入。

```mermaid
flowchart LR
    Place["归属目录"] --> Declare["SDK 声明"] --> Discover["发现"] --> Verify["验证"]
```

**归属目录**。将声明和实现放在对应核心的节点目录下，即 `crates/isos-node/`、`ei/node/` 或 `eos/node/`。外部包则采用自己的检出布局，并通过已验证发行版声明包内实现。

<a id="namespaces"></a><a id="doc-sdk-node-namespaces"></a><a id="doc-sdk-node-type"></a><a id="type"></a><a id="type--注册节点类型"></a><a id="ports"></a><a id="ports--节点端口"></a><a id="doc-sdk-node-node-ports"></a><a id="selectors"></a><a id="selectors--设置与选择器"></a><a id="doc-sdk-node-settings-and-selectors"></a><a id="extensions"></a><a id="doc-sdk-node-versioned-node-extensions"></a><a id="authoring"></a><a id="authoring--节点声明规则"></a><a id="doc-sdk-node-node-declaration-rules"></a><a id="data_types"></a><a id="data_types--节点数据类型"></a><a id="doc-sdk-node-node-data-types"></a><a id="doc-sdk-node-unified-datatype-registration"></a><a id="data_types--隔离节点库与场景描述符身份"></a><a id="edges"></a><a id="edges--图连接"></a><a id="doc-sdk-node-graph-edges"></a><a id="publication-multiplicity"></a><a id="doc-sdk-node-publication-multiplicity"></a>

**SDK 声明**。使用归属方 SDK 声明类型、端口、设置与生命周期，并绑定规范的数据类型。 节点类型可声明服务和动作端点，详见[节点声明][doc:sdk.node.declaration]。

<a id="registry"></a><a id="registry--自定义节点注册表v023"></a><a id="doc-sdk-node-custom-node-registry-v023"></a><a id="registry--软件包与核心注册边界"></a><a id="registry--实现形式"></a><a id="registry--数据和载体"></a><a id="doc-sdk-node-inspection"></a><a id="doc-sdk-node-debug-input-admission"></a>

**发现**。IsOS 和 EOS 在构建时生成内置注册表和绑定，EI 在运行时发现随产品交付的声明。保存图通过类型 ID 选择内置节点。 目录来源与检查结果见[节点注册表与检查][doc:sdk.node.registry-and-inspection]。

**验证**。使用选定目录和实际归属方运行时检查图准入、节点行为和 Stop。验证步骤见[变更验证指南][doc:contributing.verify-the-changed-boundary]。

<a id="instance"></a><a id="instance--保存的节点实例"></a><a id="doc-sdk-node-saved-node-instance"></a><a id="requirements"></a><a id="doc-sdk-node-requirements"></a><a id="robot-bound-graph"></a><a id="doc-sdk-node-robot-bound-graph-031"></a><a id="migration"></a><a id="doc-sdk-node-migrate-a-saved-profile-or-package-implementation"></a><a id="选择所需契约"></a><a id="profile"></a><a id="profile--保存图中的节点配置"></a><a id="doc-sdk-node-node-profile-in-the-saved-graph"></a>

### 保存图中的节点配置

**节点配置**。保存图以完整实例路径作为 `nodes` 键，例如 `isos/ui/button/trigger`。实例选择注册类型，该类型的[命名空间][doc:sdk.node.namespaces]标识核心、层、组和接口版本。以下 JSON 节选使用 `"..."` 标记省略的字段或值。完整规则见[保存的节点实例][doc:sdk.node.saved-instances]。

```json
{
  "nodes": {
    "eos/primary/hardware/camera/example": {
      "node_type": "eos.hardware.camera.example@v0.2",
      "label": "Example camera",
      "description": "Illustrative node profile",
      "settings": {
        "...": "..."
      },
      "inputs": {
        "control": {
          "node": "...",
          "output": "..."
        },
        "...": "..."
      },
      "package": {
        "id": "vendor/example",
        "version": "0.2.0"
      },
      "resources": {
        "...": "..."
      },
      "service_bindings": {
        "...": "..."
      },
      "debug_inputs": ["..."],
      "debug_endpoints": ["..."],
      "hardware_id": "camera-0",
      "adapter": {
        "...": "..."
      },
      "...": "..."
    }
  }
}
```

`node_type` 选择注册类型，`label` 与 `description` 提供显示文本。`settings` 填写已声明的[设置值][doc:sdk.node.settings-and-selectors]，`inputs` 将目标输入连接到来源节点和输出端口。其他绑定形式见[端口连接][doc:sdk.node.data-and-connections]。

外部类型通过 `package` 选择精确发行版。`resources` 与 `service_bindings` 选择归属方支持的资源及服务。`hardware_id` 与 `adapter` 选择机器人本地硬件及其[适配器][doc:sdk.eos.hardware]。`debug_inputs` 与 `debug_endpoints` 记录经[调试准入][doc:sdk.node.debug-input-admission]允许的输入和调用端点。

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

## 编写与验证指南

- [P01 冻结验证用例][doc:crates.isos.tests.fixtures.package-verification]
- [读取器特性用例][doc:crates.isos.tests.fixtures.reader-features]
- [编写节点与软件包扩展][doc:sdk]

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:crates.isos.tests.fixtures.package-verification]: <../crates/isos/tests/fixtures/package_verification/README_cn.md>
[doc:crates.isos.tests.fixtures.reader-features]: <../crates/isos/tests/fixtures/reader_features/README_cn.md>
[doc:design]: <architecture_cn.md#doc-runtime-specifications>
[doc:design.isos.runtime.config-layout]: <specs/core/isos/deployment_cn.md#doc-design-isos-runtime-config-layout>
[doc:interfaces.server.ei]: <api/server/ei_cn.md>
[doc:interfaces.server.eos]: <api/server/eos_cn.md>
[doc:interfaces.server.isos]: <api/server/isos_cn.md>
[doc:interfaces.server.isos.owner-session]: <api/server/isos_cn.md#doc-interfaces-server-isos-owner-session>
[doc:interfaces.servers.owner-node-debugging]: <api/server/isos_cn.md#doc-interfaces-servers-owner-node-debugging>
[doc:interfaces:en]: <../docs/api.md>
[doc:nodes]: <architecture_cn.md#doc-specs-nodes>
[doc:nodes.isos.ui.input.button-group-interface]: <specs/node/isos/ui/button_cn.md#doc-nodes-isos-ui-input-button-group-interface>
[doc:packages]: <start/cli/packages_cn.md>
[doc:sdk]: <api/node/authoring_cn.md>
[doc:sdk.eos.hardware]: <specs/core/eos/adapters_cn.md>
[doc:sdk.node.data-and-connections]: <api/node/data-and-connections_cn.md>
[doc:sdk.node.debug-input-admission]: <api/node/registry-and-inspection_cn.md#doc-sdk-node-debug-input-admission>
[doc:sdk.node.declaration]: <api/node/declaration_cn.md>
[doc:sdk.node.graph-edges]: <api/node/data-and-connections_cn.md#doc-sdk-node-graph-edges>
[doc:sdk.node.namespaces]: <api/node/declaration_cn.md#doc-sdk-node-namespaces>
[doc:sdk.node.node-profile-in-the-saved-graph]: <#保存图中的节点配置>
[doc:sdk.node.registry-and-inspection]: <api/node/registry-and-inspection_cn.md>
[doc:sdk.node.saved-instances]: <api/node/saved-instances_cn.md>
[doc:sdk.node.settings-and-selectors]: <api/node/declaration_cn.md#doc-sdk-node-settings-and-selectors>
[doc:sdk.package.bindings]: <api/package/bindings_cn.md>
[doc:sdk.package.configuration]: <api/package/configuration_cn.md>
[doc:sdk.package.contributions]: <api/package/contributions_cn.md>
[doc:sdk.package.manifest]: <api/package/manifest_cn.md>
[doc:sdk.package.native-example]: <api/package/native-example_cn.md>
[doc:sdk.package.qualification]: <api/package/qualification_cn.md>
[doc:sdk.package.scaffolds]: <api/package/scaffolds_cn.md>
[doc:sdk.package.verification]: <api/server/package-admission_cn.md>
[doc:system.overview]: <architecture_cn.md>
[doc:system.overview.time-trace]: <specs/core/isos/deployment_cn.md#doc-system-overview-time-trace>
[doc:system.overview.unified-extensions]: <architecture_cn.md#doc-system-overview-unified-extensions>
[doc:types.button-activation]: <api/type/descriptors_cn.md#doc-types-button-activation>
[doc:types.cognition]: <api/type/cognition_cn.md>
[doc:types.descriptors]: <api/type/descriptors_cn.md>
[doc:types.hardware]: <api/type/hardware_cn.md>
[doc:types.scene]: <api/type/scene_cn.md>
[doc:versions.current-version-identities]: <../README_cn.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
