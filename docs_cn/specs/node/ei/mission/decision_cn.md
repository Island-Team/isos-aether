# 决策

[English][doc:node.ei-mission.decision:en] | [EI Mission][doc:nodes.ei.mission] | [`planner`](../../../../../ei/node/mission/decision/planner.py)、[System 2](../../../../../ei/node/mission/decision/system2.py)、[History](../../../../../ei/node/mission/decision/history.py)

Mission System 2 和 History 保留已完成的模型回复，供后续请求使用。内置规划器声明由模型支持的规划路径，并要求已验证的模型包接线。

<a id="mission_decision_cn"></a><a id="mission_decision_cn--cognition--decision"></a><a id="mission--decision"></a><a id="mission_decision_cn--planner"></a><a id="planner"></a><a id="mission_decision_cn--eimissiondecisionplannerv02"></a><a id="eimissiondecisionplannerv02"></a><a id="doc-nodes-ei-mission-eimissiondecisionplannerv02"></a>

## 端口

节点声明进程内事件。将 System 2 的状态输出连接至 History。规划器端口声明受可用性限制的接口。

**`result`**（`system2`），输入，必需连接，`model_result@v0.2`\
接收当前运行的已完成回复。

**`state`**（`history`），输入，必需连接，`text_message@v0.1`\
接收 System 2 带来源归属的状态。

**`selected`**（`planner`），输入，可选连接，`selected_mission@v0.2`\
声明来自队列的已选任务。

**`snapshot`**（`planner`），输入，可选连接，`context_snapshot@v0.2`\
声明由构建器提供的上下文。

**`state`**（`system2`），输出，可选连接，`text_message@v0.1`\
在文本字段中发布 JSON 编码的历史记录及拟议命令。

**`state`**（`history`），输出，可选连接，`text_message@v0.1`\
发布保留历史及最新命令供检查。

**`proposal`**（`planner`），输出，可选连接，`primitive_proposal@v0.2`\
声明类型化原语提案。

**`plan_state`**（`planner`），输出，可选连接，`plan_state@v0.2`\
声明计划状态更新。

## 类型

链接中的契约定义 JSON 序列化。示例用 protobuf 文本记法展示对应字段。

**`result`**（`system2`），`model_result@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "Ready."
finish_reason: "stop"
```

**`state`**（`history`），`text_message@v0.1`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
message_id: "request-1"
source_id: "ei/mission/decision/system2"
source_time: "2026-12-15T09:00:00+08:00"
sequence: 1
text: "{\"history\":[{\"request_id\":\"request-1\",\"message\":\"Ready.\"}],\"current_commands\":[]}"
```

**`selected`**（`planner`），`selected_mission@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
mission_id: "mission-1"
text: "Observe the workspace."
priority: 0
```

**`snapshot`**（`planner`），`context_snapshot@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
context_id: "request-1"
```

**`state`**（`system2`），`text_message@v0.1`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
message_id: "request-1"
source_id: "ei/mission/decision/system2"
source_time: "2026-12-15T09:00:00+08:00"
sequence: 1
text: "{\"history\":[{\"request_id\":\"request-1\",\"message\":\"Ready.\"}],\"current_commands\":[]}"
```

**`state`**（`history`），`text_message@v0.1`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
message_id: "request-1"
source_id: "ei/mission/decision/system2"
source_time: "2026-12-15T09:00:00+08:00"
sequence: 1
text: "{\"history\":[{\"request_id\":\"request-1\",\"message\":\"Ready.\"}],\"current_commands\":[]}"
```

**`proposal`**（`planner`），`primitive_proposal@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
backend: "mock"
device: "arm"
primitive: "observe"
version: "1"
target_id: "arm"
arguments {

}
expires_at: "2026-12-15T09:00:01+08:00"
```

**`plan_state`**（`planner`），`plan_state@v0.2`。[载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
state: "abstained"
```

## 限制与安全

### ei.mission.decision.system2@v0.2

[System 2](../../../../../ei/node/mission/decision/system2.py) 接收同一模型在当前 Run 和修订下完成的回复，跳过空闲观测。每次在 `state` 上发布一个 JSON 文本，`history` 仅包含本次请求 ID 和最多 512 个字符的回复。`current_commands` 包含本次提议的动作，纯文本回复对应空列表。若超过 16,384 个字符，动作仅保留控制 ID。[Bridge Execute][doc:nodes.ei.bridge.command] 独立检查并提交命令。Stop 后停止接收结果。

### ei.mission.decision.history@v0.2

将 System 2 的 `state` 连接到 [History](../../../../../ei/node/mission/decision/history.py) 的 `state` 输入。History 跳过仍在历史中的重复请求 ID，默认保留最近八条回复。`current_commands` 只包含最新回复提议的动作。为满足文本上限，节点从最早的历史开始裁剪。

启动时，EI 沿输入连线回溯到 [Environment][doc:nodes.ei.cognition.context]，定位本次 Run 的共享存储（`system2_state_v1`）。上游路径缺失或不唯一时无法启动。History 将完整消息写入该存储，并在 `state` 上发布相同的消息以便检查。Stop 清空本地历史。

### ei.mission.decision.planner@v0.2

**可用性：** 图选择以 `missing_model_package` 拒绝，未提供已验证模型包接线。直接调用无模型时输出 abstained / missing_model，不产生运动。

简要模式：`context_snapshot@v0.2`, `primitive_proposal@v0.2`, `selected_mission@v0.2` 当前只要求 JSON object，`json_v1` / `application/json`，上限 65,536 字节。

Stop 关闭输入；直接调用契约见 [SDK][doc:sdk.ei.worker.direct-stage-calls]。

### 设置

**`ei.mission.decision.system2@v0.2`**

<!-- ei-node:ei.mission.decision.system2@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.mission.decision.system2@v0.2:settings:end -->

**`ei.mission.decision.history@v0.2`**

<!-- ei-node:ei.mission.decision.history@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `retained_results` | integer | `8` | false | 1..16 |

<!-- ei-node:ei.mission.decision.history@v0.2:settings:end -->

**`ei.mission.decision.planner@v0.2`**

<!-- ei-node:ei.mission.decision.planner@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.mission.decision.planner@v0.2:settings:end -->

## 链接与验证

通过 [EI 直接调用 SDK][doc:sdk.ei.worker.direct-stage-calls] 核对所有者调用的准入与校验。

<!-- doc-links:start -->
[doc:node.ei-mission.decision:en]: <../../../../../docs/specs/node/ei/mission/decision.md>
[doc:nodes.ei.bridge.command]: <command_cn.md>
[doc:nodes.ei.cognition.context]: <../cognition/context_cn.md>
[doc:nodes.ei.mission]: <../mission_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker_cn.md#doc-sdk-ei-worker-direct-stage-calls>
[doc:types.cognition]: <../../../../api/type/cognition_cn.md>
<!-- doc-links:end -->
