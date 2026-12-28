# 对话输出

[English][doc:node.ei-bridge.output:en] | [EOS 硬件][doc:nodes.eos.hardware] > 对话输出

内置节点 `eos.hardware.speech.speak@v0.2` 是硬件语音端点。将 Execute 的 `speech` 输出连接到 `text`，即可传递明确的 Mission 语音步骤。EOS 归属方将最新的 `speak_text` 值提供给绑定的 Workbench 接收端。

<a id="bridge_output_cn"></a><a id="bridge_output_cn--cognition--intent"></a><a id="bridge--output"></a><a id="bridge_output_cn--forwarder"></a><a id="forwarder"></a><a id="bridge_output_cn--eibridgeoutputforwarderv02"></a><a id="eibridgeoutputforwarderv02"></a><a id="eibridgeoutputmodel_monitorv02"></a>

## 端口

每条已接纳的消息在 `speak_text` 上发布一个普通字符串。

**`text`**，输入，必需，共享类型 `text_message@v0.1`\
接收一条附有来源信息的已完成回复。

**`speak_text`**，输出，可选，共享类型 `string@v0.1`\
发布回复文本。

## 类型

由链接的数据类型契约定义 JSON 序列化。示例用 protobuf 文本记法展示对应字段。

**`text`**，[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
message_id: "goal-1"
source_id: "ei/cognition/model/openai"
source_time: "2026-12-15T00:00:00Z"
sequence: 0
text: "Ready."
```

**`speak_text`**，[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
"Ready."
```

## 限制与安全

空白输入不会产生输出。Speak 不保存对话历史。归属方只读取当前 Run 的最新输出。Stop 关闭读取。

## 链接与验证

[节点声明](../../../../../crates/eos-builtin-nodes/hardware/speech/speak.rs)、[Workbench 文本节点][doc:node.isos-ui.text]、[EOS 所有者 API][doc:interfaces.server.eos]。

<!-- doc-links:start -->
[doc:interfaces.server.eos]: <../../../../api/server/eos_cn.md>
[doc:node.ei-bridge.output:en]: <../../../../../docs/specs/node/eos/hardware/speech.md>
[doc:node.isos-ui.text]: <../../isos/ui/text_cn.md>
[doc:nodes.eos.hardware]: <../hardware_cn.md>
[doc:types.cognition]: <../../../../api/type/cognition_cn.md>
<!-- doc-links:end -->
