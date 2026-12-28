# 模型

[English][doc:nodes.ei.cognition.model:en] | [EI 认知节点][doc:node.ei-cognition] | [`openai`](../../../../../ei/node/cognition/model/openai.py)、[`anthropic`](../../../../../ei/node/cognition/model/anthropic.py)

OpenAI 兼容节点接受图文本、结构化请求及可选图像。Anthropic 为预留声明。模型结果发送到 [Mission][doc:node.ei-mission.decision] 和模型监视器。

<a id="cognition-模型"></a>

## 端口

OpenAI 和预留的 Anthropic 节点共用以下图端口。

**`text`**（`openai / anthropic`），输入，可选连接，`text_message@v0.1`\
接收序列化的模型输入，请求 ID 须与信封消息 ID 匹配。

**`image`**（`openai / anthropic`），输入，可选连接，`image_frame@v0.2`\
提供模型输入引用的图像样本。

**`request`**（`openai / anthropic`），输入，可选连接，`model_input@v0.1`\
提交显式结构化任务请求。

**`observation`**（`openai / anthropic`），输入，可选连接，`model_input@v0.1`\
提交连续观测上下文，优先级低于显式任务。

**`cancel`**（`openai / anthropic`），输入，可选连接，`model_control@v0.2`\
取消匹配的本地推理请求。

**`text`**（`openai / anthropic`），输出，可选连接，`text_message@v0.1`\
在带归属信息的文本信封中发布最终回复。

**`speech`**（`openai / anthropic`），输出，可选连接，`text_message@v0.1`\
经 Unix 套接字事件向 [EOS Speak][doc:node.ei-bridge.output] 发布已完成的操作员回复。

**`result`**（`openai / anthropic`），输出，可选连接，`model_result@v0.2`\
发布可关联的完整推理结果。

**`info`**（`openai / anthropic`），输出，可选连接，`model_result@v0.2`\
发布匹配的状态和可用指标，不含生成文本。

## 类型

链接中的契约定义 JSON 序列化。示例用 protobuf 文本记法展示对应字段。

**`text`**（`openai / anthropic`），`text_message@v0.1`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
message_id: "request-1"
source_id: "operator"
source_time: "2026-12-15T09:00:00+08:00"
sequence: 1
text: "{\"protocol\":\"model_input/1\",\"request_id\":\"request-1\",\"messages\":[{\"role\":\"user\",\"content\":\"Observe the workspace.\"}],\"image_ref\":null}"
```

**`image`**（`openai / anthropic`），`image_frame@v0.2`。[EOS 图像帧契约][doc:types.hardware.imageframev02]

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 7
  frame_id: "camera_optical"
}
width_px: 2
height_px: 2
encoding: "jpeg"
data: "/9j/4AAQSkZJRgABAgAAAQABAAD//gAQTGF2YzYwLjMxLjEwMgD/2wBDAAgEBAQEBAUFBQUFBQYGBgYGBgYGBgYGBgYHBwcICAgHBwcGBgcHCAgICAkJCQgICAgJCQoKCgwMCwsODg4RERT/xABLAAEBAAAAAAAAAAAAAAAAAAAACAEBAAAAAAAAAAAAAAAAAAAAABABAAAAAAAAAAAAAAAAAAAAABEBAAAAAAAAAAAAAAAAAAAAAP/AABEIAAIAAgMBIgACEQADEQD/2gAMAwEAAhEDEQA/AJ/AB//Z"
```

**`request`**（`openai / anthropic`），`model_input@v0.1`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
protocol: "model_input/1"
request_id: "request-1"
messages {
  role: "user"
  content: "Observe the workspace."
}
image_ref: null
```

**`observation`**（`openai / anthropic`），`model_input@v0.1`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
protocol: "model_input/1"
request_id: "request-1"
messages {
  role: "user"
  content: "Observe the workspace."
}
image_ref: null
```

**`cancel`**（`openai / anthropic`），`model_control@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
```

**`text`**（`openai / anthropic`），`text_message@v0.1`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
message_id: "request-1"
source_id: "operator"
source_time: "2026-12-15T09:00:00+08:00"
sequence: 1
text: "Ready."
```

**`speech`**（`openai / anthropic`），`text_message@v0.1`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
message_id: "goal-1"
source_id: "ei/cognition/model/openai"
source_time: "2026-12-15T00:00:00Z"
sequence: 0
text: "Ready."
```

**`result`**（`openai / anthropic`），`model_result@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "Ready."
finish_reason: "stop"
```

**`info`**（`openai / anthropic`），`model_result@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
finish_reason: "stop"
```

## 限制与安全

Stop 关闭准入并取消本地推理 I/O。工作线程未能在配置时限内退出时，部署 Stop 保持未确认。

**迁移已保存的图。** 用 `ei.cognition.model.openai@v0.2` 替换原有的 `infer` 或 `llama` 实例。用含 API 前缀的 `base_url`（例如 `http://127.0.0.1:8080/v1`）替换 `address` 和 `port`。只保留 OpenAI 节点声明的设置。使用[编译器][doc:nodes.ei.cognition.context]时，将 `model_input` 接到模型的 `request`。把 `result` 接到消费方，并移除轮询调用。启动前验证并 Apply 修改后的图。

### 本地模型设置

推理节点通过声明的设置使用共享的[私有设置配置][doc:sdk.node.private-settings]。在 Launch 前通过 Workbench 保存配置。配置名称可移植，具体值保留在当前 home 的忽略私有设置目录中。节点在启动时解析设置，并在本次 Run 中保留。既有推理结果契约可包含模型别名；凭据和私有端点不进入保存图或配置检查。

| 节点类型 | 私有设置字段 |
| --- | --- |
| `ei.cognition.model.openai@v0.2` | `base_url`、`model`、`api_key` |
| `ei.cognition.model.anthropic@v0.2` | `address`、`port`、`model`；保留节点，服务提供方传输仍未实现。 |

默认 MuJoCo 演示选择 `mujoco-openai` 私有配置。手工编写图时，设置引用如下。

```json
{
  "private_profile": "mujoco-openai",
  "stream": true
}
```

本地 OpenAI 配置文件按 SDK 格式声明三个模型字段。

```dotenv
base_url="https://provider.example/v1"
model="replace-with-model-name"
api_key="replace-with-local-key"
```

### `ei.cognition.model.openai@v0.2`

私有 API 密钥为空字符串或 null 时选择无需认证的连接。填写的密钥须为非空格可打印 ASCII 字符。API 基础 URL 包含版本或网关前缀，节点追加 `/chat/completions`。认证 HTTP 连接须使用环回地址或 HTTPS。命名配置的 API 基础 URL 最多 4096 UTF-8 字节，非 null 模型别名最多 1024 UTF-8 字节，均不得包含控制字符。模型为 null 时沿用既有服务模型发现流程。不选择私有配置时仍可显式填写非秘密的 `model` 与 `base_url`。旧 `api_key_env`、`api_key_ref` 与 `connection_profile` 绑定用于兼容已保存图，新图使用通用私有配置。

在 `reasoning_options` 中逐行输入服务支持的值，再从列表选择 `reasoning_effort`。留空可使用服务默认值。`temperature` 默认为 1.0。设置 `stream: true` 以接收 SSE 响应。节点将助手正文和用量合并为一个最终图结果。[OpenAI Chat Completions 参数](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create)

`request_limit: 0` 表示每个 Run 接受的请求数不限。正值统计已接受的文本、请求和观测输入，包括随后被替换的排队观测。`max_tokens: 0` 使用服务的生成限制，正值发送 `max_completion_tokens`。`timeout_seconds: 0` 关闭请求时限，正值覆盖整次调用，包括需要时的模型发现。Cancel 和 Stop 仍会中断本地 HTTP I/O。

由服务提供方校验上下文。节点不另设 HTTP 请求正文或图像上传上限。共享 HTTP 响应预算限制缓冲区占用，输入和输出遵守共享图数据类型的限制。默认输入队列可容纳一帧达到数据类型上限的图像。

OpenAI 节点使用 `model_input/1`。文本信封标识必须匹配请求标识。引用图像时，声明的来源、帧元数据和解码后 JPEG 的 SHA-256 必须匹配。节点在后台处理前冻结图像字节。引用为空时不发送图像。无效绑定在 HTTP 调用前拒绝。纯文本配置拒绝图像连线。回答超限时，两个监视输出均报告 `failed` 和 `response_too_large`，不发布文本。

匹配的 `cancel` 中止本地推理，阻止迟到的回复，在 `result` 和 `info` 发布 `cancelled`。在分派前取消不会发起 HTTP 请求。其他请求标识被拒绝。工作线程释放后可执行下一请求。

### 监视发布

新增 `info` 输出使用 `model_result@v0.2`，省略生成的 `text`。请求标识、状态、模型、完成原因、令牌统计、本地单调时钟耗时和失败详情与相应的 `result` 一致。不可用字段保持缺失。节点自动发布终态结果。[模型监视器][doc:nodes.isos.ui.monitor] 通过显式 EI 输出转发节点消费这两个端口。

示例将模型的 `result` 和 `info` 直接连接到监视载体。

### `ei.cognition.model.anthropic@v0.2`

`input_protocol` 默认为 `model_input/1`，配置校验拒绝其他模式，包括 `legacy`。此预留 C2 节点提供通用的 text、image、cancel、result 和 info 端口，便于准备图。Anthropic 服务传输尚未实现。请求会立即返回 `failed/backend_unavailable`；节点不会读取凭据，也不会发起网络请求。请勿用于真实推理。

### 设置

**`ei.cognition.model.anthropic@v0.2`**

<!-- ei-node:ei.cognition.model.anthropic@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `private_profile` | string | — | false | — |
| `model` | string | — | false | — |
| `timeout_seconds` | number | `60.0` | false | 0.1..300 |
| `max_tokens` | integer | `1024` | false | 1..8192 |
| `stop_timeout_seconds` | number | `3.0` | false | 0.1..30 |
| `retained_results` | integer | `16` | false | 1..256 |
| `address` | string | `"127.0.0.1"` | false | — |
| `port` | integer | `8080` | false | 1..65535 |
| `temperature` | number | `0.3` | false | 0..2 |
| `enable_thinking` | boolean | `false` | false | — |
| `connect_timeout_seconds` | number | `2.0` | false | 0.1..30 |
| `max_request_bytes` | integer | `4194304` | false | 1024..8388608 |
| `max_image_bytes` | integer | `2097152` | false | 1..4194304 |
| `max_response_bytes` | integer | `1048576` | false | 1024..8388608 |
| `max_result_bytes` | integer | `65536` | false | 1024..65536 |
| `input_protocol` | string | `"model_input/1"` | false | — |
| `max_text_bytes` | integer | — | false | — |
| `poll_interval_seconds` | number | `0.05` | false | 0.01..1 |
| `context_window_tokens` | integer | `131072` | false | 2..131072 |
| `image_token_reserve` | integer | `8192` | false | 1..262144 |
| `modalities` | string | `"text_image"` | false | — |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.model.anthropic@v0.2:settings:end -->

**`ei.cognition.model.openai@v0.2`**

<!-- ei-node:ei.cognition.model.openai@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `private_profile` | string | — | false | — |
| `api_key_env` | string | — | false | — |
| `api_key_ref` | string | — | false | — |
| `connection_profile` | string | — | false | — |
| `model` | string | — | false | — |
| `timeout_seconds` | number | `0.0` | false | 0..— |
| `max_tokens` | integer | `0` | false | 0..— |
| `stop_timeout_seconds` | number | `3.0` | false | 0.1..30 |
| `retained_results` | integer | `16` | false | 1..256 |
| `base_url` | string | `"http://127.0.0.1:8080/v1"` | false | — |
| `api_key` | string | — | false | — |
| `reasoning_options` | array | `["none", "minimal", "low", "medium", "high", "xhigh", "max"]` | false | — |
| `reasoning_effort` | string | — | false | — |
| `temperature` | number | `1.0` | false | — |
| `stream` | boolean | `false` | false | — |
| `request_limit` | integer | `0` | false | 0..— |
| `input_protocol` | string | `"model_input/1"` | false | — |
| `modalities` | string | `"text_image"` | false | — |
| `poll_interval_seconds` | number | `0.05` | false | 0.01..— |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.model.openai@v0.2:settings:end -->

对话路由传递显式操作员请求的已完成回复。持续观测结果不会出现在对话中。

## 链接与验证

核对[推理载荷契约][doc:types.cognition.model-inference-values]，通过 [IsOS 模型监控参考页][doc:node.isos-ui.model]核对结果和信息的接线。

[Mission 决策节点][doc:node.ei-mission.decision] 对当前模型结果中的 Python 源码求值。

<!-- doc-links:start -->
[doc:node.ei-bridge.output]: <../../eos/hardware/speech_cn.md>
[doc:node.ei-cognition]: <../cognition_cn.md>
[doc:node.ei-mission.decision]: <../mission/decision_cn.md>
[doc:node.isos-ui.model]: <../../isos/ui/model_cn.md>
[doc:nodes.ei.cognition.context]: <context_cn.md>
[doc:nodes.ei.cognition.model:en]: <../../../../../docs/specs/node/ei/cognition/model.md>
[doc:nodes.isos.ui.monitor]: <../../isos/ui/monitor_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.node.private-settings]: <../../../../api/node/declaration_cn.md#doc-sdk-node-private-settings>
[doc:types.cognition]: <../../../../api/type/cognition_cn.md>
[doc:types.cognition.model-inference-values]: <../../../../api/type/cognition_cn.md#doc-types-cognition-model-inference-values>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera_cn.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
