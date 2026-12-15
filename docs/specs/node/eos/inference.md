<a id="eos-inference-nodes"></a>

# Run vision and audio inference in EOS

[中文][doc:nodes.eos.inference:zh] | [System architecture][doc:system.overview] > Run vision and audio inference in EOS

EOS inference nodes turn source observations or explicit requests into typed results for downstream graph consumers. Vision and Audio provide independent paths through configured providers.

Vision nodes take frames from a compatible camera or pool, or accept an admitted typed request. Each calls its configured detection or recognition capability and publishes to a matching consumer. Audio nodes receive speech recognition, voice activity or synthesis requests and return their corresponding result types. To combine operations, wire a producer or processing node that supplies the next typed request. [Vision][doc:node.eos-inference.vision], [Audio][doc:node.eos-inference.audio]

<a id="eos-inference-nodes-1"></a>

## Shared node contract

EOS inference nodes send a typed request to the configured provider and publish the validated result. Four vision nodes interpret images and three audio nodes handle speech recognition, voice activity and text-to-speech. Each capability retains the same node identity when the provider changes. Non-model processing, Dispatcher admission and emergency Stop stay with their existing owners.

<a id="frequency-and-carriers"></a>

### Frequency and carriers

Inference is input-driven, with no periodic request or default result frequency. A request input uses the declared Unix-socket bridge and a result output uses `in_process`; vision frame inputs use the carrier declared on the vision node. A node executes only for admitted input or a selected resource sample. Node timeout (default 1000 ms) bounds work; it is not a requested sampling period. The shared settings below apply unchanged to each of the seven node types.

<a id="registration-and-lifecycle"></a>

### Registration and lifecycle

The built-in inference definitions are colocated with their factory in [eos-builtin-nodes](../../../../crates/eos-builtin-nodes/inference/inference.rs). The profile registry imports these declarations, and EOS Setup and the worker use the same type lookup to validate and construct instances. Installed package declarations remain separately verified. There is no folder scan or provider-driven registration. These seven types are graph-runnable; the six existing isolated-library types remain direct-only until separately qualified.

Instances use `eos/<instance>/inference/<group>/<name>` in saved graph `0.2.2`; the EOS owner projection uses local `eos/inference/<group>/<name>`. These are software nodes with no hardware adapter, movement limits or actuator inputs. They use the generic worker's lifecycle and run fence. Setup rejects invalid settings and missing/wrong-capability providers. Start creates only selected instances; input validates exact port and type before calling the selected provider. Stop seals the instance, and subsequent input is rejected. A failed call emits no fabricated result.

| Setting | Type / unit | Validation and purpose | Default |
| --- | --- | --- | --- |
| `provider_id` | string / — | 1–128 ASCII letters, digits, `_`, `-` or `.`; selects an explicitly configured provider with the exact capability. | Required. |
| `timeout_ms` | integer / ms | 1–1000; maximum duration of one provider call, subject to the remaining graph-input inference budget. | 1000. |

Unknown settings reject. URLs, bearer tokens and vendor-specific request templates are not graph settings. Configure the [provider][doc:design.eos.providers] before Apply. Provider configuration changes require Apply again before Run.

<a id="shared-request-and-result-envelopes"></a><a id="doc-nodes-eos-inference-envelope"></a>

### Shared request and result envelopes

Every node has an optional `request` input over an explicitly declared Unix-socket bridge and a local in-process `result` output. External EI/IsOS producers must be declared and type-compatible; an endpoint alone grants no input route. The absence of an authored input does not synthesize a request. Four vision nodes also accept `frame`; that port is described by the [vision contract][doc:node.eos-inference.vision]. Port payload IDs are `inference_<name>_request@v0.2` and `inference_<name>_result@v0.2`, with `<name>` equal to `objects`, `humans`, `pose`, `faces`, `asr`, `vad`, or `tts`. Registered schemas reject unknown fields. Payloads must fit the graph's registered byte bound; the current HTTP provider imposes a narrower 1 MiB request and response bound. Direct owner input, including its transport envelope, must fit the owner request bound.

| Request field | Type / unit | Meaning, validation and absence |
| --- | --- | --- |
| `sample` | object / source clock | Required `{source_time_ns,clock,sequence,frame_id}` provenance; common observation schema, nonnegative nanoseconds, nonnegative sequence, nonblank frame. The node rejects non-increasing sequences for the same admitted source and sample clock/frame. Independent request and camera producers keep separate replay fences. At most 64 source domains are retained; a new domain beyond that bound rejects rather than evicting replay state. It does not treat simulated source time as host monotonic time. |
| `request_id` | string / — | Required bounded nonblank correlation ID supplied by the producer. Auto-frame calls derive an ID from the sample sequence. |
| `request` | object / capability-specific | Required canonical provider request, validated against the owning capability schema and semantic rules before transport. |

Owner/worker delivery envelopes separately require the active `run_id` and graph `revision`. A different or missing run/revision fails before inference. Result payloads preserve source sample identity:

| Result field | Type / unit | Meaning, validation and absence |
| --- | --- | --- |
| `sample`, `request_id` | object, string / source clock and correlation | Required values copied from the admitted request. |
| `capability` | string / identity | Required exact capability from the selected definition. |
| `provider_id` | string / identity | Required selected provider ID; no endpoint or credential. |
| `source_node` | string / node path | Required producing inference node path in the EOS owner projection. |
| `run_id`, `revision` | strings / active run and SHA-256 | Required execution fence; independent of source sample clock. |
| `result` | object / capability-specific | Required normalized response, validated against the owning response schema and semantic rules. |

An example TTS request payload is:

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "monotonic",
    "sequence": 1,
    "frame_id": "speech"
  },
  "request_id": "speech-1",
  "request": {
    "text": "The update is complete.",
    "stream": false
  }
}
```

<a id="failure-and-verification"></a>

### Failure

Invalid input, provider capability mismatch, unsupported streaming, malformed media, invalid provider response, timeout and transport failure produce no result. A model failure cannot release an actuator command. Outputs are typed software data; downstream actuation still requires an explicit command-producing node and Dispatcher admission. Model health observations do not grant command authority.

The optional `frame` pool resource supports latest and newer samples. Automatic history bindings reject at Apply: these scalar callbacks consume one image per inference. A qualified pool export can drain bounded history as individual typed frames.

## Detailed references

<a id="doc-node-eos-inference-language"></a>

Vision-language inference runs through [EI model nodes][doc:nodes.ei.cognition.model]. For a saved graph that used the former EOS VLM node, select an EI model node and wire its declared inputs and outputs before Check and Apply.

**Verification.** The profile tests confirm the seven service types and reject the retired EOS Language type. The owner replay checks Audio input admission, provider responses, and Stop. From the repository root, run `cargo test --locked -p eos-profile --test inference` and `cargo test --locked -p eos-runtime --test inference_graph`.

<!-- doc-links:start -->
[doc:design.eos.providers]: <../../core/eos/providers.md>
[doc:node.eos-inference.audio]: <inference/audio.md>
[doc:node.eos-inference.vision]: <inference/vision.md>
[doc:nodes.ei.cognition.model]: <../ei/cognition/model.md>
[doc:nodes.eos.inference:zh]: <../../../../docs_cn/specs/node/eos/inference_cn.md>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
