# EI 认知节点

[English][doc:node.ei-cognition:en] | [系统架构][doc:system.overview] > EI 认知节点

Cognition 节点将目标和机器人观测转为模型请求和推理结果。上下文节点组织请求，模型节点执行推理。

**[上下文][doc:nodes.ei.cognition.context]。** 根据机器人状态和目标组装推理请求。

**[模型][doc:nodes.ei.cognition.model]。** 执行推理并保留结果供读取。

**[直接调用策略][doc:node.ei-cognition.policy]**。

**[直接调用预测器][doc:node.ei-cognition.world]**。

<!-- doc-links:start -->
[doc:node.ei-cognition.policy]: <cognition/policy_cn.md>
[doc:node.ei-cognition.world]: <cognition/world_cn.md>
[doc:node.ei-cognition:en]: <../../../../docs/specs/node/ei/cognition.md>
[doc:nodes.ei.cognition.context]: <cognition/context_cn.md>
[doc:nodes.ei.cognition.model]: <cognition/model_cn.md>
[doc:system.overview]: <../../../architecture_cn.md>
<!-- doc-links:end -->
