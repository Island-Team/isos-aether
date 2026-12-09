# Mission queue nodes

<a id="mission_queue"></a><a id="mission_queue--cognition--missions"></a><a id="mission--queue"></a><a id="mission_queue--queue"></a><a id="queue"></a><a id="mission_queue--eimissionqueuepriorityv02"></a><a id="eimissionqueuepriorityv02"></a>

## ei.mission.queue.priority@v0.2

The queue selects explicit pending work by priority, preserving insertion order for equal priorities. The demo includes this implemented queue at `ei/mission/queue/pending`, with optional ports unconnected. It remains idle until explicit input; it does not orchestrate the context/inference branch.

**Ports:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `intent` | `mission_intent@v0.2` | `in_process` / `event` | optional; `one` |
| Input | `result` | `operation_result@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `selected` | `selected_mission@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `lifecycle` | `mission_lifecycle@v0.2` | `in_process` / `event` | optional; `one` |

Brief schema: `selected_mission@v0.2` currently requires only a JSON object, `json_v1` / `application/json`, at most 65,536 bytes.

Stop clears its local queue and closes input. Direct-call inputs and validation belong to the [SDK][doc:sdk.ei.worker.direct-stage-calls].

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Select pending missions by priority][doc:nodes.ei.mission]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/ei/mission</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Mission decision nodes](decision.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.ei.mission]: <../mission.md>
[doc:project]: <../../../../../README.md>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
