# Plan

<a id="mission_queue"></a><a id="mission_queue--cognition--missions"></a><a id="mission--queue"></a><a id="mission_queue--queue"></a><a id="queue"></a><a id="mission_queue--eimissionqueuepriorityv02"></a><a id="eimissionqueuepriorityv02"></a>

[中文][doc:node.ei-mission.queue:zh] | [EI Mission][doc:nodes.ei.mission] > Plan | [Declaration](../../../../../ei/node/mission/plan/plan.py)

`ei.mission.plan.plan@v0.2` applies ordered edits from a successful Python cell and selects the next pending step of the current task.

| Port | Direction | Datatype | Use |
| --- | --- | --- | --- |
| `cell` | Input, one source | `mission_event@v0.1` | Accept the Mission cell result. |
| `execution` | Optional feedback input, one source | `mission_event@v0.1` | Receive Execute's current step result. |
| `next` | Output | `mission_event@v0.1` | Release one step to Execute with its task, step and dispatch IDs. |
| `current` | Output | `mission_event@v0.1` | Send the current tasks and steps, cell outputs, proposed mission replacements and completed task results to System Transfer Pin. |

Steps retain insertion order. Setting a task moves it to the front of the list and makes it current. Replacement and removal apply to pending steps. A task can finish after pending steps have run or have been removed. When an edit batch is invalid, the current task list remains intact and the error is routed to Memory. A mission replacement travels with the digest seen by the cell for Memory to check.

When execution feedback is connected, Plan releases one step at a time. Its settlement timer consumes feedback and updates the current step before publishing the next turn's resume identity. The model sees the result before Plan releases another step. Stop ends this Run's Plan and fences work in flight. [Plan design][doc:design.ei.mission.missions]

## Settings

**`ei.mission.plan.plan@v0.2`**

<!-- ei-node:ei.mission.plan.plan@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.mission.plan.plan@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:design.ei.mission.missions]: <../../../core/ei/mission-queue.md>
[doc:node.ei-mission.queue:zh]: <../../../../../docs_cn/specs/node/ei/mission/queue_cn.md>
[doc:nodes.ei.mission]: <../mission.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
