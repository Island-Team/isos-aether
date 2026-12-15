# Vision

[中文][doc:node.eos-inference.vision:zh] | [Run vision and audio inference in EOS][doc:nodes.eos.inference] | [`objects`](../../../../../crates/eos-builtin-nodes/inference/vision/objects.rs), [`humans`](../../../../../crates/eos-builtin-nodes/inference/vision/humans.rs), [`pose`](../../../../../crates/eos-builtin-nodes/inference/vision/pose.rs), [`faces`](../../../../../crates/eos-builtin-nodes/inference/vision/faces.rs)

The EOS vision group provides object detection, human tracking, pose estimation and face operations. Each built-in node interprets a supplied image or handles an explicit request through its configured provider.

## Ports

<a id="inferencevision-group"></a>

A connected producer supplies a typed request over the declared `unix_socket` event route. A local camera can instead supply a frame over `in_process`. Each successful call emits one local `in_process` result event. The frame route retains the source sample and constructs a JPEG request, using `recognize` for faces.

| Node type | Provider capability |
| --- | --- |
| `eos.inference.vision.objects@v0.2` | `vision.object_detection` |
| `eos.inference.vision.humans@v0.2` | `vision.human` |
| `eos.inference.vision.pose@v0.2` | `vision.human_pose` |
| `eos.inference.vision.faces@v0.2` | `vision.face` |

**`frame`**, input, optional on all four nodes, `image_frame@v0.2`\
Consumes one compatible camera frame.

**`request`** on `objects`, input, optional connection, `inference_objects_request@v0.2`\
Requests the configured provider. Detects objects.

**`request`** on `humans`, input, optional connection, `inference_humans_request@v0.2`\
Requests the configured provider. Tracks people.

**`request`** on `pose`, input, optional connection, `inference_pose_request@v0.2`\
Requests the configured provider. Estimates human poses.

**`request`** on `faces`, input, optional connection, `inference_faces_request@v0.2`\
Requests the configured provider. Runs the selected face operation.

**`result`** on `objects`, output, optional connection, `inference_objects_result@v0.2`\
Publishes the validated provider response.

**`result`** on `humans`, output, optional connection, `inference_humans_result@v0.2`\
Publishes the validated provider response.

**`result`** on `pose`, output, optional connection, `inference_pose_result@v0.2`\
Publishes the validated provider response.

**`result`** on `faces`, output, optional connection, `inference_faces_result@v0.2`\
Publishes the validated provider response.

## Types

The [EOS request and result contract][doc:nodes.eos.inference.envelope] defines the JSON encoding, source sample, request correlation and run fence. The examples use protobuf text notation.

**`frame`**, `image_frame@v0.2`, EOS [camera datatype][doc:types.hardware.imageframev02]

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

<a id="objects"></a>

**`request`** on `objects`, `inference_objects_request@v0.2`, EOS envelope, [provider schema v1](../../../../../contract/foundation/schemas/models/detection_request.v1.json)

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.input` | object / encoded image | Required `data_b64`; optional `filename` and `media_type:"image/jpeg"`; bounded valid base64 JPEG bytes. |
| `request.conf`, `request.iou` | number / probability | Optional thresholds in [0,1]; omission leaves provider default. |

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

<a id="tracked-humans"></a>

**`request`** on `humans`, `inference_humans_request@v0.2`, EOS envelope, [provider schema v1](../../../../../contract/foundation/schemas/models/human_request.v1.json)

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.input`, `request.conf` | object, number / image, probability | Required encoded image and optional [0,1] threshold. Depth is unsupported in this implementation. |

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

<a id="human-pose"></a>

**`request`** on `pose`, `inference_pose_request@v0.2`, EOS envelope, [provider schema v1](../../../../../contract/foundation/schemas/models/human_pose_request.v1.json)

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.input` | object / encoded image | Required canonical image. |
| `request.persons` | array / tracked detections | Optional already-detected persons; schema defines permitted identity and boxes. |
| `request.conf`, `request.kpt_conf` | number / probability | Optional [0,1] detector/keypoint thresholds. |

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

<a id="faces"></a>

**`request`** on `faces`, `inference_faces_request@v0.2`, EOS envelope, [provider schema v1](../../../../../contract/foundation/schemas/models/face_request.v1.json)

| Operation | Required request fields | Result and constraints |
| --- | --- | --- |
| `recognize` | `operation`, encoded `input` | `data.faces` and matching `face_count`; known flag, identity, similarity and ordered pixel boxes follow the schema. Optional `return_image` requests an annotated image. |
| `register` | `operation`, encoded `input`, `name` | Provider registration response must match the requested name. This operation mutates the configured provider's identity store. |
| `list` | `operation` | Bounded identity listing as defined by the schema. |
| `delete` | `operation`, `name` | Provider deletion response must match the requested name. This operation mutates the provider's identity store. |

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

**`result`** on `objects`, `inference_objects_result@v0.2`, EOS envelope, [provider schema v1](../../../../../contract/foundation/schemas/models/detection_response.v1.json)

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `result.objects` | array / detections | Required; each row has nonempty `label`, confidence in [0,1], and four ordered `bbox` pixel coordinates. Optional track/class/source identity and polygon follow the schema. |
| `result.object_count` | integer / count | Required nonnegative value equal to `objects.length`. |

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

**`result`** on `humans`, `inference_humans_result@v0.2`, EOS envelope, [provider schema v1](../../../../../contract/foundation/schemas/models/human_response.v1.json)

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `result.persons` | array / tracked detections | Required; rows carry `track_id`, ordered pixel `bbox`, and [0,1] confidence. Optional `distance_m` is a provider estimate in metres, not host-derived depth. |
| `result.person_count` | integer / count | Required; equals `persons.length`. |
| `result.furniture` | array / detections | Optional provider annotations, validated by the response schema. |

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

**`result`** on `pose`, `inference_pose_result@v0.2`, EOS envelope, [provider schema v1](../../../../../contract/foundation/schemas/models/human_pose_response.v1.json)

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `result.persons` | array / poses | Required tracked rows with complete COCO-17 `keypoints` in pixels and `keypoint_scores` in [0,1], plus posture/action values and confidence according to the schema. |
| `result.person_count` | integer / count | Required; equals `persons.length`. |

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

**`result`** on `faces`, `inference_faces_result@v0.2`, EOS envelope, [provider schema v1](../../../../../contract/foundation/schemas/models/face_response.v1.json)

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

## Limits and safety

Inference runs on admitted input, with no periodic port rate. Stop seals the run and fences delivery of late results. Invalid or timed-out provider calls produce no result. Executing a command requires independent downstream Dispatcher admission.

**`frame`** (Vision). A frame must carry valid JPEG bytes and matching dimensions. Decoded images are bounded to 24 MiB and each dimension to 8192 pixels. RGB8 conversion and depth inference are unavailable.

**`request`**. Image-bearing requests require JPEG and accept only `image/jpeg` when a media type is supplied. Frame image-size limits also apply. Depth fields are rejected, including `depth_input`, `depth_scale` and `depth_intrinsics` on pose requests. Configure and authorize the external identity store before sending face registration or deletion requests.

**`result`**. Image coordinates use a top-left origin and boxes use `[x1, y1, x2, y2]`. A face reply must match the requested operation. Empty detections and confidence scores describe provider output, with no safety guarantee. Depth-derived calibration and 3D output are unavailable.

Set `provider_id` to an explicitly configured provider with the required capability. `timeout_ms` defaults to 1000 ms and accepts 1–1000 ms, subject to the remaining input budget. [Shared inference settings][doc:nodes.eos.inference.envelope]

## Links and verification

Check the node declarations above and the [inference worker](../../../../../crates/eos-builtin-nodes/inference/inference.rs) for admission and result fencing. From the repository root, run `cargo test --locked -p eos-profile --test inference` and `cargo test --locked -p eos-runtime --test inference_graph`.

<!-- doc-links:start -->
[doc:node.eos-inference.vision:zh]: <../../../../../docs_cn/specs/node/eos/inference/vision_cn.md>
[doc:nodes.eos.inference]: <../inference.md>
[doc:nodes.eos.inference.envelope]: <../inference.md#doc-nodes-eos-inference-envelope>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
