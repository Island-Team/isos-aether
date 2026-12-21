# Mission decision

<a id="mission_decision"></a><a id="mission_decision--cognition--decision"></a><a id="mission--decision"></a><a id="mission_decision--planner"></a><a id="planner"></a><a id="mission_decision--eimissiondecisionplannerv02"></a><a id="eimissiondecisionplannerv02"></a><a id="doc-nodes-ei-mission-eimissiondecisionplannerv02"></a>

[中文][doc:node.ei-mission.decision:zh] | [EI Mission][doc:nodes.ei.mission] > Mission decision | [Declaration](../../../../../ei/node/mission/decision/mission.py)

`ei.mission.decision.mission@v0.2` evaluates one Python source reply for the current turn. The reply comes from a configured model and runs under the [Mission Python execution contract][doc:design.ei.mission.decision].

| Port | Direction | Datatype | Use |
| --- | --- | --- | --- |
| `turn` | Input, one source | `mission_event@v0.1` | Receive Environment's request identity and bounded context. |
| `result` | Input, one source | `model_result@v0.2` | Receive the terminal model result for that Run, revision and request. |
| `cell` | Output | `mission_event@v0.1` | Send proposed edits, ordered output values and any error to Plan. |
| `skill_request` | Output | `mission_event@v0.1` | Send a lookup cell directly to [Skill][doc:node.ei-mission.memory], bypassing Plan. |

**Skill calls.** When Environment enables lookup for the current order, issue a separate Python cell before task edits. `search_skills(query)` accepts 1–512 characters with nonblank text. `list_skills()` requests the catalog. `load_skill(name)` and `unload_skill(name)` accept exact registered names. Calls return None and the next model request carries the result. Use 1–16 calls per cell. The last search or list sets the candidates. Repeating a load or unload is harmless. Unknown names, mixed plan edits or excess active size reject the whole batch. Display outputs in lookup cells are discarded. The worker receives no catalog files. See [Skill limits][doc:node.ei-mission.memory].

Mission uses the `mission_python_v1` and `applied_robot_profile_v1` owner dependencies. The selected applied profile supplies generated control callable names. The runtime waits for a terminal result matching the current `turn` and ignores unrelated results. Incomplete inference produces an error result with an empty edit list.

`set_task(id, text)` opens or updates a task, makes it current, and returns its ID. Calling it by itself adds zero steps and issues zero actions. When a new order lacks a required reading, register the full order and wait. If an existing task is waiting and has no edits, return `pass`.

To propose an action once the required readings are current, call `append_step(task_id, step_id, *actions)` with a new step ID. Use the ID returned by `set_task` for a newly registered task or the ID already in the plan for an existing task. Pass the value returned by each generated control constructor as a positional action argument.

Use `replace_step(task_id, step_id, *actions)` or `remove_step(task_id, step_id)` to revise a pending step. After evidence confirms the ordered effects and delivery of any requested report, use `finish_task(task_id, result)` on a turn with zero actions. `replace_mission(markdown)` asks [Memory][doc:node.ei-mission.memory] to replace the exact live file for the version seen by the model.

Use `append_step(task_id, step_id, speak("Hello"))` for a spoken reply. Give speech its own step and connect Execute’s `speech` output to EOS Speak. `display` and `print` record cell findings in Memory.

A cell can keep the plan unchanged and return several output values.

```python
def main():
    display(context["plan"])
    print("Reviewed the current plan.")
    return {"reviewed": True}
```

Syntax and runtime exceptions return a bounded diagnostic with a source line when available. Outputs already produced remain available and the cell's proposed edits are discarded. Stop cancels the process and fences output.

## Settings

**`ei.mission.decision.mission@v0.2`**

<!-- ei-node:ei.mission.decision.mission@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `python_timeout_seconds` | number | `5` | false | 0.1..30 |
| `stop_timeout_seconds` | number | `3` | false | 0.5..30 |

<!-- ei-node:ei.mission.decision.mission@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:design.ei.mission.decision]: <../../../core/ei/decision.md>
[doc:node.ei-mission.decision:zh]: <../../../../../docs_cn/specs/node/ei/mission/decision_cn.md>
[doc:node.ei-mission.memory]: <memory.md>
[doc:nodes.ei.mission]: <../mission.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
