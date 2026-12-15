# 文本节点

[English][doc:node.isos-ui.text:en] | [IsOS UI 节点][doc:node.isos-ui] > 文本节点

**节点声明** [`speak_text`](../../../../../crates/isos-builtin-nodes/ui/text/speak_text.rs)、[`hear_text`](../../../../../crates/isos-builtin-nodes/ui/text/hear_text.rs)

<a id="isos-ui-文本输入"></a>

Monitor 根据所选图自动发现文本节点。只连一个方向时显示仅发送或仅接收的面板。像 `demo-mujoco` 一样连接两个方向时，共用一个聊天面板。两个节点各有一个端口，均无设置，通过 `unix_socket` 传递 [`string@v0.1`][doc:types.cognition] 事件，协议为 `shared/string/0.1`。

| 节点 | 端口 | 连接 |
| --- | --- | --- |
| `isos.ui.text.speak_text@v0.2` | 输出 `text` | 将操作员文本提交至 [Environment][doc:nodes.ei.cognition.context] 的 `hear_text`，拒绝纯空白文本。 |
| `isos.ui.text.hear_text@v0.2` | 输入 `text` | 显示 [EI 对话桥][doc:node.ei-bridge.output] 的 `speak_text` 输出。 |

每次提交发布一次原始字符串。编辑草稿不会发布事件。Stop 关闭本次运行的投递，部署 Stop 仍在 Monitor 工具栏。

每次提交 1 至 16,384 个字符，至少含一个非空白字符。[文本接口][doc:interfaces.server.isos.text-input] 核验当前 Run 和图中绑定。每个发送节点在一次 Run 中最多保留 256 条不同消息。重试时复用事件标识及原文。

<!-- doc-links:start -->
[doc:interfaces.server.isos.text-input]: <../../../../api/server/isos_cn.md#doc-interfaces-server-isos-text-input>
[doc:node.ei-bridge.output]: <../../ei/cognition/output_cn.md>
[doc:node.isos-ui]: <../ui_cn.md>
[doc:node.isos-ui.text:en]: <../../../../../docs/specs/node/isos/ui/text.md>
[doc:nodes.ei.cognition.context]: <../../ei/cognition/context_cn.md>
[doc:types.cognition]: <../../../../api/type/cognition_cn.md>
<!-- doc-links:end -->
