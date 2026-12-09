# 已验证软件包准入

[English][doc:sdk.package.verification:en] · [软件包概览][doc:sdk.package]

了解 IsOS 如何验证已安装的字节、读取器能力与回执。

<a id="verification"></a><a id="verification--已验证软件包准入"></a><a id="doc-sdk-package-verified-package-admission"></a>

在保存图中引用已安装的精确 `{id,version}`。若链接载荷的字节变化，显式重新链接。若源码检出发生变化，在 Apply 前运行 `pkg install --source <绝对源码路径> --allow-source-build` 或显式刷新源码。开发构建可以使用当前未提交的文件，构建失败时保留上一次接受的安装。参见[安装操作][doc:packages]与[管理器准入流程][doc:design.isos.pkg]。

| 失败 | 结果 | 状态影响 |
| --- | --- | --- |
| 缺少必需的通用贡献 | `unsupported_package_contract` | 不更改保存的图或活动运行。 |
| 发行包无效、不安全路径、符号链接、摘要不符或元数据过大 | 带图指针和阶段的有界软件包诊断 | 不发生部分安装或替换。 |
| 未知注册类型、位置、所有者或适配器 | 类型化准入诊断 | 不启动子进程，不发布图。 |
| 未知资源 ID 或资源字节变化 | 类型化资源诊断 | 不启动子进程，不发布图。 |
| 保存修订或运行栅栏过期 | 冲突诊断 | 不替换活动运行。 |

直接安装/链接错误使用空图指针；图上错误使用实际选中节点的指针。诊断包含稳定代码、阶段、精确锁定、净化消息及规范指针，不泄露本地路径、原始元数据或秘密。响应封套见[HTTP 软件包][doc:interfaces.server.isos.packages-http-api]。

<a id="verification--读取器与功能预检"></a><a id="doc-sdk-package-reader-and-feature-preflight"></a>

## 读取器与功能预检

在 Apply、Run 或 Restart 前，选择支持图版本、完整类型 ID 和所需能力的读取器。能力回复须描述实际启动的字节。更换可执行文件、解释器、模块树或软件包回执后须重新通过准入。部署前准备好所选解释器，预检不会运行 `uv sync`。外部设置回复使用模式 3，IsOS HTTP API 独立使用 `"0.1.0"`。

<a id="verification--读取器身份字段"></a>

## 读取器身份字段

| 字段 | JSON 类型 / 单位 | 用途、缺省及验证 |
| --- | --- | --- |
| `supported_graph_versions` | 非空唯一字符串数组 / 图版本 | 选中二进制实际读取的精确版本。选中读取器声明支持图版本时必需。 |
| `supported_node_type_versions` | 非空唯一字符串数组 / 类型后缀 | 二进制读取的精确后缀；不足以准入完整类型 ID。 |
| `supported_node_types` | 唯一完整 ID 数组 / 类型 | 读取器实现的内建 ID。贡献类型还需要已验证精确软件包锁定和所有者目录。 |
| `features` | 唯一 ASCII 字符串数组 / 能力 | 该二进制实际能力。缺失表示空集；所需能力随后失败。 |
| `binary` | 字符串 / 选中可执行身份 | 运行时 `--capabilities` 角色，例如 `aether-runtime`；设置使用 `core`。 |
| `product_version` | 非空字符串 / 发行版本 | 仅用于展示与来源，不是兼容性判据。 |
| `setup_schema_version` | 整数 / 外部设置模式 | 当前选中设置身份必须为 `3`。 |

对于 `package-process-v1` 贡献，使用声明相应能力的归属方。根据图的需求，所选运行时还可能需要 `managed-control-grants`、`managed-config-v1` 或 `eos-gateway-client-v2`。缺少所需能力会阻止启动。通过预检后，通过运行时健康状态确认就绪。

当选中软件包声明 `compatibility.required_owner_capabilities` 时，IsOS 将每项 EI 或 EOS 要求与精确选中的所有者能力回复比较。管理器为 IsOS 所属配置扩展支持 `node-extensions-v1`，其他不受支持的外部节点能力要求仍被拒绝。缺少能力会在启动前拒绝所选锁定。验证发行包时检查所声明的 IsOS 版本范围；该范围不能代替选中所有者的能力证明。

<a id="verification--诊断字段"></a>

## 诊断字段

| 字段 | JSON 类型 / 单位 | 用途与验证 |
| --- | --- | --- |
| `code` | 稳定字符串 / 失败 | 为 `reader_identity_invalid`、`reader_graph_unsupported`、`reader_type_unsupported`、`reader_feature_unsupported`、`reader_binary_mismatch` 或 `reader_package_pin_mismatch`。 |
| `path` | JSON 指针 / 图字段 | 精确选中类型/软件包或 `/version`；选中子进程错误可用 `/settings/role`。 |
| `message` | 有界字符串 / 修复文本 | 净化后的操作，不含原始 stderr、本地路径或秘密。 |
| `stage` | `graph`、`package`、`reader`、`feature` / 阶段 | 标识失败的准入步骤。 |
| `reader.core`、`.binary`、`.binary_sha256` | 字符串及可选 64 位十六进制 / 选中二进制 | 精确选中所有者、可执行身份及字节来源。 |
| `reader.requested` | 对象 / 请求声明 | 适用的图版本、完整类型、功能及精确软件包锁定；不适用值为 null。 |
| `reader.supported` | 对象 / 已声明能力 | 排序后的图版本、类型版本、完整 ID 及功能；不可信声明为空数组。 |

[P01 验证用例][doc:crates.isos.tests.fixtures.package-verification] · [读取器功能用例][doc:crates.isos.tests.fixtures.reader-features]

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [服务器接口][doc:interfaces.servers]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/server</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [EI 服务端接口](ei_cn.md)
  - [EOS 服务端接口](eos_cn.md)
  - [IsOS 服务端接口](isos_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:crates.isos.tests.fixtures.package-verification]: <../../../crates/isos/tests/fixtures/package_verification/README_cn.md>
[doc:crates.isos.tests.fixtures.reader-features]: <../../../crates/isos/tests/fixtures/reader_features/README_cn.md>
[doc:design.isos.pkg]: <../../specs/core/isos/packages_cn.md>
[doc:interfaces.server.isos.packages-http-api]: <isos_cn.md#doc-interfaces-server-isos-packages-http-api>
[doc:interfaces.servers]: <../server_cn.md>
[doc:packages]: <../../start/cli/packages_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.package]: <../package_cn.md>
[doc:sdk.package.verification:en]: <../../../docs/api/server/package-admission.md>
<!-- doc-links:end -->
