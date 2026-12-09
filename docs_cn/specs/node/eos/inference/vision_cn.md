# 视觉推理节点

<a id="inferencevision-分组"></a>

这些软件节点解释明确提供的图像，不采集相机、不读取文件、不决定对谁采取动作，也不控制硬件。所有节点使用[共享请求／结果信封与设置][doc:nodes.eos.inference.envelope]。除类型化 `request` 入口外，各节点还接受来自已声明相机的本地可选 `frame: image_frame@v0.2`。帧必须是 JPEG，编码字节有效且与声明尺寸一致。节点构造规范图像请求，保留来源样本；人脸帧调用选择 `recognize`。需要选项或其他支持操作时使用 `request`。规范图像请求同样只接受 JPEG；若提供媒体类型，必须是 `image/jpeg`。解码图像缓冲最多 24 MiB，每轴尺寸最多 8192 像素。尚未实现 RGB8 转换或深度推理；深度输入明确拒绝。

| 节点类型 | 能力 | 请求／结果载荷 ID |
| --- | --- | --- |
| `eos.inference.vision.objects@v0.2` | `vision.object_detection` | `inference_objects_request@v0.2` / `inference_objects_result@v0.2` |
| `eos.inference.vision.humans@v0.2` | `vision.human` | `inference_humans_request@v0.2` / `inference_humans_result@v0.2` |
| `eos.inference.vision.pose@v0.2` | `vision.human_pose` | `inference_pose_request@v0.2` / `inference_pose_result@v0.2` |
| `eos.inference.vision.faces@v0.2` | `vision.face` | `inference_faces_request@v0.2` / `inference_faces_result@v0.2` |

<a id="目标"></a>

## 目标

规范字段及嵌套 schema：[请求](../../../../../contract/schemas/models/detection_request.v1.json)和[响应](../../../../../contract/schemas/models/detection_response.v1.json)。节点同时校验 schema 和语义关系。

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.input` | object／编码图像 | 必需 `data_b64`；可选 `filename` 和 `media_type:"image/jpeg"`；有界且有效的 base64 JPEG 字节。 |
| `request.conf`、`request.iou` | number／概率 | 可选的 [0,1] 阈值；省略时使用提供方默认值。 |
| `result.objects` | array／检测 | 必需；各行有非空 `label`、[0,1] 置信度及四个有序 `bbox` 像素坐标。可选跟踪／类别／来源身份及 polygon 遵循 schema。 |
| `result.object_count` | integer／数量 | 必需的非负值，等于 `objects.length`。 |

图像坐标原点在左上角；边框为 `[x1,y1,x2,y2]`。置信度是模型估计，不是安全许可。空检测数组表示提供方结果，不证明场景安全。

<a id="跟踪人体"></a>

## 跟踪人体

规范字段及嵌套 schema：[请求](../../../../../contract/schemas/models/human_request.v1.json)和[响应](../../../../../contract/schemas/models/human_response.v1.json)。

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.input`、`request.conf` | object、number／图像、概率 | 必需的编码图像及可选 [0,1] 阈值。本实现不支持深度。 |
| `result.persons` | array／跟踪检测 | 必需；行中有 `track_id`、有序像素 `bbox` 及 [0,1] 置信度。可选 `distance_m` 是提供方给出的米制估计，不是主机派生深度。 |
| `result.person_count` | integer／数量 | 必需，等于 `persons.length`。 |
| `result.furniture` | array／检测 | 可选提供方标注，按响应 schema 校验。 |

<a id="人体姿态"></a>

## 人体姿态

规范字段及嵌套 schema：[请求](../../../../../contract/schemas/models/human_pose_request.v1.json)和[响应](../../../../../contract/schemas/models/human_pose_response.v1.json)。

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.input` | object／编码图像 | 必需的规范图像。 |
| `request.persons` | array／跟踪检测 | 可选的已有检测人体；允许的身份及边框由 schema 定义。 |
| `request.conf`、`request.kpt_conf` | number／概率 | 可选 [0,1] 检测／关键点阈值。 |
| `result.persons` | array／姿态 | 必需的跟踪行，含完整的 COCO-17 像素 `keypoints`、[0,1] `keypoint_scores`，以及 schema 定义的姿态／动作值及置信度。 |
| `result.person_count` | integer／数量 | 必需，等于 `persons.length`。 |

`depth_input`、`depth_scale` 及 `depth_intrinsics` 仍保留在提供方 schema 中，但此仅 RGB 节点实现会拒绝。EOS 不会静默丢弃提供的深度输入，也不声称产生已标定的三维结果。

<a id="人脸"></a>

## 人脸

操作专用规范字段：[请求](../../../../../contract/schemas/models/face_request.v1.json)和[响应](../../../../../contract/schemas/models/face_response.v1.json)。请求与响应操作必须一致。

| 操作 | 必需请求字段 | 结果及约束 |
| --- | --- | --- |
| `recognize` | `operation`、编码 `input` | `data.faces` 和匹配的 `face_count`；known 标志、身份、相似度及有序像素边框遵循 schema。可选 `return_image` 请求标注图像。 |
| `register` | `operation`、编码 `input`、`name` | 提供方注册响应必须匹配请求姓名。此操作修改配置的提供方身份库。 |
| `list` | `operation` | schema 定义的有界身份列表。 |
| `delete` | `operation`、`name` | 提供方删除响应必须匹配请求姓名。此操作修改提供方身份库。 |

节点不隐式增加人体存在门控或自动 ArcFace 请求调度。生产者明确选择请求；通用工作进程限制交付，Stop 对结果施加栅栏。启用修改操作前须配置并授权外部身份库。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [在 EOS 中执行视觉、音频与语言推理][doc:nodes.eos.inference]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/eos/inference</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [音频推理节点](audio_cn.md)
  - [语言推理节点](language_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.eos.inference]: <../inference_cn.md>
[doc:nodes.eos.inference.envelope]: <../inference_cn.md#doc-nodes-eos-inference-envelope>
[doc:project]: <../../../../../README_cn.md>
<!-- doc-links:end -->
