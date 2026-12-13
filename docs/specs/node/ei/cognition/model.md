<a id="cognition-model"></a>

# Run model inference on text and images

[中文][doc:nodes.ei.cognition.model:zh] | [EI cognition nodes][doc:node.ei-cognition] > Run model inference on text and images

**Node declarations** [`infer`](../../../../../ei/node/cognition/model/infer/__init__.py), [`llama`](../../../../../ei/node/cognition/model/llama/__init__.py), [`openai`](../../../../../ei/node/cognition/model/openai.py), [`anthropic`](../../../../../ei/node/cognition/model/anthropic.py)

Choose the generic inference node for structured requests with retained result snapshots. For graph text and optional images, use a llama.cpp or OpenAI-compatible node. The reserved Anthropic declaration has no live inference implementation.

## ei.cognition.model.infer@v0.2

This implemented EI-owned software node performs one bounded text or image-assisted completion through an independently running llama.cpp HTTP service. It belongs at `ei/cognition/model/<id>`. The backend owns weights and compute; the node owns request admission, local HTTP lifetime and retained results. No model download, process launch, planner, tools or actuator command is implicit.

[`infer/__init__.py`](../../../../../ei/node/cognition/model/infer/__init__.py) declares the node and its settings. `infer/runtime.py` owns the worker lifetime.

### Ports and availability

<!-- ei-node:ei.cognition.model.infer@v0.2:ports:start -->

| Direction | Port | Data type | Class | Carrier / delivery | Cardinality / required |
| --- | --- | --- | --- | --- | --- |
| Input | `request` | `model_request@v0.2` | event | `in_process` / `event` | many / false |
| Input | `poll` | `model_control@v0.2` | event | `in_process` / `event` | many / false |
| Input | `cancel` | `model_control@v0.2` | event | `in_process` / `event` | many / false |
| Output | `result` | `model_result@v0.2` | event | `in_process` / `event` | many / false |
| Output | `info` | `model_result@v0.2` | event | `in_process` / `event` | many / false |

<!-- ei-node:ei.cognition.model.infer@v0.2:ports:end -->

The node is executable through the run-fenced EI owner `POST /v1/node-input`. The [context compiler][doc:nodes.ei.cognition.context] supplies explicit requests, and completed results can feed the [Bridge command translator][doc:nodes.ei.bridge.command]. Arm the translator with the same compiler request; inference result snapshots alone cannot authorize a proposal. These routes provide bounded request/response composition; mission scheduling and automatic control iteration remain unavailable. Ports do not imply arbitrary registered graph routes. Every admitted input emits one result snapshot. Terminal results are retained and published by the 10 Hz SDK timer. Node readiness means local admission is open; it does not attest backend availability or modality support. An unavailable backend produces a failed result.

### Settings

Unknown fields reject at setup and construction. Values are per instance; request bodies cannot override the selected endpoint, model or budgets.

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

Settings ending in `_seconds` use seconds; `_bytes` use bytes, `max_tokens` uses tokens and `retained_results` counts records. `address` accepts IP literals or `localhost`, without a URL scheme/path or arbitrary DNS hostname. An omitted `model` discovers exactly one loaded model; no or ambiguous candidates fail explicitly. `enable_thinking` defaults to `false` for direct control; explicit `true` opts into thinking. It is passed to the chat template and depends on backend support.

The canonical robot demo uses the llama-specific node below. Construction of this generic inference node does not contact the backend. Only an explicit inference request performs discovery or completion HTTP. Configurable budgets can narrow request/image/result protocol ceilings; they cannot widen those versioned wire bounds.

HTTP uses `POST /v1/chat/completions`, `stream:false`, inline message content and the configured or uniquely discovered alias. This initial adapter supports plain HTTP without authentication or redirect following. The [llama.cpp server reference](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md) owns backend behavior.

### Payload and results

[Shared inference schemas][doc:types.cognition.model-inference-values] own the complete fields and bounds. A request carries an ASCII `request_id` and 1–32 chat messages. Text and inline PNG/JPEG content are supported. The result contains request/run/revision identity, model alias and status, with final text, usage and finish reason when available. Provider reasoning is not substituted for a final answer.

Only one call may be active per node; a second new ID rejects as busy without HTTP. An identical retained ID returns its snapshot without another call; changed content under that ID rejects. Poll and cancel require a retained ID. By default, sixteen records are retained in insertion order; admitting the next request evicts the oldest terminal record. Identity is run-local and nondurable: an evicted ID or a new run has no deduplication guarantee. Polling never submits inference.

Statuses are `running`, `completed`, `incomplete`, `failed`, `cancelled`, and `timeout`. Only a nonblank final answer with backend `finish_reason:"stop"` is completed. Token exhaustion, empty final content or reasoning-only output is incomplete. Transport loss yields `failed/backend_unavailable`; non-200 HTTP yields `failed/backend_http_error`; malformed or wrong-model replies yield `failed/invalid_response`; oversized HTTP/result data yields `failed/response_too_large`. Discovery with no unique loaded candidate returns `model_unavailable` or `model_ambiguous`. An encoded HTTP request exceeding the configured byte budget returns `failed/request_too_large` before network submission. No retry or fallback model is automatic. HTTP 200 from the owner does not itself mean inference completed.

### Cancellation and Stop

Cancel targets only its request ID. Stop closes admission, cancels local I/O and joins the worker within `stop_timeout_seconds`; failure to join leaves owner Stop unconfirmed. Deadline/cancellation fences late replies. Only subsequent explicit input calls publish snapshots. Closing the HTTP socket cannot prove quiescence of the external server; EOS physical Stop is unrelated. Retained results disappear when the node is destroyed.

## `ei.cognition.model.llama@v0.2`

A provider-specific SDK node calls llama.cpp and emits only the final answer on `text` (`text_message@v0.1`). Its input `text` uses that identical contract: ordinary text becomes a user message; the context builder's JSON string supplies ordered chat `messages`. Optional `image` is a separate `image_frame@v0.2` input and is attached to the last user message. In legacy mode, a context JSON request with `use_image:false` sends text only even if the node has a cached frame. `cancel` accepts `model_control@v0.2` and closes local inference for the Run. The node performs no robot interpretation or command submission.

Endpoint, model alias, thinking mode, sampling, connection/deadline/Stop, retention and media budgets use the inference settings above, with `enable_thinking=false`, `max_image_bytes=2097152` (1–4194304), and `max_request_bytes=4194304` (1024–8388608). Additional settings are `max_text_bytes=16000` (1–16000 encoded bytes) and `poll_interval_seconds=0.05` (0.01–1). All settings, including SDK queue limits, are visible in the node inspector. One request is active; incomplete, oversized or failed inference produces failure text rather than an executable command. Provider reasoning is not published.

**Large request input and token admission.** The optional `request` input consumes [large model input][doc:types.cognition] directly, with the local protocol `{owner:"ei",id:"model-input",version:"1"}`. Use `input_protocol:"model_input/1"` and an explicit model alias. It shares busy, duplicate-ID, media binding, cancellation and Stop admission with text requests, but does not pass through the small text envelope. Connect one request path per producer; no output duplication is intended. The receiving adapter still applies its shared carrier/SDK and HTTP bounds (`max_request_bytes`); Context adds no independent 2 MiB task gate. `max_text_bytes` limits generated text and the legacy text path, not this input.

There is no separate input-token cap. `context_window_tokens` defaults to and cannot exceed 131,072 tokens (128K; configurable downward to 2), the approved client window ceiling rather than a measured backend value. Configuration rejects an output reservation greater than or equal to the window. Remove the earlier `input_token_budget` setting and replace any previous 262,144-token window override before Check. Before completion, the adapter uses the selected service's `/apply-template` and `/tokenize` endpoints with the same model/options; it counts the rendered text/template, not escaped transport JSON. Missing or malformed counting support fails closed without a completion. OpenAI-compatible providers using this input must expose these llama-compatible endpoints; the reserved Anthropic node stays unavailable. No character-count fallback is used. Input plus the `max_tokens` output reservation must fit the configured window. With default `max_tokens:1024`, the available input allowance is 130,048 tokens. For images, `image_token_reserve` is an explicit per-image allowance, default 8,192 (1–262,144), added to the measured text tokens; it is not an exact vision-token measurement and must be qualified for the selected model. Reported prompt usage is checked again before publishing an answer. No capability/observation is truncated automatically.

Model status exposes `budget`: request identity, window limit and derived `available_input_tokens`, output/image reservations, measured text/input counts and reported prompt usage when available. `error` distinguishes `token_count_unavailable` and `context_token_budget_exceeded`; request/result contracts stay unchanged (`backend_unavailable` and `request_too_large` respectively). HTTP and node byte refusal remain transport errors. These diagnostics contain no prompts or images. Counting shares the completion's cancellable HTTP lifetime and whole-call deadline. Identical retained requests reuse the result; a different budget configuration requires a new node Run.

## `ei.cognition.model.openai@v0.2`

The OpenAI-compatible node uses the same `text`, `image`, `cancel`, `result` and `info` ports. It calls `/v1/chat/completions` without the llama thinking extension. Configure the IP address (or localhost), port, scheme, model alias, optional `api_key_env` credential reference and `modalities` (`text` or `text_image`). Bearer credentials require HTTPS or loopback HTTP. Stop closes local inference I/O.

Both nodes support `input_protocol: "model_input/1"`. It is the default and only mode on the OpenAI-compatible node. The llama node defaults to `legacy` to preserve the existing demo. In C2 mode, the text envelope ID must match the request ID. A non-null image reference must match the single declared image producer, frame sample metadata and decoded JPEG SHA-256. Text admission freezes the matched bytes before background work. Null references send no image. Invalid bindings reject before HTTP. Only matched, normally completed answers reach the text output. Graph validation rejects multiple image sources in C2 mode and any image link on a text-only node. If a completed answer exceeds `max_text_bytes` in UTF-8, both monitor outputs report `failed` with `response_too_large`. C2 publishes no answer on `text` in that case.

In C2 mode, `cancel` targets the pending request ID. A matching cancellation before dispatch publishes `cancelled` on `result` and `info` without HTTP. A matching cancellation during inference aborts local I/O and fences a late reply. Other IDs are rejected and future requests can run after the worker releases its slot. The legacy llama mode retains Run-wide cancellation.

### Monitor publications

The additional `info` output carries `model_result@v0.2` with generated `text` omitted. Request identity, status, model, finish reason, token usage, local monotonic elapsed time and failure details match the corresponding `result`. Unavailable fields remain absent. A 10 Hz SDK timer publishes retained terminal transitions without requiring a poll input; the HTTP worker itself never publishes. Explicit poll and cancel retain their existing snapshot behavior. The [model monitor][doc:nodes.isos.ui.monitor] consumes these two ports through an explicit EI output carrier.

The llama-specific `ei.cognition.model.llama@v0.2` also publishes `result` and `info` with these same contracts while preserving its existing `text` output for command translation. Its cooperative completion loop publishes changes as inference runs and completes; repeated identical polls do not republish. Cancel reports a cancelled monitor snapshot and closes local inference I/O. The monitor carrier accepts either inference node.

## `ei.cognition.model.anthropic@v0.2`

Its `input_protocol` defaults to `model_input/1`; configuration validation rejects other modes, including `legacy`. This reserved C2 node exposes the shared text, image, cancel, result and info ports so a graph can be prepared. The provider transport is not implemented. Requests immediately produce `failed/backend_unavailable`; the node does not read credentials or make network requests. Do not use it for live inference. The existing llama and OpenAI-compatible nodes remain the supported inference choices.

## Configuration reference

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
| `input_protocol` | string | `"legacy"` | false | — |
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

<!-- doc-links:start -->
[doc:node.ei-cognition]: <../cognition.md>
[doc:nodes.ei.bridge.command]: <../bridge/command.md>
[doc:nodes.ei.cognition.context]: <context.md>
[doc:nodes.ei.cognition.model:zh]: <../../../../../docs_cn/specs/node/ei/cognition/model_cn.md>
[doc:nodes.isos.ui.monitor]: <../../isos/ui/monitor.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.cognition]: <../../../../api/type/cognition.md>
[doc:types.cognition.model-inference-values]: <../../../../api/type/cognition.md#doc-types-cognition-model-inference-values>
<!-- doc-links:end -->
