# Audio inference nodes

[中文][doc:node.eos-inference.audio:zh] | [Run vision and audio inference in EOS][doc:nodes.eos.inference] > Audio inference nodes

**Node declarations** [`asr`](../../../../../crates/eos-builtin-nodes/inference/audio/asr.rs), [`vad`](../../../../../crates/eos-builtin-nodes/inference/audio/vad.rs), [`tts`](../../../../../crates/eos-builtin-nodes/inference/audio/tts.rs)

<a id="inferenceaudio-group"></a>

EOS audio inference nodes take typed `request` input and return typed `result` output through the [shared envelope][doc:nodes.eos.inference.envelope]. Callers supply the audio or text, and the graph provides any recording, playback, or file handling elsewhere. Canonical audio payloads carry size-bounded base64. Delivery is buffered and requests with `stream:true` reject.

| Node type | Capability | Request/result payload IDs |
| --- | --- | --- |
| `eos.inference.audio.asr@v0.2` | `audio.asr` | `inference_asr_request@v0.2` / `inference_asr_result@v0.2` |
| `eos.inference.audio.vad@v0.2` | `audio.vad` | `inference_vad_request@v0.2` / `inference_vad_result@v0.2` |
| `eos.inference.audio.tts@v0.2` | `audio.tts` | `inference_tts_request@v0.2` / `inference_tts_result@v0.2` |

<a id="asr"></a>

## ASR

Canonical fields and nested schemas: [request](../../../../../contract/foundation/schemas/models/asr_request.v1.json) and [response](../../../../../contract/foundation/schemas/models/asr_response.v1.json).

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.input` | object / encoded audio | Required valid base64 `data_b64`; optional `filename` and audio `media_type` describe transport. The provider must support the supplied encoding. |
| `request.language`, `request.prompt`, `request.temperature` | string, string, number / — | Optional language/context/decoding controls; exact bounds follow the schema. Omission leaves provider defaults. |
| `request.stream` | boolean / — | Optional; absent or false means buffered. True rejects. |
| `result.text` | string / — | Required normalized transcript, including an empty transcript if the provider reports no speech. |
| `result.language`, `result.duration_s`, `result.segments` | string, number, array / language, seconds, transcript segments | Optional. Segment times are nonnegative and ordered start/end; confidence is [0,1]. |

<a id="vad"></a>

## VAD

Canonical fields and nested schemas: [request](../../../../../contract/foundation/schemas/models/vad_request.v1.json) and [response](../../../../../contract/foundation/schemas/models/vad_response.v1.json).

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.input` | object / encoded WAV | Required base64 RIFF/WAVE PCM format 1, mono, 16000 Hz, 16-bit samples. Optional filename/media/sample-rate/channel hints must describe the same format. The node validates actual bytes. |
| `request.threshold` | number / probability | Optional [0,1] speech threshold; omission leaves provider default. |
| `request.stream` | boolean / — | Optional false; true rejects. |
| `result.speech` | boolean / — | Required; true exactly when `segments` is nonempty. |
| `result.probability` | number / probability | Required [0,1]; equals maximum segment confidence, or zero for an empty result. |
| `result.segments` | array / seconds | Required ordered, nonoverlapping segments with exclusive end greater than inclusive start and confidence in [0,1]. |

<a id="tts"></a>

## TTS

Canonical fields and nested schemas: [request](../../../../../contract/foundation/schemas/models/tts_request.v1.json) and [response](../../../../../contract/foundation/schemas/models/tts_response.v1.json).

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.text` | string / — | Required text to synthesize. |
| `request.language`, `voice`, `instruction`, `temperature`, `top_p`, `prompt_text` | strings or numbers / — | Optional provider-neutral language, voice and generation controls; bounds follow the schema. |
| `request.reference_audio_b64`, `reference_audio_media_type` | strings / encoded audio and media type | Optional voice-reference data; valid bounded base64, with the declared audio type. |
| `request.stream` | boolean / — | Optional false; true rejects. |
| `result.data_b64` | string / encoded WAV | Required valid base64 with actual WAV bytes. |
| `result.media_type`, `result.format` | strings / media type and container | Required `audio/wav` and `wav`. The node produces data; playback requires a separately declared consumer. |

<!-- doc-links:start -->
[doc:node.eos-inference.audio:zh]: <../../../../../docs_cn/specs/node/eos/inference/audio_cn.md>
[doc:nodes.eos.inference]: <../inference.md>
[doc:nodes.eos.inference.envelope]: <../inference.md#doc-nodes-eos-inference-envelope>
<!-- doc-links:end -->
