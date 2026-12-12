# EI cognition nodes

[中文][doc:node.ei-cognition:zh] | [System architecture][doc:system.overview] > EI cognition nodes

Cognition nodes turn goals and robot observations into model requests and inference results. Context nodes assemble the request, and model nodes run inference.

**[Context][doc:nodes.ei.cognition.context].** Assemble inference requests from robot state and goals.

**[Models][doc:nodes.ei.cognition.model].** Run inference and retain results for readers.

**[Direct-call policies][doc:node.ei-cognition.policy]**.

**[Direct-call prediction][doc:node.ei-cognition.world]**.

<!-- doc-links:start -->
[doc:node.ei-cognition.policy]: <cognition/policy.md>
[doc:node.ei-cognition.world]: <cognition/world.md>
[doc:node.ei-cognition:zh]: <../../../../docs_cn/specs/node/ei/cognition_cn.md>
[doc:nodes.ei.cognition.context]: <cognition/context.md>
[doc:nodes.ei.cognition.model]: <cognition/model.md>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
