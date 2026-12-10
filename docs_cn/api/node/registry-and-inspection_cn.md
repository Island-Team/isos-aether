# 节点注册表与检查

本页说明已验证的软件包和归属方声明如何形成选定目录，以及如何检查或调试实例。

[节点概览][doc:sdk.node] · [English][doc:sdk.node.registry-and-inspection:en]

<a id="registry"></a><a id="registry--自定义节点注册表v023"></a><a id="doc-sdk-node-custom-node-registry-v023"></a>

## 自定义节点注册表（v0.2.3）

[English][doc:sdk.node.custom-node-registry-v023:en] · [节点接口][doc:nodes] · [软件包发布][doc:sdk.package.package-release-contract]

IsOS 使用本地声明及所选 EI、EOS 归属方目录，为该图组成一个选定目录。两种注册入口遵循相同的节点声明和端口契约。

- **内置节点。** 在本仓库中，将 SDK 声明与实现放在归属核心的节点目录中。Rust 在构建时通过发现机制生成 IsOS 和 EOS 的注册表及绑定。EI 在运行时发现随产品提供的 Python 声明。保存图中的实例通过注册类型 ID 选择内置类型，无需软件包锁定。
- **外部软件包。** 在发行版的 `node_contributions` 中声明类型。管理器验证精确选定的 `{id,version}` 发行版及包内文件，所选归属方必须支持声明的实现。实例通过注册类型 ID 和精确软件包锁定选择类型。外部声明若与内置类型 ID 冲突，将被拒绝。

类型查找和图准入都使用选定目录。每条路由仍须获得适用的归属方声明，每项实现也须通过归属方的就绪检查。

<a id="registry--软件包与核心注册边界"></a>

### 软件包与核心注册边界

软件包管理器是已安装发行包、已验证字节、贡献节点类型、数据类型、资源、进程和精确固定版本的唯一来源。IsOS 仅向核心的设置接口传入该核心的图投影和已验证软件包引用。核心通过目录与验证操作返回受支持的类型、路由、适配器和诊断。IsOS 按完整类型 ID 和精确软件包固定版本合并声明，核对图中每条连接的两端所有者，并在所有选定所有者接受后发布图。软件包名、组名、可执行文件名和硬件实现均不选择特殊注册路径。未知软件包采用相同准入顺序；安装或链接并验证发行包之前，其内容保持未知。

图格式 `0.2.1` 保留 `isos`、`ei`、`eos` 三个核心和现有的 `@v0.2` 类型标识。软件包可以在其中一个核心下选择层和分组名称；类型 ID 必须与声明的位置一致。每个类型固定位置、设置、端口、载体和实现。实例在对应位置选择类型，并提供值及精确的软件包固定版本。非模拟 EOS 硬件类型由软件包声明，不再内建。重复的类型或数据标识、错误的位置、未声明的库、变化的字节、不受支持的 ABI 和不可用的所有者实现均拒绝准入。

<a id="registry--实现形式"></a>

### 实现形式

`implementation.kind: "native_plugin"` 声明 Linux `.so` 和选定归属方支持的 ABI。版本、回调、字节归属和 Stop 语义见[原生 ABI 参考][doc:sdk.native]。在 `node_contributions.libraries` 中只声明一次安全的软件包相对库路径及 SHA-256。

`implementation.kind: "external"` 指定版本 `1` 的所有者接口和生命周期适配器。所有者验证接口，启动或连接所声明的工作进程，将其绑定到所选运行和修订，并在报告完成前证明 Stop。接口仅供所有者使用；节点声明不能提供任意可执行命令或执行器路由。

<a id="registry--数据和载体"></a>

### 数据和载体

[类型接口][doc:sdk.node.type]定义供读者理解的节点元数据；注册的[数据类型][doc:sdk.node.node-data-types] 包含 JSON Schema、编解码器、媒体类型和字节上限。实时端口精确选择一种 `in_process` 或 `unix_socket` 载体、交付模式、数据类型和 `{owner,id,version}` 协议契约。`none` 仅用于静态声明。所有者为已实现路径通告通用发布能力，其他路径通告精确 `port_routes`／`bridge_adapters`；适用范围由[连接准入][doc:sdk.node.graph-edges]定义。端口名称匹配本身不授权交付。Unix socket 信封包含运行 ID、图修订、源节点、输出端口、数据类型和有界载荷。IsOS 及两端所有者在跨界时检查这些绑定。

<a id="doc-sdk-node-inspection"></a>

## 检查所选节点

管理器提供上述 mock 控制图时，可检查示例中的同一 EI 输入节点。

```sh
isos node info ei/bridge/input/trigger --json
```

- **图中配置。** `node` 与 `instance` 标识保存的条目。`connections` 列出指向它和从它出发的连接引用。`revision` 标识保存的图修订。
- **所选声明。** `definition` 是与该实例及其软件包选择匹配的注册类型。`data_types` 给出端口绑定的载荷描述符及来源，可用来查询声明的类型、编解码方式和字节上限。
- **观测状态。** 比较 `revision` 与 `active_revision` 并检查 `run_id`，可以确定正在运行的图。`owner_state` 描述归属方进程。`debug_capabilities` 根据当前运行、图中显式开放的操作及归属方准入，报告操作的可用性和原因。

例如，可见的 `activation` 输入说明该类型接收哪种载荷。调试发布还要求实例显式开放该输入，并且操作在当前运行中可用。[调试接口][doc:interfaces.servers.owner-node-debugging]规定请求形式及其运行身份校验。

<a id="doc-sdk-node-debug-input-admission"></a>

## 调试输入准入

实例可以声明 debug_inputs：可选数组，最多包含 64 个互不重复的已注册输入名（ASCII 字母开头，后续为字母、数字或下划线，最多 48 个字符）。省略或 [] 禁用调试发布。后继实例模式为 contract/node/{node-instance,saved-node-instance}.v3.schema.json；原有固定模式保持不可变。此增量选项不改变图格式 0.2.1 或载荷版本。保存、Apply 并 Run 修改后的图再使用。

实例的 `debug_endpoints` 列出准许调试的服务或动作名称，名称及数量限制与 `debug_inputs` 相同。默认空数组关闭端点调用；保存并重新 Apply/Run 后生效。EOS 执行器服务还需有选定的 Dispatcher 部件绑定。

仅 Dispatcher 层之外的软件节点可以接纳调试输入；硬件和安全适配器拒绝。EI 接纳已注册运行时输入；EOS 接纳受支持的原生软件输入；IsOS 支持贡献的外部 worker 输入，内置 UI 节点不开放通用调试接口。调试输入通过正常回调/队列及图投递接收已注册载荷，不能冒充硬件输出、创建图边或授予运动权限。下游执行器命令仍须经过正常 Dispatcher 准入。成功回复表示输入被接纳，不表示物理执行完成。删除允许列表并 Apply/Run 可关闭输入。

```json
{
  "node_type": "ei.bridge.input.trigger@v0.2",
  "debug_inputs": ["activation"],
  "inputs": {
    "activation": {
      "node": "isos/ui/button/trigger",
      "output": "activation"
    }
  }
}
```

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
  - [保存的节点实例](saved-instances_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.servers.owner-node-debugging]: <../server/isos_cn.md#doc-interfaces-servers-owner-node-debugging>
[doc:nodes]: <../../specs_cn.md#doc-specs-nodes>
[doc:sdk.native]: <native_cn.md>
[doc:sdk.node]: <../../api_cn.md#doc-api-nodes>
[doc:sdk.node.custom-node-registry-v023:en]: <../../../docs/api/node/registry-and-inspection.md#doc-sdk-node-custom-node-registry-v023>
[doc:sdk.node.graph-edges]: <data-and-connections_cn.md#doc-sdk-node-graph-edges>
[doc:sdk.node.node-data-types]: <../type/descriptors_cn.md#doc-sdk-node-node-data-types>
[doc:sdk.node.registry-and-inspection:en]: <../../../docs/api/node/registry-and-inspection.md>
[doc:sdk.node.type]: <declaration_cn.md#doc-sdk-node-type>
[doc:sdk.package.package-release-contract]: <../package/manifest_cn.md#doc-sdk-package-package-release-contract>
<!-- doc-links:end -->
