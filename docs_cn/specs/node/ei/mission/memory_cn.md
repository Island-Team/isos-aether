# 记忆

[English][doc:node.ei-mission.memory:en] | [任务节点][doc:nodes.ei.mission] | [`remember`](../../../../../ei/node/mission/memory/remember.py)、[`recall`](../../../../../ei/node/mission/memory/recall.py)

内置节点 `ei.mission.memory.remember@v0.2` 和 `ei.mission.memory.recall@v0.2` 在注入的有界 EI Cognition 存储中写入和查询类型化引用。

<a id="direct-memory"></a><a id="直接调用记忆"></a><a id="doc-sdk-ei-library-direct-call-memory"></a><a id="memory-记忆引用载荷与行为"></a><a id="记忆引用载荷与行为"></a><a id="memory-memoryreferencev02-结构"></a><a id="memory_referencev02-结构"></a><a id="memory-调用载体与时序"></a><a id="调用载体与时序-2"></a>

## 端口

使用进程内直接调用。调用对应输入后读取最新的 `output`。图验证以 `isolated_node_only` 拒绝这两个节点。

**`record`**（`remember`），输入，直接调用参数，`memory_reference@v0.2`\
保存唯一的记忆引用。

**`query`**（`recall`），输入，直接调用参数，`memory_reference@v0.2`\
按记录 ID 和策略范围查询。

**`output`**（`remember`），输出，直接读取，`memory_reference@v0.2`\
返回已接受的引用。

**`output`**（`recall`），输出，直接读取，`memory_reference@v0.2`\
返回存储中的引用。

## 类型

链接中的契约定义 JSON 序列化。示例用 protobuf 文本记法展示对应字段。

**`record`**（`remember`），`memory_reference@v0.2`。[EI 直接调用载荷定义](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
record_id: "m1"
policy_id: "public"
digest: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
```

**`query`**（`recall`），`memory_reference@v0.2`。[EI 直接调用载荷定义](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
record_id: "m1"
policy_id: "public"
digest: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
```

**`output`**（`remember`），`memory_reference@v0.2`。[EI 直接调用载荷定义](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
record_id: "m1"
policy_id: "public"
digest: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
```

**`output`**（`recall`），`memory_reference@v0.2`。[EI 直接调用载荷定义](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
record_id: "m1"
policy_id: "public"
digest: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
```

每条引用均须包含共享归属字段。`record_id` 和 `policy_id` 长度各为 1–128 个字符。`digest` 必须为 64 个小写十六进制字符。示例使用测试夹具时钟。实际调用前须相应更新来源时间与有效期。

## 限制与安全

Stop 关闭输入并确认本地调用已停止。直接调用宿主拒绝类型错误、未知设置、陈旧或来自未来的输入，以及编码大小超过 65,536 字节的值。

**`record`**。重复 ID 或存储容量耗尽时拒绝写入。

**`query`**。记录不存在或策略 ID 不匹配时拒绝查询。

**`remember` 的 `output`**。读取返回最后接受的引用，不再次写入记录。

**`recall` 的 `output`**。读取返回最后接受的引用，不重复查询。

直接调用宿主验证截止时间、输出预算与调用速率设置。`execution` 字段用于图调度，直接调用宿主拒绝该字段。

### 设置

**`ei.mission.memory.remember@v0.2`**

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

**`ei.mission.memory.recall@v0.2`**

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

## 链接与验证

在[隔离节点测试](../../../../../tests/ei/ei/test_isolated.py)中核对输入、输出和 Stop 行为。[直接调用规则][doc:node.ei-cognition.policy]

<!-- doc-links:start -->
[doc:node.ei-cognition.policy]: <../cognition/policy_cn.md>
[doc:node.ei-mission.memory:en]: <../../../../../docs/specs/node/ei/mission/memory.md>
[doc:nodes.ei.mission]: <../mission_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
