# 文本输入节点

<a id="isos-ui-文本输入"></a>

`isos.ui.text.input@v0.2` 是位于 `isos/ui/text/<id>` 的 IsOS 操作员文本源，无输入端口或设置。唯一可选输出 `text` 使用 `text_message@v0.1`，以 JSON 经 `unix_socket` 事件传递，基数为一，协议为 `shared/text_message/0.1`。字段及边界由[规范载荷](../../../../../contract/schemas/node/text_message.v0.1.schema.json)定义。文本必须包含非空白字符，最多 16384 个 Unicode 码点；完整编码载荷不得超过 65536 字节。

演示将 `text` 连接至 `ei.cognition.context.robot@v0.2.goal`，旧机器人节点仍兼容。文本端口共享上下文／推理文本契约，不按角色拆分类型。发送文本仅更新保留目标，不启动机器人会话。图卡片和视觉指令面板分别提供 **发送目标**、**开始**、**停止控制**。编辑草稿不会发布事件。文本键盘事件与图编辑和相机快捷键隔离。视觉工具栏在填满窗口及浏览器全屏时仍提供停止部署。

IsOS 在首次接收时分配来源标识、UTC 时间及序号，在转发 EI 前持久保存完整载荷。同一消息 ID 和文本的重试复用原归属；同一 ID 对应不同文本则拒绝。顺序以部署、运行、修订、来源为作用域，每个来源每次运行最多接受 256 个不同消息，不通过淘汰将旧重试变成新目标。新运行使用新作用域。EI 拥有目标生命周期与会话行为，观测新鲜度限制不会使保留目标过期。

节点不会定时发布。未运行或过期运行的提交被拒绝。Stop 通过当前运行栅栏阻止旧运行投递；停止文本源不等于已经证明机器人停止，物理停止证据应读取部署 Stop 结果。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [IsOS UI 节点][doc:node.isos-ui]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/isos/ui</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [提交操作员激活事件和文本目标](button_cn.md)
  - [相机控制节点](control_cn.md)
  - [模型监控节点](model_cn.md)
  - [在 IsOS 中监看相机画面与模型结果](monitor_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:node.isos-ui]: <../ui_cn.md>
[doc:project]: <../../../../../README_cn.md>
<!-- doc-links:end -->
