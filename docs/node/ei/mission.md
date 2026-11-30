# EI Mission nodes

<a id="mission_queue"></a><a id="mission_queue--cognition--missions"></a><a id="mission--queue"></a>

## Mission / queue

<a id="mission_queue--queue"></a><a id="queue"></a><a id="mission_queue--eimissionqueuepriorityv02"></a><a id="eimissionqueuepriorityv02"></a>

### ei.mission.queue.priority@v0.2

The demo includes this implemented queue at `ei/mission/queue/pending`, with optional ports unconnected. It remains idle until explicit input; it does not orchestrate the context/inference branch.

**Ports and defaults:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `intent` | `mission_intent@v0.2` | `in_process` / `event` | optional; `one` |
| Input | `result` | `operation_result@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `selected` | `selected_mission@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `lifecycle` | `mission_lifecycle@v0.2` | `in_process` / `event` | optional; `one` |

Brief schema: `selected_mission@v0.2` currently require a JSON object only, `json_v1` / `application/json`, at most 65,536 bytes.

The queue selects explicit pending work by priority, preserving insertion order for equal priorities. Stop clears its local queue and closes input. Direct-call inputs and validation belong to the [SDK][doc:sdk.ei.worker.direct-stage-calls].

<a id="mission_decision"></a><a id="mission_decision--cognition--decision"></a><a id="mission--decision"></a>

## Mission / decision

<a id="mission_decision--planner"></a><a id="planner"></a><a id="mission_decision--eimissiondecisionplannerv02"></a><a id="eimissiondecisionplannerv02"></a><a id="doc-nodes-ei-mission-eimissiondecisionplannerv02"></a>

### ei.mission.decision.planner@v0.2

**Ports and defaults:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `selected` | `selected_mission@v0.2` | `in_process` / `event` | optional; `one` |
| Input | `snapshot` | `context_snapshot@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `proposal` | `primitive_proposal@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `plan_state` | `plan_state@v0.2` | `in_process` / `event` | optional; `one` |

Brief schema: `context_snapshot@v0.2`, `primitive_proposal@v0.2`, `selected_mission@v0.2` currently require a JSON object only, `json_v1` / `application/json`, at most 65,536 bytes.

**Availability:** Graph selection rejects missing_model_package; verified model-package wiring is unavailable. Direct invocation without a model abstains with missing_model and produces no movement. Stop closes input. Direct-call validation belongs to the [SDK][doc:sdk.ei.worker.direct-stage-calls].

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [EI built-in nodes][doc:nodes.ei]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: node/ei</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [EI built-in nodes](README.md)
  - [EI Bridge nodes](bridge.md)
- Subfolders:
  - [bridge/](bridge/)
  - [cognition/](cognition/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.ei]: <README.md>
[doc:project]: <../../../README.md>
[doc:sdk.ei.worker.direct-stage-calls]: <../../api/sdk/ei/worker.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
