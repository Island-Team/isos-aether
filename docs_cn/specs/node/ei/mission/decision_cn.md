# Mission 决策

<a id="mission_decision_cn"></a><a id="mission_decision_cn--cognition--decision"></a><a id="mission--decision"></a><a id="mission_decision_cn--planner"></a><a id="planner"></a><a id="mission_decision_cn--eimissiondecisionplannerv02"></a><a id="eimissiondecisionplannerv02"></a><a id="doc-nodes-ei-mission-eimissiondecisionplannerv02"></a>

[English][doc:node.ei-mission.decision:en] | [EI Mission][doc:nodes.ei.mission] > Mission 决策 | [声明](../../../../../ei/node/mission/decision/mission.py)

`ei.mission.decision.mission@v0.2` 对当前轮次求值一份 Python 源码回复。回复来自配置的模型，并遵循 [Mission Python 执行契约][doc:design.ei.mission.decision]。

| 端口 | 方向 | 数据类型 | 用途 |
| --- | --- | --- | --- |
| `turn` | 输入，单一来源 | `mission_event@v0.1` | 接收 Environment 提供的请求标识和有大小预算的上下文。 |
| `result` | 输入，单一来源 | `model_result@v0.2` | 接收匹配 Run、修订和请求的模型终态结果。 |
| `cell` | 输出 | `mission_event@v0.1` | 向 Plan 发送拟议编辑、有序输出值和错误。 |
| `speech` | 输出，Unix 套接字 | `text_message@v0.1` | 将 Chat 轮次的字符串输出拼接后发送到所选 EOS Speak 输入，遵守载荷预算。 |

Mission 声明 `mission_python_v1` 与 `applied_robot_profile_v1` 归属方依赖。所选已应用配置档提供生成的控制函数名。运行时等待匹配当前 `turn` 的终态结果，并忽略无关结果。未完整结束的推理产生错误结果，编辑列表为空。

使用 `set_task(id, text)` 新建任务或更新描述并将它设为当前任务。该函数返回任务 ID 字符串。用 `append_step(task_id, step_id, *actions)` 新增步骤，用 `replace_step(task_id, step_id, *actions)` 或 `remove_step(task_id, step_id)` 修改待执行步骤，并在步骤结束后调用 `finish_task(task_id, result)`。硬件参考提供动作构造函数，例如已应用图选择的夹爪函数。`replace_mission(markdown)` 请求 [Memory][doc:node.ei-mission.memory] 按模型所见版本替换实时文件的完整内容。

使用 `append_step(task_id, step_id, speak("Hello"))` 发出语音回复。语音使用独立步骤，并将 Execute 的 `speech` 输出连接到 EOS Speak。`display` 和 `print` 将单元结果记录到 Memory。

单元可以保持计划内容并产生多个输出值。

```python
def main():
    display(context["plan"])
    print("已检查当前计划。")
    return {"reviewed": True}
```

语法和运行时异常返回有大小限制的诊断，能定位时包含源码行。已产生的输出保留，单元的拟议编辑被丢弃。Stop 取消进程并隔离其输出。

## 设置

**`ei.mission.decision.mission@v0.2`**

<!-- ei-node:ei.mission.decision.mission@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `python_timeout_seconds` | number | `5` | false | 0.1..30 |
| `stop_timeout_seconds` | number | `3` | false | 0.5..30 |

<!-- ei-node:ei.mission.decision.mission@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:design.ei.mission.decision]: <../../../core/ei/decision_cn.md>
[doc:node.ei-mission.decision:en]: <../../../../../docs/specs/node/ei/mission/decision.md>
[doc:node.ei-mission.memory]: <memory_cn.md>
[doc:nodes.ei.mission]: <../mission_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
