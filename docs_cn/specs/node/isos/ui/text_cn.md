# 文本输入节点

[English][doc:node.isos-ui.text:en] | [IsOS UI 节点][doc:node.isos-ui] > 文本输入节点

**节点声明** [`input`](../../../../../crates/isos-builtin-nodes/ui/text/input.rs)

<a id="isos-ui-文本输入"></a>

使用 `isos/ui/text/<id>` 处由 IsOS 所有的 `isos.ui.text.input@v0.2` 将操作员目标送入图。节点没有输入或设置，唯一可选的 `text` 输出通过 `unix_socket` 发送 `text_message@v0.1` JSON 事件，连接基数为一，协议为 `shared/text_message/0.1`。[载荷模式](../../../../../contract/foundation/schemas/node/text_message.v0.1.schema.json)定义字段。文本必须包含非空白字符且最多为 16384 个 Unicode 码点，完整编码载荷不得超过 65536 字节。

演示将 `text` 连接至 `ei.cognition.context.robot_event@v0.2.goal`，旧机器人节点仍兼容。图卡片和 Vision 指令区通过 **发送** 传递文本，并在 EI 接收目标后启动空闲会话。任务会话已活动时，新目标加入队列。编辑草稿不会发布事件。指令区的文本键盘事件与图编辑及相机快捷键隔离。Vision 工具栏在填满窗口及浏览器全屏时仍提供停止部署。

IsOS 在首次接收时分配来源标识、UTC 时间及序号，在转发 EI 前持久保存完整载荷。同一消息 ID 和文本的重试复用原归属；同一 ID 对应不同文本则拒绝。顺序以部署、运行、修订、来源为作用域，每个来源每次运行最多接受 256 个不同消息，不通过淘汰将旧重试变成新目标。新运行使用新作用域。EI 拥有目标生命周期与会话行为，观测新鲜度限制不会使保留目标过期。

节点不会定时发布。未运行或过期运行的提交被拒绝。Stop 通过当前运行栅栏阻止旧运行投递；停止文本源不等于已经证明机器人停止，物理停止证据应读取部署 Stop 结果。

<!-- doc-links:start -->
[doc:node.isos-ui]: <../ui_cn.md>
[doc:node.isos-ui.text:en]: <../../../../../docs/specs/node/isos/ui/text.md>
<!-- doc-links:end -->
