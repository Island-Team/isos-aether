<a id="isos-操作输入"></a>

# 按钮

[English][doc:nodes.isos.ui.input:en] | [IsOS UI 节点][doc:node.isos-ui] | [Trigger 实现](../../../../../crates/isos-builtin-nodes/ui/button/trigger.rs)

内置 Workbench 节点 `isos.ui.button.trigger@v0.2` 位于 `isos/ui/button/<id>`，每次点击发送一个激活事件。

<a id="isos-ui-按钮分组"></a><a id="button"></a><a id="button--按钮分组接口"></a><a id="按钮分组接口"></a><a id="doc-nodes-isos-ui-input-button-group-interface"></a><a id="端口时序与默认值"></a>

## 端口

点击源于 Workbench。IsOS 通过受运行标识约束的 `unix_socket` 事件路由将事件投递给 EI，使用协议 `isos/button-activation/1`。客户端按事件 ID 单独查询结果。事件引发的运动须经 EOS Dispatcher 准入。

**`activation`**，输出，可选连接，`button_activation@v0.2`\
接线后，通过已准入的 EI 路由发布激活事件。

<a id="button_activationv02-载荷模式"></a>

## 类型

注册数据类型定义 JSON 线上编码。以下 protobuf 文本记法用于展示字段。

**`activation`**，IsOS 类型 `button_activation@v0.2`。[数据类型契约][doc:types.button-activation]

```textproto
event_id: "click-1"
kind: "activate"
```

## 限制与安全

IsOS 仅接受当前运行及其精确已应用图修订的事件。部署 Stop 确认后，该次运行的投递被阻断。

**`activation`**。每次点击使用新的事件 ID。ID 长度为 1–64 个字符，仅允许 ASCII 字母、数字、下划线、句点和连字符。IsOS 在向所有者投递前拒绝无效路径、过期的运行或修订标识，以及缺失的路由。重复 ID 返回已记录状态，不再分发激活。端口由点击驱动。

节点无设置。

## 链接与验证

在 Trigger 实现中核对声明与校验规则。通过服务端契约核对事件提交、重复处理与结果查询。[IsOS 服务端契约][doc:interfaces.server.isos]

<!-- doc-links:start -->
[doc:interfaces.server.isos]: <../../../../api/server/isos_cn.md>
[doc:node.isos-ui]: <../ui_cn.md>
[doc:nodes.isos.ui.input:en]: <../../../../../docs/specs/node/isos/ui/button.md>
[doc:types.button-activation]: <../../../../api/type/descriptors_cn.md#doc-types-button-activation>
<!-- doc-links:end -->
