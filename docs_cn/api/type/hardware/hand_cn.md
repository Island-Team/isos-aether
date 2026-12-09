# 灵巧手与夹爪

本页供主链类型评审。草案条目仅列出请求意图和候选输入。类型标识、编码、校验和路由尚待确定。

| 请求 | 输入 | 状态 |
| --- | --- | --- |
| 张开／闭合 | 二值夹爪动作 | 现有载荷 |
| 设置开口 | 目标夹爪间距，单位 m | 草案 |
| 设置夹持力 | 请求的夹持力，单位 N | 草案 |
| 设置手指位置 | 有序手指关节名称和目标角度（rad） | 草案 |
| 设置手指速度 | 有序手指关节角速度（rad/s），带租约 | 草案 |
| 选择抓取预设 | 已配置的抓取标识 | 草案 |
| 保持抓取 | 请求保持当前抓取 | 草案 |
| 释放抓取 | 请求释放当前持有的物体 | 草案 |

## 现有载荷

<a id="gripper-state"></a>

### `gripper_state@v0.2`

`sample` 为必填的通用观测对象；`channels` 包含 1–32 个对象，每项的 `name` 非空且不超过 64 字符，`value` 为有限数值，`unit` 非空且不超过 32 字符。通道对象拒绝未知字段。

有效 JSON 负载：

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "simulation",
    "sequence": 7,
    "frame_id": "gripper_base"
  },
  "channels": [{"name": "opening", "value": 0.04, "unit": "m"}]
}
```

<a id="gripper-binary-command"></a>

### `gripper_binary_command@v0.2`

`action`: `open` or `close`.

有效 JSON 负载：

```json
{
  "action": "open"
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
  - [相机](camera_cn.md)
  - [事务请求](chore_cn.md)
  - [机械臂](manipulator_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:project]: <../../../../README_cn.md>
[doc:types.hardware]: <../hardware_cn.md>
<!-- doc-links:end -->
