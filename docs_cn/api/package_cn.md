# 软件包编写与注册契约

`vendor/custom` 等软件包 ID 由发布者和包名组成；`{id,version}` 标识准确发行。此命名空间独立于节点的 `core.layer.group.type` 位置。已声明的库和资源路径按契约规定的包根目录解释；发行资产 URL 表示下载位置。两者都不是图引用。选择贡献名称前请阅读[命名空间作用域][doc:sdk.node.namespaces]。

使用本页接口添加外部软件包。IsOS 将软件包选择解析为已验证的数字版本构建；`kind` 只是描述性元数据。软件包通过 `node_contributions` 贡献注册节点类型、资源、进程、数据类型及可选节点集。归属核心在就绪前验证负载特有语义。

[English][doc:sdk.package:en] · [软件包管理指南][doc:packages] · [注册节点契约][doc:sdk.node.type]

## 选择所需契约

[从外部软件包编写流程开始][doc:sdk.package.authoring]。

<a id="release"></a><a id="release--软件包发行契约"></a><a id="doc-sdk-package-package-release-contract"></a>

**[软件包发行清单][doc:sdk.package.manifest].** 从这里开始声明精确发行版及其资产、来源和依赖。

<a id="release--软件包自带的配置表单"></a><a id="release--package-owned-configuration-form"></a>

**[软件包配置与检查器][doc:sdk.package.configuration].** 声明配置表单、验证输入与检查器协议。

<a id="contribution-fields"></a><a id="resources"></a><a id="resources--通用软件包资源"></a><a id="doc-sdk-package-generic-package-resources"></a><a id="process"></a><a id="process--通用进程贡献"></a><a id="doc-sdk-package-generic-process-contribution"></a><a id="process--通用技能选择"></a><a id="release--运行服务字段021"></a>

**[软件包贡献][doc:sdk.package.contributions].** 声明节点贡献、资源文件、进程与运行服务。

<a id="verification"></a><a id="verification--已验证软件包准入"></a><a id="doc-sdk-package-verified-package-admission"></a><a id="verification--读取器与功能预检"></a><a id="doc-sdk-package-reader-and-feature-preflight"></a><a id="verification--读取器身份字段"></a><a id="verification--诊断字段"></a>

**[已验证软件包准入][doc:sdk.package.verification].** 了解 IsOS 如何验证已安装的字节、读取器能力与回执。

<a id="source-build"></a>

**[源码构建与检查发布][doc:sdk.package.qualification].** 从源码构建，经实际归属方运行时验证精确归档，并准备检查发布。

**[软件包脚手架][doc:sdk.package.scaffolds].** 创建并自定义软件包脚手架，包括检查器和发行元数据。

<a id="doc-sdk-package-generated-payload-bindings"></a>

**[软件包载荷绑定][doc:sdk.package.bindings].** 使用官方 SDK 绑定，或为软件包自有数据类型生成绑定。

<a id="minimal-native-release-example"></a><a id="doc-sdk-package-minimal-native-release-example"></a>

**[最小原生发行示例][doc:sdk.package.native-example].** 查看最小原生贡献所需的文件和图条目。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [API 阅读入口][doc:interfaces]

**深入阅读：**

- [P01 冻结验证用例][doc:crates.isos.tests.fixtures.package-verification]
- [读取器特性用例][doc:crates.isos.tests.fixtures.reader-features]
- [软件包发行清单][doc:sdk.package.manifest]
- [软件包配置与检查器][doc:sdk.package.configuration]
- [软件包贡献][doc:sdk.package.contributions]
- [源码构建与检查发布][doc:sdk.package.qualification]
- [软件包脚手架][doc:sdk.package.scaffolds]
- [软件包载荷绑定][doc:sdk.package.bindings]
- [最小原生发行示例][doc:sdk.package.native-example]
- [开发外部软件包][doc:sdk.package.authoring]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [节点编写概览](node_cn.md)
  - [服务器接口](server_cn.md)
  - [数据类型接口](type_cn.md)
- 下级目录：
  - [node/](node/)
  - [package/](package/)
  - [server/](server/)
  - [type/](type/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:crates.isos.tests.fixtures.package-verification]: <../../crates/isos/tests/fixtures/package_verification/README_cn.md>
[doc:crates.isos.tests.fixtures.reader-features]: <../../crates/isos/tests/fixtures/reader_features/README_cn.md>
[doc:interfaces]: <../api_cn.md>
[doc:packages]: <../start/cli/packages_cn.md>
[doc:project]: <../../README_cn.md>
[doc:sdk.node.namespaces]: <node/declaration_cn.md#doc-sdk-node-namespaces>
[doc:sdk.node.type]: <node/declaration_cn.md#doc-sdk-node-type>
[doc:sdk.package.authoring]: <package/authoring_cn.md>
[doc:sdk.package.bindings]: <package/bindings_cn.md>
[doc:sdk.package.configuration]: <package/configuration_cn.md>
[doc:sdk.package.contributions]: <package/contributions_cn.md>
[doc:sdk.package.manifest]: <package/manifest_cn.md>
[doc:sdk.package.native-example]: <package/native-example_cn.md>
[doc:sdk.package.qualification]: <package/qualification_cn.md>
[doc:sdk.package.scaffolds]: <package/scaffolds_cn.md>
[doc:sdk.package.verification]: <server/package-admission_cn.md>
[doc:sdk.package:en]: <../../docs/api/package.md>
<!-- doc-links:end -->
