# 软件包与扩展 SDK

[English][doc:sdk:en] · [文档导航][doc:docs] · [服务端集成][doc:interfaces.servers] · [软件包管理与 CLI][doc:packages]

本页是编写 IsOS 软件包的入口。软件包提供版本化声明与已验证实现；IsOS 将其精确版本准入保存图，由选中的核心执行。使用受支持的软件包机制不需要修改 IsOS 仓库。在本仓库内修改代码时，还应遵循[贡献指南][doc:contributing]。

名称、作用域与基本节点设计见[文档入口][doc:sdk.node.namespaces]。本页从实现选择开始介绍包作者流程。

## SDK 的五个部分

SDK 分为两个共享部分与三个执行核心部分。为节点选择一个核心门面，再使用该门面实现的共享契约。这是当前源码中的接口边界，不代表五个独立发布的发行包，也不代表五个执行核心。

| 部分 | 职责 | 外部作者入口 |
| --- | --- | --- |
| Node | 核心无关的声明、载荷描述符、设置、端口、验证、本地生命周期与检查 | [节点契约][doc:sdk.node]；Rust `node-sdk` 位于 `crates/node-sdk/`，通过核心门面暴露；Python 对应接口由 `ei.lib.node` 提供 |
| IsOS foundation | 共享时钟、身份、诊断与有界传输机制 | [基础接口][doc:sdk.foundation]；Rust `isos-foundation` 与 Python `isos_foundation`；传输见 [CPU bridge][doc:sdk.infra] |
| IsOS | IsOS 节点编写与外部 UI worker 托管 | [IsOS SDK][doc:sdk.isos]；Rust `isos-node-sdk` 位于 `crates/isos-node-sdk/` |
| EOS | EOS 软件节点、原生适配器、技能与显式池依赖 | [EOS SDK][doc:sdk.eos]；Rust `eos-node-sdk` 位于 `eos/lib/node/`；细分为[硬件][doc:sdk.eos.hardware]、[库][doc:sdk.eos.library]与[池][doc:sdk.eos.pools]接口 |
| EI | Python 节点编写、Cognition/Mission 库与软件包 worker 托管 | [EI 编写][doc:sdk.ei.authoring]；Python `ei.lib.node`、[库][doc:sdk.ei.library]与[worker 契约][doc:sdk.ei.worker] |

**依赖方向：** IsOS 与 EOS 的 Rust 门面重新导出 `node-sdk`；共享 Rust SDK 不依赖任何一个核心。EI 在 Python 中实现共享声明契约，而非导入 Rust 门面。Foundation 独立于节点声明提供复用机制。使用基础传输不代表该传输成为已准入的图路由。`isos-infra` 为 ML 基础设施预留，不是第六个通用 SDK 部分。

**公开边界：** 导入所选 SDK 门面，而非管理器或核心实现模块。共享载荷含义由 [API 类型][doc:types]与根目录 `contract/` 拥有；精确描述符身份与碰撞检查遵循节点契约。Core 服务只能通过其显式版本化依赖接口使用。管理器拥有包验证、Apply 与运行身份；EOS 拥有资源授权与 Dispatcher 准入。Node SDK 与 Foundation 均不授予这些能力。

**五部分共用的打包契约：** [软件包契约][doc:sdk.package]是共同分发封装，[原生 ABI][doc:sdk.native]是一种托管方式。两者是支撑契约，而非额外执行核心。一个包可以包含多个受支持核心的贡献，各自按实现接口检查。此组织方式不改变包、图、载荷或线协议版本。

## 开发外部软件包

1. 从下表选择核心与受支持宿主。从完整可运行示例开始：[IsOS 单文件 worker][doc:sdk.isos.run-the-single-file-example]、[EOS 单文件节点][doc:sdk.eos.start-with-one-file]或 [EI Python 节点][doc:sdk.ei.authoring]。设置、载荷、端口与行为放在一起；检查操作不得启动设备或模型服务。
2. 通过 SDK 声明精确载荷身份、字节上限、设置默认值与验证、生命周期及 Stop 行为。检查、导出声明并本地执行。导出清单用于审查，不是发行清单，也不能证明核心准入。
3. 按[最小原生发行示例][doc:sdk.package.minimal-native-release-example]及所选核心的托管契约组装发行。在[包清单][doc:sdk.package]中声明实现入口、宿主资产与摘要、资源、依赖、所需能力及受支持路由声明。发布前使用真实发行来源。
4. 通过[软件包操作][doc:packages]安装或链接。在保存的图中选择精确固定版本，刷新图依赖，验证并 Apply 保存的修订，再按[首次使用][doc:isos.first-use] Run。端口兼容本身不能证明新路由可用。
5. 在真实核心边界验证类型正确的成功调用、无效设置与载荷拒绝、依赖或回调失败、过期运行/修订拒绝及 Stop。资格验证或发布前检查就绪与失败证据。本地示例通过不能证明部署包合格。

**当前托管限制：** IsOS 外部 UI worker 使用显式 input/read 调用，通用图边仍不可用。EI 本地 Python 编写不代表自动加载 Python 包：部署贡献使用已定义的原生或外部 worker 接口，其同步请求/响应协议不支持后台发布。EOS 池访问与执行器命令需要显式核心准入。承诺部署能力前应查阅所选核心契约。

<a id="doc-sdk-choose-an-implementation"></a>

## 选择实现方式

节点有两种接口：归属核心调用实现的生命周期；图端口描述节点交换的数据。原生插件导出 C ABI 函数表，并接收有限的宿主回调。端口兼容、软件包注册与路由准入是独立检查；加载 `.so` 不会自动连接所有兼容节点，也不会授予任意核心内部访问权限。

| 归属 | 编写入口 |
| --- | --- |
| IsOS | [IsOS 编写与工作进程接口][doc:sdk.isos] |
| EI | [EI 编写][doc:sdk.ei.authoring]与[工作进程接口][doc:sdk.ei.worker] |
| EOS | [EOS 编写与执行接口][doc:sdk.eos] |
| 直接调用库 | [EI 库][doc:sdk.ei.library]与[EOS 库][doc:sdk.eos.library] |

物理硬件从 EOS [适配器贡献契约][doc:sdk.eos]开始。软件包服务提供硬件实现，核心管理生命周期，Dispatcher 准入每条执行器命令。库调用与端口声明均不能绕过准入。

<a id="构建一个软件包"></a>
**软件包示例：** [最小原生发行示例][doc:sdk.package.minimal-native-release-example]给出完整构建、清单与图选择流程。

<a id="添加通信和配置"></a>
**通信与设置：** [节点契约][doc:sdk.node]拥有声明、端口、设置、频率与路由兼容性。[软件包契约][doc:sdk.package]拥有服务配置及资源，[共享类型][doc:types]拥有复用载荷。

<a id="验证运行与演进"></a>
**交付：** 按[软件包契约][doc:sdk.package.verified-package-admission]构建及验证实现。使用[软件包操作][doc:packages]安装或发布、[首次使用][doc:isos.first-use]运行、[贡献指南][doc:contributing.verify-the-changed-boundary]检查源码。

<a id="doc-sdk-compatibility"></a><a id="compatibility"></a>
**兼容性：** [版本身份][doc:versions.current-version-identities]相互独立。[读取器预检][doc:sdk.package.reader-and-feature-preflight]及[图迁移][doc:sdk.node.migrate-a-saved-profile-or-package-implementation]定义准入与转换。资格验证不会隐式改变选定固定版本。

## 接口详情

| 任务 | 归属 |
| --- | --- |
| 发行清单、资源及源码构建 | [软件包][doc:sdk.package] |
| 图、声明与注册 | [节点][doc:sdk.node] |
| C ABI 与内存归属 | [原生 ABI][doc:sdk.native] |
| IsOS 编写与外部 UI worker | [IsOS][doc:sdk.isos] |
| EI 编写、直接调用库及 worker | [编写][doc:sdk.ei.authoring]、[库][doc:sdk.ei.library]、[worker][doc:sdk.ei.worker] |
| EOS 编写、硬件、库及池 | [EOS][doc:sdk.eos]、[硬件][doc:sdk.eos.hardware]、[库][doc:sdk.eos.library]、[池][doc:sdk.eos.pools] |
| 共享时钟、诊断及原生 Python 绑定 | [基础][doc:sdk.foundation] |
| CPU 传输协议 | [CPU bridge][doc:sdk.infra] |

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project]

**深入阅读：**

- [EI 节点编写与发现][doc:sdk.ei.authoring]
- [EI 库接口][doc:sdk.ei.library]
- [EI worker 与宿主接口][doc:sdk.ei.worker]
- [EOS 节点与技能 SDK][doc:sdk.eos]
- [IsOS 共享基础][doc:sdk.foundation]
- [共享 CPU 桥接基础设施][doc:sdk.infra]
- [IsOS 节点 SDK 与外部工作进程][doc:sdk.isos]
- [原生插件 C ABI][doc:sdk.native]
- [节点编写、图配置与注册][doc:sdk.node]
- [软件包编写与注册契约][doc:sdk.package]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [API 阅读入口](README_cn.md)
  - [服务器接口](server_cn.md)
  - [共享数据类型](type_cn.md)
- 下级目录：
  - [sdk/](sdk/)
  - [server/](server/)
  - [type/](type/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing]: <../contributing_cn.md>
[doc:contributing.verify-the-changed-boundary]: <../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:docs]: <../README_cn.md>
[doc:interfaces.servers]: <server_cn.md>
[doc:isos.first-use]: <../start/isos_cn.md>
[doc:packages]: <../package_cn.md>
[doc:project]: <../../README_cn.md>
[doc:sdk.ei.authoring]: <sdk/ei/authoring_cn.md>
[doc:sdk.ei.library]: <sdk/ei/library_cn.md>
[doc:sdk.ei.worker]: <sdk/ei/worker_cn.md>
[doc:sdk.eos]: <sdk/eos_cn.md>
[doc:sdk.eos.hardware]: <sdk/eos/hardware_cn.md>
[doc:sdk.eos.library]: <sdk/eos/library_cn.md>
[doc:sdk.eos.pools]: <sdk/eos/pools_cn.md>
[doc:sdk.eos.start-with-one-file]: <sdk/eos_cn.md#doc-sdk-eos-start-with-one-file>
[doc:sdk.foundation]: <sdk/foundation_cn.md>
[doc:sdk.infra]: <sdk/infra_cn.md>
[doc:sdk.isos]: <sdk/isos_cn.md>
[doc:sdk.isos.run-the-single-file-example]: <sdk/isos_cn.md#doc-sdk-isos-run-the-single-file-example>
[doc:sdk.native]: <sdk/native_cn.md>
[doc:sdk.node]: <sdk/node_cn.md>
[doc:sdk.node.migrate-a-saved-profile-or-package-implementation]: <sdk/node_cn.md#doc-sdk-node-migrate-a-saved-profile-or-package-implementation>
[doc:sdk.node.namespaces]: <sdk/node_cn.md#doc-sdk-node-namespaces>
[doc:sdk.package]: <sdk/package_cn.md>
[doc:sdk.package.minimal-native-release-example]: <sdk/package_cn.md#doc-sdk-package-minimal-native-release-example>
[doc:sdk.package.reader-and-feature-preflight]: <sdk/package_cn.md#doc-sdk-package-reader-and-feature-preflight>
[doc:sdk.package.verified-package-admission]: <sdk/package_cn.md#doc-sdk-package-verified-package-admission>
[doc:sdk:en]: <../../docs/api/sdk.md>
[doc:types]: <type_cn.md>
[doc:versions.current-version-identities]: <../changelog_cn.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
