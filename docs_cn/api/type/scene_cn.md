# 场景数据类型

<a id="scene_data_cn"></a><a id="scene_data_cn--eos-物理场景数据"></a><a id="doc-types-scene-eos-physical-scene-data"></a>

## EOS 物理场景数据

[English][doc:types.scene.eos-physical-scene-data:en] · [EOS 接口][doc:nodes.eos] · [通用硬件][doc:sdk.eos.hardware.general-eos-hardware-declarations]

EOS 注册九个用于隔离物理来源的 JSON v1 元数据和引用类型。它们只声明负载含义：这里不注册新节点、图路由、解码器、物理驱动或工件读取端点。生产者仍须单独证明其真实设备或所选软件包。引用携带所有者控制的工件 ID 和 SHA-256，不携带主机路径、凭据、套接字或内联媒体。来源对采集时间、坐标系、标定和有效性负责。EI 可以衍生任务层含义，但不改变这些 EOS 来源记录。

九个描述符均使用 `version: "0.2"`、`media_type: "application/json"`、`codec: "json_v1"` 和 `max_payload_bytes: 4096`。JSON 对象拒绝未知字段、缺失必需字段和非有限数字。每个负载都必须有 `sample`、`calibration_id` 和 `validity`；字段没有默认值。`sample` 必须有单调时钟中的非负 `source_time_ns`、`clock: "monotonic"`、非负 `sequence`、非空 `frame_id` 和 `source_id`。`calibration_id`、`source_id` 和工件 ID 是 1–128 个 ASCII 字母、数字、下划线、连字符或点。`validity` 为 `valid`、`invalid` 或 `unknown`；未知样本不会被默认为实测真值。调用者向 `validate_scene_payload` 提供当前单调时间、期望坐标系和标定。未来样本、超过一秒的样本或坐标系/标定不匹配都会在使用前被拒绝。

| ID | 额外必需字段和精确含义 |
| --- | --- |
| `depth_frame_ref@v0.2` | `artifact_id`、64 位小写十六进制 `sha256`、1–100,000,000 字节的 `byte_length`、1–8192 像素的 `width_px`/`height_px`、`encoding: "u16le"`、>0–1 m/unit 的 `metres_per_unit`、0–100 m 的 `uncertainty_m`。它引用像素，描述符不解码像素。 |
| `segmentation_mask_ref@v0.2` | 相同的工件和尺寸字段、`source_image_id`、`mask_kind: "binary"`、`encoding: "u8"`。它标识物理二值掩码，不包含语义类别标签。 |
| `point_cloud_ref@v0.2` | 相同的工件字段、1–10,000,000 的 `point_count`、`unit: "m"`、`encoding: "xyz_f32_le"`、0–100 m 的 `uncertainty_m`。没有隐式毫米换算。 |
| `physical_detection@v0.2` | `detection_id`、`kind`（`obstacle`、`person_proximity`、`unknown`）、三元素米制 `position_m`、0–1 的 `confidence`、0–100 m 的 `uncertainty_m`。它报告物理证据，不报告物体或任务身份。 |
| `imu_sample@v0.2` | 三元素 m/s² 的 `acceleration_m_s2`、三元素 rad/s 的 `angular_velocity_rad_s`、0–100 m/s² 的 `uncertainty_m_s2`。 |
| `force_torque_sample@v0.2` | 三元素牛顿制 `force_n`、三元素 N·m 的 `torque_nm`、0–100,000 N 的 `uncertainty_n`。 |
| `tactile_sample@v0.2` | `sensor_id`、1–32 个范围为 0–10,000,000 Pa 的 `pressure_pa` 值、相同范围的 `uncertainty_pa`。 |
| `contact_event@v0.2` | `event_id`、`body_a`、`body_b`、`state`（`began`、`ended`、`unknown`）、可空的 0–100,000 N `force_n`。null 表示未测量力。 |
| `audio_chunk_ref@v0.2` | 相同的工件字段、`encoding: "pcm_s16le"`、8,000–192,000 Hz 的 `sample_rate_hz`、1–8 的 `channels`、1–1,000 ms 的 `duration_ms`。不包含转录文本或语音含义。 |

以下是一个深度引用和一个物理检测示例：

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

[夹具测试](../../../eos/core/profile/tests/scene_data.rs)为九个 ID 各提供一个有效示例，并拒绝缺失来源身份、坐标系/标定错误、过期源时间、超出限制的 JSON 大小、不安全的工件 ID，以及每个家族的错误单位、形状、范围或编码。运行 `cargo test -p aether-node-profile --test scene_data`。这些描述符本身不证明引用字节与摘要一致；受治理的工件读取器必须在打开工件前验证字节和授权。二进制编解码器和原始媒体传递需要单独的所有者接口和解码器。

对 `u16le` 深度图、`u8` 掩码和 `xyz_f32_le` 点云引用，`validate_scene_payload` 还要求 `byte_length` 分别等于宽 × 高 × 2、宽 × 高以及点数 × 12。音频字节长度受限，但不能从舍入到毫秒的时长推导。引用契约不提供工件读取器或物理采集路径。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [数据类型接口][doc:types]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/type</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [内置描述符目录](catalog_cn.md)
  - [EI 共享认知数据类型](cognition_cn.md)
  - [数据类型描述符与注册](descriptors_cn.md)
  - [共享硬件载荷](hardware_cn.md)
- 下级目录：
  - [hardware/](hardware/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.eos]: <../../specs/node/eos_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.eos.hardware.general-eos-hardware-declarations]: <../../specs/core/eos/adapters_cn.md#doc-sdk-eos-hardware-general-eos-hardware-declarations>
[doc:types]: <../type_cn.md>
[doc:types.scene.eos-physical-scene-data:en]: <../../../docs/api/type/scene.md#doc-types-scene-eos-physical-scene-data>
<!-- doc-links:end -->
