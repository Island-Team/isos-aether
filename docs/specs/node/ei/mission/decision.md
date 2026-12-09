# Mission decision nodes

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

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Select pending missions by priority][doc:nodes.ei.mission]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/ei/mission</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Mission queue nodes](queue.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.ei.mission]: <../mission.md>
[doc:project]: <../../../../../README.md>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
