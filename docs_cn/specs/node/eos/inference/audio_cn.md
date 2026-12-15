# 音频

[English][doc:node.eos-inference.audio:en] | [在 EOS 中执行视觉与音频推理][doc:nodes.eos.inference] | [`asr`](../../../../../crates/eos-builtin-nodes/inference/audio/asr.rs), [`vad`](../../../../../crates/eos-builtin-nodes/inference/audio/vad.rs), [`tts`](../../../../../crates/eos-builtin-nodes/inference/audio/tts.rs)

EOS 音频组提供语音识别、语音活动检测与语音合成。每个内置节点调用配置了对应音频能力的提供方。

## 端口

<a id="inferenceaudio-分组"></a>

已连接的生产者通过声明的 `unix_socket` 事件路由提供类型化请求。每次成功调用会发出一个本地 `in_process` 结果事件。请求采用缓冲传递。录制、播放及文件操作由其他节点处理。

| 节点类型 | 提供方能力 |
| --- | --- |
| `eos.inference.audio.asr@v0.2` | `audio.asr` |
| `eos.inference.audio.vad@v0.2` | `audio.vad` |
| `eos.inference.audio.tts@v0.2` | `audio.tts` |

**`request`**（`asr`），输入，可选连接，`inference_asr_request@v0.2`\
向配置的提供方发起请求。转录语音。

**`request`**（`vad`），输入，可选连接，`inference_vad_request@v0.2`\
向配置的提供方发起请求。检测语音活动。

**`request`**（`tts`），输入，可选连接，`inference_tts_request@v0.2`\
向配置的提供方发起请求。合成语音。

**`result`**（`asr`），输出，可选连接，`inference_asr_result@v0.2`\
发布已通过校验的提供方响应。

**`result`**（`vad`），输出，可选连接，`inference_vad_result@v0.2`\
发布已通过校验的提供方响应。

**`result`**（`tts`），输出，可选连接，`inference_tts_result@v0.2`\
发布已通过校验的提供方响应。

## 类型

[EOS 请求和结果契约][doc:nodes.eos.inference.envelope]定义 JSON 编码、源样本、请求关联和运行围栏。示例使用 protobuf 文本记法。

<a id="asr"></a>

**`request`**（`asr`），`inference_asr_request@v0.2`，EOS 信封，[提供方 schema v1](../../../../../contract/foundation/schemas/models/asr_request.v1.json)

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.input` | object／编码音频 | 必需且有效的 base64 `data_b64`；可选 `filename` 及音频 `media_type` 描述传输。提供方须支持所给编码。 |
| `request.language`、`request.prompt`、`request.temperature` | string、string、number／— | 可选语言／上下文／解码控制；精确上限遵循 schema，省略时使用提供方默认值。 |
| `request.stream` | boolean／— | 可选；缺省或 false 表示缓冲。True 被拒绝。 |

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

**`request`**（`vad`），`inference_vad_request@v0.2`，EOS 信封，[提供方 schema v1](../../../../../contract/foundation/schemas/models/vad_request.v1.json)

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.input` | object／编码 WAV | 必需的 base64 RIFF/WAVE PCM 格式 1、单声道、16000 Hz、16-bit 样本。可选文件名／媒体／采样率／声道提示须描述相同格式。节点校验实际字节。 |
| `request.threshold` | number／概率 | 可选 [0,1] 语音阈值；省略时使用提供方默认值。 |
| `request.stream` | boolean／— | 可选 false；true 被拒绝。 |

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

**`request`**（`tts`），`inference_tts_request@v0.2`，EOS 信封，[提供方 schema v1](../../../../../contract/foundation/schemas/models/tts_request.v1.json)

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.text` | string／— | 必需的待合成文本。 |
| `request.language`、`voice`、`instruction`、`temperature`、`top_p`、`prompt_text` | strings 或 numbers／— | 可选的提供方无关语言、音色及生成控制，上限遵循 schema。 |
| `request.reference_audio_b64`、`reference_audio_media_type` | strings／编码音频及媒体类型 | 可选音色参考，须为有界且有效的 base64，并声明音频类型。 |
| `request.stream` | boolean／— | 可选 false；true 被拒绝。 |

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

**`result`**（`asr`），`inference_asr_result@v0.2`，EOS 信封，[提供方 schema v1](../../../../../contract/foundation/schemas/models/asr_response.v1.json)

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `result.text` | string／— | 必需的规范转录；提供方报告无语音时可为空。 |
| `result.language`、`result.duration_s`、`result.segments` | string、number、array／语言、秒、转录片段 | 可选。片段时间非负，起止有序；置信度为 [0,1]。 |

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

**`result`**（`vad`），`inference_vad_result@v0.2`，EOS 信封，[提供方 schema v1](../../../../../contract/foundation/schemas/models/vad_response.v1.json)

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `result.speech` | boolean／— | 必需，恰在 `segments` 非空时为 true。 |
| `result.probability` | number／概率 | 必需 [0,1]，等于最高片段置信度；空结果为零。 |
| `result.segments` | array／秒 | 必需的有序、不重叠片段，排他结束时间大于包含起始时间，置信度为 [0,1]。 |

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

**`result`**（`tts`），`inference_tts_result@v0.2`，EOS 信封，[提供方 schema v1](../../../../../contract/foundation/schemas/models/tts_response.v1.json)

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `result.data_b64` | string／编码 WAV | 必需且有效的 base64，包含实际 WAV 字节。 |
| `result.media_type`、`result.format` | strings／媒体类型与容器 | 必需 `audio/wav` 和 `wav`。节点只产生数据；播放需要另外声明的消费者。 |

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

## 限制与安全

推理由已准入的输入驱动，端口没有周期速率。Stop 封闭该次运行并阻止延迟结果投递。无效或超时的提供方调用不会产生结果。执行命令需要下游 Dispatcher 独立准入。

**`request`**。编码音频须符合注册数据类型和提供方的大小限制。拒绝 `stream: true` 请求。VAD 检查 WAV 字节是否为 PCM 格式 1、16 kHz、16 位单声道。

**`result`**。无效的提供方输出会被拒绝。TTS 要求真实的 WAV 字节，并由独立消费者播放。空 ASR 转录或无语音的 VAD 结果均为有效提供方回复。

将 `provider_id` 设置为显式配置且具备所需能力的提供方。`timeout_ms` 默认 1000 ms，取值为 1–1000 ms，并受输入剩余预算约束。[共享推理设置][doc:nodes.eos.inference.envelope]

## 链接与验证

通过上述节点声明和[推理工作进程](../../../../../crates/eos-builtin-nodes/inference/inference.rs)核对准入与结果围栏。在仓库根目录运行 `cargo test --locked -p eos-profile --test inference` 和 `cargo test --locked -p eos-runtime --test inference_graph`。

<!-- doc-links:start -->
[doc:node.eos-inference.audio:en]: <../../../../../docs/specs/node/eos/inference/audio.md>
[doc:nodes.eos.inference]: <../inference_cn.md>
[doc:nodes.eos.inference.envelope]: <../inference_cn.md#doc-nodes-eos-inference-envelope>
<!-- doc-links:end -->
