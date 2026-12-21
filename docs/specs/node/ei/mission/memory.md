# Memory

<a id="direct-memory"></a><a id="direct-call-memory"></a><a id="doc-sdk-ei-library-direct-call-memory"></a><a id="memory-memory-reference-payload-and-behavior"></a><a id="memory-reference-payload-and-behavior"></a><a id="memory-memoryreferencev02-schema"></a><a id="memory_referencev02-schema"></a><a id="memory-invocation-carrier-and-timing"></a><a id="invocation-carrier-and-timing-2"></a>

[中文][doc:node.ei-mission.memory:zh] | [EI Mission][doc:nodes.ei.mission] > Memory | [Declaration](../../../../../ei/node/mission/memory/history.py)

`ei.mission.memory.history@v0.2` builds persistent history from current records. Connect the Environment, Plan and Execute `current` outputs to Memory's `current` input, and connect Memory's `context` output to Environment's queued `memory` feedback input. Both connections use `mission_event@v0.1` over in-process events.

Memory reads the operator's exact UTF-8 Mission document and journals selected Context records, Plan states, Python results and errors, and execution outcomes. It records image references without frame bytes. Completed task records are compressed and have a summary for context recall. The current Plan and resume information are Run-local. Memory starts a new Run with the durable goal and recent history.

Memory sends Environment the most recent operator order and a concise execution history for the model. The history groups repeated errors, keeps one result per dispatched step, and retains task outcomes and concise Python findings. Dispatcher delivery and verified effects appear separately. Environment combines this history with the current state for each request, and the full journal remains available for inspection.

**Transient lookup.** Memory forwards a Plan cell carrying `skill_requests` as a context event with the same request and order IDs. It does not journal this batch or replace the latest Mission context. [Environment][doc:nodes.ei.cognition.context] checks the identities and resolves the requests locally.

For a `mission_replace` record, Memory checks the expected digest and atomically replaces the complete Markdown document. A conflicting operator edit is preserved and an error enters history. Memory records the exact Markdown at startup and when it observes a changed file, including edits made directly by an operator. The owner supplies the live `config/mission.md` and deployment-scoped data location through `mission_memory_v1`. Stop closes the journal.

[Persistent history design][doc:design.ei.mission.memory] · [Reusable memory libraries][doc:sdk.ei.library.memory-stores-recall]

## Settings

**`ei.mission.memory.history@v0.2`**

Memory continues the current history by default. Set `start_fresh` to true to start new model history at each Launch and retain the previous history for inspection. The current Mission document carries over. Set `record_observations` to false to omit observation values and image references from new records while keeping operator inputs and execution history. Set `model_history_bytes` to zero to omit recent journal history from model context. The settings leave committed records accessible to inspection.

<!-- ei-node:ei.mission.memory.history@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `start_fresh` | boolean | `false` | false | — |
| `record_observations` | boolean | `true` | false | — |
| `model_history_bytes` | integer | `262144` | false | 0..262144 |

<!-- ei-node:ei.mission.memory.history@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:design.ei.mission.memory]: <../../../core/ei/memory.md>
[doc:node.ei-mission.memory:zh]: <../../../../../docs_cn/specs/node/ei/mission/memory_cn.md>
[doc:nodes.ei.cognition.context]: <../cognition/context.md>
[doc:nodes.ei.mission]: <../mission.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.library.memory-stores-recall]: <../../../core/ei/library.md#doc-sdk-ei-library-memory-stores-recall>
<!-- doc-links:end -->
