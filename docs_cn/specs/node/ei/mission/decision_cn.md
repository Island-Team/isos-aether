# Mission 决策节点

[English][doc:node.ei-mission.decision:en] | [按优先级选择待处理任务][doc:nodes.ei.mission] > Mission 决策节点

**节点声明** [`planner`](../../../../../ei/node/mission/decision/planner.py)

Mission 为后续请求保留模型回复。内置规划器仅在模型软件包连线通过验证后才可在图中选择。

## ei.mission.decision.system2@v0.2

[System 2](../../../../../ei/node/mission/decision/system2.py) 接收同一模型在当前 Run 和修订下完成的回复，跳过空闲观测。每次在 `state` 上发布一个 JSON 文本，`history` 仅包含本次请求 ID 和最多 512 个字符的回复。`current_commands` 包含本次提议的动作，纯文本回复对应空列表。若超过 16,384 个字符，动作仅保留控制 ID。[Bridge Execute][doc:nodes.ei.bridge.command] 独立检查并提交命令。Stop 后停止接收结果。

<!-- ei-node:ei.mission.decision.system2@v0.2:ports:start -->

| 方向 | 端口 | 数据类型 | 数据类 | 载体 / 交付 | 连接 / 必需 |
| --- | --- | --- | --- | --- | --- |
| 输入 | `result` | `model_result@v0.2` | event | `in_process` / `event` | one / true |
| 输出 | `state` | `text_message@v0.1` | event | `in_process` / `event` | many / false |

<!-- ei-node:ei.mission.decision.system2@v0.2:ports:end -->

<!-- ei-node:ei.mission.decision.system2@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.mission.decision.system2@v0.2:settings:end -->

## ei.mission.decision.history@v0.2

将 System 2 的 `state` 连接到 [History](../../../../../ei/node/mission/decision/history.py) 的 `state` 输入。History 跳过仍在历史中的重复请求 ID，默认保留最近八条回复。`current_commands` 只包含最新回复提议的动作。为满足文本上限，节点从最早的历史开始裁剪。

启动时，EI 沿输入连线回溯到 [Environment][doc:nodes.ei.cognition.context]，定位本次 Run 的共享存储（`system2_state_v1`）。上游路径缺失或不唯一时无法启动。History 将完整消息写入该存储，并在 `state` 上发布相同的消息以便检查。Stop 清空本地历史。

<!-- ei-node:ei.mission.decision.history@v0.2:ports:start -->

| 方向 | 端口 | 数据类型 | 数据类 | 载体 / 交付 | 连接 / 必需 |
| --- | --- | --- | --- | --- | --- |
| 输入 | `state` | `text_message@v0.1` | event | `in_process` / `event` | one / true |
| 输出 | `state` | `text_message@v0.1` | event | `in_process` / `event` | many / false |

<!-- ei-node:ei.mission.decision.history@v0.2:ports:end -->

<!-- ei-node:ei.mission.decision.history@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `retained_results` | integer | `8` | false | 1..16 |

<!-- ei-node:ei.mission.decision.history@v0.2:settings:end -->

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
[doc:nodes.ei.bridge.command]: <../bridge/command_cn.md>
[doc:nodes.ei.cognition.context]: <../cognition/context_cn.md>
[doc:nodes.ei.mission]: <../mission_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker_cn.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
