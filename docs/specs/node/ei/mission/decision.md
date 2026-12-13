# Mission decision nodes

[中文][doc:node.ei-mission.decision:zh] | [Select pending missions by priority][doc:nodes.ei.mission] > Mission decision nodes

**Node declarations** [`planner`](../../../../../ei/node/mission/decision/planner.py)

Mission records model replies for subsequent requests. The built-in planner becomes selectable only with verified model-package wiring.

## ei.mission.decision.system2@v0.2

[System 2](../../../../../ei/node/mission/decision/system2.py) accepts completed replies from one model for the current Run and revision. It skips idle observations. Each JSON text on `state` contains one `history` entry with the request ID and up to 512 characters of the reply. `current_commands` contains the proposed actions or an empty list for a plain reply. If the text exceeds 16,384 characters, actions reduce to their control IDs. [Bridge Execute][doc:nodes.ei.bridge.command] independently checks and submits commands. Stop closes input.

<!-- ei-node:ei.mission.decision.system2@v0.2:ports:start -->

| Direction | Port | Data type | Class | Carrier / delivery | Cardinality / required |
| --- | --- | --- | --- | --- | --- |
| Input | `result` | `model_result@v0.2` | event | `in_process` / `event` | one / true |
| Output | `state` | `text_message@v0.1` | event | `in_process` / `event` | many / false |

<!-- ei-node:ei.mission.decision.system2@v0.2:ports:end -->

<!-- ei-node:ei.mission.decision.system2@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.mission.decision.system2@v0.2:settings:end -->

## ei.mission.decision.history@v0.2

Connect System 2’s `state` output to the `state` input on [History](../../../../../ei/node/mission/decision/history.py). History skips request IDs still in memory and retains the latest eight replies by default. Only the latest reply supplies `current_commands`. History drops older entries from the published text first to fit the limit.

At startup, EI follows the authored inputs back to [Environment][doc:nodes.ei.cognition.context] to resolve the shared Run store (`system2_state_v1`). A missing or ambiguous upstream path prevents startup. History writes the full message to that store and publishes it on `state` for inspection. Stop clears local history.

<!-- ei-node:ei.mission.decision.history@v0.2:ports:start -->

| Direction | Port | Data type | Class | Carrier / delivery | Cardinality / required |
| --- | --- | --- | --- | --- | --- |
| Input | `state` | `text_message@v0.1` | event | `in_process` / `event` | one / true |
| Output | `state` | `text_message@v0.1` | event | `in_process` / `event` | many / false |

<!-- ei-node:ei.mission.decision.history@v0.2:ports:end -->

<!-- ei-node:ei.mission.decision.history@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `retained_results` | integer | `8` | false | 1..16 |

<!-- ei-node:ei.mission.decision.history@v0.2:settings:end -->

<a id="mission_decision"></a><a id="mission_decision--cognition--decision"></a><a id="mission--decision"></a><a id="mission_decision--planner"></a><a id="planner"></a><a id="mission_decision--eimissiondecisionplannerv02"></a><a id="eimissiondecisionplannerv02"></a><a id="doc-nodes-ei-mission-eimissiondecisionplannerv02"></a>

## ei.mission.decision.planner@v0.2

**Availability:** Graph selection rejects `missing_model_package`; verified model-package wiring is unavailable. Direct invocation without a model abstains with `missing_model` and produces no movement.

**Ports:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `selected` | `selected_mission@v0.2` | `in_process` / `event` | optional; `one` |
| Input | `snapshot` | `context_snapshot@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `proposal` | `primitive_proposal@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `plan_state` | `plan_state@v0.2` | `in_process` / `event` | optional; `one` |

Brief schema: `context_snapshot@v0.2`, `primitive_proposal@v0.2`, `selected_mission@v0.2` currently require a JSON object only, `json_v1` / `application/json`, at most 65,536 bytes.

Stop closes input. Direct-call validation belongs to the [SDK][doc:sdk.ei.worker.direct-stage-calls].

## Configuration reference

**`ei.mission.decision.planner@v0.2`**

<!-- ei-node:ei.mission.decision.planner@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.mission.decision.planner@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-mission.decision:zh]: <../../../../../docs_cn/specs/node/ei/mission/decision_cn.md>
[doc:nodes.ei.bridge.command]: <../bridge/command.md>
[doc:nodes.ei.cognition.context]: <../cognition/context.md>
[doc:nodes.ei.mission]: <../mission.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
