# 策略

[English][doc:node.ei-cognition.policy:en] | [认知节点][doc:node.ei-cognition] | [`vla`](../../../../../ei/node/cognition/policy/vla.py)、[System 1 Python](../../../../../ei/node/cognition/policy/system1_python.py)、[System 1 native](../../../../../ei/node/cognition/policy/system1_native.py)

内置 System 1 Python 和原生策略节点将有依据的目标转换成运动提案。内置 VLA 节点结合语言、机器人状态和图像引用生成有依据的目标。三者均要求注入已验证的模型提供方。

<a id="direct-policy"></a><a id="直接调用策略"></a><a id="doc-sdk-ei-library-direct-call-policies"></a><a id="invocation-carrier-and-timing"></a><a id="policy-vla-输入载荷"></a><a id="vla-输入载荷"></a><a id="policy-vlainputv02-结构"></a><a id="vla_inputv02-结构"></a><a id="policy-调用载体与时序"></a><a id="调用载体与时序"></a>

## 端口

使用进程内直接调用。每个节点接受一个 `input` 值，通过直接读取提供最新的类型化结果。图验证以 `isolated_node_only` 拒绝这三种类型。

**`input`**（`system1_python`），输入，直接调用参数，`grounded_goal@v0.2`\
向已验证的 Python 策略提供有依据的目标。

**`input`**（`system1_native`），输入，直接调用参数，`grounded_goal@v0.2`\
通过已验证的原生策略载体传入相同的目标。

**`input`**（`vla`），输入，直接调用参数，`vla_input@v0.2`\
提供图像引用元数据、指令和机器人状态。

**`output`**（`system1_python`），输出，直接读取，`motion_proposal@v0.2`\
返回校验后的 Python 策略提案。

**`output`**（`system1_native`），输出，直接读取，`motion_proposal@v0.2`\
返回校验后的原生策略提案。

**`output`**（`vla`），输出，直接读取，`grounded_goal@v0.2`\
返回校验后的有依据的目标。

## 类型

链接中的契约定义 JSON 序列化。示例用 protobuf 文本记法展示对应字段。

**`input`**（`system1_python`），`grounded_goal@v0.2`。[EI 直接调用载荷定义](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
goal_id: "goal-1"
target_id: "arm-1"
confidence: 0.8
expires_at: "2026-01-01T00:00:02+00:00"
model_version: "fixture-v1"
```

**`input`**（`system1_native`），`grounded_goal@v0.2`。[EI 直接调用载荷定义](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
goal_id: "goal-1"
target_id: "arm-1"
confidence: 0.8
expires_at: "2026-01-01T00:00:02+00:00"
model_version: "fixture-v1"
```

**`input`**（`vla`），`vla_input@v0.2`。[EI 直接调用载荷定义](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
image {
  resource_id: "camera-frame-4"
  digest: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
  source_time: "2026-01-01T00:00:00+00:00"
  frame_id: "base_link"
  width_px: 640
  height_px: 480
  encoding: "jpeg"
  calibration_id: "camera-cal-1"
}
language {
  text: "point to cup"
  language: "en"
}
robot_state {
  source_time: "2026-01-01T00:00:00+00:00"
  frame_id: "base_link"
  joint_names: ["joint-1"]
  position_rad: [0.1]
  model_version: "robot-v1"
}
```

**`output`**（`system1_python`），`motion_proposal@v0.2`。[EI 直接调用载荷定义](../../../../../ei/node/node.py)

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

**`output`**（`system1_native`），`motion_proposal@v0.2`。[EI 直接调用载荷定义](../../../../../ei/node/node.py)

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

**`output`**（`vla`），`grounded_goal@v0.2`。[EI 直接调用载荷定义](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
goal_id: "goal-1"
target_id: "arm-1"
confidence: 0.8
expires_at: "2026-01-01T00:00:02+00:00"
model_version: "fixture-v1"
```

### VLA 输入字段

共享归属字段与下表字段均为必填。嵌套对象拒绝未知字段。校验器检查图像引用元数据和摘要语法，图像字节与校准凭证由生产者负责。

| 字段 | JSON 类型 / 单位 | 用途 | 缺省 / 校验 |
| --- | --- | --- | --- |
| `image.resource_id` | 字符串 / — | 图像引用。 | 必填； 1–128 字符。 |
| `image.digest` | 字符串 / — | 声明的图像 SHA-256。 | 必填； 64 个小写十六进制字符。 |
| `image.source_time` | 日期时间字符串 / UTC 偏移 | 图像采集时间。 | 必填； 必须在 `max_input_age_ms` 内， 最多比当前时间晚 1 秒。 |
| `image.frame_id` | 字符串 / — | 图像坐标系。 | 必填； 1–128 characters; 必须等于外层 `frame_id`。 |
| `image.width_px`, `image.height_px` | 整数 / 像素 | 图像尺寸。 | 必填； 每项 1–8192。 |
| `image.encoding` | 字符串 / — | 图像编码。 | 必填； `jpeg` 或 `rgb8`。 |
| `image.calibration_id` | 字符串 / — | 声明的标定。 | 必填； 1–128 字符。 |
| `language.text` | 字符串 / — | 指令。 | 必填； 1–4096 字符。 |
| `language.language` | 字符串 / — | 语言标识。 | 必填； 2–16 字符。 |
| `robot_state.source_time` | 日期时间字符串 / UTC 偏移 | 关节采样时间。 | 必填； 必须在 `max_input_age_ms` 内， 最多比当前时间晚 1 秒。 |
| `robot_state.frame_id` | 字符串 / — | 关节坐标系。 | 必填； 1–128 characters; 必须等于外层 `frame_id`。 |
| `robot_state.joint_names` | 字符串数组 / — | 关节顺序。 | 必填； 1–64 个不重复名称，每个 1–128 字符。 |
| `robot_state.position_rad` | 数值数组 / 弧度 | 对应顺序的关节位置。 | 必填； 长度须与名称数组一致， 1–64 个有限数值，每个 −12.57 to 12.57. |
| `robot_state.model_version` | 字符串 / — | 机器人模型版本。 | 必填； 1–128 字符。 |

示例使用测试夹具时钟。实际调用前须相应更新来源时间与有效期。

## 限制与安全

模型节点要求 `model_resource_id`，即不超过 128 字符的非空资源选择器。提供者只有在资源 ID、精确资源文件及 SHA-256 摘要匹配时才可注入；构造及每次输入时检查文件字节。缺少提供者时，`health` 返回 `unavailable`、原因 `missing_model`，`input` 拒绝。Python 与原生 System 1 共用输入、输出和拒绝夹具。`deadline_ms` 默认 1000（1–30000）；超时回复被拒绝。`max_output_bytes` 默认 65,536（1–65,536）。`max_rate_hz` 默认 20（正有限值，最大 100 Hz）。`max_input_age_ms` 默认 5000（1–60000）；`frame_id` 约束输入坐标系。未知配置、错误类型、非有限值、过期或未来来源时间、已过期目标或提议、超大载荷均被拒绝。`read` 返回上次类型化输出而不执行工作；`health` 包含代次与源时间；`stop` 关闭输入并确认本地静止。

这些类型只接受进程内直接调用；没有已声明的图载体或跨核心路由。输入对象由 `IsolatedNode.input` 校验，`read` 返回最近输出；原生策略夹具通过 `isos_node_v1` C ABI 接收序列化 JSON。调用事件驱动，不固定发布 Hz；`max_rate_hz` 默认 20 Hz，上限 100 Hz，超额调用拒绝。通用默认值为 `deadline_ms=1000`、`max_output_bytes=65536`、`max_input_age_ms=5000`；`frame_id` 未设置时不额外固定帧。每个类型的特有必填值及限制见上述契约。

### 设置

**`ei.cognition.policy.system1_python@v0.2`**

<!-- ei-node:ei.cognition.policy.system1_python@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `max_input_age_ms` | integer / ms | `5000` | false | 1..60000 |
| `frame_id` | string | — | false | — |
| `deadline_ms` | integer / ms | `1000` | false | 1..30000 |
| `max_output_bytes` | integer / byte | `65536` | false | 1..65536 |
| `max_rate_hz` | number / Hz | `20` | false | 1e-06..100 |
| `model_resource_id` | string | — | true | — |
| `shadow_mode` | boolean | `true` | false | — |

<!-- ei-node:ei.cognition.policy.system1_python@v0.2:settings:end -->

**`ei.cognition.policy.system1_native@v0.2`**

<!-- ei-node:ei.cognition.policy.system1_native@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `max_input_age_ms` | integer / ms | `5000` | false | 1..60000 |
| `frame_id` | string | — | false | — |
| `deadline_ms` | integer / ms | `1000` | false | 1..30000 |
| `max_output_bytes` | integer / byte | `65536` | false | 1..65536 |
| `max_rate_hz` | number / Hz | `20` | false | 1e-06..100 |
| `model_resource_id` | string | — | true | — |
| `shadow_mode` | boolean | `true` | false | — |

<!-- ei-node:ei.cognition.policy.system1_native@v0.2:settings:end -->

**`ei.cognition.policy.vla@v0.2`**

<!-- ei-node:ei.cognition.policy.vla@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `max_input_age_ms` | integer / ms | `5000` | false | 1..60000 |
| `frame_id` | string | — | false | — |
| `deadline_ms` | integer / ms | `1000` | false | 1..30000 |
| `max_output_bytes` | integer / byte | `65536` | false | 1..65536 |
| `max_rate_hz` | number / Hz | `20` | false | 1e-06..100 |
| `model_resource_id` | string | — | true | — |
| `shadow_mode` | boolean | `true` | false | — |

<!-- ei-node:ei.cognition.policy.vla@v0.2:settings:end -->

## 链接与验证

[隔离节点夹具](../../../../../tests/ei/ei/test_isolated.py)覆盖共享的输入、输出和拒绝契约。原生夹具覆盖 `isos_node_v1` 输入、输出和 Stop。生产包资格验证和延迟证据需要单独测试。

<!-- doc-links:start -->
[doc:node.ei-cognition]: <../cognition_cn.md>
[doc:node.ei-cognition.policy:en]: <../../../../../docs/specs/node/ei/cognition/policy.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
