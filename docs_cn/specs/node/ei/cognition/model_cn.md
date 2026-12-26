# 模型

[English][doc:nodes.ei.cognition.model:en] | [EI 认知节点][doc:node.ei-cognition] | [`infer`](../../../../../ei/node/cognition/model/infer/__init__.py)、[`llama`](../../../../../ei/node/cognition/model/llama/__init__.py)、[`openai`](../../../../../ei/node/cognition/model/openai.py)、[`anthropic`](../../../../../ei/node/cognition/model/anthropic.py)

内置 Infer 节点向 llama.cpp 提交有界的结构化请求。Llama 和 OpenAI 兼容节点接受图文本、结构化请求及可选图像。Anthropic 为预留声明。模型结果发送到 [Mission][doc:node.ei-mission.decision] 和模型监视器。

<a id="cognition-模型"></a>

## 端口

本地端口使用进程内事件。Infer 接受显式请求、轮询和取消输入。Llama、OpenAI 和预留的 Anthropic 共用以下图端口声明。可用的后端返回可关联的结果与配套信息快照，

**`request`**（`infer`），输入，可选连接，`model_request@v0.2`\
发起一次有界的生成请求。

**`poll`**（`infer`），输入，可选连接，`model_control@v0.2`\
按请求 ID 读取保留结果。

**`cancel`**（`infer`），输入，可选连接，`model_control@v0.2`\
取消保留请求 ID 对应的工作。

**`text`**（`llama / openai / anthropic`），输入，可选连接，`text_message@v0.1`\
接收序列化的模型输入，请求 ID 须与信封消息 ID 匹配。

**`image`**（`llama / openai / anthropic`），输入，可选连接，`image_frame@v0.2`\
提供模型输入引用的图像样本。

**`request`**（`llama / openai / anthropic`），输入，可选连接，`model_input@v0.1`\
提交显式结构化任务请求。

**`observation`**（`llama / openai / anthropic`），输入，可选连接，`model_input@v0.1`\
提交连续观测上下文，优先级低于显式任务。

**`cancel`**（`llama / openai / anthropic`），输入，可选连接，`model_control@v0.2`\
取消匹配的本地推理请求。

**`result`**（`infer`），输出，可选连接，`model_result@v0.2`\
发布保留的请求结果或状态。

**`info`**（`infer`），输出，可选连接，`model_result@v0.2`\
发布不含生成文本的配套推理快照。

**`text`**（`llama / openai / anthropic`），输出，可选连接，`text_message@v0.1`\
在带归属信息的文本信封中发布最终回复。

**`speech`**（`llama / openai / anthropic`），输出，可选连接，`text_message@v0.1`\
经 Unix 套接字事件向 [EOS Speak][doc:node.ei-bridge.output] 发布已完成的操作员回复。

**`result`**（`llama / openai / anthropic`），输出，可选连接，`model_result@v0.2`\
发布可关联的完整推理结果。

**`info`**（`llama / openai / anthropic`），输出，可选连接，`model_result@v0.2`\
发布匹配的状态和可用指标，不含生成文本。

## 类型

链接中的契约定义 JSON 序列化。示例用 protobuf 文本记法展示对应字段。

**`request`**（`infer`），`model_request@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
messages {
  role: "user"
  content: "Observe the workspace."
}
```

**`poll`**（`infer`），`model_control@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
```

**`cancel`**（`infer`），`model_control@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
```

**`text`**（`llama / openai / anthropic`），`text_message@v0.1`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
message_id: "request-1"
source_id: "operator"
source_time: "2026-12-15T09:00:00+08:00"
sequence: 1
text: "{\"protocol\":\"model_input/1\",\"request_id\":\"request-1\",\"messages\":[{\"role\":\"user\",\"content\":\"Observe the workspace.\"}],\"image_ref\":null}"
```

**`image`**（`llama / openai / anthropic`），`image_frame@v0.2`。[EOS 图像帧契约][doc:types.hardware.imageframev02]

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

**`request`**（`llama / openai / anthropic`），`model_input@v0.1`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
protocol: "model_input/1"
request_id: "request-1"
messages {
  role: "user"
  content: "Observe the workspace."
}
image_ref: null
```

**`observation`**（`llama / openai / anthropic`），`model_input@v0.1`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
protocol: "model_input/1"
request_id: "request-1"
messages {
  role: "user"
  content: "Observe the workspace."
}
image_ref: null
```

**`cancel`**（`llama / openai / anthropic`），`model_control@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
```

**`result`**（`infer`），`model_result@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "Ready."
finish_reason: "stop"
```

**`info`**（`infer`），`model_result@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
finish_reason: "stop"
```

**`text`**（`llama / openai / anthropic`），`text_message@v0.1`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
message_id: "request-1"
source_id: "operator"
source_time: "2026-12-15T09:00:00+08:00"
sequence: 1
text: "Ready."
```

**`speech`**（`llama / openai / anthropic`），`text_message@v0.1`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
message_id: "goal-1"
source_id: "ei/cognition/model/llama"
source_time: "2026-12-15T00:00:00Z"
sequence: 0
text: "Ready."
```

**`result`**（`llama / openai / anthropic`），`model_result@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "Ready."
finish_reason: "stop"
```

**`info`**（`llama / openai / anthropic`），`model_result@v0.2`。[共享 Cognition 数据类型契约][doc:types.cognition]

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

### ei.cognition.model.infer@v0.2

这是已实现的 EI 软件节点，位置为 `ei/cognition/model/<id>`，通过独立运行的 llama.cpp HTTP 服务执行一次有界文本或图像辅助推理。后端拥有权重与计算资源；节点拥有请求准入、本地 HTTP 生命周期与保留结果。节点不隐式下载模型、启动后端、执行规划、调用工具或驱动执行器。

声明位于 [`infer/__init__.py`](../../../../../ei/node/cognition/model/infer/__init__.py)，并从模型组的 `settings.py` 选择设置。`infer/runtime.py` 管理工作线程生命周期。

节点可通过带运行围栏的 EI owner `POST /v1/node-input` 执行。[上下文编译器][doc:nodes.ei.cognition.context] 提供显式请求，完成结果可连接 [Cognition 输出转换器][doc:node.ei-cognition.output]。转换器须接收同一编译器请求；只有推理结果快照不能授权提案。这些路由提供显式请求与结果链。独立的 [Mission 图][doc:nodes.ei.mission] 消费模型的 Python 源码。端口不表示任意注册路由。每个准入输入发布一个结果快照。终态结果会保留，并由 10 Hz SDK 定时器发布。就绪仅表示本地准入开放，不证明后端可用性或模态支持；后端不可用产生失败结果。

设置与构造阶段都拒绝未知字段。设置属于节点实例；请求不能覆盖端点、模型或预算。

以 `_seconds` 结尾的设置单位为秒，`_bytes` 为字节，`max_tokens` 为 token，`retained_results` 为记录数。`address` 只接受 IP 字面量或 `localhost`，不接受协议、路径或任意 DNS 名称。省略 `model` 时发现唯一已加载模型，没有或多个候选都明确失败。`enable_thinking` 默认为 `false`，用于直接控制；显式设置 `true` 可启用思考。该设置传给聊天模板，实际效果取决于后端支持。

规范机器人演示使用下文的 llama 专用节点。此通用推理节点构造时不访问后端，只有显式推理请求才进行发现或完成 HTTP。可配置预算可收紧请求/图像/结果协议边界，但不能扩大版本化负载上限。

HTTP 使用 `POST /v1/chat/completions`、`stream:false`、内联消息内容和配置或唯一发现的别名。初版仅支持无认证的普通 HTTP，不跟随重定向。[llama.cpp 服务参考](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md) 拥有后端语义。

### 负载与结果

[共享推理结构][doc:types.cognition.model-inference-values] 拥有完整字段和边界。请求携带 ASCII `request_id` 与 1–32 条消息，支持文本和内联 PNG/JPEG。结果携带请求、运行、修订身份、模型与状态；适用时包含最终文本、用量和结束原因。后端思考内容不充当最终答案。

每个实例最多一个活动调用；另一个新 ID 以 busy 拒绝且不发送 HTTP。相同保留 ID 与内容返回已有快照；同 ID 修改内容则拒绝。轮询和取消要求 ID 已保留。默认按插入顺序保留 16 条记录；准入新请求时淘汰最早的终态记录。身份只在当前运行内存中有效，淘汰后或新运行中没有去重保证。轮询从不提交推理。

状态为 `running`、`completed`、`incomplete`、`failed`、`cancelled`、`timeout`。仅非空最终文本且 `finish_reason:"stop"` 时完成。token 耗尽、最终内容为空或仅思考输出均为 incomplete。传输失败返回 `failed/backend_unavailable`；非 200 返回 `failed/backend_http_error`；格式错误或模型不匹配返回 `failed/invalid_response`；响应或结果过大返回 `failed/response_too_large`。发现时没有唯一已加载候选返回 `model_unavailable` 或 `model_ambiguous`。编码 HTTP 请求超过配置字节预算时，在网络提交前返回 `failed/request_too_large`。不自动重试或切换模型。owner HTTP 200 本身不证明推理已完成。

### 取消与 Stop

取消只针对选定请求。Stop 关闭准入、中断本地 I/O 并在 `stop_timeout_seconds` 内等待线程退出；无法确认线程退出时 owner Stop 不确认成功。截止时间和取消屏蔽迟到响应，只有后续显式输入才发布快照。关闭 HTTP 连接不能证明外部模型服务已停止计算；它与 EOS 物理 Stop 无关。节点销毁后不再保留结果。

### `ei.cognition.model.llama@v0.2`

Llama 使用 `model_input/1` 调用 llama.cpp。`text` 输入接收 `text_message@v0.1` 中的序列化请求。`request` 和 `observation` 直接接收结构化值。可选的 `image` 携带对应图像。完成时在 `result` 发布完整结果，在 `info` 发布元数据，在 `text` 发布最终回答。MuJoCo 图将 `result` 连接到 Mission 和 Model Monitor。

端点、模型别名、思考模式、采样、连接/请求/Stop 超时、结果保留和媒体预算沿用上述推理设置，但默认 `enable_thinking=false`、`max_image_bytes=2097152`（1–4194304）、`max_request_bytes=4194304`（1024–8388608）。将 `max_text_bytes` 设为正整数可进一步限制文本的 UTF-8 字节数。默认由结果和文本数据类型限制输出。轮询间隔默认为 `poll_interval_seconds=0.05`（0.01–1）。所有设置及 SDK 队列限制均显示在节点面板。

**请求准入。** 通过 `{owner:"ei",id:"model-input",version:"1"}` 连接[模型输入][doc:types.cognition]，显式配置模型别名。请求共用标识、媒体和取消检查。每个请求只走一个输入。HTTP 请求须符合 `max_request_bytes`，生成文本须符合输出数据类型以及显式设置的 `max_text_bytes`。

不再设置独立输入 token 上限。`context_window_tokens` 默认且最多为 131,072 tokens（128K，可向下配置至 2），表示获准的客户端窗口上限，不是后端实测值。输出预留大于或等于窗口时，配置直接拒绝。Check 前须删除此前的 `input_token_budget` 设置，并替换旧的 262,144-token 窗口覆盖值。推理前使用同一服务、模型及选项的 `/apply-template` 和 `/tokenize`，统计模板处理后的文字 token，不统计传输 JSON 转义。计数接口缺失或返回无效结果时，在生成前拒绝。不回退到字符估算。输入加上 `max_tokens` 输出预留不得超过窗口；默认 `max_tokens:1024` 时，可用输入额度为 130,048 tokens。图片按显式 `image_token_reserve` 每张预留，默认 8,192（1–262,144），加在实测文字 token 上；这不是精确视觉 token 计数，须针对所选模型验证。发布答案前再次检查后端报告的输入用量。不自动截断能力或观测。

模型状态的 `budget` 显示请求身份、窗口上限及派生的 `available_input_tokens`、输出／图片预留、可用时的实测文字／输入计数及后端报告用量。`error` 区分 `token_count_unavailable` 和 `context_token_budget_exceeded`；请求／结果契约不变，分别沿用 `backend_unavailable` 和 `request_too_large`。HTTP 和节点字节拒绝仍属传输错误。诊断不包含提示正文或图片。计数与生成共用可取消 HTTP 生命周期及整次调用时限。相同保留请求复用结果；预算配置变更需要新的节点 Run。

### 本地模型设置

推理节点通过声明的设置使用共享的[私有设置配置][doc:sdk.node.private-settings]。在 Launch 前通过 Workbench 保存配置。配置名称可移植，具体值保留在当前 home 的忽略私有设置目录中。节点在启动时解析设置，并在本次 Run 中保留。既有推理结果契约可包含模型别名；凭据和私有端点不进入保存图或配置检查。

| 节点类型 | 私有设置字段 |
| --- | --- |
| `ei.cognition.model.openai@v0.2` | `base_url`、`model`、`api_key` |
| `ei.cognition.model.infer@v0.2`、`ei.cognition.model.llama@v0.2` | `address`、`port`、`model` |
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

由服务提供方校验上下文。节点不另设 HTTP 请求正文或图像上传上限。共享 HTTP 响应预算限制缓冲区占用，输入和输出遵守共享图数据类型的限制。默认输入队列可容纳一帧达到数据类型上限的图像。节点直接向兼容服务发送请求，无需 llama 模板或分词接口。

两个节点都使用 `model_input/1`。文本信封标识必须匹配请求标识。引用图像时，声明的来源、帧元数据和解码后 JPEG 的 SHA-256 必须匹配。节点在后台处理前冻结图像字节。引用为空时不发送图像。无效绑定在 HTTP 调用前拒绝。纯文本配置拒绝图像连线。回答超限时，两个监视输出均报告 `failed` 和 `response_too_large`，不发布文本。

匹配的 `cancel` 中止本地推理，阻止迟到的回复，在 `result` 和 `info` 发布 `cancelled`。在分派前取消不会发起 HTTP 请求。其他请求标识被拒绝。工作线程释放后可执行下一请求。

### 监视发布

新增 `info` 输出使用 `model_result@v0.2`，省略生成的 `text`。请求标识、状态、模型、完成原因、令牌统计、本地单调时钟耗时和失败详情与相应的 `result` 一致。不可用字段保持缺失。10 Hz SDK 定时器发布保留的终态，无须 poll 输入；HTTP 工作线程本身不发布。显式 poll 和 cancel 保持原有快照行为。[模型监视器][doc:nodes.isos.ui.monitor] 通过显式 EI 输出转发节点消费这两个端口。

示例将模型的 `result` 和 `info` 直接连接到监视载体。

### `ei.cognition.model.anthropic@v0.2`

`input_protocol` 默认为 `model_input/1`，配置校验拒绝其他模式，包括 `legacy`。此预留 C2 节点提供通用的 text、image、cancel、result 和 info 端口，便于准备图。Anthropic 服务传输尚未实现。请求会立即返回 `failed/backend_unavailable`；节点不会读取凭据，也不会发起网络请求。请勿用于真实推理。目前可用的推理节点仍是 llama 和 OpenAI 兼容节点。

### 设置

**`ei.cognition.model.infer@v0.2`**

<!-- ei-node:ei.cognition.model.infer@v0.2:settings:start -->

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
| `max_request_bytes` | integer | `524288` | false | 1024..524288 |
| `max_image_bytes` | integer | `262144` | false | 1..262144 |
| `max_response_bytes` | integer | `1048576` | false | 1024..8388608 |
| `max_result_bytes` | integer | `65536` | false | 1024..65536 |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.model.infer@v0.2:settings:end -->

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

**`ei.cognition.model.llama@v0.2`**

<!-- ei-node:ei.cognition.model.llama@v0.2:settings:start -->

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
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.model.llama@v0.2:settings:end -->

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
[doc:node.ei-cognition.output]: <output_cn.md>
[doc:node.ei-mission.decision]: <../mission/decision_cn.md>
[doc:node.isos-ui.model]: <../../isos/ui/model_cn.md>
[doc:nodes.ei.cognition.context]: <context_cn.md>
[doc:nodes.ei.cognition.model:en]: <../../../../../docs/specs/node/ei/cognition/model.md>
[doc:nodes.ei.mission]: <../mission_cn.md>
[doc:nodes.isos.ui.monitor]: <../../isos/ui/monitor_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.node.private-settings]: <../../../../api/node/declaration_cn.md#doc-sdk-node-private-settings>
[doc:types.cognition]: <../../../../api/type/cognition_cn.md>
[doc:types.cognition.model-inference-values]: <../../../../api/type/cognition_cn.md#doc-types-cognition-model-inference-values>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera_cn.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
