# 点云

[English][doc:node.eos-pool.point-cloud-group:en] | [EOS 池][doc:nodes.eos.pool] | [`export`](../../../../../crates/eos-builtin-nodes/pool/point_cloud/export.rs)

`eos.pool.point_cloud.export@v0.2` 由 EOS 内置池宿主运行，将匹配池中的XYZ 点云样本导出为只读数据。

## 端口

节点从同一 EOS 实例内已准入的资源取样。输出使用 `in_process` 事件投递，采集节奏由来源节点决定。运行标识、来源和生产者代际保留在宿主信封中。

**`data`**（`export`），输出，可选连接，`point_cloud@v0.2`\
发布与声明类型匹配的不可变池样本。

## 类型

注册的 EOS 数据类型定义 JSON 编码。示例使用 protobuf 文本记法展示字段，数组和空值按 JSON 结构表示。

**`data`**（`export`），EOS 类型 `point_cloud@v0.2`。[点云载荷契约][doc:types.hardware.camera]

```textproto
frame_id: "camera_optical"
clock: "monotonic"
source_time_ns: 1000000000
sequence: 7
points: [[0, 0, 1]]
```

## 限制与安全

确认 Stop 后，宿主取消等待、封锁发布并拒绝迟到结果。Apply 会拒绝资源缺失、类型不匹配和预算不足。

**`data`**。样本过期、无效、取消、超时或来源变化时，端口不发布数据。跨核心投递须经单独准入。

节点没有可编辑设置。资源选择与可选导出速率限制由池读取契约定义。

## 链接与验证

对照声明核验输出类型，并根据池契约核验准入、选择、预算和跨核心交付。[池 SDK][doc:sdk.eos.pools]

<!-- doc-links:start -->
[doc:node.eos-pool.point-cloud-group:en]: <../../../../../docs/specs/node/eos/pool/point_cloud.md>
[doc:nodes.eos.pool]: <../pool_cn.md>
[doc:sdk.eos.pools]: <../../../core/eos/pool-sdk_cn.md>
[doc:types.hardware.camera]: <../../../../api/type/hardware/camera_cn.md>
<!-- doc-links:end -->
