# 视觉

[English][doc:node.eos-inference.vision:en] | [在 EOS 中执行视觉与音频推理][doc:nodes.eos.inference] | [`objects`](../../../../../crates/eos-builtin-nodes/inference/vision/objects.rs), [`humans`](../../../../../crates/eos-builtin-nodes/inference/vision/humans.rs), [`pose`](../../../../../crates/eos-builtin-nodes/inference/vision/pose.rs), [`faces`](../../../../../crates/eos-builtin-nodes/inference/vision/faces.rs)

EOS 视觉组提供物体检测、人体跟踪、姿态估计与人脸操作。每个内置节点通过配置的提供方解释所提供的图像或处理显式请求。

## 端口

<a id="inferencevision-分组"></a>

已连接的生产者通过声明的 `unix_socket` 事件路由提供类型化请求。也可通过本地相机以 `in_process` 方式提供帧。每次成功调用会发出一个本地 `in_process` 结果事件。帧路由保留源样本并构造 JPEG 请求，人脸操作使用 `recognize`。

| 节点类型 | 提供方能力 |
| --- | --- |
| `eos.inference.vision.objects@v0.2` | `vision.object_detection` |
| `eos.inference.vision.humans@v0.2` | `vision.human` |
| `eos.inference.vision.pose@v0.2` | `vision.human_pose` |
| `eos.inference.vision.faces@v0.2` | `vision.face` |

**`frame`**，输入，四种节点均可选连接，`image_frame@v0.2`\
接收一帧兼容的相机图像。

**`request`**（`objects`），输入，可选连接，`inference_objects_request@v0.2`\
向配置的提供方发起请求。检测物体。

**`request`**（`humans`），输入，可选连接，`inference_humans_request@v0.2`\
向配置的提供方发起请求。跟踪人体。

**`request`**（`pose`），输入，可选连接，`inference_pose_request@v0.2`\
向配置的提供方发起请求。估计人体姿态。

**`request`**（`faces`），输入，可选连接，`inference_faces_request@v0.2`\
向配置的提供方发起请求。执行所选的人脸操作。

**`result`**（`objects`），输出，可选连接，`inference_objects_result@v0.2`\
发布已通过校验的提供方响应。

**`result`**（`humans`），输出，可选连接，`inference_humans_result@v0.2`\
发布已通过校验的提供方响应。

**`result`**（`pose`），输出，可选连接，`inference_pose_result@v0.2`\
发布已通过校验的提供方响应。

**`result`**（`faces`），输出，可选连接，`inference_faces_result@v0.2`\
发布已通过校验的提供方响应。

## 类型

[EOS 请求和结果契约][doc:nodes.eos.inference.envelope]定义 JSON 编码、源样本、请求关联和运行围栏。示例使用 protobuf 文本记法。

**`frame`**，`image_frame@v0.2`，EOS [相机数据类型][doc:types.hardware.imageframev02]

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 1
  frame_id: "camera_optical"
}
width_px: 1
height_px: 1
encoding: "jpeg"
data: "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAgGBgcGBQgHBwcJCQgKDBQNDAsLDBkSEw8UHRofHh0aHBwgJC4nICIsIxwcKDcpLDAxNDQ0Hyc5PTgyPC4zNDL/2wBDAQkJCQwLDBgNDRgyIRwhMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjL/wAARCAABAAEDASIAAhEBAxEB/8QAFQABAQAAAAAAAAAAAAAAAAAAAAj/xAAUEAEAAAAAAAAAAAAAAAAAAAAA/8QAFAEBAAAAAAAAAAAAAAAAAAAAAP/EABQRAQAAAAAAAAAAAAAAAAAAAAD/2gAMAwEAAhEDEQA/AJ/AB//Z"
```

<a id="目标"></a>

**`request`**（`objects`），`inference_objects_request@v0.2`，EOS 信封，[提供方 schema v1](../../../../../contract/foundation/schemas/models/detection_request.v1.json)

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.input` | object／编码图像 | 必需 `data_b64`；可选 `filename` 和 `media_type:"image/jpeg"`；有界且有效的 base64 JPEG 字节。 |
| `request.conf`、`request.iou` | number／概率 | 可选的 [0,1] 阈值；省略时使用提供方默认值。 |

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 1
  frame_id: "camera_optical"
}
request_id: "objects-1"
request {
  input {
    data_b64: "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAgGBgcGBQgHBwcJCQgKDBQNDAsLDBkSEw8UHRofHh0aHBwgJC4nICIsIxwcKDcpLDAxNDQ0Hyc5PTgyPC4zNDL/2wBDAQkJCQwLDBgNDRgyIRwhMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjL/wAARCAABAAEDASIAAhEBAxEB/8QAFQABAQAAAAAAAAAAAAAAAAAAAAj/xAAUEAEAAAAAAAAAAAAAAAAAAAAA/8QAFAEBAAAAAAAAAAAAAAAAAAAAAP/EABQRAQAAAAAAAAAAAAAAAAAAAAD/2gAMAwEAAhEDEQA/AJ/AB//Z"
  }
}
```

<a id="跟踪人体"></a>

**`request`**（`humans`），`inference_humans_request@v0.2`，EOS 信封，[提供方 schema v1](../../../../../contract/foundation/schemas/models/human_request.v1.json)

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.input`、`request.conf` | object、number／图像、概率 | 必需的编码图像及可选 [0,1] 阈值。本实现不支持深度。 |

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 1
  frame_id: "camera_optical"
}
request_id: "humans-1"
request {
  input {
    data_b64: "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAgGBgcGBQgHBwcJCQgKDBQNDAsLDBkSEw8UHRofHh0aHBwgJC4nICIsIxwcKDcpLDAxNDQ0Hyc5PTgyPC4zNDL/2wBDAQkJCQwLDBgNDRgyIRwhMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjL/wAARCAABAAEDASIAAhEBAxEB/8QAFQABAQAAAAAAAAAAAAAAAAAAAAj/xAAUEAEAAAAAAAAAAAAAAAAAAAAA/8QAFAEBAAAAAAAAAAAAAAAAAAAAAP/EABQRAQAAAAAAAAAAAAAAAAAAAAD/2gAMAwEAAhEDEQA/AJ/AB//Z"
  }
}
```

<a id="人体姿态"></a>

**`request`**（`pose`），`inference_pose_request@v0.2`，EOS 信封，[提供方 schema v1](../../../../../contract/foundation/schemas/models/human_pose_request.v1.json)

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `request.input` | object／编码图像 | 必需的规范图像。 |
| `request.persons` | array／跟踪检测 | 可选的已有检测人体；允许的身份及边框由 schema 定义。 |
| `request.conf`、`request.kpt_conf` | number／概率 | 可选 [0,1] 检测／关键点阈值。 |

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 1
  frame_id: "camera_optical"
}
request_id: "pose-1"
request {
  input {
    data_b64: "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAgGBgcGBQgHBwcJCQgKDBQNDAsLDBkSEw8UHRofHh0aHBwgJC4nICIsIxwcKDcpLDAxNDQ0Hyc5PTgyPC4zNDL/2wBDAQkJCQwLDBgNDRgyIRwhMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjL/wAARCAABAAEDASIAAhEBAxEB/8QAFQABAQAAAAAAAAAAAAAAAAAAAAj/xAAUEAEAAAAAAAAAAAAAAAAAAAAA/8QAFAEBAAAAAAAAAAAAAAAAAAAAAP/EABQRAQAAAAAAAAAAAAAAAAAAAAD/2gAMAwEAAhEDEQA/AJ/AB//Z"
  }
}
```

<a id="人脸"></a>

**`request`**（`faces`），`inference_faces_request@v0.2`，EOS 信封，[提供方 schema v1](../../../../../contract/foundation/schemas/models/face_request.v1.json)

| 操作 | 必需请求字段 | 结果及约束 |
| --- | --- | --- |
| `recognize` | `operation`、编码 `input` | `data.faces` 和匹配的 `face_count`；known 标志、身份、相似度及有序像素边框遵循 schema。可选 `return_image` 请求标注图像。 |
| `register` | `operation`、编码 `input`、`name` | 提供方注册响应必须匹配请求姓名。此操作修改配置的提供方身份库。 |
| `list` | `operation` | schema 定义的有界身份列表。 |
| `delete` | `operation`、`name` | 提供方删除响应必须匹配请求姓名。此操作修改提供方身份库。 |

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 1
  frame_id: "camera_optical"
}
request_id: "faces-1"
request {
  operation: "list"
}
```

**`result`**（`objects`），`inference_objects_result@v0.2`，EOS 信封，[提供方 schema v1](../../../../../contract/foundation/schemas/models/detection_response.v1.json)

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `result.objects` | array／检测 | 必需；各行有非空 `label`、[0,1] 置信度及四个有序 `bbox` 像素坐标。可选跟踪／类别／来源身份及 polygon 遵循 schema。 |
| `result.object_count` | integer／数量 | 必需的非负值，等于 `objects.length`。 |

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 1
  frame_id: "camera_optical"
}
request_id: "objects-1"
capability: "vision.object_detection"
provider_id: "local"
source_node: "eos/inference/vision/objects"
run_id: "run-001"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
result {
  objects: []
  object_count: 0
}
```

**`result`**（`humans`），`inference_humans_result@v0.2`，EOS 信封，[提供方 schema v1](../../../../../contract/foundation/schemas/models/human_response.v1.json)

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `result.persons` | array／跟踪检测 | 必需；行中有 `track_id`、有序像素 `bbox` 及 [0,1] 置信度。可选 `distance_m` 是提供方给出的米制估计，不是主机派生深度。 |
| `result.person_count` | integer／数量 | 必需，等于 `persons.length`。 |
| `result.furniture` | array／检测 | 可选提供方标注，按响应 schema 校验。 |

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 1
  frame_id: "camera_optical"
}
request_id: "humans-1"
capability: "vision.human"
provider_id: "local"
source_node: "eos/inference/vision/humans"
run_id: "run-001"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
result {
  persons: []
  person_count: 0
}
```

**`result`**（`pose`），`inference_pose_result@v0.2`，EOS 信封，[提供方 schema v1](../../../../../contract/foundation/schemas/models/human_pose_response.v1.json)

| 字段 | 类型／单位 | 用途、校验及缺省行为 |
| --- | --- | --- |
| `result.persons` | array／姿态 | 必需的跟踪行，含完整的 COCO-17 像素 `keypoints`、[0,1] `keypoint_scores`，以及 schema 定义的姿态／动作值及置信度。 |
| `result.person_count` | integer／数量 | 必需，等于 `persons.length`。 |

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 1
  frame_id: "camera_optical"
}
request_id: "pose-1"
capability: "vision.human_pose"
provider_id: "local"
source_node: "eos/inference/vision/pose"
run_id: "run-001"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
result {
  persons: []
  person_count: 0
}
```

**`result`**（`faces`），`inference_faces_result@v0.2`，EOS 信封，[提供方 schema v1](../../../../../contract/foundation/schemas/models/face_response.v1.json)

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 1
  frame_id: "camera_optical"
}
request_id: "faces-1"
capability: "vision.face"
provider_id: "local"
source_node: "eos/inference/vision/faces"
run_id: "run-001"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
result {
  status: "success"
  operation: "list"
  data {
    names: []
  }
}
```

## 限制与安全

推理由已准入的输入驱动，端口没有周期速率。Stop 封闭该次运行并阻止延迟结果投递。无效或超时的提供方调用不会产生结果。执行命令需要下游 Dispatcher 独立准入。

**`frame`**（视觉）。帧须携带有效 JPEG 字节及匹配尺寸。解码图像上限为 24 MiB，每个维度最多 8192 像素。当前不提供 RGB8 转换和深度推理。

**`request`**。带图像的请求需要 JPEG，如提供媒体类型，只接受 `image/jpeg`。图像尺寸限制与帧端口相同。深度字段会被拒绝，包括姿态请求中的 `depth_input`、`depth_scale` 和 `depth_intrinsics`。发送人脸注册或删除请求前须配置外部身份存储并取得授权。

**`result`**。图像坐标原点位于左上角，检测框采用 `[x1, y1, x2, y2]`。人脸回复须与请求的操作匹配。空检测和置信度反映提供方的输出，不能作为安全证明。当前不提供基于深度的标定和三维输出。

将 `provider_id` 设置为显式配置且具备所需能力的提供方。`timeout_ms` 默认 1000 ms，取值为 1–1000 ms，并受输入剩余预算约束。[共享推理设置][doc:nodes.eos.inference.envelope]

## 链接与验证

通过上述节点声明和[推理工作进程](../../../../../crates/eos-builtin-nodes/inference/inference.rs)核对准入与结果围栏。在仓库根目录运行 `cargo test --locked -p eos-profile --test inference` 和 `cargo test --locked -p eos-runtime --test inference_graph`。

<!-- doc-links:start -->
[doc:node.eos-inference.vision:en]: <../../../../../docs/specs/node/eos/inference/vision.md>
[doc:nodes.eos.inference]: <../inference_cn.md>
[doc:nodes.eos.inference.envelope]: <../inference_cn.md#doc-nodes-eos-inference-envelope>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera_cn.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
