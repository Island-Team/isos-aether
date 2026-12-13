# 直接调用预测器

[English][doc:node.ei-cognition.world:en] | [认知节点][doc:node.ei-cognition] > 直接调用预测器

**节点声明** [`predictor`](../../../../../ei/node/cognition/world/predictor.py)

<a id="direct-predictor"></a><a id="直接调用预测器"></a><a id="doc-sdk-ei-library-direct-call-prediction"></a>

`ei.cognition.world.predictor@v0.2` 接受 `candidate`：`motion_proposal@v0.2`，输出 `prediction@v0.2`。它是仅供直接单节点调用的确定性影子基线；图校验以 `isolated_node_only` 拒绝实例。

<a id="predictor-预测载荷与行为"></a><a id="预测载荷与行为"></a>

## 预测载荷与行为

`prediction@v0.2` 使用共享溯源字段，另含 `target_id`、有限的 `predicted_value`、`unit:"rad"`、非负 `uncertainty_rad` 和 `shadow_mode:true`。它绝不替代 EOS 实测状态，也不发出执行器命令。`shadow_mode` 默认为 true 且必须保持 true。`max_input_age_ms` 默认 5000（1–60000）；`frame_id` 约束输入坐标系。未知配置、错误类型、过期或未来来源时间、过期提议、非有限值及超过 65,536 字节的载荷均被拒绝。端口声明为可选；直接调用方选择 `candidate` 端口和值。`read` 返回上次预测而不执行工作；`health` 包含代次和源时间；`stop` 关闭输入。

例如，预测器接受以下候选值：

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "proposal_id": "proposal-1",
  "target_id": "arm-1",
  "resource_id": "joint-1",
  "horizon_ms": 100,
  "delta_rad": [0.1],
  "expires_at": "2026-01-01T00:00:02+00:00",
  "model_version": "fixture-v1"
}
```

输出保留相同来源身份的影子预测：

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "target_id": "arm-1",
  "predicted_value": 0.1,
  "unit": "rad",
  "uncertainty_rad": 0.25,
  "shadow_mode": true
}
```

<a id="predictor-predictionv02-结构"></a><a id="predictionv02-结构"></a>

### `prediction@v0.2` 结构

可执行描述符位于 [`node/node.py` 中的 `DATA_TYPES`](../../../../../ei/node/node.py)。共享溯源字段 及以下全部字段均必填；未知字段被拒绝。

| 字段 | JSON 类型 / 单位 | 用途 | 缺省 / 校验 |
| --- | --- | --- | --- |
| `target_id` | 字符串 / — | 预测目标。 | 必填； 1–128 字符。 |
| `predicted_value` | 数值 / 弧度 | 预测值。 | 必填； 必须是有限数值。 |
| `unit` | 字符串 / — | 数值单位。 | 必填； 仅允许 `rad`。 |
| `uncertainty_rad` | 数值 / 弧度 | 预测不确定度。 | 必填； 必须为不小于 0 的有限数值。 |
| `shadow_mode` | 布尔值 / — | 标记非执行预测。 | 必填； 仅允许 `true`。 |

> **提示：** 候选值及预测示例使用固定的[测试夹具](../../../../../tests/ei/ei/test_isolated.py)时间。实际调用前更新源时间和过期时间，避免过期输入拒绝。

<a id="predictor-调用载体与时序"></a><a id="调用载体与时序-1"></a>
调用与时序约束见[共同规则][doc:node.ei-cognition.policy]。

## 已注册设置

表格来自注册声明。所有类型的输出端口名均为 `output`。继承的 `execution` 对象描述图调度，直接调用宿主拒绝该键。 直接宿主验证 `deadline_ms`、`max_output_bytes` 和 `max_rate_hz`；这些限制由策略处理器执行。

### `ei.cognition.world.predictor@v0.2`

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

<!-- doc-links:start -->
[doc:node.ei-cognition]: <../cognition_cn.md>
[doc:node.ei-cognition.policy]: <policy_cn.md>
[doc:node.ei-cognition.world:en]: <../../../../../docs/specs/node/ei/cognition/world.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
