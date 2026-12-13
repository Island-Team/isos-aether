# 直接调用记忆

[English][doc:node.ei-mission.memory:en] | [任务节点][doc:nodes.ei.mission] > 直接调用记忆

**节点声明** [`remember`](../../../../../ei/node/mission/memory/remember.py)、[`recall`](../../../../../ei/node/mission/memory/recall.py)

记忆节点在注入的认知存储中写入和查询类型化记录引用。

<a id="direct-memory"></a><a id="直接调用记忆"></a><a id="doc-sdk-ei-library-direct-call-memory"></a>

| 节点类型 | 输入端口 | 输出类型 | 可用性 |
| --- | --- | --- | --- |
| `ei.mission.memory.remember@v0.2` | `record`：`memory_reference@v0.2` | `memory_reference@v0.2` | 有界的注入式认知存储。 |
| `ei.mission.memory.recall@v0.2` | `query`：`memory_reference@v0.2` | `memory_reference@v0.2` | 有界的注入式认知存储。 |

两个节点都只能直接调用；图校验以 `isolated_node_only` 拒绝实例。它们不发出执行器命令。

<a id="memory-记忆引用载荷与行为"></a><a id="记忆引用载荷与行为"></a>

## 记忆引用载荷与行为

`memory_reference@v0.2` 使用共享溯源字段，另含 `record_id` 和 `policy_id`（各 1–128 字符）及小写 SHA-256 `digest`。查询必须与存储的策略 ID 匹配。此存储属于 EI 认知状态，与 EOS 物理数据集分离。`max_records` 默认 32（1–256）。`max_input_age_ms` 默认 5000（1–60000）；`frame_id` 约束输入坐标系。未知配置、错误类型、过期或未来来源时间及超过 65,536 字节的载荷均被拒绝。`read` 返回上次类型化输出而不执行工作；`health` 包含代次和源时间；`stop` 关闭输入并确认本地静止。

<a id="memory-memoryreferencev02-结构"></a><a id="memory_referencev02-结构"></a>

### `memory_reference@v0.2` 结构

| 字段 | JSON 类型 / 单位 | 用途 | 缺省 / 校验 |
| --- | --- | --- | --- |
| `record_id` | 字符串 / — | 记录身份。 | 必填； 1–128 字符。 |
| `policy_id` | 字符串 / — | 召回的策略范围。 | 必填； 1–128 characters; 查询时须匹配已存记录。 |
| `digest` | 字符串 / — | 声明的内容 SHA-256。 | 必填； exactly 64 个小写十六进制字符。 |

在[夹具](../../../../../tests/ei/ei/test_isolated.py) time `2026-01-01T00:00:00+00:00`, 时，`record` 和匹配的 `query` 均使用：

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "record_id": "m1",
  "policy_id": "public",
  "digest": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

<a id="memory-调用载体与时序"></a><a id="调用载体与时序-2"></a>
调用与时序约束见[共同规则][doc:node.ei-cognition.policy]。

## 已注册设置

表格来自注册声明。所有类型的输出端口名均为 `output`。继承的 `execution` 对象描述图调度，直接调用宿主拒绝该键。 直接宿主验证 `deadline_ms`、`max_output_bytes` 和 `max_rate_hz`；这些限制由策略处理器执行。

### `ei.mission.memory.remember@v0.2`

<!-- ei-node:ei.mission.memory.remember@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `max_input_age_ms` | integer / ms | `5000` | false | 1..60000 |
| `frame_id` | string | — | false | — |
| `deadline_ms` | integer / ms | `1000` | false | 1..30000 |
| `max_output_bytes` | integer / byte | `65536` | false | 1..65536 |
| `max_rate_hz` | number / Hz | `20` | false | 1e-06..100 |
| `max_records` | integer | `32` | false | 1..256 |

<!-- ei-node:ei.mission.memory.remember@v0.2:settings:end -->

### `ei.mission.memory.recall@v0.2`

<!-- ei-node:ei.mission.memory.recall@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `max_input_age_ms` | integer / ms | `5000` | false | 1..60000 |
| `frame_id` | string | — | false | — |
| `deadline_ms` | integer / ms | `1000` | false | 1..30000 |
| `max_output_bytes` | integer / byte | `65536` | false | 1..65536 |
| `max_rate_hz` | number / Hz | `20` | false | 1e-06..100 |
| `max_records` | integer | `32` | false | 1..256 |

<!-- ei-node:ei.mission.memory.recall@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-cognition.policy]: <../cognition/policy_cn.md>
[doc:node.ei-mission.memory:en]: <../../../../../docs/specs/node/ei/mission/memory.md>
[doc:nodes.ei.mission]: <../mission_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
