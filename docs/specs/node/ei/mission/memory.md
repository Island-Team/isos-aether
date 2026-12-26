# Memory

<a id="direct-memory"></a><a id="direct-call-memory"></a><a id="doc-sdk-ei-library-direct-call-memory"></a><a id="memory-memory-reference-payload-and-behavior"></a><a id="memory-reference-payload-and-behavior"></a><a id="memory-memoryreferencev02-schema"></a><a id="memory_referencev02-schema"></a><a id="memory-invocation-carrier-and-timing"></a><a id="invocation-carrier-and-timing-2"></a>

[中文][doc:node.ei-mission.memory:zh] | [EI Mission][doc:nodes.ei.mission] > Memory | [Declaration](../../../../../ei/node/mission/memory/history.py)

`ei.mission.memory.history@v0.2` builds persistent history from current records. Connect the Environment, Plan and Execute `current` outputs to Memory's `current` input, and connect Memory's `context` output to Environment's queued `memory` feedback input. Both connections use `mission_event@v0.1` over in-process events.

Memory reads the operator's exact UTF-8 Mission document and journals selected Context records, Plan states, Python results and errors, and execution outcomes. It records image references without frame bytes. Completed task records are compressed and have a summary for context recall. The current Plan and resume information are Run-local. Memory starts a new Run with the durable goal and recent history.

Memory sends Environment the most recent operator order and a concise execution history for the model. The history groups repeated errors, keeps one result per dispatched step, and retains task outcomes and concise Python findings. Dispatcher delivery and verified effects appear separately. Environment combines this history with the current state for each request, and the full journal remains available for inspection.

For a `mission_replace` record, Memory checks the expected digest and atomically replaces the complete Markdown document. A conflicting operator edit is preserved and an error enters history. Memory records the exact Markdown at startup and when it observes a changed file, including edits made directly by an operator. The owner supplies the live `config/mission.md` and deployment-scoped data location through `mission_memory_v1`. Stop closes the journal.

[Persistent history design][doc:design.ei.mission.memory] · [Reusable memory libraries][doc:sdk.ei.library.memory-stores-recall]

## Skill

[`ei.mission.memory.skill@v0.2`](../../../../../ei/node/mission/memory/skill.py) serves one Environment and its Decision. The node checks its feedback loop and obtains its Mission file location through the [SDK topology and resource paths][doc:sdk.ei.authoring.graph-connections-and-execution-settings]. Skill reads the adjacent [skills directory][doc:sdk.ei.library.memory-stores-recall] once. A missing or empty directory returns empty context with tools disabled. Invalid catalogs fail Start. Stop releases the snapshot and pending identity.

Connect all three in-process event links. Each uses `mission_event@v0.1` with a distinct EI port contract at version 1.

| Link | Contract | Kind and data |
| --- | --- | --- |
| Environment.skill_query → Skill.query | `skill-query` | `context` with string `operator_order_id`, `request_id` and `text`. A null order ID clears state without a reply. |
| Decision.skill_request → Skill.request | `skill-request` | `cell` with both IDs and an ordered `operations` array of [skill calls][doc:node.ei-mission.decision]. Each object has `op` and the applicable `name` or `query`. |
| Skill.context → Environment.skill_context | `skill-context` | `context` with both IDs, string `next_request_id`, `candidates` and `active` arrays of name and text pairs, string `feedback` and boolean `tools`. |

Queries preserve the request ID. A matched lookup consumes it and issues a new ID for the next snapshot. Stale or duplicate operations cannot advance the loop. Skill never sends operations to Plan or History.

Search returns up to `candidate_limit` entries. Listing considers the full catalog. `metadata_max_bytes` and `context_max_bytes` bound the respective compact UTF-8 JSON arrays. Oversized candidates are skipped with a count. Exceeding the active budget or `max_loaded` rejects the batch. After `max_rounds` consecutive lookup cells, including rejected batches, the reply disables tools until a normal Plan resume or a new order.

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

**`ei.mission.memory.skill@v0.2`**

<!-- ei-node:ei.mission.memory.skill@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `candidate_limit` | integer | `5` | false | 1..32 |
| `max_loaded` | integer | `3` | false | 1..8 |
| `max_rounds` | integer | `3` | false | 1..16 |
| `metadata_max_bytes` | integer | `8192` | false | 1..65536 |
| `context_max_bytes` | integer | `16384` | false | 1..65536 |

<!-- ei-node:ei.mission.memory.skill@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:design.ei.mission.memory]: <../../../core/ei/memory.md>
[doc:node.ei-mission.decision]: <decision.md>
[doc:node.ei-mission.memory:zh]: <../../../../../docs_cn/specs/node/ei/mission/memory_cn.md>
[doc:nodes.ei.mission]: <../mission.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.library.memory-stores-recall]: <../../../core/ei/library.md#doc-sdk-ei-library-memory-stores-recall>
<!-- doc-links:end -->
