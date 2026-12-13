<a id="cognition-模型"></a>

# 对文本和图像执行模型推理

[English][doc:nodes.ei.cognition.model:en] | [EI 认知节点][doc:node.ei-cognition] > 对文本和图像执行模型推理

**节点声明** [`infer`](../../../../../ei/node/cognition/model/infer/__init__.py)、[`llama`](../../../../../ei/node/cognition/model/llama/__init__.py)、[`openai`](../../../../../ei/node/cognition/model/openai.py)、[`anthropic`](../../../../../ei/node/cognition/model/anthropic.py)

结构化请求与保留的结果快照使用通用推理节点。图文本和可选图像使用 llama.cpp 或兼容 OpenAI 的节点。预留的 Anthropic 声明尚无实时推理实现。

## ei.cognition.model.infer@v0.2

这是已实现的 EI 软件节点，位置为 `ei/cognition/model/<id>`，通过独立运行的 llama.cpp HTTP 服务执行一次有界文本或图像辅助推理。后端拥有权重与计算资源；节点拥有请求准入、本地 HTTP 生命周期与保留结果。节点不隐式下载模型、启动后端、执行规划、调用工具或驱动执行器。

声明位于 [`infer/__init__.py`](../../../../../ei/node/cognition/model/infer/__init__.py)，也在同一文件中声明节点设置。`infer/runtime.py` 管理工作线程生命周期。

### 端口与可用性

<!-- ei-node:ei.cognition.model.infer@v0.2:ports:start -->

| 方向 | 端口 | 数据类型 | 数据类 | 载体 / 交付 | 连接 / 必需 |
| --- | --- | --- | --- | --- | --- |
| 输入 | `request` | `model_request@v0.2` | event | `in_process` / `event` | many / false |
| 输入 | `poll` | `model_control@v0.2` | event | `in_process` / `event` | many / false |
| 输入 | `cancel` | `model_control@v0.2` | event | `in_process` / `event` | many / false |
| 输出 | `result` | `model_result@v0.2` | event | `in_process` / `event` | many / false |
| 输出 | `info` | `model_result@v0.2` | event | `in_process` / `event` | many / false |

<!-- ei-node:ei.cognition.model.infer@v0.2:ports:end -->

节点可通过带运行围栏的 EI owner `POST /v1/node-input` 执行。[上下文编译器][doc:nodes.ei.cognition.context] 提供显式请求，完成结果可连接 [Bridge 命令转换器][doc:nodes.ei.bridge.command]。转换器须接收同一编译器请求；只有推理结果快照不能授权提案。这些路由提供有界请求/响应组合，Mission 调度与自动控制迭代仍不可用。端口不表示任意注册路由。每个准入输入发布一个结果快照。终态结果会保留，并由 10 Hz SDK 定时器发布。就绪仅表示本地准入开放，不证明后端可用性或模态支持；后端不可用产生失败结果。

### 设置

设置与构造阶段都拒绝未知字段。设置属于节点实例；请求不能覆盖端点、模型或预算。

<!-- ei-node:ei.cognition.model.infer@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `address` | string | `"127.0.0.1"` | false | — |
| `port` | integer | `8080` | false | 1..65535 |
| `model` | string | — | false | — |
| `timeout_seconds` | number | `60.0` | false | 0.1..300 |
| `max_tokens` | integer | `1024` | false | 1..8192 |
| `temperature` | number | `0.3` | false | 0..2 |
| `enable_thinking` | boolean | `false` | false | — |
| `connect_timeout_seconds` | number | `2.0` | false | 0.1..30 |
| `stop_timeout_seconds` | number | `3.0` | false | 0.1..30 |
| `retained_results` | integer | `16` | false | 1..256 |
| `max_request_bytes` | integer | `524288` | false | 1024..524288 |
| `max_image_bytes` | integer | `262144` | false | 1..262144 |
| `max_response_bytes` | integer | `1048576` | false | 1024..8388608 |
| `max_result_bytes` | integer | `65536` | false | 1024..65536 |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.model.infer@v0.2:settings:end -->

以 `_seconds` 结尾的设置单位为秒，`_bytes` 为字节，`max_tokens` 为 token，`retained_results` 为记录数。`address` 只接受 IP 字面量或 `localhost`，不接受协议、路径或任意 DNS 名称。省略 `model` 时发现唯一已加载模型，没有或多个候选都明确失败。`enable_thinking` 默认为 `false`，用于直接控制；显式设置 `true` 可启用思考。该设置传给聊天模板，实际效果取决于后端支持。

规范机器人演示使用下文的 llama 专用节点。此通用推理节点构造时不访问后端，只有显式推理请求才进行发现或完成 HTTP。可配置预算可收紧请求/图像/结果协议边界，但不能扩大版本化负载上限。

HTTP 使用 `POST /v1/chat/completions`、`stream:false`、内联消息内容和配置或唯一发现的别名。初版仅支持无认证的普通 HTTP，不跟随重定向。[llama.cpp 服务参考](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md) 拥有后端语义。

### 负载与结果

[共享推理结构][doc:types.cognition.model-inference-values] 拥有完整字段和边界。请求携带 ASCII `request_id` 与 1–32 条消息，支持文本和内联 PNG/JPEG。结果携带请求、运行、修订身份、模型与状态；适用时包含最终文本、用量和结束原因。后端思考内容不充当最终答案。

每个实例最多一个活动调用；另一个新 ID 以 busy 拒绝且不发送 HTTP。相同保留 ID 与内容返回已有快照；同 ID 修改内容则拒绝。轮询和取消要求 ID 已保留。默认按插入顺序保留 16 条记录；准入新请求时淘汰最早的终态记录。身份只在当前运行内存中有效，淘汰后或新运行中没有去重保证。轮询从不提交推理。

状态为 `running`、`completed`、`incomplete`、`failed`、`cancelled`、`timeout`。仅非空最终文本且 `finish_reason:"stop"` 时完成。token 耗尽、最终内容为空或仅思考输出均为 incomplete。传输失败返回 `failed/backend_unavailable`；非 200 返回 `failed/backend_http_error`；格式错误或模型不匹配返回 `failed/invalid_response`；响应或结果过大返回 `failed/response_too_large`。发现时没有唯一已加载候选返回 `model_unavailable` 或 `model_ambiguous`。编码 HTTP 请求超过配置字节预算时，在网络提交前返回 `failed/request_too_large`。不自动重试或切换模型。owner HTTP 200 本身不证明推理已完成。

### 取消与 Stop

取消只针对选定请求。Stop 关闭准入、中断本地 I/O 并在 `stop_timeout_seconds` 内等待线程退出；无法确认线程退出时 owner Stop 不确认成功。截止时间和取消屏蔽迟到响应，只有后续显式输入才发布快照。关闭 HTTP 连接不能证明外部模型服务已停止计算；它与 EOS 物理 Stop 无关。节点销毁后不再保留结果。

## `ei.cognition.model.llama@v0.2`

此 SDK 节点专门调用 llama.cpp，在 `text` 输出最终答案。输入 `text` 和输出均使用相同的 `text_message@v0.1`；普通字符串作为用户消息，上下文节点的 JSON 字符串则提供有序 `messages`。可选 `image` 使用独立 `image_frame@v0.2` 并附加到最后一条用户消息。legacy 模式下，上下文 JSON 请求设置 `use_image:false` 时，即使节点已有缓存帧，也只发送文本。`cancel` 接受 `model_control@v0.2`，关闭当前 Run 的本地推理。节点不解释机器人命令，也不提交动作。

端点、模型别名、思考模式、采样、连接/请求/Stop 超时、结果保留和媒体预算沿用上述推理设置，但默认 `enable_thinking=false`、`max_image_bytes=2097152`（1–4194304）、`max_request_bytes=4194304`（1024–8388608）。新增 `max_text_bytes=16000`（1–16000 编码字节）和 `poll_interval_seconds=0.05`（0.01–1）。所有设置及 SDK 队列限制均显示在节点面板。每次一条请求；未完成、超限或失败的推理输出失败文本，不输出可执行命令；不发布推理过程。

**大容量请求与 token 准入。** 可选 `request` 输入直接接收[大容量模型输入][doc:types.cognition]，本地协议为 `{owner:"ei",id:"model-input",version:"1"}`。须配置 `input_protocol:"model_input/1"` 和明确模型别名。它与文字请求共用忙碌、重复身份、图片绑定、取消和 Stop 准入，但不经过小型文字信封。每个生产者连接一条请求路径，避免重复输出。接收适配器仍执行共享载荷／SDK 和 HTTP 边界（`max_request_bytes`）；Context 不再额外设置独立的 2 MiB 任务限制。`max_text_bytes` 限制生成文字及旧文字路径，不约束此输入。

不再设置独立输入 token 上限。`context_window_tokens` 默认且最多为 131,072 tokens（128K，可向下配置至 2），表示获准的客户端窗口上限，不是后端实测值。输出预留大于或等于窗口时，配置直接拒绝。Check 前须删除此前的 `input_token_budget` 设置，并替换旧的 262,144-token 窗口覆盖值。推理前使用同一服务、模型及选项的 `/apply-template` 和 `/tokenize`，统计模板处理后的文字 token，不统计传输 JSON 转义。计数接口缺失或返回无效结果时，在生成前拒绝；走此端口的 OpenAI 兼容服务也须提供这些 llama 兼容接口，Anthropic 占位节点仍不可用。不回退到字符估算。输入加上 `max_tokens` 输出预留不得超过窗口；默认 `max_tokens:1024` 时，可用输入额度为 130,048 tokens。图片按显式 `image_token_reserve` 每张预留，默认 8,192（1–262,144），加在实测文字 token 上；这不是精确视觉 token 计数，须针对所选模型验证。发布答案前再次检查后端报告的输入用量。不自动截断能力或观测。

模型状态的 `budget` 显示请求身份、窗口上限及派生的 `available_input_tokens`、输出／图片预留、可用时的实测文字／输入计数及后端报告用量。`error` 区分 `token_count_unavailable` 和 `context_token_budget_exceeded`；请求／结果契约不变，分别沿用 `backend_unavailable` 和 `request_too_large`。HTTP 和节点字节拒绝仍属传输错误。诊断不包含提示正文或图片。计数与生成共用可取消 HTTP 生命周期及整次调用时限。相同保留请求复用结果；预算配置变更需要新的节点 Run。

## `ei.cognition.model.openai@v0.2`

OpenAI 兼容节点使用相同的 `text`、`image`、`cancel`、`result` 和 `info` 端口。它调用 `/v1/chat/completions`，省略 llama 的思考扩展字段。可配置 IP 地址（或 localhost）、端口、HTTP／HTTPS、模型别名、可选凭据环境变量引用 `api_key_env` 和模态 `modalities`（`text` 或 `text_image`）。Bearer 凭据要求 HTTPS 或本机回环 HTTP。Stop 关闭本地推理 I/O。

两个节点都支持 `input_protocol: "model_input/1"`。OpenAI 兼容节点只使用这一模式，llama 节点默认使用现有演示的 `legacy` 模式。C2 模式下，文本信封 ID 须与请求 ID 一致。非空图像引用须匹配唯一声明的图像生产者、帧采样元数据和解码后 JPEG 的 SHA-256。文本准入时冻结匹配的图像字节。空引用发送纯文本。绑定无效会在 HTTP 调用前被拒绝。只有身份匹配且正常完成的回答才进入文本输出。图验证会拒绝 C2 节点绑定多个图像来源，也会拒绝纯文本节点连接图像。若已完成回答的 UTF-8 字节数超过 `max_text_bytes`，两个监控输出均报告 `failed`，错误码为 `response_too_large`。此时 C2 不会在 `text` 端口发布回答。

C2 模式下，`cancel` 只作用于匹配的待处理请求。后台发送前取消时，`result` 和 `info` 发布 `cancelled`，且不会发起 HTTP 调用。推理期间取消会终止本地 I/O 并屏蔽迟到回复。其他 ID 会被拒绝，工作线程释放后可以处理新请求。llama 的 legacy 模式保留整个 Run 的取消行为。

### 监视发布

新增 `info` 输出使用 `model_result@v0.2`，省略生成的 `text`。请求标识、状态、模型、完成原因、令牌统计、本地单调时钟耗时和失败详情与相应的 `result` 一致。不可用字段保持缺失。10 Hz SDK 定时器发布保留的终态，无须 poll 输入；HTTP 工作线程本身不发布。显式 poll 和 cancel 保持原有快照行为。[模型监视器][doc:nodes.isos.ui.monitor] 通过显式 EI 输出转发节点消费这两个端口。

llama 专用节点 `ei.cognition.model.llama@v0.2` 同样发布遵循上述契约的 `result` 和 `info`，并保留用于命令转换的原有 `text` 输出。协作完成循环在推理开始、完成和状态变化时发布；相同的重复轮询不再发布。Cancel 报告取消监视快照并关闭本地推理 I/O。监视转发节点支持这两种推理节点。

## `ei.cognition.model.anthropic@v0.2`

`input_protocol` 默认为 `model_input/1`，配置校验拒绝其他模式，包括 `legacy`。此预留 C2 节点提供通用的 text、image、cancel、result 和 info 端口，便于准备图。Anthropic 服务传输尚未实现。请求会立即返回 `failed/backend_unavailable`；节点不会读取凭据，也不会发起网络请求。请勿用于真实推理。目前可用的推理节点仍是 llama 和 OpenAI 兼容节点。

## 配置参考

**`ei.cognition.model.anthropic@v0.2`**

<!-- ei-node:ei.cognition.model.anthropic@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `address` | string | `"127.0.0.1"` | false | — |
| `port` | integer | `8080` | false | 1..65535 |
| `model` | string | — | false | — |
| `timeout_seconds` | number | `60.0` | false | 0.1..300 |
| `max_tokens` | integer | `1024` | false | 1..8192 |
| `temperature` | number | `0.3` | false | 0..2 |
| `enable_thinking` | boolean | `false` | false | — |
| `connect_timeout_seconds` | number | `2.0` | false | 0.1..30 |
| `stop_timeout_seconds` | number | `3.0` | false | 0.1..30 |
| `retained_results` | integer | `16` | false | 1..256 |
| `max_request_bytes` | integer | `4194304` | false | 1024..8388608 |
| `max_image_bytes` | integer | `2097152` | false | 1..4194304 |
| `max_response_bytes` | integer | `1048576` | false | 1024..8388608 |
| `max_result_bytes` | integer | `65536` | false | 1024..65536 |
| `input_protocol` | string | `"model_input/1"` | false | — |
| `max_text_bytes` | integer | `16000` | false | 1..16000 |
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
| `address` | string | `"127.0.0.1"` | false | — |
| `port` | integer | `8080` | false | 1..65535 |
| `model` | string | — | false | — |
| `timeout_seconds` | number | `60.0` | false | 0.1..300 |
| `max_tokens` | integer | `1024` | false | 1..8192 |
| `temperature` | number | `0.3` | false | 0..2 |
| `enable_thinking` | boolean | `false` | false | — |
| `connect_timeout_seconds` | number | `2.0` | false | 0.1..30 |
| `stop_timeout_seconds` | number | `3.0` | false | 0.1..30 |
| `retained_results` | integer | `16` | false | 1..256 |
| `max_request_bytes` | integer | `4194304` | false | 1024..8388608 |
| `max_image_bytes` | integer | `2097152` | false | 1..4194304 |
| `max_response_bytes` | integer | `1048576` | false | 1024..8388608 |
| `max_result_bytes` | integer | `65536` | false | 1024..65536 |
| `input_protocol` | string | `"legacy"` | false | — |
| `max_text_bytes` | integer | `16000` | false | 1..16000 |
| `poll_interval_seconds` | number | `0.05` | false | 0.01..1 |
| `context_window_tokens` | integer | `131072` | false | 2..131072 |
| `image_token_reserve` | integer | `8192` | false | 1..262144 |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.model.llama@v0.2:settings:end -->

**`ei.cognition.model.openai@v0.2`**

<!-- ei-node:ei.cognition.model.openai@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `address` | string | `"127.0.0.1"` | false | — |
| `port` | integer | `8080` | false | 1..65535 |
| `model` | string | — | false | — |
| `timeout_seconds` | number | `60.0` | false | 0.1..300 |
| `max_tokens` | integer | `1024` | false | 1..8192 |
| `temperature` | number | `0.3` | false | 0..2 |
| `enable_thinking` | boolean | `false` | false | — |
| `connect_timeout_seconds` | number | `2.0` | false | 0.1..30 |
| `stop_timeout_seconds` | number | `3.0` | false | 0.1..30 |
| `retained_results` | integer | `16` | false | 1..256 |
| `max_request_bytes` | integer | `4194304` | false | 1024..8388608 |
| `max_image_bytes` | integer | `2097152` | false | 1..4194304 |
| `max_response_bytes` | integer | `1048576` | false | 1024..8388608 |
| `max_result_bytes` | integer | `65536` | false | 1024..65536 |
| `input_protocol` | string | `"model_input/1"` | false | — |
| `max_text_bytes` | integer | `16000` | false | 1..16000 |
| `poll_interval_seconds` | number | `0.05` | false | 0.01..1 |
| `context_window_tokens` | integer | `131072` | false | 2..131072 |
| `image_token_reserve` | integer | `8192` | false | 1..262144 |
| `scheme` | string | `"http"` | false | — |
| `api_key_env` | string | — | false | — |
| `modalities` | string | `"text_image"` | false | — |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.model.openai@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-cognition]: <../cognition_cn.md>
[doc:nodes.ei.bridge.command]: <../bridge/command_cn.md>
[doc:nodes.ei.cognition.context]: <context_cn.md>
[doc:nodes.ei.cognition.model:en]: <../../../../../docs/specs/node/ei/cognition/model.md>
[doc:nodes.isos.ui.monitor]: <../../isos/ui/monitor_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.cognition]: <../../../../api/type/cognition_cn.md>
[doc:types.cognition.model-inference-values]: <../../../../api/type/cognition_cn.md#doc-types-cognition-model-inference-values>
<!-- doc-links:end -->
