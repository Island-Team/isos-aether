# Vision inference nodes

<a id="inferencevision-group"></a>

These software nodes interpret supplied images; they do not capture a camera, read a file, choose a person to act on, or command hardware. All use the [shared request/result envelope and settings][doc:nodes.eos.inference.envelope]. In addition to typed `request` ingress, each accepts an optional local `frame: image_frame@v0.2` from a declared camera. A frame must be JPEG, with valid encoded bytes and matching declared dimensions. The node creates a canonical image request and preserves the source sample. Faces frame calls select `recognize`. Use `request` when supplying options or another supported operation. Canonical image requests also accept JPEG only; a supplied media type must be `image/jpeg`. Decoded image buffers are limited to 24 MiB and dimensions to 8192 pixels per axis. RGB8 conversion and depth inference are not implemented; depth inputs reject explicitly.

| Node type | Capability | Request/result payload IDs |
| --- | --- | --- |
| `eos.inference.vision.objects@v0.2` | `vision.object_detection` | `inference_objects_request@v0.2` / `inference_objects_result@v0.2` |
| `eos.inference.vision.humans@v0.2` | `vision.human` | `inference_humans_request@v0.2` / `inference_humans_result@v0.2` |
| `eos.inference.vision.pose@v0.2` | `vision.human_pose` | `inference_pose_request@v0.2` / `inference_pose_result@v0.2` |
| `eos.inference.vision.faces@v0.2` | `vision.face` | `inference_faces_request@v0.2` / `inference_faces_result@v0.2` |

<a id="objects"></a>

## Objects

Canonical fields and nested schemas: [request](../../../../../contract/schemas/models/detection_request.v1.json) and [response](../../../../../contract/schemas/models/detection_response.v1.json). The node validates both schema and semantic relationships.

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.input` | object / encoded image | Required `data_b64`; optional `filename` and `media_type:"image/jpeg"`; bounded valid base64 JPEG bytes. |
| `request.conf`, `request.iou` | number / probability | Optional thresholds in [0,1]; omission leaves provider default. |
| `result.objects` | array / detections | Required; each row has nonempty `label`, confidence in [0,1], and four ordered `bbox` pixel coordinates. Optional track/class/source identity and polygon follow the schema. |
| `result.object_count` | integer / count | Required nonnegative value equal to `objects.length`. |

Image coordinates use top-left origin; boxes are `[x1,y1,x2,y2]`. A confidence is a model estimate, not a safety grant. An empty detections array is valid evidence of the provider result, not proof that a scene is safe.

<a id="tracked-humans"></a>

## Tracked humans

Canonical fields and nested schemas: [request](../../../../../contract/schemas/models/human_request.v1.json) and [response](../../../../../contract/schemas/models/human_response.v1.json).

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.input`, `request.conf` | object, number / image, probability | Required encoded image and optional [0,1] threshold. Depth is unsupported in this implementation. |
| `result.persons` | array / tracked detections | Required; rows carry `track_id`, ordered pixel `bbox`, and [0,1] confidence. Optional `distance_m` is a provider estimate in metres, not host-derived depth. |
| `result.person_count` | integer / count | Required; equals `persons.length`. |
| `result.furniture` | array / detections | Optional provider annotations, validated by the response schema. |

<a id="human-pose"></a>

## Human pose

Canonical fields and nested schemas: [request](../../../../../contract/schemas/models/human_pose_request.v1.json) and [response](../../../../../contract/schemas/models/human_pose_response.v1.json).

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.input` | object / encoded image | Required canonical image. |
| `request.persons` | array / tracked detections | Optional already-detected persons; schema defines permitted identity and boxes. |
| `request.conf`, `request.kpt_conf` | number / probability | Optional [0,1] detector/keypoint thresholds. |
| `result.persons` | array / poses | Required tracked rows with complete COCO-17 `keypoints` in pixels and `keypoint_scores` in [0,1], plus posture/action values and confidence according to the schema. |
| `result.person_count` | integer / count | Required; equals `persons.length`. |

`depth_input`, `depth_scale` and `depth_intrinsics` remain retained provider-schema fields but are rejected by this RGB-only node implementation. EOS does not silently discard a supplied depth input or claim calibrated 3D output.

<a id="faces"></a>

## Faces

Canonical operation-specific fields: [request](../../../../../contract/schemas/models/face_request.v1.json) and [response](../../../../../contract/schemas/models/face_response.v1.json). The request and response operation must agree.

| Operation | Required request fields | Result and constraints |
| --- | --- | --- |
| `recognize` | `operation`, encoded `input` | `data.faces` and matching `face_count`; known flag, identity, similarity and ordered pixel boxes follow the schema. Optional `return_image` requests an annotated image. |
| `register` | `operation`, encoded `input`, `name` | Provider registration response must match the requested name. This operation mutates the configured provider's identity store. |
| `list` | `operation` | Bounded identity listing as defined by the schema. |
| `delete` | `operation`, `name` | Provider deletion response must match the requested name. This operation mutates the provider's identity store. |

The node does not invent a human-presence gate or automatic ArcFace request schedule. Producers explicitly select requests; the generic worker bounds delivery, and Stop fences results. Configure and authorize the external identity store before enabling mutating operations.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Run vision, audio and language inference in EOS][doc:nodes.eos.inference]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/eos/inference</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Audio inference nodes](audio.md)
  - [Language inference nodes](language.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.eos.inference]: <../inference.md>
[doc:nodes.eos.inference.envelope]: <../inference.md#doc-nodes-eos-inference-envelope>
[doc:project]: <../../../../../README.md>
<!-- doc-links:end -->
