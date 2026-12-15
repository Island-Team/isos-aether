# 触发

[English][doc:node.ei-bridge.input:en] | [转接][doc:node.ei-system.transfer] | [`trigger`](../../../../../../ei/node/system/transfer/trigger/__init__.py)

内置节点 `ei.system.transfer.trigger@v0.2` 为 EOS 演示技能准入操作员激活事件。

<a id="bridge_input_cn"></a><a id="bridge_input_cn--bridge--input"></a><a id="bridge--input"></a><a id="bridge_input_cn--arm-status"></a><a id="arm-status"></a><a id="bridge_input_cn--eibridgeinputarmstatusv02"></a><a id="eibridgeinputarm_statusv02"></a><a id="目录端口与默认设置"></a><a id="bridge_input_cn--trigger"></a><a id="trigger"></a><a id="bridge_input_cn--eibridgeinputtriggerv02"></a><a id="eibridgeinputtriggerv02"></a>

## 端口

触发节点通过带运行围栏的所有者接口收发 Unix 套接字事件。

**`activation`**（`trigger`），输入，必需连接，`button_activation@v0.2`\
在 EI 所有者边界接收点击事件。

**`activation`**（`trigger`），输出，可选连接，`button_activation@v0.2`\
经已准入路由将激活事件送至 EOS 演示技能。

## 类型

链接中的契约定义 JSON 序列化。示例用 protobuf 文本记法展示对应字段。

**`activation`**（`trigger`），`button_activation@v0.2`。[共享激活契约][doc:types.button-activation]

```textproto
event_id: "click-1"
kind: "activate"
```

**`activation`**（`trigger`），`button_activation@v0.2`。[共享激活契约][doc:types.button-activation]

```textproto
event_id: "click-1"
kind: "activate"
```

## 限制与安全

Stop 关闭本次运行的投递。

**`activation` 输入**。所有者准入校验当前运行及图修订。

**`activation` 输出**。演示技能发出的命令仍须经 EOS Dispatcher 单独准入。

### 设置

**`ei.system.transfer.trigger@v0.2`**

<!-- ei-node:ei.system.transfer.trigger@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.system.transfer.trigger@v0.2:settings:end -->

## 链接与验证

通过 [IsOS 按钮参考页][doc:nodes.isos.ui.input] 核对触发器接线。

参见[机械臂观测输入][doc:node.ei-cognition.input]。

<!-- doc-links:start -->
[doc:node.ei-bridge.input:en]: <../../../../../../docs/specs/node/ei/system/transfer/trigger.md>
[doc:node.ei-cognition.input]: <../../cognition/input_cn.md>
[doc:node.ei-system.transfer]: <../transfer_cn.md>
[doc:nodes.isos.ui.input]: <../../../isos/ui/button_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.button-activation]: <../../../../../api/type/descriptors_cn.md#doc-types-button-activation>
<!-- doc-links:end -->
