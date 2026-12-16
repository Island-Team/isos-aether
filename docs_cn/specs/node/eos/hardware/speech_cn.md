# 对话输出

[English][doc:node.ei-bridge.output:en] | [EOS 硬件][doc:nodes.eos.hardware] > 对话输出

内置节点 `eos.hardware.speech.speak@v0.2` 将模型回复转发给 Workbench。将节点放在 `eos/<instance>/hardware/speech/<id>`，并连接 Mission 或 Llama 节点的 `speech` 输出。MuJoCo 示例使用 Mission，两种受支持的推理服务均可通过 Python 单元向 Chat 输出消息。EOS 所有者通过私有接口向 IsOS 提供当前运行的回复记录。

<a id="bridge_output_cn"></a><a id="bridge_output_cn--cognition--intent"></a><a id="bridge--output"></a><a id="bridge_output_cn--forwarder"></a><a id="forwarder"></a><a id="bridge_output_cn--eibridgeoutputforwarderv02"></a><a id="eibridgeoutputforwarderv02"></a><a id="eibridgeoutputmodel_monitorv02"></a>

## 端口

选定的 EI 节点通过 Unix 套接字发送面向操作员的消息。EOS Speak 经准入的 Unix 套接字事件路由将文本转发给 Hear Text。

**`text`**，输入，必需，共享类型 `text_message@v0.1`\
接收一条附有来源信息的已完成回复。

**`speak_text`**，输出，可选，共享类型 `string@v0.1`\
发布回复文本。

**`history`**，输出，可选，EOS 类型 `eos.speech_history@v0.1`\
为所有者的监控读取保留最新的有序回复记录。

## 类型

由链接的数据类型契约定义 JSON 序列化。示例用 protobuf 文本记法展示对应字段。

**`text`**，[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
message_id: "goal-1"
source_id: "ei/cognition/model/llama"
source_time: "2026-12-15T00:00:00Z"
sequence: 0
text: "Ready."
```

**`speak_text`**，[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
"Ready."
```

**`history`**，节点自有的有界 `text_message@v0.1` 数组

```textproto
messages [{
  message_id: "goal-1"
  source_id: "ei/cognition/model/llama"
  source_time: "2026-12-15T00:00:00Z"
  sequence: 1
  text: "Ready."
}]
```

## 限制与安全

空白回复和保留历史中的重复 ID 均不产生发布。每条获准回复在当前运行中获得递增序号。回放最多保留 `retained_messages` 条记录（1–32，默认 16），编码预算为 128 KiB。先淘汰最早的记录。Stop 清除历史并关闭以当前运行校验的读取。

## 链接与验证

[节点声明](../../../../../crates/eos-builtin-nodes/hardware/speech/speak.rs)、[Workbench 文本节点][doc:node.isos-ui.text]、[EOS 所有者 API][doc:interfaces.server.eos]。

<!-- doc-links:start -->
[doc:interfaces.server.eos]: <../../../../api/server/eos_cn.md>
[doc:node.ei-bridge.output:en]: <../../../../../docs/specs/node/eos/hardware/speech.md>
[doc:node.isos-ui.text]: <../../isos/ui/text_cn.md>
[doc:nodes.eos.hardware]: <../hardware_cn.md>
[doc:types.cognition]: <../../../../api/type/cognition_cn.md>
<!-- doc-links:end -->
