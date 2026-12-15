# Decision

[中文][doc:node.ei-mission.decision:zh] | [EI Mission][doc:nodes.ei.mission] | [`planner`](../../../../../ei/node/mission/decision/planner.py), [System 2](../../../../../ei/node/mission/decision/system2.py), [History](../../../../../ei/node/mission/decision/history.py)

Mission System 2 and History retain completed model replies for later requests. The built-in planner declares a future model-backed planning path and requires verified model-package wiring.

<a id="mission_decision"></a><a id="mission_decision--cognition--decision"></a><a id="mission--decision"></a><a id="mission_decision--planner"></a><a id="planner"></a><a id="mission_decision--eimissiondecisionplannerv02"></a><a id="eimissiondecisionplannerv02"></a><a id="doc-nodes-ei-mission-eimissiondecisionplannerv02"></a>

## Ports

The nodes declare in-process events. Connect System 2’s state output to History. Planner ports describe a gated interface.

**`result`** on `system2`, input, required connection, `model_result@v0.2`\
Receives completed replies for the current run.

**`state`** on `history`, input, required connection, `text_message@v0.1`\
Receives System 2’s attributed state.

**`selected`** on `planner`, input, optional connection, `selected_mission@v0.2`\
Declares the selected mission from the queue.

**`snapshot`** on `planner`, input, optional connection, `context_snapshot@v0.2`\
Declares the context supplied by a builder.

**`state`** on `system2`, output, optional connection, `text_message@v0.1`\
Publishes a JSON-encoded history entry and proposed commands in the text field.

**`state`** on `history`, output, optional connection, `text_message@v0.1`\
Publishes retained history and the latest current commands for inspection.

**`proposal`** on `planner`, output, optional connection, `primitive_proposal@v0.2`\
Declares the typed primitive proposal.

**`plan_state`** on `planner`, output, optional connection, `plan_state@v0.2`\
Declares a plan status update.

## Types

The linked contracts own JSON serialization. The examples use protobuf text notation for the corresponding fields.

**`result`** on `system2`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "Ready."
finish_reason: "stop"
```

**`state`** on `history`, `text_message@v0.1`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
message_id: "request-1"
source_id: "ei/mission/decision/system2"
source_time: "2026-12-15T09:00:00+08:00"
sequence: 1
text: "{\"history\":[{\"request_id\":\"request-1\",\"message\":\"Ready.\"}],\"current_commands\":[]}"
```

**`selected`** on `planner`, `selected_mission@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
mission_id: "mission-1"
text: "Observe the workspace."
priority: 0
```

**`snapshot`** on `planner`, `context_snapshot@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
context_id: "request-1"
```

**`state`** on `system2`, `text_message@v0.1`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
message_id: "request-1"
source_id: "ei/mission/decision/system2"
source_time: "2026-12-15T09:00:00+08:00"
sequence: 1
text: "{\"history\":[{\"request_id\":\"request-1\",\"message\":\"Ready.\"}],\"current_commands\":[]}"
```

**`state`** on `history`, `text_message@v0.1`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
message_id: "request-1"
source_id: "ei/mission/decision/system2"
source_time: "2026-12-15T09:00:00+08:00"
sequence: 1
text: "{\"history\":[{\"request_id\":\"request-1\",\"message\":\"Ready.\"}],\"current_commands\":[]}"
```

**`proposal`** on `planner`, `primitive_proposal@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
backend: "mock"
device: "arm"
primitive: "observe"
version: "1"
target_id: "arm"
arguments {

}
expires_at: "2026-12-15T09:00:01+08:00"
```

**`plan_state`** on `planner`, `plan_state@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
state: "abstained"
```

## Limits and safety

### ei.mission.decision.system2@v0.2

[System 2](../../../../../ei/node/mission/decision/system2.py) accepts completed replies from one model for the current Run and revision. It skips idle observations. Each JSON text on `state` contains one `history` entry with the request ID and up to 512 characters of the reply. `current_commands` contains the proposed actions or an empty list for a plain reply. If the text exceeds 16,384 characters, actions reduce to their control IDs. [Bridge Execute][doc:nodes.ei.bridge.command] independently checks and submits commands. Stop closes input.

### ei.mission.decision.history@v0.2

Connect System 2’s `state` output to the `state` input on [History](../../../../../ei/node/mission/decision/history.py). History skips request IDs still in memory and retains the latest eight replies by default. Only the latest reply supplies `current_commands`. History drops older entries from the published text first to fit the limit.

At startup, EI follows the authored inputs back to [Environment][doc:nodes.ei.cognition.context] to resolve the shared Run store (`system2_state_v1`). A missing or ambiguous upstream path prevents startup. History writes the full message to that store and publishes it on `state` for inspection. Stop clears local history.

### ei.mission.decision.planner@v0.2

**Availability:** Graph selection rejects `missing_model_package`; verified model-package wiring is unavailable. Direct invocation without a model abstains with `missing_model` and produces no movement.

Brief schema: `context_snapshot@v0.2`, `primitive_proposal@v0.2`, `selected_mission@v0.2` currently require a JSON object only, `json_v1` / `application/json`, at most 65,536 bytes.

Stop closes input. Direct-call validation belongs to the [SDK][doc:sdk.ei.worker.direct-stage-calls].

### Settings

**`ei.mission.decision.system2@v0.2`**

<!-- ei-node:ei.mission.decision.system2@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.mission.decision.system2@v0.2:settings:end -->

**`ei.mission.decision.history@v0.2`**

<!-- ei-node:ei.mission.decision.history@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `retained_results` | integer | `8` | false | 1..16 |

<!-- ei-node:ei.mission.decision.history@v0.2:settings:end -->

**`ei.mission.decision.planner@v0.2`**

<!-- ei-node:ei.mission.decision.planner@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.mission.decision.planner@v0.2:settings:end -->

## Links and verification

Check owner call admission and validation against the [EI direct-call SDK][doc:sdk.ei.worker.direct-stage-calls].

<!-- doc-links:start -->
[doc:node.ei-mission.decision:zh]: <../../../../../docs_cn/specs/node/ei/mission/decision_cn.md>
[doc:nodes.ei.bridge.command]: <command.md>
[doc:nodes.ei.cognition.context]: <../cognition/context.md>
[doc:nodes.ei.mission]: <../mission.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker.md#doc-sdk-ei-worker-direct-stage-calls>
[doc:types.cognition]: <../../../../api/type/cognition.md>
<!-- doc-links:end -->
