# EI 认知节点

[English][doc:node.ei-cognition:en] | [系统架构][doc:system.overview] > EI 认知节点

EI 认知层将操作员目标与机器人观测组合，并进行模型推理。上下文组和模型组构成请求链路。对话输出与监控分别消费结果。

```mermaid
flowchart LR
    EOS[EOS 快照和图像] --> Observations
    Observations --> Environment
    Goal[操作员文本] --> Environment
    Environment --> Llama
    Llama -->|speech| Speak[EOS Speak]
    Llama --> Transfer[模型转接]
    Llama --> Mission
```

在 `demo-mujoco` 中，Observations 将机器人快照和可选图像交给 Environment。Environment 将其与排队的操作员文本组合，并向 Llama 发送任务请求。在显式上下文链路中，Part 分别生成各部件的状态片段，Compiler 在收到触发后将片段与目标组装为请求。[上下文][doc:nodes.ei.cognition.context]

Llama 向 EOS Speak 发布文本，为模型转接发布结果及配套信息，并在回复包含符合条件的计划时向 Mission Execute 发布决策。Mission 也可记录已完成的回复。需要通过独立节点分发结果和决策的图可使用 Parse。[模型][doc:nodes.ei.cognition.model]、[对话输出][doc:node.ei-bridge.output]、[模型转接][doc:node.ei-system.transfer]、[Mission][doc:nodes.ei.mission]

机械臂状态输入将观测转发给 EI 机械臂监控节点供检查。策略和预测是可通过库直接调用的独立节点组。[机械臂观测输入][doc:node.ei-cognition.input]、[监控][doc:node.ei-bridge.monitor]、[策略][doc:node.ei-cognition.policy]、[世界][doc:node.ei-cognition.world]

<!-- doc-links:start -->
[doc:node.ei-bridge.monitor]: <cognition/monitor_cn.md>
[doc:node.ei-bridge.output]: <../eos/hardware/speech_cn.md>
[doc:node.ei-cognition.input]: <cognition/input_cn.md>
[doc:node.ei-cognition.policy]: <cognition/policy_cn.md>
[doc:node.ei-cognition.world]: <cognition/world_cn.md>
[doc:node.ei-cognition:en]: <../../../../docs/specs/node/ei/cognition.md>
[doc:node.ei-system.transfer]: <system/transfer_cn.md>
[doc:nodes.ei.cognition.context]: <cognition/context_cn.md>
[doc:nodes.ei.cognition.model]: <cognition/model_cn.md>
[doc:nodes.ei.mission]: <mission_cn.md>
[doc:system.overview]: <../../../architecture_cn.md>
<!-- doc-links:end -->
