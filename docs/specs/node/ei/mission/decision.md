# Mission decision nodes

[中文][doc:node.ei-mission.decision:zh] | [Select pending missions by priority][doc:nodes.ei.mission] > Mission decision nodes

**Node declarations** [`planner`](../../../../../ei/node/mission/decision/planner.py)

A Mission decision node connects a selected task to a planner. The built-in planner becomes selectable only with verified model-package wiring.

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
[doc:nodes.ei.mission]: <../mission.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
