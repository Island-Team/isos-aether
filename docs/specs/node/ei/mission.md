# EI Mission

<a id="ei-mission-nodes"></a>

[中文][doc:nodes.ei.mission:zh] | [System architecture][doc:system.overview] > EI Mission

Mission pursues the goal in the deployment's live `config/mission.md`. An empty file lets the model choose useful work from the current context. A launched Mission graph can act on its first fresh EOS observation after Memory is ready. Workbench Chat can supply a new instruction for a later turn.

| Level | Role |
| --- | --- |
| Mission | A continuing Markdown goal maintained by Memory. |
| Plan | An ordered collection of tasks. The first task is current. |
| Step | One complete batch of actions for distinct hardware targets on the selected Dispatcher. |
| Action | One typed command derived from a callable in the applied robot profile. |

[Environment][doc:nodes.ei.cognition.context] builds each model request from Memory, EOS pool observations and the applied hardware reference. [Mission][doc:node.ei-mission.decision] runs the model's Python cell and publishes proposed edits, outputs and errors. [Plan][doc:node.ei-mission.queue] applies the edits and releases the next step. [Execute][doc:nodes.ei.bridge.command] validates the step against the applied profile and current observations, then submits it to [EOS Dispatcher][doc:nodes.eos.dispatcher].

Main-plane nodes publish current records. [System Transfer Pin][doc:node.ei-system.transfer] forwards them to [Memory][doc:node.ei-mission.memory], which journals them and supplies context for later turns. Plan and Execute coordinate one active step through its result. The next model turn can respond to a rejected edit, Python error or execution outcome.

<!-- doc-links:start -->
[doc:node.ei-mission.decision]: <mission/decision.md>
[doc:node.ei-mission.memory]: <mission/memory.md>
[doc:node.ei-mission.queue]: <mission/queue.md>
[doc:node.ei-system.transfer]: <system/transfer.md>
[doc:nodes.ei.bridge.command]: <mission/command.md>
[doc:nodes.ei.cognition.context]: <cognition/context.md>
[doc:nodes.ei.mission:zh]: <../../../../docs_cn/specs/node/ei/mission_cn.md>
[doc:nodes.eos.dispatcher]: <../eos/dispatcher/parts.md#doc-nodes-eos-dispatcher>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
