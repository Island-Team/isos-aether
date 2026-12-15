# Queue

[中文][doc:node.ei-mission.queue:zh] | [EI Mission][doc:nodes.ei.mission] | [`priority`](../../../../../ei/node/mission/queue/priority.py)

The built-in `ei.mission.queue.priority@v0.2` selects pending missions by priority, using insertion order to break ties. The demo leaves its optional connections unwired at `ei/mission/queue/pending`.

<a id="mission_queue"></a><a id="mission_queue--cognition--missions"></a><a id="mission--queue"></a><a id="mission_queue--queue"></a><a id="queue"></a><a id="mission_queue--eimissionqueuepriorityv02"></a><a id="eimissionqueuepriorityv02"></a>

## Ports

The queue stays idle until it accepts an intent. Its ports use in-process events. The planner route remains subject to planner availability.

**`intent`**, input, owner-injected, `mission_intent@v0.2`\
Adds a pending mission to the local queue.

**`result`**, input, optional connection, `operation_result@v0.2`\
Reports a terminal result for a pending mission.

**`selected`**, output, optional connection, `selected_mission@v0.2`\
Publishes the selected mission after admission or reselection.

**`lifecycle`**, output, optional connection, `mission_lifecycle@v0.2`\
Publishes the accepted terminal operation result.

## Types

The linked contracts own JSON serialization. The examples use protobuf text notation for the corresponding fields.

**`intent`**, `mission_intent@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
mission_id: "mission-1"
text: "Observe the workspace."
priority: 0
```

**`result`**, `operation_result@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
mission_id: "mission-1"
state: "completed"
```

**`selected`**, `selected_mission@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
mission_id: "mission-1"
text: "Observe the workspace."
priority: 0
```

**`lifecycle`**, `mission_lifecycle@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
mission_id: "mission-1"
state: "completed"
```

## Limits and safety

Stop clears pending missions and the current selection, and closes input.

**`intent`**. The queue holds up to eight missions. It rejects duplicate IDs, IDs outside 1–128 characters, text outside 1–4,096 characters, and non-integer priorities or priorities outside −100 to 100. Priority defaults to 0.

**`result`**. The mission must be pending. Accepted terminal states are `completed`, `failed`, and `cancelled`.

**`selected`**. An empty queue produces no selection.

**`lifecycle`**. A rejected result produces no lifecycle event.

### Settings

**`ei.mission.queue.priority@v0.2`**

<!-- ei-node:ei.mission.queue.priority@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.mission.queue.priority@v0.2:settings:end -->

## Links and verification

Check owner call admission and validation against the [EI direct-call SDK][doc:sdk.ei.worker.direct-stage-calls].

<!-- doc-links:start -->
[doc:node.ei-mission.queue:zh]: <../../../../../docs_cn/specs/node/ei/mission/queue_cn.md>
[doc:nodes.ei.mission]: <../mission.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
