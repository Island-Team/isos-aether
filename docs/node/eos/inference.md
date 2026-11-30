# EOS inference nodes

<a id="eos-inference-nodes"></a>

## EOS inference nodes

The `inference` layer contains graph-executable software nodes for model-backed transformations. [Vision](inference.md) owns objects, tracked humans, pose and faces; [audio](inference.md) owns ASR, VAD and TTS; [language](inference.md) owns VLM. A capability has a stable node identity independent of its configured model provider. Non-model processing remains in its domain layer. Dispatcher admission and emergency Stop remain mandatory system responsibilities.

<a id="registration-and-lifecycle"></a>

### Registration and lifecycle

The built-in inference definitions are colocated with their factory in [aether-node](../../../eos/node/inference/inference.rs). The profile registry imports these declarations, and EOS Setup and the worker use the same type lookup to validate and construct instances. Installed package declarations remain separately verified. There is no folder scan or provider-driven registration. These eight types are graph-runnable; the six existing isolated-library types remain direct-only until separately qualified.

Instances use `eos/<instance>/inference/<group>/<name>` in saved graph `0.2.1`; the EOS owner projection uses local `eos/inference/<group>/<name>`. These are software nodes with no hardware adapter, movement limits or actuator inputs. They use the generic worker's lifecycle and run fence. Setup rejects invalid settings and missing/wrong-capability providers. Start creates only selected instances; input validates exact port and type before calling the selected provider. Stop seals the instance, and subsequent input is rejected. A failed call emits no fabricated result.

| Setting | Type / unit | Validation and purpose | Default |
| --- | --- | --- | --- |
| `provider_id` | string / — | 1–128 ASCII letters, digits, `_`, `-` or `.`; selects an explicitly configured provider with the exact capability. | Required. |
| `timeout_ms` | integer / ms | 1–1000; maximum duration of one provider call, subject to the remaining graph-input inference budget. | 1000. |

Unknown settings reject. URLs, bearer tokens and vendor-specific request templates are not graph settings. Configure the [provider][doc:design.eos.providers] before Apply. Provider configuration changes require Apply again before Run.

<a id="shared-request-and-result-envelopes"></a>

### Shared request and result envelopes

Every node has an optional `request` input over an explicitly declared Unix-socket bridge and a local in-process `result` output. External EI/IsOS producers must be declared and type-compatible; an endpoint alone grants no input route. The absence of an authored input does not synthesize a request. Four vision nodes also accept `frame`; that port is described by the [vision contract](inference.md). Port payload IDs are `inference_<name>_request@v0.2` and `inference_<name>_result@v0.2`, with `<name>` equal to `objects`, `humans`, `pose`, `faces`, `asr`, `vad`, `tts` or `vlm`. Registered schemas reject unknown fields. Payloads must fit the graph's registered byte bound; the current HTTP provider imposes a narrower 1 MiB request and response bound. Direct owner input, including its transport envelope, must fit the owner request bound.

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

<a id="frequency-and-carriers"></a>

### Frequency and carriers

Inference is input-driven, with no periodic request or default result frequency. A request input uses the declared Unix-socket bridge and a result output uses `in_process`; vision frame inputs use the carrier declared on the vision node. A node executes only for admitted input or a selected resource sample. Node timeout (default 1000 ms) bounds work; it is not a requested sampling period. The shared settings above apply unchanged to each of the eight node types.

<a id="inferencevision-group"></a>

## inference/vision group

These software nodes interpret supplied images; they do not capture a camera, read a file, choose a person to act on, or command hardware. All use the [shared request/result envelope and settings](inference.md#shared-request-and-result-envelopes). In addition to typed `request` ingress, each accepts an optional local `frame: image_frame@v0.2` from a declared camera. A frame must be JPEG, with valid encoded bytes and matching declared dimensions. The node creates a canonical image request and preserves the source sample. Faces frame calls select `recognize`. Use `request` when supplying options or another supported operation. Canonical image requests also accept JPEG only; a supplied media type must be `image/jpeg`. Decoded image buffers are limited to 24 MiB and dimensions to 8192 pixels per axis. RGB8 conversion and depth inference are not implemented; depth inputs reject explicitly.

| Node type | Capability | Request/result payload IDs |
| --- | --- | --- |
| `eos.inference.vision.objects@v0.2` | `vision.object_detection` | `inference_objects_request@v0.2` / `inference_objects_result@v0.2` |
| `eos.inference.vision.humans@v0.2` | `vision.human` | `inference_humans_request@v0.2` / `inference_humans_result@v0.2` |
| `eos.inference.vision.pose@v0.2` | `vision.human_pose` | `inference_pose_request@v0.2` / `inference_pose_result@v0.2` |
| `eos.inference.vision.faces@v0.2` | `vision.face` | `inference_faces_request@v0.2` / `inference_faces_result@v0.2` |

<a id="objects"></a>

### Objects

Canonical fields and nested schemas: [request](../../../contract/schemas/models/detection_request.v1.json) and [response](../../../contract/schemas/models/detection_response.v1.json). The node validates both schema and semantic relationships.

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.input` | object / encoded image | Required `data_b64`; optional `filename` and `media_type:"image/jpeg"`; bounded valid base64 JPEG bytes. |
| `request.conf`, `request.iou` | number / probability | Optional thresholds in [0,1]; omission leaves provider default. |
| `result.objects` | array / detections | Required; each row has nonempty `label`, confidence in [0,1], and four ordered `bbox` pixel coordinates. Optional track/class/source identity and polygon follow the schema. |
| `result.object_count` | integer / count | Required nonnegative value equal to `objects.length`. |

Image coordinates use top-left origin; boxes are `[x1,y1,x2,y2]`. A confidence is a model estimate, not a safety grant. An empty detections array is valid evidence of the provider result, not proof that a scene is safe.

<a id="tracked-humans"></a>

### Tracked humans

Canonical fields and nested schemas: [request](../../../contract/schemas/models/human_request.v1.json) and [response](../../../contract/schemas/models/human_response.v1.json).

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.input`, `request.conf` | object, number / image, probability | Required encoded image and optional [0,1] threshold. Depth is unsupported in this implementation. |
| `result.persons` | array / tracked detections | Required; rows carry `track_id`, ordered pixel `bbox`, and [0,1] confidence. Optional `distance_m` is a provider estimate in metres, not host-derived depth. |
| `result.person_count` | integer / count | Required; equals `persons.length`. |
| `result.furniture` | array / detections | Optional provider annotations, validated by the response schema. |

<a id="human-pose"></a>

### Human pose

Canonical fields and nested schemas: [request](../../../contract/schemas/models/human_pose_request.v1.json) and [response](../../../contract/schemas/models/human_pose_response.v1.json).

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.input` | object / encoded image | Required canonical image. |
| `request.persons` | array / tracked detections | Optional already-detected persons; schema defines permitted identity and boxes. |
| `request.conf`, `request.kpt_conf` | number / probability | Optional [0,1] detector/keypoint thresholds. |
| `result.persons` | array / poses | Required tracked rows with complete COCO-17 `keypoints` in pixels and `keypoint_scores` in [0,1], plus posture/action values and confidence according to the schema. |
| `result.person_count` | integer / count | Required; equals `persons.length`. |

`depth_input`, `depth_scale` and `depth_intrinsics` remain retained provider-schema fields but are rejected by this RGB-only node implementation. EOS does not silently discard a supplied depth input or claim calibrated 3D output.

<a id="faces"></a>

### Faces

Canonical operation-specific fields: [request](../../../contract/schemas/models/face_request.v1.json) and [response](../../../contract/schemas/models/face_response.v1.json). The request and response operation must agree.

| Operation | Required request fields | Result and constraints |
| --- | --- | --- |
| `recognize` | `operation`, encoded `input` | `data.faces` and matching `face_count`; known flag, identity, similarity and ordered pixel boxes follow the schema. Optional `return_image` requests an annotated image. |
| `register` | `operation`, encoded `input`, `name` | Provider registration response must match the requested name. This operation mutates the configured provider's identity store. |
| `list` | `operation` | Bounded identity listing as defined by the schema. |
| `delete` | `operation`, `name` | Provider deletion response must match the requested name. This operation mutates the provider's identity store. |

The node does not invent a human-presence gate or automatic ArcFace request schedule. Producers explicitly select requests; the generic worker bounds delivery, and Stop fences results. Configure and authorize the external identity store before enabling mutating operations.

<a id="inferenceaudio-group"></a>

## inference/audio group

These nodes consume explicit typed `request` input and emit typed `result` output through the [shared envelope](inference.md#shared-request-and-result-envelopes). They do not capture a microphone, play audio, or read files. Raw audio is bounded base64 in the canonical request or result. All delivery is buffered; `stream:true` rejects explicitly.

| Node type | Capability | Request/result payload IDs |
| --- | --- | --- |
| `eos.inference.audio.asr@v0.2` | `audio.asr` | `inference_asr_request@v0.2` / `inference_asr_result@v0.2` |
| `eos.inference.audio.vad@v0.2` | `audio.vad` | `inference_vad_request@v0.2` / `inference_vad_result@v0.2` |
| `eos.inference.audio.tts@v0.2` | `audio.tts` | `inference_tts_request@v0.2` / `inference_tts_result@v0.2` |

<a id="asr"></a>

### ASR

Canonical fields and nested schemas: [request](../../../contract/schemas/models/asr_request.v1.json) and [response](../../../contract/schemas/models/asr_response.v1.json).

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.input` | object / encoded audio | Required valid base64 `data_b64`; optional `filename` and audio `media_type` describe transport. The provider must support the supplied encoding. |
| `request.language`, `request.prompt`, `request.temperature` | string, string, number / — | Optional language/context/decoding controls; exact bounds follow the schema. Omission leaves provider defaults. |
| `request.stream` | boolean / — | Optional; absent or false means buffered. True rejects. |
| `result.text` | string / — | Required normalized transcript, including an empty transcript if the provider reports no speech. |
| `result.language`, `result.duration_s`, `result.segments` | string, number, array / language, seconds, transcript segments | Optional. Segment times are nonnegative and ordered start/end; confidence is [0,1]. |

<a id="vad"></a>

### VAD

Canonical fields and nested schemas: [request](../../../contract/schemas/models/vad_request.v1.json) and [response](../../../contract/schemas/models/vad_response.v1.json).

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.input` | object / encoded WAV | Required base64 RIFF/WAVE PCM format 1, mono, 16000 Hz, 16-bit samples. Optional filename/media/sample-rate/channel hints must describe the same format. The node validates actual bytes. |
| `request.threshold` | number / probability | Optional [0,1] speech threshold; omission leaves provider default. |
| `request.stream` | boolean / — | Optional false; true rejects. |
| `result.speech` | boolean / — | Required; true exactly when `segments` is nonempty. |
| `result.probability` | number / probability | Required [0,1]; equals maximum segment confidence, or zero for an empty result. |
| `result.segments` | array / seconds | Required ordered, nonoverlapping segments with exclusive end greater than inclusive start and confidence in [0,1]. |

<a id="tts"></a>

### TTS

Canonical fields and nested schemas: [request](../../../contract/schemas/models/tts_request.v1.json) and [response](../../../contract/schemas/models/tts_response.v1.json).

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.text` | string / — | Required text to synthesize. |
| `request.language`, `voice`, `instruction`, `temperature`, `top_p`, `prompt_text` | strings or numbers / — | Optional provider-neutral language, voice and generation controls; bounds follow the schema. |
| `request.reference_audio_b64`, `reference_audio_media_type` | strings / encoded audio and media type | Optional voice-reference data; valid bounded base64, with the declared audio type. |
| `request.stream` | boolean / — | Optional false; true rejects. |
| `result.data_b64` | string / encoded WAV | Required valid base64 with actual WAV bytes. |
| `result.media_type`, `result.format` | strings / media type and container | Required `audio/wav` and `wav`. The node produces data; playback requires a separately declared consumer. |

<a id="inferencelanguage-group"></a>

## inference/language group

`eos.inference.language.vlm@v0.2` calls capability `vision.vlm`. Its `request` input is `inference_vlm_request@v0.2` and `result` output is `inference_vlm_result@v0.2`, wrapped by the [shared contract](inference.md#shared-request-and-result-envelopes). The language group supports text and explicitly supplied image context. It does not capture a camera, read an asset URI, invoke a skill, or command hardware.

Canonical fields and nested schemas: [request](../../../contract/schemas/models/vlm_request.v1.json) and [response](../../../contract/schemas/models/vlm_response.v1.json).

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.messages` | array / conversation | Required 1–8 messages, each with role `system`, `user` or `assistant` and nonempty content up to 4096 characters. |
| `request.input` | object / encoded JPEG | Optional canonical `{data_b64,media_type:"image/jpeg"}`. Actual JPEG bytes are validated, and an image request requires a user message. Without input, the request is text-only. |
| `request.temperature` | number / — | Optional [0,2]; provider default when absent. |
| `request.max_tokens` | integer / tokens | Optional 1–128000; provider default when absent. |
| `request.reasoning` | boolean / — | Optional provider-neutral reasoning preference; no inference transport behavior is implied. |
| `request.stream` | boolean / — | Optional false; true rejects. |
| `result.text` | string / — | Required generated text according to the response schema. No provider-specific tool action is executed. |

The provider endpoint must accept this canonical JSON request directly. Gemma-specific conversion, targeted posture classification, and a `ReadVlmImage` helper are not implemented. A producer must supply its own bounded image and provenance. Invalid requests, provider failures and invalid responses produce no result; a model response never bypasses EI governance or EOS Dispatcher admission.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [EOS built-in nodes][doc:nodes.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: node/eos</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [EOS built-in nodes](README.md)
  - [EOS Dispatcher nodes](dispatcher.md)
  - [EOS built-in hardware](hardware.md)
  - [EOS interface nodes](interface.md)
  - [EOS resource nodes](pool.md)
  - [EOS demo skill](skill.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos.providers]: <../../core/eos/providers.md>
[doc:nodes.eos]: <README.md>
[doc:project]: <../../../README.md>
<!-- doc-links:end -->
