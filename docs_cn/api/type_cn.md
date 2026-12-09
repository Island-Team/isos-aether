# 数据类型接口

数据类型是内置节点与外部软件包共用的载荷契约。描述符给出精确的版本化 ID、含义、编码、结构和字节上限。端口通过 ID 引用描述符。

[API 概览][doc:interfaces] · [节点接口][doc:sdk.node] · [外部软件包][doc:sdk.package] · [核心服务器][doc:interfaces.servers] · [English][doc:types:en]

## 查找类型

| 内容 | 从这里开始 |
| --- | --- |
| 声明与注册类型 | [描述符与注册规则][doc:types.descriptors] |
| 查找已发布的描述符 | [内置描述符目录][doc:design.catalog-types] |
| 查找具体载荷的字段和单位 | [认知][doc:types.cognition]、[硬件][doc:types.hardware]、[场景][doc:types.scene] |
| 为外部软件包提供类型 | [软件包贡献][doc:sdk.package.contributions]与[载荷绑定][doc:sdk.package.bindings] |

## 在节点端口之间使用类型

1. **选用或定义。** 复用语义相符的现有描述符。新类型按注册规则使用精确的版本化 ID。外部软件包通过 `node_contributions.data_types` 提供描述符。
2. **声明端口。** 输出端口与接收它的输入端口在 `data_type` 中声明同一个精确 ID。端口另外声明各自的传输与交付契约。
3. **连接并检查。** 在保存图中将目标输入指向源节点的输出。IsOS 按[连接规则][doc:sdk.node.graph-edges]检查端口兼容性和路由可用性。运行时，接收归属方按描述符和自身准入规则校验载荷。

例如，IsOS 按钮在 `activation` 输出发布 [`button_activation@v0.2`][doc:types.button-activation]，演示图将它连接到 EI 触发节点的 `activation` 输入。共享 ID 约束两端对载荷的理解，实际交付仍依赖该路由支持的传输与归属方准入。参见[保存图示例][doc:sdk.node.node-profile-in-the-saved-graph]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [API 阅读入口][doc:interfaces]

**深入阅读：**

- [数据类型描述符与注册][doc:types.descriptors]
- [内置描述符目录][doc:design.catalog-types]
- [EI 共享认知数据类型][doc:types.cognition]
- [共享硬件载荷][doc:types.hardware]
- [场景数据类型][doc:types.scene]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [节点编写概览](node_cn.md)
  - [软件包编写与注册契约](package_cn.md)
  - [服务器接口](server_cn.md)
- 下级目录：
  - [node/](node/)
  - [package/](package/)
  - [server/](server/)
  - [type/](type/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.catalog-types]: <type/catalog_cn.md>
[doc:interfaces]: <../api_cn.md>
[doc:interfaces.servers]: <server_cn.md>
[doc:project]: <../../README_cn.md>
[doc:sdk.node]: <node_cn.md>
[doc:sdk.node.graph-edges]: <node/data-and-connections_cn.md#doc-sdk-node-graph-edges>
[doc:sdk.node.node-profile-in-the-saved-graph]: <node_cn.md#doc-sdk-node-node-profile-in-the-saved-graph>
[doc:sdk.package]: <package_cn.md>
[doc:sdk.package.bindings]: <package/bindings_cn.md>
[doc:sdk.package.contributions]: <package/contributions_cn.md>
[doc:types.button-activation]: <type/catalog_cn.md#doc-types-button-activation>
[doc:types.cognition]: <type/cognition_cn.md>
[doc:types.descriptors]: <type/descriptors_cn.md>
[doc:types.hardware]: <type/hardware_cn.md>
[doc:types.scene]: <type/scene_cn.md>
[doc:types:en]: <../../docs/api/type.md>
<!-- doc-links:end -->
