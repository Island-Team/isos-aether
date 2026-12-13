# 音频推理节点

[English][doc:node.eos-inference.audio:en] | [在 EOS 中执行视觉与音频推理][doc:nodes.eos.inference] > 音频推理节点

**节点声明** [`asr`](../../../../../crates/eos-builtin-nodes/inference/audio/asr.rs)、[`vad`](../../../../../crates/eos-builtin-nodes/inference/audio/vad.rs)、[`tts`](../../../../../crates/eos-builtin-nodes/inference/audio/tts.rs)

<a id="inferenceaudio-分组"></a>

EOS 音频推理节点通过[共享信封][doc:nodes.eos.inference.envelope]接收类型化 `request` 并返回类型化 `result`。调用方提供音频或文本，录制、播放和文件处理由图的其他部分负责。标准音频载荷使用有大小上限的 base64。传递采用缓冲方式，并拒绝 `stream:true` 请求。

| 节点类型 | 能力 | 请求／结果载荷 ID |
| --- | --- | --- |
| `eos.inference.audio.asr@v0.2` | `audio.asr` | `inference_asr_request@v0.2` / `inference_asr_result@v0.2` |
| `eos.inference.audio.vad@v0.2` | `audio.vad` | `inference_vad_request@v0.2` / `inference_vad_result@v0.2` |
| `eos.inference.audio.tts@v0.2` | `audio.tts` | `inference_tts_request@v0.2` / `inference_tts_result@v0.2` |

<a id="asr"></a>

## ASR

规范字段及嵌套 schema：[请求](../../../../../contract/foundation/schemas/models/asr_request.v1.json)和[响应](../../../../../contract/foundation/schemas/models/asr_response.v1.json)。

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.input` | object／编码音频 | 必需且有效的 base64 `data_b64`；可选 `filename` 及音频 `media_type` 描述传输。提供方须支持所给编码。 |
| `request.language`、`request.prompt`、`request.temperature` | string、string、number／— | 可选语言／上下文／解码控制；精确上限遵循 schema，省略时使用提供方默认值。 |
| `request.stream` | boolean／— | 可选；缺省或 false 表示缓冲。True 被拒绝。 |
| `result.text` | string／— | 必需的规范转录；提供方报告无语音时可为空。 |
| `result.language`、`result.duration_s`、`result.segments` | string、number、array／语言、秒、转录片段 | 可选。片段时间非负，起止有序；置信度为 [0,1]。 |

<a id="vad"></a>

## VAD

规范字段及嵌套 schema：[请求](../../../../../contract/foundation/schemas/models/vad_request.v1.json)和[响应](../../../../../contract/foundation/schemas/models/vad_response.v1.json)。

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.input` | object／编码 WAV | 必需的 base64 RIFF/WAVE PCM 格式 1、单声道、16000 Hz、16-bit 样本。可选文件名／媒体／采样率／声道提示须描述相同格式。节点校验实际字节。 |
| `request.threshold` | number／概率 | 可选 [0,1] 语音阈值；省略时使用提供方默认值。 |
| `request.stream` | boolean／— | 可选 false；true 被拒绝。 |
| `result.speech` | boolean／— | 必需，恰在 `segments` 非空时为 true。 |
| `result.probability` | number／概率 | 必需 [0,1]，等于最高片段置信度；空结果为零。 |
| `result.segments` | array／秒 | 必需的有序、不重叠片段，排他结束时间大于包含起始时间，置信度为 [0,1]。 |

<a id="tts"></a>

## TTS

规范字段及嵌套 schema：[请求](../../../../../contract/foundation/schemas/models/tts_request.v1.json)和[响应](../../../../../contract/foundation/schemas/models/tts_response.v1.json)。

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.text` | string／— | 必需的待合成文本。 |
| `request.language`、`voice`、`instruction`、`temperature`、`top_p`、`prompt_text` | strings 或 numbers／— | 可选的提供方无关语言、音色及生成控制，上限遵循 schema。 |
| `request.reference_audio_b64`、`reference_audio_media_type` | strings／编码音频及媒体类型 | 可选音色参考，须为有界且有效的 base64，并声明音频类型。 |
| `request.stream` | boolean／— | 可选 false；true 被拒绝。 |
| `result.data_b64` | string／编码 WAV | 必需且有效的 base64，包含实际 WAV 字节。 |
| `result.media_type`、`result.format` | strings／媒体类型与容器 | 必需 `audio/wav` 和 `wav`。节点只产生数据；播放需要另外声明的消费者。 |

<!-- doc-links:start -->
[doc:node.eos-inference.audio:en]: <../../../../../docs/specs/node/eos/inference/audio.md>
[doc:nodes.eos.inference]: <../inference_cn.md>
[doc:nodes.eos.inference.envelope]: <../inference_cn.md#doc-nodes-eos-inference-envelope>
<!-- doc-links:end -->
