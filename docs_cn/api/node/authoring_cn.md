# 编写节点与软件包扩展

<a id="软件包与扩展-sdk"></a>

[English][doc:sdk:en] · [文档导航][doc:docs] · [服务端集成][doc:interfaces.servers] · [软件包操作][doc:packages]

IsOS 软件包提供版本化声明与实现。作者可在本仓库之外开发受支持的扩展。管理器验证保存图中选定的精确发行版本，由对应的执行核心托管实现。

<a id="doc-sdk-choose-an-implementation"></a>

## 选择实现方式

按节点要提供的功能选择示例或接口，再[声明注册类型及其端口][doc:sdk.node.node-declaration-rules]。类型 ID、保存的实例路径、端口名及包版本固定值的区别见[节点名称与作用域][doc:sdk.node.namespaces]。

| 要实现的功能 | 从这里开始 |
| --- | --- |
| 工作台输入或数据显示 | [运行单文件 Rust worker][doc:sdk.isos.run-the-single-file-example]。IsOS 外部 UI 宿主接收显式输入与读取调用；扩展 UI 节点尚不支持通用图边。 |
| 用于认知或任务处理的 Python 节点 | [在本地声明、检查并运行 EI 节点][doc:sdk.ei.authoring]。部署时选择受支持的[原生或外部 worker 宿主][doc:sdk.ei.worker]。同步外部协议不支持后台发布。 |
| EOS 软件处理节点或技能 | [运行单文件 Rust 节点][doc:sdk.eos.start-with-one-file]。托管限制见[执行接口][doc:sdk.eos]，访问已准入资源所需的声明见[池依赖契约][doc:sdk.eos.pools]。 |
| 硬件适配器 | [声明硬件适配器扩展][doc:sdk.eos.hardware]。包服务实现设备接口，EOS 管理生命周期，Dispatcher 准入每条执行器命令。 |
| 直接库调用 | 根据所需能力使用 [Cognition 与 Mission 库接口][doc:sdk.ei.library]或 [EOS 软件库接口][doc:sdk.eos.library]。 |

宿主调用实现的生命周期接口。图端口描述节点可在已准入路由上交换的数据。[原生插件][doc:sdk.native]导出 C ABI 函数表并接收有界的宿主回调。软件包验证与路由准入仍分别检查。

[开发外部软件包][doc:sdk.package.authoring]包含构建、选择与验证流程。

<a id="doc-sdk-compatibility"></a><a id="compatibility"></a>

**版本兼容性。** 软件包、图、载荷和线协议的[版本身份][doc:versions.current-version-identities]独立演进。更新固定版本时，请查阅[读取器预检][doc:sdk.package.reader-and-feature-preflight]及[保存图或软件包的迁移规则][doc:sdk.node.migrate-a-saved-profile-or-package-implementation]。资格验证保留选定的固定版本。

<a id="接口详情"></a>

## SDK 的五个部分

两个共享接口为三个执行核心提供支持。这五个部分描述源码中的接口。一个软件包可通过统一发行清单向多个受支持的核心提供实现，每个实现都按其宿主契约检查。

| 部分 | 编写接口 |
| --- | --- |
| Node | [声明、载荷描述符、设置、端口与本地生命周期][doc:sdk.node]。Rust 核心门面重新导出位于 `crates/node-sdk/` 的 `node-sdk`；EI 用 Python 实现共享声明。 |
| IsOS foundation | Rust `isos-foundation` 和 Python `isos_foundation` 提供[时钟、身份、诊断与原生绑定][doc:sdk.foundation]，并提供[有界 CPU 桥接][doc:sdk.infra]。`isos-infra` 为 ML 基础设施预留。 |
| IsOS | 通过 `crates/isos-node-sdk/` 中的 Rust `isos-node-sdk` [编写和托管外部 UI worker][doc:sdk.isos]。 |
| EI | 通过 `ei.lib.node` [编写 Python 节点][doc:sdk.ei.authoring]，并使用 Cognition 和 Mission 库以及 worker 托管接口。 |
| EOS | 通过 `eos/lib/node/` 中的 Rust `eos-node-sdk` [编写软件节点、技能与原生适配器][doc:sdk.eos]。 |

导入所选核心的 SDK。共享 Rust SDK 不依赖核心门面。[共享载荷定义][doc:types]位于根目录 `contract/` 下；[数据类型注册表][doc:sdk.node.unified-datatype-registration]负责精确描述符身份与碰撞检查。使用 Core 服务时必须声明版本化依赖。使用 Foundation 传输仍须通过核心的路由准入；资源授权与执行器准入由 EOS 负责。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [节点编写概览][doc:sdk.node]

**深入阅读：**

- [IsOS 共享基础][doc:sdk.foundation]
- [共享 CPU 桥接基础设施][doc:sdk.infra]
- [原生插件 C ABI][doc:sdk.native]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/node</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [节点端口连接](data-and-connections_cn.md)
  - [节点声明](declaration_cn.md)
  - [IsOS 共享基础](foundation_cn.md)
  - [共享 CPU 桥接基础设施](infra_cn.md)
  - [原生插件 C ABI](native_cn.md)
  - [Protobuf 包数据类型](protobuf_cn.md)
  - [节点注册表与检查](registry-and-inspection_cn.md)
  - [保存的节点实例](saved-instances_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:docs]: <../../README_cn.md>
[doc:interfaces.servers]: <../server_cn.md>
[doc:packages]: <../../start/cli/packages_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.ei.authoring]: <../../specs/core/ei/node-sdk_cn.md>
[doc:sdk.ei.library]: <../../specs/core/ei/library_cn.md>
[doc:sdk.ei.worker]: <../../specs/core/ei/worker_cn.md>
[doc:sdk.eos]: <../../specs/core/eos/node-sdk_cn.md>
[doc:sdk.eos.hardware]: <../../specs/core/eos/adapters_cn.md>
[doc:sdk.eos.library]: <../../specs/core/eos/library_cn.md>
[doc:sdk.eos.pools]: <../../specs/core/eos/pool-sdk_cn.md>
[doc:sdk.eos.start-with-one-file]: <../../specs/core/eos/node-sdk_cn.md#doc-sdk-eos-start-with-one-file>
[doc:sdk.foundation]: <foundation_cn.md>
[doc:sdk.infra]: <infra_cn.md>
[doc:sdk.isos]: <../../specs/core/isos/node-sdk_cn.md>
[doc:sdk.isos.run-the-single-file-example]: <../../specs/core/isos/node-sdk_cn.md#doc-sdk-isos-run-the-single-file-example>
[doc:sdk.native]: <native_cn.md>
[doc:sdk.node]: <../node_cn.md>
[doc:sdk.node.migrate-a-saved-profile-or-package-implementation]: <saved-instances_cn.md#doc-sdk-node-migrate-a-saved-profile-or-package-implementation>
[doc:sdk.node.namespaces]: <declaration_cn.md#doc-sdk-node-namespaces>
[doc:sdk.node.node-declaration-rules]: <declaration_cn.md#doc-sdk-node-node-declaration-rules>
[doc:sdk.node.unified-datatype-registration]: <../type/descriptors_cn.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.package.authoring]: <../package/authoring_cn.md>
[doc:sdk.package.reader-and-feature-preflight]: <../server/package-admission_cn.md#doc-sdk-package-reader-and-feature-preflight>
[doc:sdk:en]: <../../../docs/api/node/authoring.md>
[doc:types]: <../type_cn.md>
[doc:versions.current-version-identities]: <../../changelog_cn.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
