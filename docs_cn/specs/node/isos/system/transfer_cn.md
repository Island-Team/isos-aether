# 转接

[English][doc:node.isos-system.transfer:en] | [Workbench 设计][doc:design.isos.ui.webui] | [输入标记](../../../../../crates/isos-builtin-nodes/system/transfer/pin_in.rs)、[输出标记](../../../../../crates/isos-builtin-nodes/system/transfer/pin_out.rs)、[共享声明](../../../../../crates/isos-builtin-nodes/system/transfer/transfer.rs)、[投影实现](../../../../../ui/src/components/isos/graph/GraphPlanes.tsx)

Workbench 使用内置的 `isos.system.transfer.pin_in@v0.2` 和 `isos.system.transfer.pin_out@v0.2` 配置显示跨画布平面的图连线。

## 端口

已注册配置的输入和输出列表均为空。Workbench 在现有跨平面连线的两侧分别投影一个 `passage` 端口，继承连线的精确载荷类型。底层连线在两个运行时节点间直接传输数据。

**`passage`**（`pin_in`），投影输入，绑定现有连线，继承载荷类型\
显示连线离开生产者平面的位置。

**`passage`**（`pin_out`），投影输出，绑定现有连线，继承载荷类型\
显示连线进入消费者平面的位置。

## 类型

两个投影端口显示相同的类型。序列化由已绑定的数据类型定义。例如，`string@v0.1` 连线的两端表示同一个 JSON 字符串。示例采用 protobuf 文本标量字面量。[字符串类型][doc:types.cognition]

**`passage`**（`pin_in`），继承自已绑定连线

```textproto
"Ready."
```

**`passage`**（`pin_out`），继承自已绑定连线

```textproto
"Ready."
```

## 限制与安全

运行时投递、准入和 Stop 由底层生产者与消费者负责。Workbench 将通道标记位置保存为布局。

**`passage`**（`pin_in`）。保存图将该标记配置选为节点时，验证返回 `editor_projection_only`。

**`passage`**（`pin_out`）。接收侧标记配置适用相同验证规则。

配置无节点设置。

## 链接与验证

对照声明和 Workbench 投影，核验已注册端口列表为空且所显示类型继承自连线。布局编辑与导航见 Workbench 设计。[Workbench 设计][doc:design.isos.ui.webui]

<!-- doc-links:start -->
[doc:design.isos.ui.webui]: <../../../core/isos/workbench_cn.md>
[doc:node.isos-system.transfer:en]: <../../../../../docs/specs/node/isos/system/transfer.md>
[doc:types.cognition]: <../../../../api/type/cognition_cn.md>
<!-- doc-links:end -->
