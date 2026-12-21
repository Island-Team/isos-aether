# Plan

<a id="mission_queue"></a><a id="mission_queue--cognition--missions"></a><a id="mission--queue"></a><a id="mission_queue--queue"></a><a id="queue"></a><a id="mission_queue--eimissionqueuepriorityv02"></a><a id="eimissionqueuepriorityv02"></a>

[中文][doc:node.ei-mission.queue:zh] | [EI Mission][doc:nodes.ei.mission] > Plan | [Declaration](../../../../../ei/node/mission/plan/plan.py)

`ei.mission.plan.plan@v0.2` applies ordered edits from a successful Python cell and selects the next pending step of the current task.

| Port | Direction | Datatype | Use |
| --- | --- | --- | --- |
| `cell` | Input, one source | `mission_event@v0.1` | Accept the Mission cell result. |
| `execution` | Action binding, one source | `mission_event@v0.1` | Select Execute's `result` port. Plan submits a step and reads its result through the same action. |
| `current` | Output | `mission_event@v0.1` | Send the current tasks and steps, cell outputs, proposed mission replacements and completed task results to Memory. |

**Skill lookup.** For a [skill request][doc:node.ei-mission.decision], Plan forwards the cell’s `skill_requests`, request ID and order ID to Memory without changing tasks, publishing a Plan resume or dispatching pending steps.

Steps retain insertion order. Setting a task moves it to the front of the list and makes it current. Replacement and removal apply to pending steps. A task can finish after pending steps have run or have been removed. When an edit batch is invalid, the current task list remains intact and the error is routed to Memory. A mission replacement travels with the digest seen by the cell for Memory to check.

Plan sends accepted edits alongside the Python cell result and includes explicit task and step order in each snapshot. A task has a stable instance ID until it finishes. Plan sends the requested actions before submitting the step, so Memory can show the request and correlate any later receipt by dispatch ID.

When an action is connected, Plan submits one step at a time. A cell tied to an operator order can dispatch only the current task owned by that order. Opening a task or editing one of its steps assigns its order identity. Finishing it may expose an older task, whose pending steps remain queued until an eligible turn. The settlement timer updates the current step from its terminal result before publishing the resume identity. The model sees the result before Plan releases another step. Stop ends this Run's Plan and fences work in flight. [Plan design][doc:design.ei.mission.missions]

## Settings

**`ei.mission.plan.plan@v0.2`**

<!-- ei-node:ei.mission.plan.plan@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.mission.plan.plan@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:design.ei.mission.missions]: <../../../core/ei/mission-queue.md>
[doc:node.ei-mission.decision]: <decision.md>
[doc:node.ei-mission.queue:zh]: <../../../../../docs_cn/specs/node/ei/mission/queue_cn.md>
[doc:nodes.ei.mission]: <../mission.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
