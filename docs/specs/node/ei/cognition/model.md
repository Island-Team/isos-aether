# Model

[中文][doc:nodes.ei.cognition.model:zh] | [EI cognition nodes][doc:node.ei-cognition] | [`infer`](../../../../../ei/node/cognition/model/infer/__init__.py), [`llama`](../../../../../ei/node/cognition/model/llama/__init__.py), [`openai`](../../../../../ei/node/cognition/model/openai.py), [`anthropic`](../../../../../ei/node/cognition/model/anthropic.py), [`parse`](../../../../../ei/node/cognition/model/parse.py)

The built-in Infer node submits bounded structured requests to llama.cpp. The Llama and OpenAI-compatible nodes accept graph text, structured requests and optional images. The Anthropic declaration is reserved. Parse forwards current-run model results to consumers and sends completed plans to Execute.

<a id="cognition-model"></a>

## Ports

Local ports use in-process events. Infer accepts explicit request, poll and cancel inputs. Llama, OpenAI and reserved Anthropic share the graph port declarations below. An available backend returns a correlated result and companion info snapshot. An explicit plan can also produce a decision.

**`request`** on `infer`, input, optional connection, `model_request@v0.2`\
Starts one bounded completion request.

**`poll`** on `infer`, input, optional connection, `model_control@v0.2`\
Reads a retained result by request ID.

**`cancel`** on `infer`, input, optional connection, `model_control@v0.2`\
Cancels work for a retained request ID.

**`text`** on `llama / openai / anthropic`, input, optional connection, `text_message@v0.1`\
Accepts a serialized model input whose request ID matches the envelope message ID.

**`image`** on `llama / openai / anthropic`, input, optional connection, `image_frame@v0.2`\
Supplies the image sample referenced by a model input.

**`request`** on `llama / openai / anthropic`, input, optional connection, `model_input@v0.1`\
Submits an explicit structured task request.

**`observation`** on `llama / openai / anthropic`, input, optional connection, `model_input@v0.1`\
Submits continuous observation context with lower priority than an explicit task.

**`cancel`** on `llama / openai / anthropic`, input, optional connection, `model_control@v0.2`\
Cancels the matching local inference request.

**`result`** on `parse`, input, required connection, `model_result@v0.2`\
Receives the current run’s model reply.

**`result`** on `infer`, output, optional connection, `model_result@v0.2`\
Publishes the retained request result or status.

**`info`** on `infer`, output, optional connection, `model_result@v0.2`\
Publishes the companion inference snapshot without generated text.

**`text`** on `llama / openai / anthropic`, output, optional connection, `text_message@v0.1`\
Publishes the final generated reply in an attributed text envelope.

**`speech`** on `llama / openai / anthropic`, output, optional connection, `text_message@v0.1`\
Publishes the completed operator-facing reply to [EOS Speak][doc:node.ei-bridge.output] over a Unix socket event.

**`result`** on `llama / openai / anthropic`, output, optional connection, `model_result@v0.2`\
Publishes the correlated full inference result.

**`decision`** on `llama / openai / anthropic`, output, optional connection, `model_result@v0.2`\
Publishes the original completed result for a validated explicit plan.

**`info`** on `llama / openai / anthropic`, output, optional connection, `model_result@v0.2`\
Publishes matching status and available metrics without generated text.

**`result`** on `parse`, output, optional connection, `model_result@v0.2`\
Forwards unchanged results to graph consumers such as the model monitor.

**`decision`** on `parse`, output, optional connection, `model_result@v0.2`\
Forwards completed explicit plans to Execute.

## Types

The linked contracts own JSON serialization. The examples use protobuf text notation for the corresponding fields.

**`request`** on `infer`, `model_request@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
messages {
  role: "user"
  content: "Observe the workspace."
}
```

**`poll`** on `infer`, `model_control@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
```

**`cancel`** on `infer`, `model_control@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
```

**`text`** on `llama / openai / anthropic`, `text_message@v0.1`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
message_id: "request-1"
source_id: "operator"
source_time: "2026-12-15T09:00:00+08:00"
sequence: 1
text: "{\"protocol\":\"model_input/1\",\"request_id\":\"request-1\",\"messages\":[{\"role\":\"user\",\"content\":\"Observe the workspace.\"}],\"image_ref\":null}"
```

**`image`** on `llama / openai / anthropic`, `image_frame@v0.2`. [EOS image frame contract][doc:types.hardware.imageframev02]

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

**`request`** on `llama / openai / anthropic`, `model_input@v0.1`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
protocol: "model_input/1"
request_id: "request-1"
messages {
  role: "user"
  content: "Observe the workspace."
}
image_ref: null
```

**`observation`** on `llama / openai / anthropic`, `model_input@v0.1`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
protocol: "model_input/1"
request_id: "request-1"
messages {
  role: "user"
  content: "Observe the workspace."
}
image_ref: null
```

**`cancel`** on `llama / openai / anthropic`, `model_control@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
```

**`result`** on `parse`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "protocol=\"robot_task/3\"\nrequest_id=\"request-1\"\nsnapshot_id=\"snapshot-1\"\nkind=\"plan\"\nobservation=\"At rest.\"\nmessage=\"Maintain position.\"\nsteps=[{actions=[{control_id=\"lift\",payload={lift=0.0,lease_ms=50}}]}]"
finish_reason: "stop"
```

**`result`** on `infer`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "Ready."
finish_reason: "stop"
```

**`info`** on `infer`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
finish_reason: "stop"
```

**`text`** on `llama / openai / anthropic`, `text_message@v0.1`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
message_id: "request-1"
source_id: "operator"
source_time: "2026-12-15T09:00:00+08:00"
sequence: 1
text: "Ready."
```

**`speech`** on `llama / openai / anthropic`, `text_message@v0.1`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
message_id: "goal-1"
source_id: "ei/cognition/model/llama"
source_time: "2026-12-15T00:00:00Z"
sequence: 0
text: "Ready."
```

**`result`** on `llama / openai / anthropic`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "Ready."
finish_reason: "stop"
```

**`decision`** on `llama / openai / anthropic`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "protocol=\"robot_task/3\"\nrequest_id=\"request-1\"\nsnapshot_id=\"snapshot-1\"\nkind=\"plan\"\nobservation=\"At rest.\"\nmessage=\"Maintain position.\"\nsteps=[{actions=[{control_id=\"lift\",payload={lift=0.0,lease_ms=50}}]}]"
finish_reason: "stop"
```

**`info`** on `llama / openai / anthropic`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
finish_reason: "stop"
```

**`result`** on `parse`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "protocol=\"robot_task/3\"\nrequest_id=\"request-1\"\nsnapshot_id=\"snapshot-1\"\nkind=\"plan\"\nobservation=\"At rest.\"\nmessage=\"Maintain position.\"\nsteps=[{actions=[{control_id=\"lift\",payload={lift=0.0,lease_ms=50}}]}]"
finish_reason: "stop"
```

**`decision`** on `parse`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "protocol=\"robot_task/3\"\nrequest_id=\"request-1\"\nsnapshot_id=\"snapshot-1\"\nkind=\"plan\"\nobservation=\"At rest.\"\nmessage=\"Maintain position.\"\nsteps=[{actions=[{control_id=\"lift\",payload={lift=0.0,lease_ms=50}}]}]"
finish_reason: "stop"
```

## Limits and safety

Stop closes admission and cancels local inference I/O. Deployment Stop stays unconfirmed if the worker fails to join within the configured deadline.

### ei.cognition.model.infer@v0.2

This implemented EI-owned software node performs one bounded text or image-assisted completion through an independently running llama.cpp HTTP service. It belongs at `ei/cognition/model/<id>`. The backend owns weights and compute; the node owns request admission, local HTTP lifetime and retained results. No model download, process launch, planner, tools or actuator command is implicit.

[`infer/__init__.py`](../../../../../ei/node/cognition/model/infer/__init__.py) declares the node and its settings. `infer/runtime.py` owns the worker lifetime.

The node is executable through the run-fenced EI owner `POST /v1/node-input`. The [context compiler][doc:nodes.ei.cognition.context] supplies explicit requests, and completed results can feed the [Bridge command translator][doc:nodes.ei.bridge.command]. Arm the translator with the same compiler request; inference result snapshots alone cannot authorize a proposal. These routes provide bounded request/response composition; mission scheduling and automatic control iteration remain unavailable. Ports do not imply arbitrary registered graph routes. Every admitted input emits one result snapshot. Terminal results are retained and published by the 10 Hz SDK timer. Node readiness means local admission is open; it does not attest backend availability or modality support. An unavailable backend produces a failed result.

Unknown fields reject at setup and construction. Values are per instance; request bodies cannot override the selected endpoint, model or budgets.

Settings ending in `_seconds` use seconds; `_bytes` use bytes, `max_tokens` uses tokens and `retained_results` counts records. `address` accepts IP literals or `localhost`, without a URL scheme/path or arbitrary DNS hostname. An omitted `model` discovers exactly one loaded model; no or ambiguous candidates fail explicitly. `enable_thinking` defaults to `false` for direct control; explicit `true` opts into thinking. It is passed to the chat template and depends on backend support.

The canonical robot demo uses the llama-specific node below. Construction of this generic inference node does not contact the backend. Only an explicit inference request performs discovery or completion HTTP. Configurable budgets can narrow request/image/result protocol ceilings; they cannot widen those versioned wire bounds.

HTTP uses `POST /v1/chat/completions`, `stream:false`, inline message content and the configured or uniquely discovered alias. This initial adapter supports plain HTTP without authentication or redirect following. The [llama.cpp server reference](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md) owns backend behavior.

### Payload and results

[Shared inference schemas][doc:types.cognition.model-inference-values] own the complete fields and bounds. A request carries an ASCII `request_id` and 1–32 chat messages. Text and inline PNG/JPEG content are supported. The result contains request/run/revision identity, model alias and status, with final text, usage and finish reason when available. Provider reasoning is not substituted for a final answer.

Only one call may be active per node; a second new ID rejects as busy without HTTP. An identical retained ID returns its snapshot without another call; changed content under that ID rejects. Poll and cancel require a retained ID. By default, sixteen records are retained in insertion order; admitting the next request evicts the oldest terminal record. Identity is run-local and nondurable: an evicted ID or a new run has no deduplication guarantee. Polling never submits inference.

Statuses are `running`, `completed`, `incomplete`, `failed`, `cancelled`, and `timeout`. Only a nonblank final answer with backend `finish_reason:"stop"` is completed. Token exhaustion, empty final content or reasoning-only output is incomplete. Transport loss yields `failed/backend_unavailable`; non-200 HTTP yields `failed/backend_http_error`; malformed or wrong-model replies yield `failed/invalid_response`; oversized HTTP/result data yields `failed/response_too_large`. Discovery with no unique loaded candidate returns `model_unavailable` or `model_ambiguous`. An encoded HTTP request exceeding the configured byte budget returns `failed/request_too_large` before network submission. No retry or fallback model is automatic. HTTP 200 from the owner does not itself mean inference completed.

### Cancellation and Stop

Cancel targets only its request ID. Stop closes admission, cancels local I/O and joins the worker within `stop_timeout_seconds`; failure to join leaves owner Stop unconfirmed. Deadline/cancellation fences late replies. Only subsequent explicit input calls publish snapshots. Closing the HTTP socket cannot prove quiescence of the external server; EOS physical Stop is unrelated. Retained results disappear when the node is destroyed.

### `ei.cognition.model.llama@v0.2`

Llama calls llama.cpp using `model_input/1`. The `text` input accepts a serialized request in `text_message@v0.1`. The `request` and `observation` ports accept the structured value directly. The optional `image` carries the corresponding frame. A completed reply produces a full `result`, metadata on `info` and the final answer on `text`. The MuJoCo graph sends `result` to Mission and Model Monitor.

Endpoint, model alias, thinking mode, sampling, connection/deadline/Stop, retention and media budgets use the inference settings above, with `enable_thinking=false`, `max_image_bytes=2097152` (1–4194304), and `max_request_bytes=4194304` (1024–8388608). Additional settings are `max_text_bytes=16000` (1–16000 encoded bytes) and `poll_interval_seconds=0.05` (0.01–1). All settings, including SDK queue limits, are visible in the node inspector.

**Request admission.** Connect [model input][doc:types.cognition] over `{owner:"ei",id:"model-input",version:"1"}` and configure an explicit model alias. Requests share identity, media and cancellation checks. Choose one input per request. The HTTP request must fit `max_request_bytes`. The generated text must fit `max_text_bytes`.

There is no separate input-token cap. `context_window_tokens` defaults to and cannot exceed 131,072 tokens (128K; configurable downward to 2), the approved client window ceiling rather than a measured backend value. Configuration rejects an output reservation greater than or equal to the window. Remove the earlier `input_token_budget` setting and replace any previous 262,144-token window override before Check. Before completion, the adapter uses the selected service's `/apply-template` and `/tokenize` endpoints with the same model/options; it counts the rendered text/template, not escaped transport JSON. Missing or malformed counting support fails closed without a completion. OpenAI-compatible providers using this input must expose these llama-compatible endpoints; the reserved Anthropic node stays unavailable. No character-count fallback is used. Input plus the `max_tokens` output reservation must fit the configured window. With default `max_tokens:1024`, the available input allowance is 130,048 tokens. For images, `image_token_reserve` is an explicit per-image allowance, default 8,192 (1–262,144), added to the measured text tokens; it is not an exact vision-token measurement and must be qualified for the selected model. Reported prompt usage is checked again before publishing an answer. No capability/observation is truncated automatically.

Model status exposes `budget`: request identity, window limit and derived `available_input_tokens`, output/image reservations, measured text/input counts and reported prompt usage when available. `error` distinguishes `token_count_unavailable` and `context_token_budget_exceeded`; request/result contracts stay unchanged (`backend_unavailable` and `request_too_large` respectively). HTTP and node byte refusal remain transport errors. These diagnostics contain no prompts or images. Counting shares the completion's cancellable HTTP lifetime and whole-call deadline. Identical retained requests reuse the result; a different budget configuration requires a new node Run.

### `ei.cognition.model.openai@v0.2`

The OpenAI-compatible node uses the same `text`, `image`, `cancel`, `result`, `decision` and `info` ports. It calls `/v1/chat/completions` without the llama thinking extension. Configure the IP address (or localhost), port, scheme, model alias, optional `api_key_env` credential reference and `modalities` (`text` or `text_image`). Bearer credentials require HTTPS or loopback HTTP. Stop closes local inference I/O.

Both nodes use `model_input/1`. The text envelope ID must match the request ID. When an image is referenced, the declared source, frame metadata and decoded JPEG SHA-256 must match. The node freezes those bytes before background work. A null reference omits the image. Invalid bindings reject before HTTP. Text-only configurations reject image links. An oversized answer produces `failed` and `response_too_large` on both monitor outputs and no text publication.

A matching `cancel` aborts local inference, fences late replies and publishes `cancelled` on `result` and `info`. Before dispatch, cancellation avoids the HTTP call. Other request IDs are rejected. The next request can run when the worker releases its slot.

### Monitor publications

The additional `info` output carries `model_result@v0.2` with generated `text` omitted. Request identity, status, model, finish reason, token usage, local monotonic elapsed time and failure details match the corresponding `result`. Unavailable fields remain absent. A 10 Hz SDK timer publishes retained terminal transitions without requiring a poll input; the HTTP worker itself never publishes. Explicit poll and cancel retain their existing snapshot behavior. The [model monitor][doc:nodes.isos.ui.monitor] consumes these two ports through an explicit EI output carrier.

The demo connects `result` and `info` directly to the monitor carrier.

### `ei.cognition.model.anthropic@v0.2`

Its `input_protocol` defaults to `model_input/1`; configuration validation rejects other modes, including `legacy`. This reserved C2 node exposes the shared text, image, cancel, result, decision and info ports so a graph can be prepared. The provider transport is not implemented. Requests immediately produce `failed/backend_unavailable`; the node does not read credentials or make network requests. Do not use it for live inference. The existing llama and OpenAI-compatible nodes remain the supported inference choices.

### ei.cognition.model.parse@v0.2

Parse receives results from one model and forwards current-run events unchanged to the connected result consumers. Only a completed plan for an explicit request goes to Execute on `decision`. Observations, clarifications, empty plans and malformed replies cannot issue commands. Parse retains no state. Stop closes publication.

**Decision format.** The [prompt](../../../../../config/prompt.md) specifies the compact `robot_task/3` record. The [decision parser](../../../../../ei/node/cognition/model/decision.py) requires matching `request_id` and `snapshot_id` for execution. A reply contains an observation (1–2,048 characters), a message (1–1,024 characters) and a kind. A `plan` contains 1–16 ordered steps and at most 16 total actions. Each step has one or more actions targeting distinct Dispatcher parts. Each action names a control, its typed payload and up to eight measured checks. A check selects a member and a JSON pointer and compares a value using `equals`, `near`, `at_least` or `at_most`. The remaining kinds `clarify`, `unsupported` and `done` carry no steps.

### Settings

**`ei.cognition.model.parse@v0.2`**

<!-- ei-node:ei.cognition.model.parse@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.model.parse@v0.2:settings:end -->

**`ei.cognition.model.infer@v0.2`**

<!-- ei-node:ei.cognition.model.infer@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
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
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.model.infer@v0.2:settings:end -->

**`ei.cognition.model.anthropic@v0.2`**

<!-- ei-node:ei.cognition.model.anthropic@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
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
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.model.anthropic@v0.2:settings:end -->

**`ei.cognition.model.llama@v0.2`**

<!-- ei-node:ei.cognition.model.llama@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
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
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.model.llama@v0.2:settings:end -->

**`ei.cognition.model.openai@v0.2`**

<!-- ei-node:ei.cognition.model.openai@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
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
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.model.openai@v0.2:settings:end -->

The speech route carries completed replies for explicit operator requests. Continuous observation results do not appear in chat.

## Links and verification

Verify the [inference payload schemas][doc:types.cognition.model-inference-values] and read the [IsOS model monitor reference][doc:node.isos-ui.model] for result and info wiring.

Check the Parse implementation for result forwarding and decision output. [Execute][doc:nodes.ei.bridge.command]

<!-- doc-links:start -->
[doc:node.ei-bridge.output]: <../../eos/hardware/speech.md>
[doc:node.ei-cognition]: <../cognition.md>
[doc:node.isos-ui.model]: <../../isos/ui/model.md>
[doc:nodes.ei.bridge.command]: <../mission/command.md>
[doc:nodes.ei.cognition.context]: <context.md>
[doc:nodes.ei.cognition.model:zh]: <../../../../../docs_cn/specs/node/ei/cognition/model_cn.md>
[doc:nodes.isos.ui.monitor]: <../../isos/ui/monitor.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.cognition]: <../../../../api/type/cognition.md>
[doc:types.cognition.model-inference-values]: <../../../../api/type/cognition.md#doc-types-cognition-model-inference-values>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
