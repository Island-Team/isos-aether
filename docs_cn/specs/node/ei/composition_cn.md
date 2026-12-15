<a id="ei-bridge-节点"></a>

# 接收与转发 EI 观测和事件

[English][doc:nodes.ei.bridge:en] | [系统架构][doc:system.overview] > 接收与转发 EI 观测和事件

EI 通过认知、Mission 和 System 中相互配合的节点交换观测、事件和结果。

## 节点如何协作

**从 EOS 到 EI。** 机械臂观测输入将类型化样本交给机械臂监控节点。网关传递显式提供的 EOS 发现、操作和健康记录。健康监控节点单独显示所有者提供的健康信息。[机械臂观测输入][doc:node.ei-cognition.input]、[网关][doc:node.ei-bridge.link]、[监控][doc:node.ei-bridge.monitor]

**从 Workbench 到 EOS。** 按钮事件经 Mission Trigger 进入 EI。Trigger 将获准的激活事件发给 EOS 演示技能，由 Dispatcher 准入后续执行器命令。[Mission 输入][doc:node.ei-bridge.input]、[EOS 入口][doc:node.eos-interface.ingress]

**从 EI 到 Workbench。** EI 模型提取完成回复中的文本并送给 EOS Speak，由其发布给 Workbench。模型转接从同一个模型接收结果与配套信息，并将两者提供给 Workbench 检查。[对话输出][doc:node.ei-bridge.output]、[模型转接][doc:node.ei-system.transfer]

<!-- doc-links:start -->
[doc:node.ei-bridge.input]: <mission/input_cn.md>
[doc:node.ei-bridge.link]: <cognition/link_cn.md>
[doc:node.ei-bridge.monitor]: <cognition/monitor_cn.md>
[doc:node.ei-bridge.output]: <../eos/hardware/speech_cn.md>
[doc:node.ei-cognition.input]: <cognition/input_cn.md>
[doc:node.ei-system.transfer]: <system/transfer_cn.md>
[doc:node.eos-interface.ingress]: <../eos/interface/ingress_cn.md>
[doc:nodes.ei.bridge:en]: <../../../../docs/specs/node/ei/composition.md>
[doc:system.overview]: <../../../architecture_cn.md>
<!-- doc-links:end -->
