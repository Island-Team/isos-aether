# EI 共享认知数据类型

[English][doc:types.cognition:en] | [API][doc:interfaces] > EI 共享认知数据类型

EI 认知节点共享带来源的文本、部件状态、模型上下文和语义动作的载荷契约。已注册的数据类型在数据通过上下文链时保留观测标识和顺序。

规范 schema 和载荷描述符位于根目录 [`contract/foundation/schemas/node/`](../../../contract/foundation/schemas/node)，包括 [`payloads.json`](../../../contract/foundation/schemas/node/payloads.json)。各自所属 `ei/core/{cognition,mission,bridge}/` 模块中的 Python 消费方提供私有校验和 DTO，不替代共享 schema 的权威来源。

**纯文本。** [`string@v0.1`](../../../contract/foundation/schemas/node/string.v0.1.schema.json) 传递单个 JSON 字符串，例如 `"你好"`。值包含 1 至 16,384 个 Unicode 码点。按 `json_v1` / `application/json` 编码后，含引号和转义字符在内最多为 65,536 个 UTF-8 字节。传输来源信息由字符串之外的接口承载。

<a id="doc-types-cognition-context-and-semantic-action-values"></a>

## 上下文与语义动作结构

上下文链使用四个 `@v0.1` 类型，编码为 `json_v1`、媒体类型为 `application/json`，序列化 UTF-8 总长度不超过 65,536 字节。拒绝未知顶层字段；下表字段均必填。身份字段采用 ASCII `[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}`。文本信封不要求坐标系；物理单位和坐标系身份仍由部件所属的 `status` 内容显式携带。

| 类型 | 字段 | 用途 |
| --- | --- | --- |
| [`text_message@v0.1`](../../../contract/foundation/schemas/node/text_message.v0.1.schema.json) | `message_id`、`source_id`、`source_time`、`sequence`、`text` | 可复用的带来源文本，包括操作员目标。 |
| [`part_status@v0.1`](../../../contract/foundation/schemas/node/part_status.v0.1.schema.json) | `message_id`、`source_id`、`source_time`、`sequence`、`part_id`、`status` | 显式提供给部件上下文构建器的逻辑部件状态。 |
| [`context_section@v0.1`](../../../contract/foundation/schemas/node/context_section.v0.1.schema.json) | `message_id`、`source_id`、`source_time`、`sequence`、`part_id`、`text` | 保留观测来源与顺序的部件上下文文本。 |
| [`semantic_action@v0.1`](../../../contract/foundation/schemas/node/semantic_action.v0.1.schema.json) | `action_id`、`request_id`、`context_id`、`target`、`primitive`、`version`、`arguments` | 供已配置 Bridge 翻译使用的严格结构化模型输出。 |

`source_time` 是带时区偏移的 RFC3339 时间戳，使用大写 `T`，以 `Z` 或数字 UTC 偏移结尾，小数秒最多九位，总长最多 40 字符。`sequence` 为 0 至 9,007,199,254,740,991 的整数。`text` 为 1–16,384 字符。`status` 和 `arguments` 是最多包含 64 个属性的 JSON 对象，各属性名长 1–128 字符。内部值由所属部件接口或已配置的原语参数 schema 解释，并受完整载荷字节上限约束。`version` 为 1–32 字符的字符串。语义动作中除 `version` 和 `arguments` 外的字段均为身份字段。

编译器使用显式编译请求身份作为 `context_id`；动作必须保留该值，并在 `request_id` 中保留推理请求身份。操作员目标保留其原始 `message_id`。语义动作不授予执行权限：Bridge 仍要求精确匹配已配置的目标、原语及版本，并在向 EOS 准入提交提议前校验原语参数。自由文本解释不能作为可执行动作。

```json
{
  "message_id": "arm-status-42",
  "source_id": "eos:robot/arm",
  "source_time": "2026-11-21T09:00:00+08:00",
  "sequence": 42,
  "part_id": "arm",
  "status": {
    "moving": false,
    "frame_id": "base_link",
    "joint_positions_rad": [0, 0, 0, 0, 0, 0]
  }
}
```

## 隔离策略结构

这些 `@v0.2` 值由多个直接调用的 EI 认知节点复用。它们使用 `json_v1`、`application/json`、版本 `0.2`，最大 65,536 字节。每个对象都必须有 `source_id`（1–128 字符）、带时区偏移的 `source_time`、非负 `sequence` 和 `frame_id`（1–128 字符）。未知字段被拒绝。源时间超过配置的 `max_input_age_ms` 或比当前时间晚超过一秒时被拒绝。不会隐式转换坐标系或单位。

| 类型 | 额外必需字段与界限 | 使用节点 |
| --- | --- | --- |
| `grounded_goal@v0.2` | `goal_id`、`target_id`、`model_version`（各 1–128 字符）、`confidence`（0–1）、未来的 `expires_at`。 | VLA 输出及两个 System 1 输入。 |
| `motion_proposal@v0.2` | `proposal_id`、`target_id`、`resource_id`、`model_version`（各 1–128 字符）、`horizon_ms`（1–1000）、`delta_rad`（1–32 个有限弧度值，各在 ±0.25 内）、未来的 `expires_at`。这是提议，不是命令。 | 两个 System 1 输出及预测器输入。 |

其余载荷字段、配置及作用见对应的[策略][doc:sdk.ei.library.direct-call-policies]、[预测器][doc:sdk.ei.library.direct-call-prediction]和记忆节点契约。

## Schema 权威来源与示例时间

可执行 JSON Schema 位于 [`grounded_goal.v0.2.schema.json`](../../../contract/foundation/schemas/node/grounded_goal.v0.2.schema.json) 与 [`motion_proposal.v0.2.schema.json`](../../../contract/foundation/schemas/node/motion_proposal.v0.2.schema.json)；`node/node.py` 加载规范描述符；[`test_isolated.py`](../../../tests/ei/ei/test_isolated.py) 用它们验证示例。以下示例使用夹具时钟 `2026-01-01T00:00:00+00:00`；实际调用时需改为当前源时间和未来的失效时间。所有列出的字段均必填；未知字段被拒绝。

| 共享字段 | JSON 类型 / 单位 | 用途 | 缺省 / 校验 |
| --- | --- | --- | --- |
| `source_id` | 字符串 / — | 来源身份。 | 必填； 1–128 字符。 |
| `source_time` | 日期时间字符串 / UTC 偏移 | 来源观测时间。 | 必填； 必须包含时区偏移； no older than `max_input_age_ms` 或超过当前时间 1 秒。 |
| `sequence` | 整数 / — | 来源序号。 | 必填； 不小于 0。 |
| `frame_id` | 字符串 / — | 坐标系。 | 必填； 1–128 characters; 不会隐式转换。 |

## `grounded_goal@v0.2` 结构

| 字段 | JSON 类型 / 单位 | 用途 | 缺省 / 校验 |
| --- | --- | --- | --- |
| `goal_id` | 字符串 / — | 目标身份。 | 必填； 1–128 字符。 |
| `target_id` | 字符串 / — | 目标对象身份。 | 必填； 1–128 字符。 |
| `confidence` | 数值 / 比例 | 模型置信度。 | 必填； 0–1（含边界）。 |
| `expires_at` | 日期时间字符串 / UTC 偏移 | 目标过期时间。 | 必填； offset-aware 且晚于校验时间。 |
| `model_version` | 字符串 / — | 产出模型版本。 | 必填； 1–128 字符。 |

包含共享溯源字段的有效 `grounded_goal@v0.2` 载荷示例如下：

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "goal_id": "goal-1",
  "target_id": "arm-1",
  "confidence": 0.8,
  "expires_at": "2026-01-01T00:00:02+00:00",
  "model_version": "fixture-v1"
}
```

## `motion_proposal@v0.2` 结构

| 字段 | JSON 类型 / 单位 | 用途 | 缺省 / 校验 |
| --- | --- | --- | --- |
| `proposal_id` | 字符串 / — | 提议身份。 | 必填； 1–128 字符。 |
| `target_id` | 字符串 / — | 目标对象身份。 | 必填； 1–128 字符。 |
| `resource_id` | 字符串 / — | 提议资源。 | 必填； 1–128 字符。 |
| `horizon_ms` | 整数 / 毫秒 | 预测时域。 | 必填； 1–1000。 |
| `delta_rad` | 数值数组 / 弧度 | 提议的关节增量。 | 必填； 1–32 个有限数值，每个在 −0.25 至 0.25 之间。 |
| `expires_at` | 日期时间字符串 / UTC 偏移 | 提议过期时间。 | 必填； offset-aware 且晚于校验时间。 |
| `model_version` | 字符串 / — | 产出模型版本。 | 必填； 1–128 字符。 |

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

<a id="model-inference-values"></a><a id="doc-types-cognition-model-inference-values"></a>

## 模型推理结构

`model_request@v0.2`、`model_control@v0.2`、`model_result@v0.2` 的可执行 schema 权威为根目录 [`contract/foundation/schemas/node/`](../../../contract/foundation/schemas/node)。[`node/cognition/model/model.py`](../../../ei/node/cognition/model/model.py) 执行包括图像及响应界限在内的运行时校验；EI setup 发布共享描述符。这些是[模型节点][doc:nodes.ei.cognition.model]使用的 `json_v1` / `application/json` 对象，与上文的隔离 policy/world 类型独立。未知字段拒绝，共享请求类型不内嵌端点、模型权重或特定后端身份。

**大容量模型输入。** [`model_input@v0.1`](../../../contract/foundation/schemas/node/model_input.v0.1.schema.json) 是独立 `json_v1` / `application/json` 请求载荷，编码上限为 4,194,304 字节。必填 `protocol:"model_input/1"`、相同规则的请求身份与角色、1–32 条 `messages`，以及 `image_ref`（显式 null，或含 `source_node`、`source_time_ns`、`clock`、`sequence`、`frame_id`、`data_sha256` 的记录）。每段文字非空、最多 1,048,576 字符；多部分内容为 1–8 项，沿用上述文字／图片形状。图模型适配器拒绝该端口中的内联图片；图片必须匹配独立连接的生产者及准确样本／哈希。未知字段（含图片引用额外字段）拒绝。时间／序号为非负整数，clock 为 `system|simulation|monotonic`，frame ID 为 1–128 字符，摘要为 64 位小写十六进制。此载荷不改变 `text_message@v0.1` 或 `model_request@v0.2`。字节容量独立于接收模型的 token 预算。

下列请求字段描述 `model_request@v0.2`。

| 请求字段 | 类型 / 单位 | 用途与校验 |
| --- | --- | --- |
| `request_id` | string / — | 必填 ASCII `[A-Za-z0-9][A-Za-z0-9._-]{0,127}`；用于关联与保留记录去重。 |
| `messages` | array / 消息 | 必填 1–32 条；整个紧凑 UTF-8 请求 JSON 不超过 512 KiB。 |
| `messages[].role` | string / — | 必填 `system`、`user` 或 `assistant`。 |
| `messages[].content` | string 或 array / — | 必填非空文本，最多 65,536 字符；或 1–8 个有类型的内容项。 |
| 文本项 | object / — | 精确为 `{type:"text",text:<非空字符串>}`；最多 65,536 字符。 |
| 图像项 | object / — | 精确为 `{type:"image_url",image_url:{url:<data URL>}}`；仅内联 base64 PNG/JPEG，要求合法 base64 和匹配文件签名，解码后 1–262,144 字节。图像解码与语义有效性仍由后端准入。拒绝远程 URL 和文件路径。 |

`model_control@v0.2` 只包含必填 `request_id`，使用相同校验，用于编译器的 `compile` 和 OpenAI 的 `cancel`。请求与控制值均没有缺省字段。

| 结果字段 | 类型 / 单位 | 用途与缺省行为 |
| --- | --- | --- |
| `request_id`、`run_id`、`revision` | string / — | 必填请求身份及精确 owner 运行/修订隔离值。 |
| `status` | string / — | 必填 `running`、`completed`、`incomplete`、`failed`、`cancelled` 或 `timeout`。 |
| `model` | string / — | 字段必填；未配置别名且未发现时为 null，解析完成后报告精确选定别名。 |
| `text` | string / — | 有效完成响应的最终内容；其他路径缺省。不返回后端思考作为答案。 |
| `finish_reason` | string / — | 有完成响应时为 `stop` 或 `length`，否则缺省；只有非空最终文本且 stop 才为 completed。 |
| `usage` | object / token | 解析结果包含 `prompt_tokens`、`completion_tokens`、`total_tokens` 非负整数；后端缺失计数默认 0。未解析完成前缺省。 |
| `elapsed_ms` | number / ms | 工作线程结束后的本地单调时钟耗时；初始 running 和立即取消快照缺省。 |
| `error_code` | string / — | 失败时为 `backend_unavailable`、`backend_http_error`、`invalid_response`、`request_too_large`、`response_too_large`、`model_unavailable` 或 `model_ambiguous`；其他状态缺省。 |
| `http_status` | integer / — | 仅非 200 HTTP 失败时包含后端状态码；否则缺省。 |

结果紧凑 JSON 不超过 65,536 字节。token 计数、传输确认、思考开关或生成文本都不是物理观察或执行器权限。不兼容字段或语义变更需要更新所属类型版本。

<a id="ei-owner-and-mission-objects"></a>

## Mission 图事件

[`mission_event@v0.1` 模式](../../../contract/foundation/schemas/node/mission_event.v0.1.schema.json)定义 EI 本地 JSON 记录，包含 `kind` 和对象 `data`。编码上限为 262,144 字节。各端口接收与生成的当前记录种类由节点组声明。[EI Mission][doc:nodes.ei.mission]

## EI 所有者与 Mission 对象

`gateway_endpoint@v0.2`、`discovery_result@v0.2`、`operation_result@v0.2`、`health_status@v0.2`、`mission_intent@v0.2`、`mission_lifecycle@v0.2` 和 `plan_state@v0.2` 保留现有目录身份，其规范描述符现位于[载荷目录](../../../contract/foundation/schemas/node/payloads.json)。各载荷均为 JSON 对象，使用 `json_v1`、`application/json`、版本 `0.2`，编码上限为 65,536 字节（`health_status` 为 65,561 字节，用于容纳最大健康更新及固定包装）；信封边界允许未知对象属性。信封不提供默认值、单位、执行权限或新增路由。接收方按所属 [gateway][doc:nodes.ei.bridge]、健康监视器、[Mission queue][doc:nodes.ei.mission] 或受门控 planner 契约验证领域字段。gateway 配置与 Mission intent 仍由所有者注入，planner 图执行仍不可用。这些信封独立于 `ei.stage.*@v0.1` 托管运行值。

<!-- doc-links:start -->
[doc:interfaces]: <../../api_cn.md>
[doc:nodes.ei.bridge]: <../../specs/node/ei/composition_cn.md>
[doc:nodes.ei.cognition.model]: <../../specs/node/ei/cognition/model_cn.md>
[doc:nodes.ei.mission]: <../../specs/node/ei/mission_cn.md>
[doc:sdk.ei.library.direct-call-policies]: <../../specs/node/ei/cognition/policy_cn.md#doc-sdk-ei-library-direct-call-policies>
[doc:sdk.ei.library.direct-call-prediction]: <../../specs/node/ei/cognition/world_cn.md#doc-sdk-ei-library-direct-call-prediction>
[doc:types.cognition:en]: <../../../docs/api/type/cognition.md>
<!-- doc-links:end -->
