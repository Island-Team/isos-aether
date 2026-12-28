# EI cognition nodes

[中文][doc:node.ei-cognition:zh] | [System architecture][doc:system.overview] > EI cognition nodes

EI Cognition combines operator goals with robot observations, then runs model inference. The context and model groups form the request path. Speech and monitoring consume results on separate branches.

```mermaid
flowchart LR
    EOS[EOS snapshots and images] --> Observations
    Observations --> Environment
    Goal[Operator text] --> Environment
    Environment --> OpenAI
    Mission -->|speech| Speak[EOS Speak]
    OpenAI --> Transfer[Model transfer]
    OpenAI --> Mission
```

In `demo-mujoco`, Observations supplies Environment with a robot snapshot and an optional image. Environment combines them with queued operator text and sends a task request to OpenAI. In the explicit context path, Part instead renders individual status sections and Compiler assembles them with a goal when triggered. [Context][doc:nodes.ei.cognition.context]

OpenAI publishes its result to [Mission][doc:nodes.ei.mission] and its result and companion info to [Model Transfer][doc:node.ei-system.transfer]. Mission can publish Chat strings to [EOS Speak][doc:node.ei-bridge.output]. The explicit semantic-action path uses [Translator][doc:node.ei-cognition.output]. [Model][doc:nodes.ei.cognition.model]

The arm-status input forwards observations to the EI arm monitor for inspection. Policy and prediction are separate direct-call groups available through the library. [Arm observation input][doc:node.ei-cognition.input], [Monitor][doc:node.ei-bridge.monitor], [Policy][doc:node.ei-cognition.policy], [World][doc:node.ei-cognition.world]

<!-- doc-links:start -->
[doc:node.ei-bridge.monitor]: <cognition/monitor.md>
[doc:node.ei-bridge.output]: <../eos/hardware/speech.md>
[doc:node.ei-cognition.input]: <cognition/input.md>
[doc:node.ei-cognition.output]: <cognition/output.md>
[doc:node.ei-cognition.policy]: <cognition/policy.md>
[doc:node.ei-cognition.world]: <cognition/world.md>
[doc:node.ei-cognition:zh]: <../../../../docs_cn/specs/node/ei/cognition_cn.md>
[doc:node.ei-system.transfer]: <system/transfer.md>
[doc:nodes.ei.cognition.context]: <cognition/context.md>
[doc:nodes.ei.cognition.model]: <cognition/model.md>
[doc:nodes.ei.mission]: <mission.md>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
