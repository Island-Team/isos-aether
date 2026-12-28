# Model

[中文][doc:nodes.ei.cognition.model:zh] | [EI cognition nodes][doc:node.ei-cognition] | [`openai`](../../../../../ei/node/cognition/model/openai.py), [`anthropic`](../../../../../ei/node/cognition/model/anthropic.py)

The OpenAI-compatible node accepts graph text, structured requests and optional images. The Anthropic declaration is reserved. The model result feeds [Mission][doc:node.ei-mission.decision] and the model monitor.

<a id="cognition-model"></a>

## Ports

OpenAI and the reserved Anthropic node share the following graph ports.

**`text`** on `openai / anthropic`, input, optional connection, `text_message@v0.1`\
Accepts a serialized model input whose request ID matches the envelope message ID.

**`image`** on `openai / anthropic`, input, optional connection, `image_frame@v0.2`\
Supplies the image sample referenced by a model input.

**`request`** on `openai / anthropic`, input, optional connection, `model_input@v0.1`\
Submits an explicit structured task request.

**`observation`** on `openai / anthropic`, input, optional connection, `model_input@v0.1`\
Submits continuous observation context with lower priority than an explicit task.

**`cancel`** on `openai / anthropic`, input, optional connection, `model_control@v0.2`\
Cancels the matching local inference request.

**`text`** on `openai / anthropic`, output, optional connection, `text_message@v0.1`\
Publishes the final generated reply in an attributed text envelope.

**`speech`** on `openai / anthropic`, output, optional connection, `text_message@v0.1`\
Publishes the completed operator-facing reply to [EOS Speak][doc:node.ei-bridge.output] over a Unix socket event.

**`result`** on `openai / anthropic`, output, optional connection, `model_result@v0.2`\
Publishes the correlated full inference result.

**`info`** on `openai / anthropic`, output, optional connection, `model_result@v0.2`\
Publishes matching status and available metrics without generated text.

## Types

The linked contracts own JSON serialization. The examples use protobuf text notation for the corresponding fields.

**`text`** on `openai / anthropic`, `text_message@v0.1`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
message_id: "request-1"
source_id: "operator"
source_time: "2026-12-15T09:00:00+08:00"
sequence: 1
text: "{\"protocol\":\"model_input/1\",\"request_id\":\"request-1\",\"messages\":[{\"role\":\"user\",\"content\":\"Observe the workspace.\"}],\"image_ref\":null}"
```

**`image`** on `openai / anthropic`, `image_frame@v0.2`. [EOS image frame contract][doc:types.hardware.imageframev02]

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

**`request`** on `openai / anthropic`, `model_input@v0.1`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
protocol: "model_input/1"
request_id: "request-1"
messages {
  role: "user"
  content: "Observe the workspace."
}
image_ref: null
```

**`observation`** on `openai / anthropic`, `model_input@v0.1`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
protocol: "model_input/1"
request_id: "request-1"
messages {
  role: "user"
  content: "Observe the workspace."
}
image_ref: null
```

**`cancel`** on `openai / anthropic`, `model_control@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
```

**`text`** on `openai / anthropic`, `text_message@v0.1`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
message_id: "request-1"
source_id: "operator"
source_time: "2026-12-15T09:00:00+08:00"
sequence: 1
text: "Ready."
```

**`speech`** on `openai / anthropic`, `text_message@v0.1`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
message_id: "goal-1"
source_id: "ei/cognition/model/openai"
source_time: "2026-12-15T00:00:00Z"
sequence: 0
text: "Ready."
```

**`result`** on `openai / anthropic`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "Ready."
finish_reason: "stop"
```

**`info`** on `openai / anthropic`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
finish_reason: "stop"
```

## Limits and safety

Stop closes admission and cancels local inference I/O. Deployment Stop stays unconfirmed if the worker fails to join within the configured deadline.

**Migrating a saved graph.** Replace the former `infer` or `llama` instance with `ei.cognition.model.openai@v0.2`. Replace `address` and `port` with `base_url` including the API prefix, for example `http://127.0.0.1:8080/v1`. Keep only settings declared by the OpenAI node. For the [Compiler][doc:nodes.ei.cognition.context], wire `model_input` to the model’s `request`. Connect `result` to the consumer and remove any poll calls. Validate and Apply the edited graph before Launch.

### Local model settings

The inference nodes use the shared [private settings profile][doc:sdk.node.private-settings] through their declared settings. Save the profile in Workbench before Launch. The profile name is portable, while its values remain in the active home's ignored private-settings directory. A node resolves its settings at startup and keeps them for its Run. Model aliases may appear in the existing inference result contract; credentials and private endpoints stay outside the saved graph and configuration inspection.

| Node type | Private fields |
| --- | --- |
| `ei.cognition.model.openai@v0.2` | `base_url`, `model`, `api_key` |
| `ei.cognition.model.anthropic@v0.2` | `address`, `port`, `model`; reserved node, provider transport remains unavailable. |

The default MuJoCo demo selects the `mujoco-openai` private profile. For an authored graph the settings reference is:

```json
{
  "private_profile": "mujoco-openai",
  "stream": true
}
```

A local file supplying the OpenAI profile declares the three model fields using the SDK format:

```dotenv
base_url="https://provider.example/v1"
model="replace-with-model-name"
api_key="replace-with-local-key"
```

### `ei.cognition.model.openai@v0.2`

An empty or null private API key selects unauthenticated access. A supplied key must be printable non-space ASCII. Include the version or gateway prefix in the API base URL; the node appends `/chat/completions`. Authenticated HTTP requires loopback or HTTPS. A named profile accepts at most 4096 UTF-8 bytes for the API base URL and 1024 for a non-null model alias, without control characters. A null model selects the provider model through the existing discovery path. The explicitly authored nonsecret `model` and `base_url` fields remain available without a private profile. The older `api_key_env`, `api_key_ref`, and `connection_profile` bindings are retained for previously saved graphs; use the generic private profile for new graphs.

Enter the provider-supported `reasoning_options`, one per line, then choose `reasoning_effort` from the resulting list. Leave the selection empty to use provider defaults. `temperature` defaults to 1.0. Set `stream: true` for an SSE response. The node assembles the assistant content and usage into one final graph result. [OpenAI Chat Completions parameters](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create)

`request_limit: 0` permits unlimited accepted requests per Run. A positive value counts accepted text, request and observation inputs, including queued observations that are later replaced. `max_tokens: 0` leaves the provider's completion limit in effect and a positive value sends `max_completion_tokens`. `timeout_seconds: 0` disables the request deadline. A positive timeout covers the entire call, including model discovery when needed. Cancel and Stop still interrupt local HTTP I/O.

The provider performs context admission. The node adds no HTTP request-body or image upload cap. The shared HTTP response budget bounds buffering, and the shared graph datatypes bound input and output values. The default input queue can hold one full-size image frame.

The OpenAI node uses `model_input/1`. The text envelope ID must match the request ID. When an image is referenced, the declared source, frame metadata and decoded JPEG SHA-256 must match. The node freezes those bytes before background work. A null reference omits the image. Invalid bindings reject before HTTP. Text-only configurations reject image links. An oversized answer produces `failed` and `response_too_large` on both monitor outputs and no text publication.

A matching `cancel` aborts local inference, fences late replies and publishes `cancelled` on `result` and `info`. Before dispatch, cancellation avoids the HTTP call. Other request IDs are rejected. The next request can run when the worker releases its slot.

### Monitor publications

The additional `info` output carries `model_result@v0.2` with generated `text` omitted. Request identity, status, model, finish reason, token usage, local monotonic elapsed time and failure details match the corresponding `result`. Unavailable fields remain absent. The node publishes terminal results automatically. The [model monitor][doc:nodes.isos.ui.monitor] consumes these two ports through an explicit EI output carrier.

The demo connects `result` and `info` directly to the monitor carrier.

### `ei.cognition.model.anthropic@v0.2`

Its `input_protocol` defaults to `model_input/1`; configuration validation rejects other modes, including `legacy`. This reserved C2 node exposes the shared text, image, cancel, result and info ports so a graph can be prepared. The provider transport is not implemented. Requests immediately produce `failed/backend_unavailable`; the node does not read credentials or make network requests. Do not use it for live inference.

### Settings

**`ei.cognition.model.anthropic@v0.2`**

<!-- ei-node:ei.cognition.model.anthropic@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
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
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.model.anthropic@v0.2:settings:end -->

**`ei.cognition.model.openai@v0.2`**

<!-- ei-node:ei.cognition.model.openai@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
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
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.model.openai@v0.2:settings:end -->

The speech route carries completed replies for explicit operator requests. Continuous observation results do not appear in chat.

## Links and verification

Verify the [inference payload schemas][doc:types.cognition.model-inference-values] and read the [IsOS model monitor reference][doc:node.isos-ui.model] for result and info wiring.

The [Mission decision node][doc:node.ei-mission.decision] evaluates Python source from the current model result.

<!-- doc-links:start -->
[doc:node.ei-bridge.output]: <../../eos/hardware/speech.md>
[doc:node.ei-cognition]: <../cognition.md>
[doc:node.ei-mission.decision]: <../mission/decision.md>
[doc:node.isos-ui.model]: <../../isos/ui/model.md>
[doc:nodes.ei.cognition.context]: <context.md>
[doc:nodes.ei.cognition.model:zh]: <../../../../../docs_cn/specs/node/ei/cognition/model_cn.md>
[doc:nodes.isos.ui.monitor]: <../../isos/ui/monitor.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.node.private-settings]: <../../../../api/node/declaration.md#doc-sdk-node-private-settings>
[doc:types.cognition]: <../../../../api/type/cognition.md>
[doc:types.cognition.model-inference-values]: <../../../../api/type/cognition.md#doc-types-cognition-model-inference-values>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
