# API 阅读入口

API 文档定义平台共享的节点与数据类型接口、外部软件包接口，以及各核心的服务器接口。

- [节点][doc:sdk.node]定义声明、端口、生命周期与注册。
- [数据类型][doc:types]定义描述符、版本、编码与注册。
- [外部软件包][doc:sdk.package]说明如何声明、构建和验证贡献。
- [核心服务器][doc:interfaces.servers]定义 IsOS、EI 和 EOS 的传输与消息契约。

**目标，尚未完整实现。** 所有节点、数据类型和外部软件包均使用统一的平台扩展契约。当前支持的归属方绑定及内置实现见[运行时规格][doc:design]，安装和部署操作见[首次使用][doc:isos.first-use]。

[English][doc:interfaces:en]

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [文档地图][doc:docs]

**深入阅读：**

- [节点编写概览][doc:sdk.node]
- [软件包编写与注册契约][doc:sdk.package]
- [服务器接口][doc:interfaces.servers]
- [数据类型接口][doc:types]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：docs_cn</summary>

浏览本目录的文档及下级目录。

- [仓库](../README_cn.md)
- 同级文档：
  - [文档地图](README_cn.md)
  - [系统架构](architecture_cn.md)
  - [仓库变更记录](changelog_cn.md)
  - [共享契约与源码资源](contract_cn.md)
  - [贡献指南](contributing_cn.md)
  - [代码与文档规范](conventions.v2.0.2_cn.md)
  - [IsOS 统一发布](release_cn.md)
  - [运行时实现规格](specs_cn.md)
  - [IsOS 首次使用](start_cn.md)
  - [测试与基准结果](testing_cn.md)
- 下级目录：
  - [api/](api/)
  - [specs/](specs/)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design]: <specs_cn.md>
[doc:docs]: <README_cn.md>
[doc:interfaces.servers]: <api/server_cn.md>
[doc:interfaces:en]: <../docs/api.md>
[doc:isos.first-use]: <start_cn.md>
[doc:project]: <../README_cn.md>
[doc:sdk.node]: <api/node_cn.md>
[doc:sdk.package]: <api/package_cn.md>
[doc:types]: <api/type_cn.md>
<!-- doc-links:end -->
