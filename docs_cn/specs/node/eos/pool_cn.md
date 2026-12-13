<a id="eos-资源节点"></a>

# 在 EOS 池中写入与读取有类型的样本

[English][doc:nodes.eos.pool:en] | [系统架构][doc:system.overview] > 在 EOS 池中写入与读取有类型的样本

EOS 池通过类型化资源连接生产者和读取者。写入节点发布已准入的图数据，视觉、状态和点云导出节点提供只读样本访问。

<a id="eos-资源导出层"></a>

## EOS 资源导出层

池层将已接纳资源中的样本导出为类型化只读输出。它不采集传感器、不变换坐标、不执行推理，也不授予命令权限。源节点拥有域载荷；EOS 核心拥有存储、生命周期和租约。

资源声明、选择、配额和自定义扩展接口见 [SDK][doc:sdk.eos.pools]. 运行机制见 [pool design][doc:design.eos.pools].

**[池写入节点][doc:node.eos-pool.ingest]。** 向池发布已准入的图数据。

<a id="doc-node-eos-pool-export"></a>

## 只读池导出节点

池导出将同一 EOS 实例内已准入且类型匹配的资源发布为只读进程内事件。每个导出节点声明一个名为 `data` 的输出，没有图输入和可编辑设置。宿主信封在借用和复制中保留运行、来源和生产者代际，[硬件载荷][doc:types.hardware]定义字段和验证规则。

选择支持 latest、newer 或已准入的有界历史。资源缺失、类型不匹配或预算不足会拒绝 Apply。过期、无效、取消、超时或来源变化不产生数据。读取不会触发采集，也没有固定频率；选择策略及可选 max_rate_hz 决定输出节奏。

**Stop：** 取消等待、封锁发布并拒绝迟到结果。跨核心交付仍需兼容的准入路由；导出不创建通用 HTTP 端点。EI 路由要求 max_sample_bytes 不超过 32768，且仅支持 latest/newer；中间值可能丢弃。

<a id="doc-node-eos-pool-vision"></a><a id="poolvision"></a>

### 视觉池导出

| 节点类型 | 资源与输出的载荷类型 |
| --- | --- |
| [`eos.pool.vision.export@v0.2`](../../../../crates/eos-builtin-nodes/pool/vision/export.rs) | `image_frame@v0.2` |

<a id="doc-node-eos-pool-status"></a><a id="poolstatus"></a>

### 状态池导出

| 节点类型 | 资源与输出的载荷类型 |
| --- | --- |
| [`eos.pool.status.export@v0.2`](../../../../crates/eos-builtin-nodes/pool/status/export.rs) | `arm_monitor_state@v0.2` |
| [`eos.pool.status.joint_export@v0.2`](../../../../crates/eos-builtin-nodes/pool/status/joint_export.rs) | `joint_state@v0.2` |

<a id="doc-node-eos-pool-point-cloud"></a><a id="poolpoint_cloud"></a>

### 点云池导出

| 节点类型 | 资源与输出的载荷类型 |
| --- | --- |
| [`eos.pool.point_cloud.export@v0.2`](../../../../crates/eos-builtin-nodes/pool/point_cloud/export.rs) | `point_cloud@v0.2` |

<!-- doc-links:start -->
[doc:design.eos.pools]: <../../core/eos/pools_cn.md>
[doc:node.eos-pool.ingest]: <pool/ingest_cn.md>
[doc:nodes.eos.pool:en]: <../../../../docs/specs/node/eos/pool.md>
[doc:sdk.eos.pools]: <../../core/eos/pool-sdk_cn.md>
[doc:system.overview]: <../../../architecture_cn.md>
[doc:types.hardware]: <../../../api/type/hardware_cn.md>
<!-- doc-links:end -->
