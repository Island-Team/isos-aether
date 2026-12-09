# 相机

本页供主链类型评审。草案条目仅列出请求意图和候选输入。类型标识、编码、校验和路由尚待确定。 现有图相机路由为只读，帧请求仅用于直调用模拟相机。

| 请求 | 输入 | 状态 |
| --- | --- | --- |
| 请求帧 | 现有直调用模拟请求中的源时间、采样序号和坐标系 | 现有载荷 |
| 连拍 | 帧数和采集间隔 | 草案 |
| 选择流配置 | 已声明的分辨率、格式和帧率配置 | 草案 |
| 开始／停止流 | 已配置的流标识 | 草案 |
| 设置曝光 | 自动曝光或手动曝光时长 | 草案 |
| 设置增益 | 自动增益或使用声明单位的手动值 | 草案 |
| 设置对焦 | 自动对焦或已声明的手动对焦设置 | 草案 |
| 设置感兴趣区域 | 所选图像配置中的像素矩形 | 草案 |

## 现有载荷

<a id="image-frame"></a><a id="doc-types-hardware-imageframev02"></a>

### `image_frame@v0.2`

`image_frame@v0.2` 使用 JSON v1，观测包含共有 sample 结构。

| 字段 | 类型 / 单位 | 验证 |
| --- | --- | --- |
| `sample` | object / 来源时钟 | 必需；包含 source_time_ns、clock、sequence、frame_id；见 [sample][doc:types.hardware.sample]. |
| `width_px`, `height_px` | integer / px | 必需、正整数。 |
| `encoding` | enum / — | 必需，jpeg 或 rgb8。 |
| `data` | string / base64 | 必需，有界图像字节；rgb8 解码长度为 width × height × 3；JPEG 解码尺寸必须匹配。 |

内置描述符建议编码 JSON 载荷不超过 20 MiB，并将其作为默认上限。明确获准的图像池或来源观测可选择更大的有限字节上限；EOS 将该上限传播到来源、直通写入器及匹配导出的规范缓存，并校验完整内存计划。此载荷类型没有固定的 4K、8K 或其他分辨率上限。尺寸、编码、字节长度及精确模式仍须校验；设备、编解码器或传输路线可有独立限制。其他注册类型保留描述符字节上限。见[池大小配置][doc:sdk.eos.pools]。拒绝未知字段。精确模式见 [registry](../../../../eos/core/profile/src/registry.rs)。

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "monotonic",
    "sequence": 7,
    "frame_id": "camera_optical"
  },
  "width_px": 2,
  "height_px": 2,
  "encoding": "rgb8",
  "data": "AAAAAAAAAAAAAAAA"
}
```

这是域载荷而非 WebSocket 二进制封装；Vision JPEG 推送和外部原生采集的实际支持受其独立接口约束。注册类型本身不提供相机或采集路由。

EOS 原生[媒体 ABI v3][doc:sdk.native.binary-media-abi-v3]以小型 JSON 元数据及单独的原始图像字节承载相同字段；仅在该认证原生边界省略 `data`。JSON 载荷仍保留上述精确的 base64 字段。此传输优化不改变域类型标识或版本。

<a id="point-cloud"></a>

### `point_cloud@v0.2`

`point_cloud@v0.2` 为有界 JSON XYZ 点云；其模式源是 [`aether-node`](../../../../contract/schemas/node/point_cloud.v0.2.schema.json)。

| 字段 | 类型 / 单位 | 验证 |
| --- | --- | --- |
| `frame_id` | string / 坐标系 | 必需、非空、最多 128 字符。 |
| `clock` | enum / 时钟域 | 必需，`system`、`monotonic` 或 `simulation`。 |
| `source_time_ns` | integer / ns | 必需、非负测量时间。 |
| `sequence` | integer / 样本序号 | 必需、非负；不同于池发布序号。 |
| `points` | array / m | 必需，最多 262144 项；每项恰好三个有限坐标，范围 ±1000000 m；允许空数组。 |

拒绝未知字段；编码后最大 16 MiB。数据格式不提供采集、标定、滤波或融合算法；`point_cloud_ref@v0.2` 是独立的工件引用类型。

<a id="sample-request"></a>

### `sample_request@v0.2`

版本 0.2，application/json，json_v1；载荷上限 16,384 字节，拒绝未知字段。

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `source_time_ns` | integer ≥0 | ns | 请求源时间 | 必填；无默认值 |
| `sequence` | integer ≥1 | samples | 请求采样序号 | 必填；无默认值 |
| `frame_id` | nonempty string ≤128 | — | 声明坐标系 | 必填；无默认值 |
| `clock` | monotonic | — | 时钟身份 | 必填常量 |

有效 JSON 负载：

```json
{
  "source_time_ns": 1000000000,
  "sequence": 7,
  "frame_id": "camera_optical",
  "clock": "monotonic"
}
```

[注册表 Schema](../../../../eos/core/profile/src/registry.rs) 要求下列字段全部存在，并拒绝未知字段；数值必须为有限值。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [共享硬件载荷][doc:types.hardware]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/type/hardware</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [躯干、升降机构与云台](auxiliary_cn.md)
  - [移动底盘](base_cn.md)
  - [事务请求](chore_cn.md)
  - [灵巧手与夹爪](hand_cn.md)
  - [机械臂](manipulator_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:project]: <../../../../README_cn.md>
[doc:sdk.eos.pools]: <../../../specs/core/eos/pool-sdk_cn.md>
[doc:sdk.native.binary-media-abi-v3]: <../../node/native_cn.md#doc-sdk-native-binary-media-abi-v3>
[doc:types.hardware]: <../hardware_cn.md>
[doc:types.hardware.sample]: <../hardware_cn.md#doc-types-hardware-sample>
<!-- doc-links:end -->
