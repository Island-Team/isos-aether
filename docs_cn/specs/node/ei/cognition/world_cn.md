# 世界

[English][doc:node.ei-cognition.world:en] | [认知节点][doc:node.ei-cognition] | [`predictor`](../../../../../ei/node/cognition/world/predictor.py)

内置节点 `ei.cognition.world.predictor@v0.2` 根据候选运动提案生成确定性的影子预测。

<a id="direct-predictor"></a><a id="直接调用预测器"></a><a id="doc-sdk-ei-library-direct-call-prediction"></a><a id="predictor-预测载荷与行为"></a><a id="预测载荷与行为"></a><a id="predictor-predictionv02-结构"></a><a id="predictionv02-结构"></a><a id="predictor-调用载体与时序"></a><a id="调用载体与时序-1"></a>

## 端口

使用进程内直接调用。调用方传入 `candidate`，再读取最新的 `output`。图验证以 `isolated_node_only` 拒绝此节点。

**`candidate`**，输入，直接调用参数，`motion_proposal@v0.2`\
提供候选运动及来源归属。

**`output`**，输出，直接读取，`prediction@v0.2`\
报告提案的第一个关节增量（弧度），不确定度为 0.25 rad。

## 类型

链接中的契约定义 JSON 序列化。示例用 protobuf 文本记法展示对应字段。

**`candidate`**，`motion_proposal@v0.2`。[EI 直接调用载荷定义](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
proposal_id: "proposal-1"
target_id: "arm-1"
resource_id: "joint-1"
horizon_ms: 100
delta_rad: [0.1]
expires_at: "2026-01-01T00:00:02+00:00"
model_version: "fixture-v1"
```

**`output`**，`prediction@v0.2`。[EI 直接调用载荷定义](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
target_id: "arm-1"
predicted_value: 0.1
unit: "rad"
uncertainty_rad: 0.25
shadow_mode: true
```

示例使用测试夹具时钟。实际调用前须相应更新来源时间与有效期。

## 限制与安全

Stop 关闭输入并确认本地调用已停止。健康状态包含代次和来源时间。

**`candidate`**。宿主拒绝未知设置、类型错误、陈旧或来自未来的来源时间、过期提案及无效值。如配置了坐标系，输入必须匹配。

**`output`**。预测保留来源归属和目标 ID，包含有限的弧度值 `predicted_value`、非负的 `uncertainty_rad` 和 `shadow_mode: true`。直接调用载荷的编码上限为 65,536 字节。EOS 继续负责实测状态和执行器权限。

必须启用影子模式。直接调用宿主验证截止时间、输出预算和调用速率设置。`execution` 字段用于图调度，直接调用宿主拒绝该字段。

### 设置

**`ei.cognition.world.predictor@v0.2`**

<!-- ei-node:ei.cognition.world.predictor@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `max_input_age_ms` | integer / ms | `5000` | false | 1..60000 |
| `frame_id` | string | — | false | — |
| `deadline_ms` | integer / ms | `1000` | false | 1..30000 |
| `max_output_bytes` | integer / byte | `65536` | false | 1..65536 |
| `max_rate_hz` | number / Hz | `20` | false | 1e-06..100 |
| `shadow_mode` | boolean | `true` | false | — |

<!-- ei-node:ei.cognition.world.predictor@v0.2:settings:end -->

## 链接与验证

在[隔离节点测试](../../../../../tests/ei/ei/test_isolated.py)中核对输入、输出和 Stop 行为。[直接调用规则][doc:node.ei-cognition.policy]

<!-- doc-links:start -->
[doc:node.ei-cognition]: <../cognition_cn.md>
[doc:node.ei-cognition.policy]: <policy_cn.md>
[doc:node.ei-cognition.world:en]: <../../../../../docs/specs/node/ei/cognition/world.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
