# IsOS UI 节点

[English][doc:node.isos-ui:en] | [系统架构][doc:system.overview] > IsOS UI 节点

IsOS UI 节点将操作员操作和 Workbench 面板连接到运行中的图。各面板按所选图绑定显示。

**激活。** Button 向 EI Mission Trigger 发出一次事件。Trigger 可将事件转发给 EOS 演示技能，Workbench 可查询关联结果。[按钮][doc:nodes.isos.ui.input]、[Mission 输入][doc:node.ei-bridge.input]

**对话。** Speak Text 向 Environment 发送操作员文本。推理完成后，EOS Speak 将回复发布到 Hear Text。两端均接线时，Workbench 将两个方向合并为同一个对话面板。[文本][doc:node.isos-ui.text]、[上下文][doc:nodes.ei.cognition.context]、[对话输出][doc:node.ei-bridge.output]

**监控。** 相机监控从选定的 EOS 来源接收画面，可选的视角控制发给与之匹配的 MuJoCo 相机控制节点。模型监控经 EI 模型转接接收结果与配套信息。相机和模型面板可独立于对话运行。[相机监控][doc:nodes.isos.ui.monitor]、[模型监控][doc:node.isos-ui.model]、[EI 模型转接][doc:node.ei-system.transfer]

<!-- doc-links:start -->
[doc:node.ei-bridge.input]: <../ei/mission/input_cn.md>
[doc:node.ei-bridge.output]: <../eos/hardware/speech_cn.md>
[doc:node.ei-system.transfer]: <../ei/system/transfer_cn.md>
[doc:node.isos-ui.model]: <ui/model_cn.md>
[doc:node.isos-ui.text]: <ui/text_cn.md>
[doc:node.isos-ui:en]: <../../../../docs/specs/node/isos/ui.md>
[doc:nodes.ei.cognition.context]: <../ei/cognition/context_cn.md>
[doc:nodes.isos.ui.input]: <ui/button_cn.md>
[doc:nodes.isos.ui.monitor]: <ui/monitor_cn.md>
[doc:system.overview]: <../../../architecture_cn.md>
<!-- doc-links:end -->
