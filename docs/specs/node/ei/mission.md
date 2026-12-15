<a id="ei-mission-nodes"></a>

# EI Mission

[中文][doc:nodes.ei.mission:zh] | [System architecture][doc:system.overview] > EI Mission

EI Mission tracks operator goals and executes one plan for each admitted goal. Mission is the general-purpose container and stays empty in the current runtime.

| Level | Current role |
| --- | --- |
| Mission | Reserved for general-purpose work organization. |
| Plan | Binds one goal to ordered steps. |
| Step | Admits one or more actions through one Dispatcher. The next step waits for the current outcome. |
| Action | Invokes one admitted robot-part control. Within a step, the hardware-part target sets of any two actions must be disjoint. |

## How the nodes work together

The model returns a complete `robot_task/3` plan. Execute validates it against the goal and frozen snapshot retained by Environment, then sends each complete step batch to EOS Dispatcher. Dispatcher releases the actions to their selected hardware. Execute reads the receipts and by default verifies the step against fresh observations. [Command][doc:nodes.ei.bridge.command], [Dispatcher parts][doc:nodes.eos.dispatcher]

Environment supplies the current plan, current step and a short goal history in later model requests. System 2 and History retain completed model replies. The operator button follows its separate Trigger and EOS demo-skill route. [Context][doc:nodes.ei.cognition.context], [Decision][doc:node.ei-mission.decision], [Input][doc:node.ei-bridge.input], [Demo skill][doc:nodes.eos.skill]

The priority queue selects pending work for the planner. The built-in planner still requires verified model-package wiring. Remember and Recall run as direct calls. [Queue][doc:node.ei-mission.queue], [Memory][doc:node.ei-mission.memory]

<!-- doc-links:start -->
[doc:node.ei-bridge.input]: <system/transfer/trigger.md>
[doc:node.ei-mission.decision]: <mission/decision.md>
[doc:node.ei-mission.memory]: <mission/memory.md>
[doc:node.ei-mission.queue]: <mission/queue.md>
[doc:nodes.ei.bridge.command]: <mission/command.md>
[doc:nodes.ei.cognition.context]: <cognition/context.md>
[doc:nodes.ei.mission:zh]: <../../../../docs_cn/specs/node/ei/mission_cn.md>
[doc:nodes.eos.dispatcher]: <../eos/dispatcher/parts.md#doc-nodes-eos-dispatcher>
[doc:nodes.eos.skill]: <../eos/skill/demo.md#doc-nodes-eos-skill>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
