# Scene data types

<a id="scene_data"></a><a id="scene_data--eos-physical-scene-data"></a><a id="doc-types-scene-eos-physical-scene-data"></a>

## EOS physical scene data

[中文][doc:types.scene.eos-physical-scene-data:zh] · [EOS interfaces][doc:nodes.eos] · [General hardware][doc:sdk.eos.hardware.general-eos-hardware-declarations]

EOS registers nine JSON v1 metadata and reference types for isolated physical sources. They declare payload meaning only: no new node, graph route, decoder, physical driver, or artifact read endpoint is registered here. A producer must prove its real device or selected package separately. A reference carries an owner-controlled artifact ID and SHA-256, never a host path, credential, socket, or inline media. The source remains authoritative for capture time, coordinate frame, calibration and validity. EI may derive task-level meaning without changing these EOS source records.

All nine descriptors use `version: "0.2"`, `media_type: "application/json"`, `codec: "json_v1"`, and `max_payload_bytes: 4096`. JSON objects reject unknown fields, missing required fields and nonfinite numbers. Every payload requires `sample`, `calibration_id`, and `validity`; no field has a default. `sample` requires nonnegative `source_time_ns` in the monotonic clock, `clock: "monotonic"`, nonnegative `sequence`, nonblank `frame_id` and `source_id`. `calibration_id`, `source_id` and artifact IDs are 1–128 ASCII letters, digits, underscore, hyphen or dot. `validity` is `valid`, `invalid`, or `unknown`; an unknown sample never silently becomes measured truth. The caller supplies its current monotonic time, expected frame and calibration to `validate_scene_payload`. A future sample, a sample older than one second, or a mismatched frame/calibration rejects before use.

| ID | Additional required fields and exact meaning |
| --- | --- |
| `depth_frame_ref@v0.2` | `artifact_id`, lowercase 64-hex `sha256`, `byte_length` 1–100,000,000 bytes, `width_px`/`height_px` 1–8192 pixels, `encoding: "u16le"`, `metres_per_unit` >0–1 m/unit, `uncertainty_m` 0–100 m. It references pixels; the descriptor does not decode them. |
| `segmentation_mask_ref@v0.2` | Same artifact and dimension fields, `source_image_id`, `mask_kind: "binary"`, `encoding: "u8"`. It identifies a physical binary mask without semantic class labels. |
| `point_cloud_ref@v0.2` | Same artifact fields, `point_count` 1–10,000,000, `unit: "m"`, `encoding: "xyz_f32_le"`, `uncertainty_m` 0–100 m. No implicit millimetre conversion. |
| `physical_detection@v0.2` | `detection_id`, `kind` (`obstacle`, `person_proximity`, `unknown`), three-element `position_m` in metres, `confidence` 0–1, `uncertainty_m` 0–100 m. It reports physical evidence, not object or task identity. |
| `imu_sample@v0.2` | Three-element `acceleration_m_s2` in m/s², three-element `angular_velocity_rad_s` in rad/s, `uncertainty_m_s2` 0–100 m/s². |
| `force_torque_sample@v0.2` | Three-element `force_n` in newtons, three-element `torque_nm` in N·m, `uncertainty_n` 0–100,000 N. |
| `tactile_sample@v0.2` | `sensor_id`, 1–32 `pressure_pa` values in 0–10,000,000 Pa, `uncertainty_pa` in the same range. |
| `contact_event@v0.2` | `event_id`, `body_a`, `body_b`, `state` (`began`, `ended`, `unknown`), nullable `force_n` in 0–100,000 N. Null means force was not measured. |
| `audio_chunk_ref@v0.2` | Same artifact fields, `encoding: "pcm_s16le"`, `sample_rate_hz` 8,000–192,000 Hz, `channels` 1–8, `duration_ms` 1–1,000 ms. It contains no transcript or speech meaning. |

For example, one depth reference and one physical detection are:

```json
{
  "sample": {
    "source_time_ns": 100,
    "clock": "monotonic",
    "sequence": 7,
    "frame_id": "sensor_frame",
    "source_id": "sensor_1"
  },
  "calibration_id": "cal_1",
  "validity": "valid",
  "artifact_id": "depth_1",
  "sha256": "0000000000000000000000000000000000000000000000000000000000000000",
  "byte_length": 8,
  "width_px": 2,
  "height_px": 2,
  "encoding": "u16le",
  "metres_per_unit": 0.001,
  "uncertainty_m": 0.01
}
```

```json
{
  "sample": {
    "source_time_ns": 100,
    "clock": "monotonic",
    "sequence": 7,
    "frame_id": "sensor_frame",
    "source_id": "sensor_1"
  },
  "calibration_id": "cal_1",
  "validity": "valid",
  "detection_id": "det_1",
  "kind": "obstacle",
  "position_m": [1.0, 0.0, 0.0],
  "confidence": 0.9,
  "uncertainty_m": 0.1
}
```

The [fixture test](../../../eos/core/profile/tests/scene_data.rs) provides a valid example for each of the nine IDs and rejects missing source identity, wrong frame/calibration, stale source time, over-limit JSON size, unsafe artifact ID, and an invalid unit, shape, range or encoding for each family. Run `cargo test -p aether-node-profile --test scene_data`. These descriptors alone do not prove referenced bytes match the digest; a governed artifact reader must verify bytes and authorization before opening an artifact. Binary codecs and raw media delivery require a separate owner interface and decoder.

For `u16le` depth, `u8` mask and `xyz_f32_le` point cloud references, `validate_scene_payload` also requires `byte_length` to equal width × height × 2, width × height, and point count × 12 respectively. Audio byte length is bounded but is not inferred from rounded millisecond duration. The reference contract does not establish an artifact reader or a physical capture path.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Datatype interfaces][doc:types]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/type</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Built-in descriptor catalog](catalog.md)
  - [Shared EI cognition data types](cognition.md)
  - [Datatype descriptors and registration](descriptors.md)
  - [Shared hardware payloads](hardware.md)
- Subfolders:
  - [hardware/](hardware/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.eos]: <../../specs/node/eos.md>
[doc:project]: <../../../README.md>
[doc:sdk.eos.hardware.general-eos-hardware-declarations]: <../../specs/core/eos/adapters.md#doc-sdk-eos-hardware-general-eos-hardware-declarations>
[doc:types]: <../type.md>
[doc:types.scene.eos-physical-scene-data:zh]: <../../../docs_cn/api/type/scene_cn.md#doc-types-scene-eos-physical-scene-data>
<!-- doc-links:end -->
