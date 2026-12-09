# 开发外部软件包

1. **实现并检查节点。** 将载荷类型及上限、端口、设置和默认值、验证、生命周期与 Stop 行为一起声明。检查和导出声明时无需启动设备或模型服务。在本地运行并验证行为。
2. <a id="构建一个软件包"></a>**构建发行版本。** 根据导出的清单准备[最小原生发行包][doc:sdk.package.minimal-native-release-example]。在[发行清单][doc:sdk.package.package-release-contract]中声明实现入口、宿主资产与摘要、资源、依赖、所需能力及支持的路由。发布前填写真实的发行来源。
3. <a id="添加通信和配置"></a>**在图中选择软件包。** [安装或链接软件包][doc:packages]。在[保存的节点实例][doc:sdk.node.saved-node-instance]中固定精确版本，然后配置[设置][doc:sdk.node.settings-and-selectors]和[有类型的连线][doc:sdk.node.graph-edges]。刷新依赖、验证并 Apply 保存的修订，再[运行部署][doc:isos.first-use]。
4. <a id="验证运行与演进"></a>**在所属核心的边界上验证。** 覆盖类型正确的成功调用、无效设置或载荷被拒绝、依赖或回调失败、运行或修订过期被拒绝，以及 Stop。使用就绪与失败证据[验证软件包的准入资格][doc:sdk.package.verified-package-admission]。修改 IsOS 仓库时，遵循[源码验证流程][doc:contributing.verify-the-changed-boundary]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [软件包编写与注册契约][doc:sdk.package]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/package</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [软件包载荷绑定](bindings_cn.md)
  - [软件包配置与检查器](configuration_cn.md)
  - [软件包贡献](contributions_cn.md)
  - [软件包发行清单](manifest_cn.md)
  - [最小原生发行示例](native-example_cn.md)
  - [源码构建与检查发布](qualification_cn.md)
  - [软件包脚手架](scaffolds_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:isos.first-use]: <../../start_cn.md>
[doc:packages]: <../../start/cli/packages_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.node.graph-edges]: <../node/data-and-connections_cn.md#doc-sdk-node-graph-edges>
[doc:sdk.node.saved-node-instance]: <../node/saved-instances_cn.md#doc-sdk-node-saved-node-instance>
[doc:sdk.node.settings-and-selectors]: <../node/declaration_cn.md#doc-sdk-node-settings-and-selectors>
[doc:sdk.package]: <../package_cn.md>
[doc:sdk.package.minimal-native-release-example]: <native-example_cn.md#doc-sdk-package-minimal-native-release-example>
[doc:sdk.package.package-release-contract]: <manifest_cn.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.verified-package-admission]: <../server/package-admission_cn.md#doc-sdk-package-verified-package-admission>
<!-- doc-links:end -->
