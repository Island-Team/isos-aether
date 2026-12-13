# Mission 决策节点

[English][doc:node.ei-mission.decision:en] | [按优先级选择待处理任务][doc:nodes.ei.mission] > Mission 决策节点

**节点声明** [`planner`](../../../../../ei/node/mission/decision/planner.py)

Mission 决策节点将选定任务交给规划器。内置规划器仅在模型软件包连线通过验证后才可在图中选择。

<a id="mission_decision_cn"></a><a id="mission_decision_cn--cognition--decision"></a><a id="mission--decision"></a><a id="mission_decision_cn--planner"></a><a id="planner"></a><a id="mission_decision_cn--eimissiondecisionplannerv02"></a><a id="eimissiondecisionplannerv02"></a><a id="doc-nodes-ei-mission-eimissiondecisionplannerv02"></a>

## ei.mission.decision.planner@v0.2

**可用性：** 图选择以 `missing_model_package` 拒绝，未提供已验证模型包接线。直接调用无模型时输出 abstained / missing_model，不产生运动。

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `selected` | `selected_mission@v0.2` | `in_process` / `event` | 可选; `one` |
| 输入 | `snapshot` | `context_snapshot@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `proposal` | `primitive_proposal@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `plan_state` | `plan_state@v0.2` | `in_process` / `event` | 可选; `one` |

简要模式：`context_snapshot@v0.2`, `primitive_proposal@v0.2`, `selected_mission@v0.2` 当前只要求 JSON object，`json_v1` / `application/json`，上限 65,536 字节。

Stop 关闭输入；直接调用契约见 [SDK][doc:sdk.ei.worker.direct-stage-calls]。

## 配置参考

**`ei.mission.decision.planner@v0.2`**

<!-- ei-node:ei.mission.decision.planner@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.mission.decision.planner@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-mission.decision:en]: <../../../../../docs/specs/node/ei/mission/decision.md>
[doc:nodes.ei.mission]: <../mission_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker_cn.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
