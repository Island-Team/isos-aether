<a id="isos-操作输入"></a>

# 提交操作员激活事件和文本目标

[English][doc:nodes.isos.ui.input:en] | [IsOS UI 节点][doc:node.isos-ui] > 提交操作员激活事件和文本目标

**节点声明** [`trigger`](../../../../../crates/isos-builtin-nodes/ui/button/trigger.rs)

操作员可通过按钮发布一次激活，或通过文本源提交目标。每个事件都对应一次特定运行和保存的图修订。

<a id="isos-ui-按钮分组"></a>

## IsOS UI 按钮分组

`isos.ui.button.trigger@v0.2` 是 `isos/ui/button/<id>` 路径下由 IsOS 拥有的输入节点。`activation` 输出以事件方式携带 `button_activation@v0.2`。编写的连线须经过已声明的 EI 激活路径和 EOS Dispatcher 路线，运动才可能获准。

<a id="button"></a><a id="button--按钮分组接口"></a><a id="按钮分组接口"></a><a id="doc-nodes-isos-ui-input-button-group-interface"></a>

### 按钮分组接口

<a id="端口时序与默认值"></a>
**端口、时序与默认值：**

| 方向／端口 | 数据类型 | 载体／传递 | 基数 | 时序／默认值 |
| --- | --- | --- | --- | --- |
| 输出 `activation` | `button_activation@v0.2` | `unix_socket` / `event` | `one`，可选 | 点击驱动；未声明 `frequency_hz` 或定时器。 |

没有输入端口或节点设置；默认设置对象为空。注册协议为 `isos/button-activation/1`，数据类为 `event`。工作台生命周期为内部管理（`isos.ui.node.v1`，适配器 `isos-workbench`）；此声明不意味着加载了本地 `.so`。[节点源码](../../../../../crates/isos-builtin-nodes/ui/button/trigger.rs)拥有声明。HTTP 提交和结果消息见[服务契约][doc:interfaces.server.isos]。

<a id="button_activationv02-载荷模式"></a>

#### `button_activation@v0.2` 载荷模式

每次独立点击使用新的事件 ID。[激活事件的字段与示例][doc:types.button-activation]

这是 UI→EI 图端口，通过带运行围栏的 IsOS 到 EI Unix 套接字事件私有传输。独立的 UI→EOS 操作员控制通过 EOS 回环桥接提交类型化原语请求，并由 EOS Dispatcher 准入。该请求是与选定原语绑定关联的控制端点，不是可执行图边，也不是此按钮的另一输出。

IsOS 仅对活动运行和精确的保存修订接受激活。同一事件 ID 重复提交时返回已记录状态，不会再次运动。客户端使用同一事件 ID 单独读取最终结果。无效路径、过期身份及缺失路线在交付所有者前被拒绝。[服务端 API][doc:interfaces.server.isos]定义准确的请求、响应和错误码。

## 本节节点

- [文本输入节点][doc:node.isos-ui.text]

<!-- doc-links:start -->
[doc:interfaces.server.isos]: <../../../../api/server/isos_cn.md>
[doc:node.isos-ui]: <../ui_cn.md>
[doc:node.isos-ui.text]: <text_cn.md>
[doc:nodes.isos.ui.input:en]: <../../../../../docs/specs/node/isos/ui/button.md>
[doc:types.button-activation]: <../../../../api/type/descriptors_cn.md#doc-types-button-activation>
<!-- doc-links:end -->
