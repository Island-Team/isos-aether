# Audio

[中文][doc:node.eos-inference.audio:zh] | [Run vision and audio inference in EOS][doc:nodes.eos.inference] | [`asr`](../../../../../crates/eos-builtin-nodes/inference/audio/asr.rs), [`vad`](../../../../../crates/eos-builtin-nodes/inference/audio/vad.rs), [`tts`](../../../../../crates/eos-builtin-nodes/inference/audio/tts.rs)

The EOS audio group provides speech recognition, voice activity detection and speech synthesis. Each built-in node calls a configured provider with the corresponding audio capability.

## Ports

<a id="inferenceaudio-group"></a>

A connected producer supplies a typed request over the declared `unix_socket` event route. Each successful call emits one local `in_process` result event. Request delivery is buffered. Recording, playback and file handling use separate nodes.

| Node type | Provider capability |
| --- | --- |
| `eos.inference.audio.asr@v0.2` | `audio.asr` |
| `eos.inference.audio.vad@v0.2` | `audio.vad` |
| `eos.inference.audio.tts@v0.2` | `audio.tts` |

**`request`** on `asr`, input, optional connection, `inference_asr_request@v0.2`\
Requests the configured provider. Transcribes speech.

**`request`** on `vad`, input, optional connection, `inference_vad_request@v0.2`\
Requests the configured provider. Detects speech activity.

**`request`** on `tts`, input, optional connection, `inference_tts_request@v0.2`\
Requests the configured provider. Synthesizes speech.

**`result`** on `asr`, output, optional connection, `inference_asr_result@v0.2`\
Publishes the validated provider response.

**`result`** on `vad`, output, optional connection, `inference_vad_result@v0.2`\
Publishes the validated provider response.

**`result`** on `tts`, output, optional connection, `inference_tts_result@v0.2`\
Publishes the validated provider response.

## Types

The [EOS request and result contract][doc:nodes.eos.inference.envelope] defines the JSON encoding, source sample, request correlation and run fence. The examples use protobuf text notation.

<a id="asr"></a>

**`request`** on `asr`, `inference_asr_request@v0.2`, EOS envelope, [provider schema v1](../../../../../contract/foundation/schemas/models/asr_request.v1.json)

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.input` | object / encoded audio | Required valid base64 `data_b64`; optional `filename` and audio `media_type` describe transport. The provider must support the supplied encoding. |
| `request.language`, `request.prompt`, `request.temperature` | string, string, number / — | Optional language/context/decoding controls; exact bounds follow the schema. Omission leaves provider defaults. |
| `request.stream` | boolean / — | Optional; absent or false means buffered. True rejects. |

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 1
  frame_id: "speech"
}
request_id: "asr-1"
request {
  input {
    data_b64: "UklGRiYAAABXQVZFZm10IBAAAAABAAEAgD4AAAB9AAACABAAZGF0YQIAAAAAAA=="
    media_type: "audio/wav"
  }
}
```

<a id="vad"></a>

**`request`** on `vad`, `inference_vad_request@v0.2`, EOS envelope, [provider schema v1](../../../../../contract/foundation/schemas/models/vad_request.v1.json)

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.input` | object / encoded WAV | Required base64 RIFF/WAVE PCM format 1, mono, 16000 Hz, 16-bit samples. Optional filename/media/sample-rate/channel hints must describe the same format. The node validates actual bytes. |
| `request.threshold` | number / probability | Optional [0,1] speech threshold; omission leaves provider default. |
| `request.stream` | boolean / — | Optional false; true rejects. |

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 1
  frame_id: "speech"
}
request_id: "vad-1"
request {
  input {
    data_b64: "UklGRiYAAABXQVZFZm10IBAAAAABAAEAgD4AAAB9AAACABAAZGF0YQIAAAAAAA=="
  }
}
```

<a id="tts"></a>

**`request`** on `tts`, `inference_tts_request@v0.2`, EOS envelope, [provider schema v1](../../../../../contract/foundation/schemas/models/tts_request.v1.json)

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.text` | string / — | Required text to synthesize. |
| `request.language`, `voice`, `instruction`, `temperature`, `top_p`, `prompt_text` | strings or numbers / — | Optional provider-neutral language, voice and generation controls; bounds follow the schema. |
| `request.reference_audio_b64`, `reference_audio_media_type` | strings / encoded audio and media type | Optional voice-reference data; valid bounded base64, with the declared audio type. |
| `request.stream` | boolean / — | Optional false; true rejects. |

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 1
  frame_id: "speech"
}
request_id: "tts-1"
request {
  text: "Ready."
}
```

**`result`** on `asr`, `inference_asr_result@v0.2`, EOS envelope, [provider schema v1](../../../../../contract/foundation/schemas/models/asr_response.v1.json)

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `result.text` | string / — | Required normalized transcript, including an empty transcript if the provider reports no speech. |
| `result.language`, `result.duration_s`, `result.segments` | string, number, array / language, seconds, transcript segments | Optional. Segment times are nonnegative and ordered start/end; confidence is [0,1]. |

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 1
  frame_id: "speech"
}
request_id: "asr-1"
capability: "audio.asr"
provider_id: "local"
source_node: "eos/inference/audio/asr"
run_id: "run-001"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
result {
  text: ""
}
```

**`result`** on `vad`, `inference_vad_result@v0.2`, EOS envelope, [provider schema v1](../../../../../contract/foundation/schemas/models/vad_response.v1.json)

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `result.speech` | boolean / — | Required; true exactly when `segments` is nonempty. |
| `result.probability` | number / probability | Required [0,1]; equals maximum segment confidence, or zero for an empty result. |
| `result.segments` | array / seconds | Required ordered, nonoverlapping segments with exclusive end greater than inclusive start and confidence in [0,1]. |

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 1
  frame_id: "speech"
}
request_id: "vad-1"
capability: "audio.vad"
provider_id: "local"
source_node: "eos/inference/audio/vad"
run_id: "run-001"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
result {
  speech: false
  probability: 0
  segments: []
}
```

**`result`** on `tts`, `inference_tts_result@v0.2`, EOS envelope, [provider schema v1](../../../../../contract/foundation/schemas/models/tts_response.v1.json)

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `result.data_b64` | string / encoded WAV | Required valid base64 with actual WAV bytes. |
| `result.media_type`, `result.format` | strings / media type and container | Required `audio/wav` and `wav`. The node produces data; playback requires a separately declared consumer. |

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 1
  frame_id: "speech"
}
request_id: "tts-1"
capability: "audio.tts"
provider_id: "local"
source_node: "eos/inference/audio/tts"
run_id: "run-001"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
result {
  data_b64: "UklGRiYAAABXQVZFZm10IBAAAAABAAEAgD4AAAB9AAACABAAZGF0YQIAAAAAAA=="
  media_type: "audio/wav"
  format: "wav"
}
```

## Limits and safety

Inference runs on admitted input, with no periodic port rate. Stop seals the run and fences delivery of late results. Invalid or timed-out provider calls produce no result. Executing a command requires independent downstream Dispatcher admission.

**`request`**. Encoded audio must fit the registered datatype and provider bounds. A request with `stream: true` is rejected. VAD validates mono PCM format 1, 16 kHz and 16-bit samples against the actual WAV bytes.

**`result`**. Invalid provider output is rejected. TTS requires actual WAV bytes and a separate consumer for playback. An empty ASR transcript or a VAD result with no speech is a valid provider response.

Set `provider_id` to an explicitly configured provider with the required capability. `timeout_ms` defaults to 1000 ms and accepts 1–1000 ms, subject to the remaining input budget. [Shared inference settings][doc:nodes.eos.inference.envelope]

## Links and verification

Check the node declarations above and the [inference worker](../../../../../crates/eos-builtin-nodes/inference/inference.rs) for admission and result fencing. From the repository root, run `cargo test --locked -p eos-profile --test inference` and `cargo test --locked -p eos-runtime --test inference_graph`.

<!-- doc-links:start -->
[doc:node.eos-inference.audio:zh]: <../../../../../docs_cn/specs/node/eos/inference/audio_cn.md>
[doc:nodes.eos.inference]: <../inference.md>
[doc:nodes.eos.inference.envelope]: <../inference.md#doc-nodes-eos-inference-envelope>
<!-- doc-links:end -->
