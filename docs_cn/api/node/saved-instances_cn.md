# 保存的节点实例

[节点概览][doc:sdk.node] · [English][doc:sdk.node.saved-instances:en]

在保存图中配置节点、检查部署需求或迁移图及软件包锁定引用时，请查阅本页。

<a id="instance"></a><a id="instance--保存的节点实例"></a><a id="doc-sdk-node-saved-node-instance"></a>

## 保存的节点实例

[English][doc:sdk.node.saved-node-instance:en] · [配置形态][doc:sdk.node.node-profile-in-the-saved-graph] · [类型][doc:sdk.node.type]

图格式 `0.2.1` 有一个顶层 `nodes` 对象，以及 `robots`、`eos_instances` 和[需求][doc:sdk.node.requirements]。IsOS 与 EI 键为四个非空路径段；EOS 键为五段，含已声明的 EOS 实例。所有段遵循注册标识符规则。映射键是唯一节点实例身份；提供 `id` 字段或顶层 `cores` 对象会被拒绝。`node_type` 选择在该准确位置注册的 `<core>.<layer>.<group>.<type>@v0.2`。JSON 与 TOML 均以完整路径作为一个键；TOML 写为 `[nodes."eos/primary/dispatcher/parts/control"]`。节点类型和软件包版本独立于图格式。已发布图 `0.2.0` 及开发格式 `0.3.0`/`0.3.1` 文件需显式迁移。 纯软件图将 `eos_instances` 声明为空对象。

| 字段 | 含义 |
| --- | --- |
| `nodes` 映射键、`node_type` | 规范实例路径和注册的包装类型。 |
| `label`、`description` | 展示文本。`label` 须为非空白字符串；`description` 可省略或为空字符串。 |
| `settings` | 仅包含所选类型声明的设置。 |
| `hardware_id` | 软件包服务型 EOS 硬件节点可选的机器人内引用。保存的节点仍保留其图路径。见[硬件绑定][doc:sdk.eos.hardware]。 |
| `inputs` | 指向已声明来源端口的引用。 |
| `package` | 贡献类型的软件包 ID 和发行选择器，准入前须完成验证。开发用 `source` 选择器见[图需求][doc:sdk.node.requirements]。 |
| `resources`、`service_bindings` | 在归属方支持时，将声明的依赖绑定到所选池或带版本的服务。归属方接纳绑定后授予访问权。 |
| `debug_inputs`、`debug_endpoints` | 针对命名输入和端点的可选允许列表，默认均为空。 |

管理器按完整的 `node_type` 及所选 `package` 引用查找贡献类型。两个发行版可以声明相同的 ID 和位置，各自的端口和设置独立。内置节点省略 `package`。对于软件包硬件，`package` 选择类型，`adapter.package` 选择适配器与服务。EOS 核对两项选择。

归属方负责校验专用实例字段。例如，EOS 硬件可以声明适配器，访问池时可能需要资源绑定。实例可以显式开放[调试输入或端点][doc:sdk.node.debug-input-admission]。共享字段见[实例模式][doc:contract.node]。

**MuJoCo 演示示例。** 图键 `eos/primary/hardware/base/mobile-base` 选择类型 `eos.hardware.base.normalized_axes@v0.2`。节点使用 `hardware_id: "base-0"` 选择机器人的[硬件注册表条目][doc:sdk.eos.hardware]。适配器设置保留 `service_instance: "robocasa"` 与 `frequency_hz: 10`。节点的 `command` 输入引用 `eos/primary/dispatcher/parts/control` 的 `mobile_base` 输出。Apply 解析软件包，并依据声明的路由核对命名端点。参见[完整演示图](../../../config/graph-pool/demo-mujoco.nodes.json)。

**稳定引用。** 常规编辑应保留实例键，增删节点时应保留其他实例的键。端口引用由节点路径、方向和声明的端口名组成。保存的图边由输出端口引用和输入端口引用按顺序组成。节点设置归属于该图修订中的节点实例，共享软件包服务设置遵循[软件包配置契约][doc:packages.configure-and-compose]。

<a id="requirements"></a><a id="doc-sdk-node-requirements"></a>

## 图需求

保存图 `0.2.1` 要求顶层 `requirements` 对象，声明支持的 IsOS 产品版本范围，以及每个必需软件包 ID 的一个选择器：精确数字发行版或已登记的开发 `source` 选择器。

```json
{
  "requirements": {
    "isos_min_inclusive": "0.2.3",
    "isos_max_exclusive": "0.2.4",
    "packages": {
      "island/mujoco-sim": "source"
    }
  }
}
```

**开发软件包选择：** 软件包引用可使用 `version:"source"`；`requirements.packages` 中对应条目也必须为 `source`。它选择为该 ID 显式登记的本地源码目录，构建当前磁盘内容，包括未提交修改。管理器将其解析为已验证的数字版本供准入使用；保存图保留选择值。同一 ID 的源码与数字版本引用冲突，缺失绑定会拒绝准备。登记与批准流程见[软件包准备][doc:packages]。

产品边界使用 SemVer，包含下界、不包含上界。新图及显式迁移默认从当前 IsOS 版本到下一补丁版（不含）；保存保留已编写的范围。无软件包的图使用空 `packages` 映射。产品、图和软件包版本相互独立。

软件包映射汇总所有具体软件包引用，包括节点与适配器固定版本，不取代这些引用。保存和组合自动重新生成汇总，无需已安装软件包。同一图中同一软件包 ID 的两个版本会被拒绝，包括跨 EOS 实例的冲突。手工编辑图必须使汇总与引用一致，才可准入；使用 `isos pkg requirements --graph FILE` 显式刷新。普通读取、安装、验证、Apply 和 Run 不改写图文件。本地安装流程见[启动 profile][doc:packages.profiles]。

保存图也可声明 `requirements.package_lineage`，包含 `schema_version: "0.1.0"` 和以软件包限定名称为键的 `packages` 映射。每条记录绑定精确的 `version`、已验证的 UUIDv4 `uuid` 和规范的 `release_sha256`。本地链接及源码选择还通过 `local_payload_sha256` 绑定已验证的文件树。来自签名 Center 的绑定使用谱系架构 `0.1.1`，并在 `center` 中记录配置的 `source` 和 `key_id`。条目覆盖完整依赖闭包，管理器会在归属方准入前比对。同步会在获取前拒绝发行摘要不一致或缺失的已绑定本地包。旧版读取器拒绝未知需求字段。预览与记录绑定见[软件包操作指南][doc:packages]。

谱系架构 `0.1.2` 为整个依赖闭包选择 UUID 存储。每条记录保留限定清单名称、精确发行版、UUID、清单摘要与签名 Center 来源，并添加选定归档的 `asset_sha256` 与已验证安装文件树的 `payload_sha256`。Check、Apply 与 Run 从精确的已安装 UUID 槽读取，无需连接 Center。具有相同名称与版本的命名槽不能替代缺失或无效的 UUID 槽。同步仅能从匹配的签名来源恢复缺失的发行版，并检查批准的制品摘要。一个依赖闭包使用同一种存储。

<a id="robot-bound-graph"></a><a id="doc-sdk-node-robot-bound-graph-031"></a>

## 绑定机器人图 `0.2.1`

[English][doc:sdk.node.robot-bound-graph-031:en] · [部件 Dispatcher][doc:nodes.eos.dispatcher.dispatcherparts-group]

图 `0.2.1` 在平铺的 `nodes` 映射旁保留非空 `robots` 和 `eos_instances` 映射。机器人键是 1–48 个字符的规范 ASCII 标识；其值要求非空白 `name`，可带 `id`，但必须与映射键相等。EOS 实例键遵循相同标识规则；其值要求 `robot_id` 字段指向已声明机器人，并可按 [EOS 池契约][doc:sdk.eos.pools]声明 `pools` 和 `pool_budget_bytes`。每个 EOS 节点属于一个实例，每个实例指向一个机器人。当前 Check、Apply 和 Run 每个部署只允许一个 EOS 实例。拓扑边界见 [IsOS 运行时设计][doc:design.isos.runtime]。

IsOS 和 EI 节点路径仍为四段。EOS 节点路径增加实例段：`eos/<instance>/<layer>/<group>/<id>`。注册类型仍使用 `eos.<layer>.<group>.<type>@v0.2`；实例段不改变类型身份。保存的连接使用完整路径。EOS 本地连接只能连接同一实例中的节点；实例间协作不属于 Dispatcher。图验证器拒绝缺失实例、位置错误、跨实例本地连接和指向其他实例的 Dispatcher 部件。它根据准确注册的硬件命令输入检查具名部件端口，并要求该硬件输入引用所选 Dispatcher 输出。每次运行中，一个硬件节点仅归一个 Dispatcher 所有。 多部件 control Dispatcher 另外声明 `request` 输入和 `receipt` 输出，这两个名称保留，不能作为所选部件名称。request 从本地 EOS 接口或技能消费类型化命令封套，receipt 使用单独准入的跨核心路由。静态端口与硬件派生部件端口共存，保留各自目录契约。单部件 Dispatcher 保持已有 `command` 接口。

以下片段展示单 EOS 图中的机器人和 EOS 实例映射。可部署的入门图还包含节点定义和连接：

```json
{
  "version": "0.2.1",
  "requirements": {
    "isos_min_inclusive": "0.2.3",
    "isos_max_exclusive": "0.2.4",
    "packages": {}
  },
  "robots": {
    "robot-a": {
      "name": "Robot A"
    }
  },
  "eos_instances": {
    "primary": {
      "robot_id": "robot-a"
    }
  }
}
```

选中的 EOS 实例运行在 EOS 归属进程中。一个 Dispatcher 只服务该实例内的部件，因此仅服务一个机器人。多个 Dispatcher 可划分同一机器人的部件；整个机群的调度和协作仍在 Dispatcher 职责之外。

迁移期间仍可读取现有保存的 `0.3.0` 图。明确的迁移保留原有机器人 ID 和名称，将所有 EOS 节点归入 `primary` 实例，并将 EOS 节点及连接引用改为五段路径；仅修改 `version` 无效。Apply 和归属投影保留机器人及 EOS 实例身份，归属服务仅接收选定实例。

<a id="migration"></a><a id="doc-sdk-node-migrate-a-saved-profile-or-package-implementation"></a>

## 迁移保存配置或软件包实现

保存的扁平图 `0.2.1` 与嵌套归属方运行时 profile `0.2.1` 是不同契约，按归属接口及结构区分。IsOS 将保存的 `nodes` 映射转换为选中归属方的 `cores`/层级投影；版本字符串相同不代表两种表示可互换。当前保存实例使用图 `0.2.1`，包含机器人/EOS 实例映射和规范路径键。[图转换 API][doc:interfaces.server.isos.graph-api-v1]返回草稿，转换本身不保存也不 Apply。

`0.3.1` 转换为 `0.2.1` 会增加[需求][doc:sdk.node.requirements]，保留图结构及精确引用，并拒绝软件包版本冲突。保留原字节与修订，预览转换，检查节点路径、输入引用和 Dispatcher 部件绑定，再针对原修订保存。Run 前完成验证和 Apply。`0.3.0` 转换保留机器人身份，增加 EOS 实例 `primary`，并将 EOS 引用重写为五段路径。更早的嵌套表示需要通过支持的读取器进行结构转换，只改版本字符串无效。迁移后验证成功投递、拒绝、失败和 Stop。

软件包迁移独立进行：实现字节或契约变化时发布新的精确版本，选择新固定版本，审查设置与端口并重新准入。并列安装不会升级图固定版本。开发载荷变化后必须显式重新链接。不同的数据含义需要独立载荷 ID；ABI 变化要求实现新 ABI 且核心支持。v2 原生接口不能替代 v1 通用软件输入。见[原生 ABI 选择][doc:sdk.native.choose-the-abi]和[软件包兼容性][doc:sdk.package.verified-package-admission]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [节点编写概览][doc:sdk.node]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/node</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [编写节点与软件包扩展](authoring_cn.md)
  - [节点端口连接](data-and-connections_cn.md)
  - [节点声明](declaration_cn.md)
  - [IsOS 共享基础](foundation_cn.md)
  - [共享 CPU 桥接基础设施](infra_cn.md)
  - [原生插件 C ABI](native_cn.md)
  - [Protobuf 包数据类型](protobuf_cn.md)
  - [节点注册表与检查](registry-and-inspection_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contract.node]: <../../../contract/node/README_cn.md>
[doc:design.isos.runtime]: <../../specs/core/isos/deployment_cn.md>
[doc:interfaces.server.isos.graph-api-v1]: <../server/isos_cn.md#doc-interfaces-server-isos-graph-api-v1>
[doc:nodes.eos.dispatcher.dispatcherparts-group]: <../../specs/node/eos/dispatcher/parts_cn.md#doc-nodes-eos-dispatcher-dispatcherparts-group>
[doc:packages]: <../../start/cli/packages_cn.md>
[doc:packages.configure-and-compose]: <../../start/cli/packages_cn.md#doc-packages-configure-and-compose>
[doc:packages.profiles]: <../../start/cli/packages_cn.md#doc-packages-profiles>
[doc:project]: <../../../README_cn.md>
[doc:sdk.eos.hardware]: <../../specs/core/eos/adapters_cn.md>
[doc:sdk.eos.pools]: <../../specs/core/eos/pool-sdk_cn.md>
[doc:sdk.native.choose-the-abi]: <native_cn.md#doc-sdk-native-choose-the-abi>
[doc:sdk.node]: <../node_cn.md>
[doc:sdk.node.debug-input-admission]: <registry-and-inspection_cn.md#doc-sdk-node-debug-input-admission>
[doc:sdk.node.node-profile-in-the-saved-graph]: <../node_cn.md#doc-sdk-node-node-profile-in-the-saved-graph>
[doc:sdk.node.requirements]: <saved-instances_cn.md#doc-sdk-node-requirements>
[doc:sdk.node.robot-bound-graph-031:en]: <../../../docs/api/node/saved-instances.md#doc-sdk-node-robot-bound-graph-031>
[doc:sdk.node.saved-instances:en]: <../../../docs/api/node/saved-instances.md>
[doc:sdk.node.saved-node-instance:en]: <../../../docs/api/node/saved-instances.md#doc-sdk-node-saved-node-instance>
[doc:sdk.node.type]: <declaration_cn.md#doc-sdk-node-type>
[doc:sdk.package.verified-package-admission]: <../server/package-admission_cn.md#doc-sdk-package-verified-package-admission>
<!-- doc-links:end -->
