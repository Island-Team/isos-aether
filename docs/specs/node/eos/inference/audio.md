# Audio inference nodes

<a id="inferenceaudio-group"></a>

These nodes consume explicit typed `request` input and emit typed `result` output through the [shared envelope][doc:nodes.eos.inference.envelope]. They do not capture a microphone, play audio, or read files. Raw audio is bounded base64 in the canonical request or result. All delivery is buffered; `stream:true` rejects explicitly.

| Node type | Capability | Request/result payload IDs |
| --- | --- | --- |
| `eos.inference.audio.asr@v0.2` | `audio.asr` | `inference_asr_request@v0.2` / `inference_asr_result@v0.2` |
| `eos.inference.audio.vad@v0.2` | `audio.vad` | `inference_vad_request@v0.2` / `inference_vad_result@v0.2` |
| `eos.inference.audio.tts@v0.2` | `audio.tts` | `inference_tts_request@v0.2` / `inference_tts_result@v0.2` |

<a id="asr"></a>

## ASR

Canonical fields and nested schemas: [request](../../../../../contract/schemas/models/asr_request.v1.json) and [response](../../../../../contract/schemas/models/asr_response.v1.json).

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.input` | object / encoded audio | Required valid base64 `data_b64`; optional `filename` and audio `media_type` describe transport. The provider must support the supplied encoding. |
| `request.language`, `request.prompt`, `request.temperature` | string, string, number / — | Optional language/context/decoding controls; exact bounds follow the schema. Omission leaves provider defaults. |
| `request.stream` | boolean / — | Optional; absent or false means buffered. True rejects. |
| `result.text` | string / — | Required normalized transcript, including an empty transcript if the provider reports no speech. |
| `result.language`, `result.duration_s`, `result.segments` | string, number, array / language, seconds, transcript segments | Optional. Segment times are nonnegative and ordered start/end; confidence is [0,1]. |

<a id="vad"></a>

## VAD

Canonical fields and nested schemas: [request](../../../../../contract/schemas/models/vad_request.v1.json) and [response](../../../../../contract/schemas/models/vad_response.v1.json).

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

Canonical fields and nested schemas: [request](../../../../../contract/schemas/models/tts_request.v1.json) and [response](../../../../../contract/schemas/models/tts_response.v1.json).

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.text` | string / — | Required text to synthesize. |
| `request.language`, `voice`, `instruction`, `temperature`, `top_p`, `prompt_text` | strings or numbers / — | Optional provider-neutral language, voice and generation controls; bounds follow the schema. |
| `request.reference_audio_b64`, `reference_audio_media_type` | strings / encoded audio and media type | Optional voice-reference data; valid bounded base64, with the declared audio type. |
| `request.stream` | boolean / — | Optional false; true rejects. |
| `result.data_b64` | string / encoded WAV | Required valid base64 with actual WAV bytes. |
| `result.media_type`, `result.format` | strings / media type and container | Required `audio/wav` and `wav`. The node produces data; playback requires a separately declared consumer. |

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Run vision, audio and language inference in EOS][doc:nodes.eos.inference]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/eos/inference</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Language inference nodes](language.md)
  - [Vision inference nodes](vision.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.eos.inference]: <../inference.md>
[doc:nodes.eos.inference.envelope]: <../inference.md#doc-nodes-eos-inference-envelope>
[doc:project]: <../../../../../README.md>
<!-- doc-links:end -->
