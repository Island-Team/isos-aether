# 文本

[English][doc:node.isos-ui.text:en] | [IsOS UI 节点][doc:node.isos-ui] | [接收](../../../../../crates/isos-builtin-nodes/ui/text/hear_text.rs)、[发送](../../../../../crates/isos-builtin-nodes/ui/text/speak_text.rs)、[共享实现](../../../../../crates/isos-builtin-nodes/ui/text/text.rs)

<a id="isos-ui-文本输入"></a>

内置 Workbench 节点 `isos.ui.text.hear_text@v0.2` 和 `isos.ui.text.speak_text@v0.2` 分别显示 EI 的话语和发送操作员文本。单向接线可使用单向面板，双向接线可像 `demo-mujoco` 一样使用聊天面板。

## 端口

两个方向独立工作。两个端口均使用 `unix_socket` 事件投递，协议为 `shared/string/0.1`。

**`text`**（`hear_text`），输入，必需连接，`string@v0.1`\
显示 [EOS Speak][doc:node.ei-bridge.output]的 `speak_text` 输出。

**`text`**（`speak_text`），输出，可选连接，`string@v0.1`\
每次提交发布一次原始字符串。提交接口要求图中恰有一条到 [Environment][doc:nodes.ei.cognition.context] 的 `hear_text` 的连线。

## 类型

共享数据类型定义 JSON 字符串编码。以下 protobuf 文本标量字面量用于展示取值。

**`text`**（`hear_text`），EI 类型 `string@v0.1`。[数据类型契约][doc:types.cognition]

```textproto
"Ready."
```

**`text`**（`speak_text`），EI 类型 `string@v0.1`。[数据类型契约][doc:types.cognition]

```textproto
"Begin the task."
```

## 限制与安全

部署 Stop 确认后，该次运行的投递被阻断。

**`text`**（`hear_text`）。输入必须为字符串。投递成功后，话语可在 Monitor 中查看。

**`text`**（`speak_text`）。每次提交须含 1–16,384 个字符，其中至少一个为非空白字符。IsOS 核验当前运行和图中绑定。EI Environment 在配置的容量内保留已准入的事件标识。重试时复用事件 ID 和原文。编辑草稿不会发布事件。

两个节点的设置均为空，端口均由事件驱动。

## 链接与验证

在声明与共享实现中核对端口方向、必需连接与文本校验。通过服务端契约核对提交与重试行为。[文本提交接口][doc:interfaces.server.isos.text-input]

准备好源码构建产物和 EI 环境后，在仓库根目录运行 `ei/.venv/bin/python tests/rust/isos/mock_product_lifecycle.py --ui-events --evidence data/test/text-input`。测试覆盖第 257 条消息、相同内容重试、复用事件标识提交不同文本以及 Stop 确认。

<!-- doc-links:start -->
[doc:interfaces.server.isos.text-input]: <../../../../api/server/isos_cn.md#doc-interfaces-server-isos-text-input>
[doc:node.ei-bridge.output]: <../../eos/hardware/speech_cn.md>
[doc:node.isos-ui]: <../ui_cn.md>
[doc:node.isos-ui.text:en]: <../../../../../docs/specs/node/isos/ui/text.md>
[doc:nodes.ei.cognition.context]: <../../ei/cognition/context_cn.md>
[doc:types.cognition]: <../../../../api/type/cognition_cn.md>
<!-- doc-links:end -->
