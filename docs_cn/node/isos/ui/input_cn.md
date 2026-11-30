# IsOS 操作输入

<a id="isos-ui-按钮分组"></a>

## IsOS UI 按钮分组

`isos.ui.button.trigger@v0.2` 是 `isos/ui/button/<id>` 路径下由 IsOS 拥有的输入节点。`activation` 输出以事件方式携带 `button_activation@v0.2`。载荷包含新的 `event_id` 与 `kind:"activate"`，不含运动目标。节点没有设置。编写的连线须经过已声明的 EI 激活路径和 EOS Dispatcher 路线，运动才可能获准。

这是 UI→EI 图端口，通过带运行围栏的 IsOS 到 EI Unix 套接字事件私有传输。独立的 UI→EOS 操作员控制通过 EOS 回环桥接提交类型化原语请求，并由 EOS Dispatcher 准入。该请求是与选定原语绑定关联的控制端点，不是可执行图边，也不是此按钮的另一输出。

IsOS 仅对活动运行和精确的保存修订接受激活。同一事件 ID 重复提交时返回已记录状态，不会再次运动。客户端使用同一事件 ID 单独读取最终结果。无效路径、过期身份及缺失路线在交付所有者前被拒绝。[服务端 API][doc:interfaces.server.isos]定义准确的请求、响应和错误码。

<a id="button"></a><a id="button--按钮分组接口"></a><a id="按钮分组接口"></a><a id="doc-nodes-isos-ui-input-button-group-interface"></a>

### 按钮分组接口

<a id="button_activationv02-载荷模式"></a>

#### `button_activation@v0.2` 载荷模式

已注册的 JSON v1 载荷上限为 1024 字节。可执行定义见 [`builtin_data_schema`](../../../../eos/core/profile/src/registry.rs)。必填字段见下表。

| 字段 | 类型／单位 | 用途与校验 | 缺省／默认 |
| --- | --- | --- | --- |
| `event_id` | 字符串／— | 关联一次激活；1–64 个 ASCII 字母、数字、`_`、`.` 或 `-`。不同点击使用新 ID。 | 必填；无默认值。 |
| `kind` | 字面值 `activate`／— | 标识激活事件，不包含运动目标。 | 必填；无默认值。 |

一个有效的输出载荷为：

```json
{
  "event_id": "click-1",
  "kind": "activate"
}
```

<a id="端口时序与默认值"></a>
**端口、时序与默认值：**

| 方向／端口 | 数据类型 | 载体／传递 | 基数 | 时序／默认值 |
| --- | --- | --- | --- | --- |
| 输出 `activation` | `button_activation@v0.2` | `unix_socket` / `event` | `one`，可选 | 点击驱动；未声明 `frequency_hz` 或定时器。 |

没有输入端口或节点设置；默认设置对象为空。注册协议为 `isos/button-activation/1`，数据类为 `event`。工作台生命周期为内部管理（`isos.ui.node.v1`，适配器 `isos-workbench`）；此声明不意味着加载了本地 `.so`。[节点源码](../../../../crates/isos-node/ui/button/trigger.rs)拥有声明。HTTP 提交和结果消息见[服务契约][doc:interfaces.server.isos]。

<a id="isos-ui-文本输入"></a>

## IsOS UI 文本输入

`isos.ui.text.input@v0.2` 是位于 `isos/ui/text/<id>` 的 IsOS 操作员文本源，无输入端口或设置。唯一可选输出 `text` 使用 `text_message@v0.1`，以 JSON 经 `unix_socket` 事件传递，基数为一，协议为 `shared/text_message/0.1`。字段及边界由[规范载荷](../../../../contract/schemas/node/text_message.v0.1.schema.json)定义。文本必须包含非空白字符，最多 16384 个 Unicode 码点；完整编码载荷不得超过 65536 字节。

演示将 `text` 连接至 `ei.cognition.context.robot@v0.2.goal`，旧机器人节点仍兼容。文本端口共享上下文／推理文本契约，不按角色拆分类型。发送文本仅更新保留目标，不启动机器人会话。图卡片和视觉指令面板分别提供 **发送目标**、**开始**、**停止控制**。编辑草稿不会发布事件。文本键盘事件与图编辑和相机快捷键隔离。视觉工具栏在填满窗口及浏览器全屏时仍提供停止部署。

IsOS 在首次接收时分配来源标识、UTC 时间及序号，在转发 EI 前持久保存完整载荷。同一消息 ID 和文本的重试复用原归属；同一 ID 对应不同文本则拒绝。顺序以部署、运行、修订、来源为作用域，每个来源每次运行最多接受 256 个不同消息，不通过淘汰将旧重试变成新目标。新运行使用新作用域。EI 拥有目标生命周期与会话行为，观测新鲜度限制不会使保留目标过期。

节点不会定时发布。未运行或过期运行的提交被拒绝。Stop 通过当前运行栅栏阻止旧运行投递；停止文本源不等于已经证明机器人停止，物理停止证据应读取部署 Stop 结果。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [IsOS 内置节点][doc:nodes.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：node/isos/ui</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [IsOS 监视与相机控制](monitor_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.isos]: <../../../api/server/isos_cn.md>
[doc:nodes.isos]: <../README_cn.md>
[doc:project]: <../../../../README_cn.md>
<!-- doc-links:end -->
