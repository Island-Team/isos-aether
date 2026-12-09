# 节点编写概览

[SDK 总览][doc:sdk] · [载荷类型][doc:types]

节点类型描述执行归属方实现的行为。保存的节点配置将该类型的一个实例放入图中。本契约说明如何阅读配置、声明类型，以及核对所选归属方能够执行哪些声明。各个节点的行为见[内置节点参考][doc:nodes]。

<a id="profile"></a><a id="profile--保存图中的节点配置"></a><a id="doc-sdk-node-node-profile-in-the-saved-graph"></a>

## 保存图中的节点配置

[English][doc:sdk.node.node-profile-in-the-saved-graph:en] · [节点接口][doc:nodes] · [实例][doc:sdk.node.saved-node-instance]

节点配置是保存图 `nodes` 映射中的一个条目。阅读节点时，可以按问题选择信息来源。

| 想了解什么？ | 查看哪里？ |
| --- | --- |
| 该类型能接收或发出什么？ | [注册类型][doc:sdk.node.type]声明设置、端口、通信角色、服务或动作端点及实现。 |
| 这张图选用了什么？ | [保存的实例][doc:sdk.node.saved-node-instance]给出路径、类型、所选设置、连接和所需的软件包版本锁定。 |
| 当前安装能否接纳这条连接？ | [注册表][doc:sdk.node.custom-node-registry-v023]汇总已验证的软件包和归属方目录声明。Apply 检查确切修订和路由。 |
| 哪次运行正在使用它？哪些操作可用？ | [节点检查][doc:sdk.node.inspection]报告保存修订、活动修订、归属方状态和调试能力。 |

**沿一条连接阅读。** 以下两个条目取自 [纯软件演示图](../../config/graph-pool/demo.nodes.json)，节选中省略了图的外层字段和其他节点。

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

先读接收方。`ei/bridge/input/trigger` 的 `inputs.activation` 给出来源实例和输出端口。[按钮声明](../../crates/isos-node/ui/button/trigger.rs)与 [EI 输入声明](../../ei/node/bridge/input/trigger.py)都将 `button_activation@v0.2` 绑定到 `unix_socket` 载体及协议 `{owner:"isos", id:"button-activation", version:"1"}`。EI 声明还指定按钮类型及其输出作为入口。Run 期间，按钮通过已准入的连接发布[激活值][doc:types.button-activation]。事件处理及 Stop 行为见[按钮参考][doc:nodes.isos.ui.input.button-group-interface]。

## 查阅详细契约

<a id="namespaces"></a><a id="doc-sdk-node-namespaces"></a><a id="doc-sdk-node-type"></a><a id="type"></a><a id="type--注册节点类型"></a><a id="ports"></a><a id="ports--节点端口"></a><a id="doc-sdk-node-node-ports"></a><a id="selectors"></a><a id="selectors--设置与选择器"></a><a id="doc-sdk-node-settings-and-selectors"></a><a id="extensions"></a><a id="doc-sdk-node-versioned-node-extensions"></a><a id="authoring"></a><a id="authoring--节点声明规则"></a><a id="doc-sdk-node-node-declaration-rules"></a>

**[节点声明][doc:sdk.node.declaration].** 定义类型 ID、端口、设置与实现。

<a id="data_types"></a><a id="data_types--节点数据类型"></a><a id="doc-sdk-node-node-data-types"></a><a id="doc-sdk-node-unified-datatype-registration"></a><a id="data_types--隔离节点库与场景描述符身份"></a><a id="edges"></a><a id="edges--图连接"></a><a id="doc-sdk-node-graph-edges"></a><a id="publication-multiplicity"></a><a id="doc-sdk-node-publication-multiplicity"></a>

**[节点数据类型与连接][doc:sdk.node.data-and-connections].** 复用共享数据类型并检查两个端口能否连接。

<a id="registry"></a><a id="registry--自定义节点注册表v023"></a><a id="doc-sdk-node-custom-node-registry-v023"></a><a id="registry--软件包与核心注册边界"></a><a id="registry--实现形式"></a><a id="registry--数据和载体"></a><a id="doc-sdk-node-inspection"></a><a id="doc-sdk-node-debug-input-admission"></a>

**[节点注册表与检查][doc:sdk.node.registry-and-inspection].** 检查选定归属方的支持情况，并检查或调试运行中的节点。

<a id="instance"></a><a id="instance--保存的节点实例"></a><a id="doc-sdk-node-saved-node-instance"></a><a id="requirements"></a><a id="doc-sdk-node-requirements"></a><a id="robot-bound-graph"></a><a id="doc-sdk-node-robot-bound-graph-031"></a><a id="migration"></a><a id="doc-sdk-node-migrate-a-saved-profile-or-package-implementation"></a>

**[保存的节点实例][doc:sdk.node.saved-instances].** 配置节点、检查图需求或迁移保存图。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [API 阅读入口][doc:interfaces]

**深入阅读：**

- [编写节点与软件包扩展][doc:sdk]
- [节点声明][doc:sdk.node.declaration]
- [节点端口连接][doc:sdk.node.data-and-connections]
- [节点注册表与检查][doc:sdk.node.registry-and-inspection]
- [保存的节点实例][doc:sdk.node.saved-instances]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [软件包编写与注册契约](package_cn.md)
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
[doc:interfaces]: <../api_cn.md>
[doc:nodes]: <../specs/node_cn.md>
[doc:nodes.isos.ui.input.button-group-interface]: <../specs/node/isos/ui/button_cn.md#doc-nodes-isos-ui-input-button-group-interface>
[doc:project]: <../../README_cn.md>
[doc:sdk]: <node/authoring_cn.md>
[doc:sdk.node.custom-node-registry-v023]: <node/registry-and-inspection_cn.md#doc-sdk-node-custom-node-registry-v023>
[doc:sdk.node.data-and-connections]: <node/data-and-connections_cn.md>
[doc:sdk.node.declaration]: <node/declaration_cn.md>
[doc:sdk.node.inspection]: <node/registry-and-inspection_cn.md#doc-sdk-node-inspection>
[doc:sdk.node.node-profile-in-the-saved-graph:en]: <../../docs/api/node.md#doc-sdk-node-node-profile-in-the-saved-graph>
[doc:sdk.node.registry-and-inspection]: <node/registry-and-inspection_cn.md>
[doc:sdk.node.saved-instances]: <node/saved-instances_cn.md>
[doc:sdk.node.saved-node-instance]: <node/saved-instances_cn.md#doc-sdk-node-saved-node-instance>
[doc:sdk.node.type]: <node/declaration_cn.md#doc-sdk-node-type>
[doc:types]: <type_cn.md>
[doc:types.button-activation]: <type/catalog_cn.md#doc-types-button-activation>
<!-- doc-links:end -->
