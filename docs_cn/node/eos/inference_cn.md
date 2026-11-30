# EOS 推理节点

<a id="eos-推理节点"></a>

## EOS 推理节点

`inference` 层包含模型驱动的数据变换图节点。[视觉](inference_cn.md)负责目标、跟踪人体、姿态和人脸；[音频](inference_cn.md)负责 ASR、VAD 和 TTS；[语言](inference_cn.md)负责 VLM。能力使用稳定节点身份，与配置的模型提供方独立。非模型处理仍属于各自领域层。Dispatcher 准入及紧急 Stop 继续由系统强制执行。

<a id="注册与生命周期"></a>

### 注册与生命周期

内置推理定义与工厂同位于 [aether-node](../../../eos/node/inference/inference.rs)。配置注册表导入这些声明，EOS Setup 和工作进程使用相同类型查找来校验和构造实例。已安装软件包声明仍单独验证。不扫描文件夹，也不由提供方注册节点。这八个类型可在图中运行；已有六个隔离库类型在单独完成验证前仍仅支持直接调用。

保存图 `0.2.1` 的实例路径为 `eos/<instance>/inference/<group>/<name>`；EOS 所有者投影使用本地 `eos/inference/<group>/<name>`。这些是软件节点，没有硬件适配器、运动限制或执行器输入，使用通用工作进程生命周期及运行栅栏。Setup 拒绝无效设置、缺少提供方或能力不匹配。Start 仅创建选定实例；输入在调用所选提供方前校验精确端口及类型。Stop 封闭实例，之后的输入被拒绝。失败调用不伪造结果。

| 设置 | 类型／单位 | 校验与用途 | 默认值 |
| --- | --- | --- | --- |
| `provider_id` | string／— | 1–128 个 ASCII 字母、数字、`_`、`-` 或 `.`；选择明确配置且提供精确能力的提供方。 | 必需。 |
| `timeout_ms` | integer／ms | 1–1000；单次调用的最长时间，受图输入剩余推理预算限制。 | 1000。 |

未知设置被拒绝。URL、bearer token 和厂商请求模板不是图设置。Apply 前配置[提供方][doc:design.eos.providers]。提供方配置变化后须重新 Apply 才能 Run。

<a id="共享请求与结果信封"></a>

### 共享请求与结果信封

每个节点都有通过明确声明的 Unix 套接字桥接的可选 `request` 输入，以及本地进程内 `result` 输出。外部 EI／IsOS 生产者须已声明且类型兼容；端点本身不授予输入路线。缺少图输入不会自动生成请求。四个视觉节点还有 `frame` 输入，见[视觉契约](inference_cn.md)。端口载荷 ID 为 `inference_<name>_request@v0.2` 和 `inference_<name>_result@v0.2`，其中 `<name>` 为 `objects`、`humans`、`pose`、`faces`、`asr`、`vad`、`tts` 或 `vlm`。注册 schema 拒绝未知字段。载荷须符合图的注册字节上限；当前 HTTP 提供方还对请求及响应施加更小的 1 MiB 上限。直接所有者输入及其传输信封须符合所有者请求上限。

| 请求字段 | 类型／单位 | 含义、校验及缺省行为 |
| --- | --- | --- |
| `sample` | object／来源时钟 | 必需的 `{source_time_ns,clock,sequence,frame_id}` 来源信息；遵循通用观测 schema，纳秒非负、序列号非负、坐标系非空。节点按同一获准来源及样本时钟／坐标系拒绝非递增序列号；独立请求与相机生产者使用各自的重放栅栏；最多保留 64 个来源域，超限的新域会被拒绝，不淘汰旧重放状态，不把模拟来源时间当作主机单调时钟。 |
| `request_id` | string／— | 必需的有界非空关联 ID，由生产者提供。自动帧调用从样本序列号派生。 |
| `request` | object／能力专用 | 必需的规范提供方请求，传输前按所属能力 schema 及语义规则校验。 |

所有者／工作进程交付信封还必须包含活动 `run_id` 和图 `revision`；缺失或不同的运行／修订在推理前被拒绝。结果载荷保留来源样本身份：

| 结果字段 | 类型／单位 | 含义、校验及缺省行为 |
| --- | --- | --- |
| `sample`、`request_id` | object、string／来源时钟及关联 | 必需，复制获准请求中的值。 |
| `capability` | string／身份 | 必需，选定定义中的精确能力。 |
| `provider_id` | string／身份 | 必需，所选提供方 ID，不含端点或凭据。 |
| `source_node` | string／节点路径 | 必需，产生结果的推理节点在 EOS 所有者投影中的路径。 |
| `run_id`、`revision` | strings／活动运行及 SHA-256 | 必需的执行栅栏，与来源样本时钟独立。 |
| `result` | object／能力专用 | 必需的规范响应，经所属响应 schema 及语义规则校验。 |

TTS 请求载荷示例：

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

<a id="失败与验证"></a>

### 失败

输入无效、提供方能力不匹配、不支持的流模式、媒体格式错误、提供方响应无效、超时或传输失败均不产生结果。模型失败不能释放执行器命令。输出是类型化软件数据；下游动作仍需要明确的命令生产节点及 Dispatcher 准入。模型健康观测不授予命令权限。

可选的 `frame` 池资源支持最新样本和更新样本选择。Apply 拒绝自动历史窗口绑定，因为这些标量回调每次推理只消费一幅图像。经过准入的池导出节点可将有界历史窗口逐条导出为带类型的帧。

<a id="频率与载体"></a>

### 频率与载体

推理由输入驱动，没有周期请求或默认结果频率。请求输入采用声明的 Unix socket 桥，结果输出采用 `in_process`；视觉帧输入使用视觉节点声明的载体。节点仅在输入已准入或选中资源样本时执行。节点超时（默认 1000 ms）限制工作，不代表采样周期。上述共享设置原样适用于八种节点。

<a id="inferencevision-分组"></a>

## inference/vision 分组

这些软件节点解释明确提供的图像，不采集相机、不读取文件、不决定对谁采取动作，也不控制硬件。所有节点使用[共享请求／结果信封与设置](inference_cn.md#共享请求与结果信封)。除类型化 `request` 入口外，各节点还接受来自已声明相机的本地可选 `frame: image_frame@v0.2`。帧必须是 JPEG，编码字节有效且与声明尺寸一致。节点构造规范图像请求，保留来源样本；人脸帧调用选择 `recognize`。需要选项或其他支持操作时使用 `request`。规范图像请求同样只接受 JPEG；若提供媒体类型，必须是 `image/jpeg`。解码图像缓冲最多 24 MiB，每轴尺寸最多 8192 像素。尚未实现 RGB8 转换或深度推理；深度输入明确拒绝。

| 节点类型 | 能力 | 请求／结果载荷 ID |
| --- | --- | --- |
| `eos.inference.vision.objects@v0.2` | `vision.object_detection` | `inference_objects_request@v0.2` / `inference_objects_result@v0.2` |
| `eos.inference.vision.humans@v0.2` | `vision.human` | `inference_humans_request@v0.2` / `inference_humans_result@v0.2` |
| `eos.inference.vision.pose@v0.2` | `vision.human_pose` | `inference_pose_request@v0.2` / `inference_pose_result@v0.2` |
| `eos.inference.vision.faces@v0.2` | `vision.face` | `inference_faces_request@v0.2` / `inference_faces_result@v0.2` |

<a id="目标"></a>

### 目标

规范字段及嵌套 schema：[请求](../../../contract/schemas/models/detection_request.v1.json)和[响应](../../../contract/schemas/models/detection_response.v1.json)。节点同时校验 schema 和语义关系。

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.input` | object／编码图像 | 必需 `data_b64`；可选 `filename` 和 `media_type:"image/jpeg"`；有界且有效的 base64 JPEG 字节。 |
| `request.conf`、`request.iou` | number／概率 | 可选的 [0,1] 阈值；省略时使用提供方默认值。 |
| `result.objects` | array／检测 | 必需；各行有非空 `label`、[0,1] 置信度及四个有序 `bbox` 像素坐标。可选跟踪／类别／来源身份及 polygon 遵循 schema。 |
| `result.object_count` | integer／数量 | 必需的非负值，等于 `objects.length`。 |

图像坐标原点在左上角；边框为 `[x1,y1,x2,y2]`。置信度是模型估计，不是安全许可。空检测数组表示提供方结果，不证明场景安全。

<a id="跟踪人体"></a>

### 跟踪人体

规范字段及嵌套 schema：[请求](../../../contract/schemas/models/human_request.v1.json)和[响应](../../../contract/schemas/models/human_response.v1.json)。

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.input`、`request.conf` | object、number／图像、概率 | 必需的编码图像及可选 [0,1] 阈值。本实现不支持深度。 |
| `result.persons` | array／跟踪检测 | 必需；行中有 `track_id`、有序像素 `bbox` 及 [0,1] 置信度。可选 `distance_m` 是提供方给出的米制估计，不是主机派生深度。 |
| `result.person_count` | integer／数量 | 必需，等于 `persons.length`。 |
| `result.furniture` | array／检测 | 可选提供方标注，按响应 schema 校验。 |

<a id="人体姿态"></a>

### 人体姿态

规范字段及嵌套 schema：[请求](../../../contract/schemas/models/human_pose_request.v1.json)和[响应](../../../contract/schemas/models/human_pose_response.v1.json)。

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.input` | object／编码图像 | 必需的规范图像。 |
| `request.persons` | array／跟踪检测 | 可选的已有检测人体；允许的身份及边框由 schema 定义。 |
| `request.conf`、`request.kpt_conf` | number／概率 | 可选 [0,1] 检测／关键点阈值。 |
| `result.persons` | array／姿态 | 必需的跟踪行，含完整的 COCO-17 像素 `keypoints`、[0,1] `keypoint_scores`，以及 schema 定义的姿态／动作值及置信度。 |
| `result.person_count` | integer／数量 | 必需，等于 `persons.length`。 |

`depth_input`、`depth_scale` 及 `depth_intrinsics` 仍保留在提供方 schema 中，但此仅 RGB 节点实现会拒绝。EOS 不会静默丢弃提供的深度输入，也不声称产生已标定的三维结果。

<a id="人脸"></a>

### 人脸

操作专用规范字段：[请求](../../../contract/schemas/models/face_request.v1.json)和[响应](../../../contract/schemas/models/face_response.v1.json)。请求与响应操作必须一致。

| 操作 | 必需请求字段 | 结果及约束 |
| --- | --- | --- |
| `recognize` | `operation`、编码 `input` | `data.faces` 和匹配的 `face_count`；known 标志、身份、相似度及有序像素边框遵循 schema。可选 `return_image` 请求标注图像。 |
| `register` | `operation`、编码 `input`、`name` | 提供方注册响应必须匹配请求姓名。此操作修改配置的提供方身份库。 |
| `list` | `operation` | schema 定义的有界身份列表。 |
| `delete` | `operation`、`name` | 提供方删除响应必须匹配请求姓名。此操作修改提供方身份库。 |

节点不隐式增加人体存在门控或自动 ArcFace 请求调度。生产者明确选择请求；通用工作进程限制交付，Stop 对结果施加栅栏。启用修改操作前须配置并授权外部身份库。

<a id="inferenceaudio-分组"></a>

## inference/audio 分组

这些节点通过[共享信封](inference_cn.md#共享请求与结果信封)消费明确的类型化 `request` 输入，产生类型化 `result` 输出。不采集麦克风、不播放音频，也不读取文件。原始音频是规范请求或结果中有界的 base64。所有交付都是缓冲式；`stream:true` 明确拒绝。

| 节点类型 | 能力 | 请求／结果载荷 ID |
| --- | --- | --- |
| `eos.inference.audio.asr@v0.2` | `audio.asr` | `inference_asr_request@v0.2` / `inference_asr_result@v0.2` |
| `eos.inference.audio.vad@v0.2` | `audio.vad` | `inference_vad_request@v0.2` / `inference_vad_result@v0.2` |
| `eos.inference.audio.tts@v0.2` | `audio.tts` | `inference_tts_request@v0.2` / `inference_tts_result@v0.2` |

<a id="asr"></a>

### ASR

规范字段及嵌套 schema：[请求](../../../contract/schemas/models/asr_request.v1.json)和[响应](../../../contract/schemas/models/asr_response.v1.json)。

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.input` | object／编码音频 | 必需且有效的 base64 `data_b64`；可选 `filename` 及音频 `media_type` 描述传输。提供方须支持所给编码。 |
| `request.language`、`request.prompt`、`request.temperature` | string、string、number／— | 可选语言／上下文／解码控制；精确上限遵循 schema，省略时使用提供方默认值。 |
| `request.stream` | boolean／— | 可选；缺省或 false 表示缓冲。True 被拒绝。 |
| `result.text` | string／— | 必需的规范转录；提供方报告无语音时可为空。 |
| `result.language`、`result.duration_s`、`result.segments` | string、number、array／语言、秒、转录片段 | 可选。片段时间非负，起止有序；置信度为 [0,1]。 |

<a id="vad"></a>

### VAD

规范字段及嵌套 schema：[请求](../../../contract/schemas/models/vad_request.v1.json)和[响应](../../../contract/schemas/models/vad_response.v1.json)。

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.input` | object／编码 WAV | 必需的 base64 RIFF/WAVE PCM 格式 1、单声道、16000 Hz、16-bit 样本。可选文件名／媒体／采样率／声道提示须描述相同格式。节点校验实际字节。 |
| `request.threshold` | number／概率 | 可选 [0,1] 语音阈值；省略时使用提供方默认值。 |
| `request.stream` | boolean／— | 可选 false；true 被拒绝。 |
| `result.speech` | boolean／— | 必需，恰在 `segments` 非空时为 true。 |
| `result.probability` | number／概率 | 必需 [0,1]，等于最高片段置信度；空结果为零。 |
| `result.segments` | array／秒 | 必需的有序、不重叠片段，排他结束时间大于包含起始时间，置信度为 [0,1]。 |

<a id="tts"></a>

### TTS

规范字段及嵌套 schema：[请求](../../../contract/schemas/models/tts_request.v1.json)和[响应](../../../contract/schemas/models/tts_response.v1.json)。

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.text` | string／— | 必需的待合成文本。 |
| `request.language`、`voice`、`instruction`、`temperature`、`top_p`、`prompt_text` | strings 或 numbers／— | 可选的提供方无关语言、音色及生成控制，上限遵循 schema。 |
| `request.reference_audio_b64`、`reference_audio_media_type` | strings／编码音频及媒体类型 | 可选音色参考，须为有界且有效的 base64，并声明音频类型。 |
| `request.stream` | boolean／— | 可选 false；true 被拒绝。 |
| `result.data_b64` | string／编码 WAV | 必需且有效的 base64，包含实际 WAV 字节。 |
| `result.media_type`、`result.format` | strings／媒体类型与容器 | 必需 `audio/wav` 和 `wav`。节点只产生数据；播放需要另外声明的消费者。 |

<a id="inferencelanguage-分组"></a>

## inference/language 分组

`eos.inference.language.vlm@v0.2` 调用能力 `vision.vlm`。`request` 输入类型为 `inference_vlm_request@v0.2`，`result` 输出类型为 `inference_vlm_result@v0.2`，采用[共享契约](inference_cn.md#共享请求与结果信封)。语言分组支持文本及明确提供的图像上下文，不采集相机、不读取资产 URI、不调用技能，也不控制硬件。

规范字段及嵌套 schema：[请求](../../../contract/schemas/models/vlm_request.v1.json)和[响应](../../../contract/schemas/models/vlm_response.v1.json)。

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.messages` | array／对话 | 必需 1–8 条消息，各有 `system`、`user` 或 `assistant` 角色，以及最多 4096 字符的非空内容。 |
| `request.input` | object／编码 JPEG | 可选规范 `{data_b64,media_type:"image/jpeg"}`。校验实际 JPEG 字节；图像请求须含 user 消息。不提供 input 时仅使用文本。 |
| `request.temperature` | number／— | 可选 [0,2]；缺省时使用提供方默认值。 |
| `request.max_tokens` | integer／tokens | 可选 1–128000；缺省时使用提供方默认值。 |
| `request.reasoning` | boolean／— | 可选的提供方无关推理偏好，不暗含传输行为。 |
| `request.stream` | boolean／— | 可选 false；true 被拒绝。 |
| `result.text` | string／— | 响应 schema 定义的必需生成文本，不执行提供方专用工具动作。 |

提供方端点须直接接收此规范 JSON 请求。Gemma 专用转换、目标姿态分类及 `ReadVlmImage` 辅助接口尚未实现。生产者须明确提供自己的有界图像及来源。无效请求、提供方失败及无效响应均不产生结果；模型响应不能绕过 EI 治理或 EOS Dispatcher 准入。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [EOS 内置节点][doc:nodes.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：node/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [EOS 内置节点](README_cn.md)
  - [EOS Dispatcher 节点](dispatcher_cn.md)
  - [EOS 内置硬件](hardware_cn.md)
  - [EOS 接口节点](interface_cn.md)
  - [EOS 资源节点](pool_cn.md)
  - [EOS 演示技能](skill_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos.providers]: <../../core/eos/providers_cn.md>
[doc:nodes.eos]: <README_cn.md>
[doc:project]: <../../../README_cn.md>
<!-- doc-links:end -->
