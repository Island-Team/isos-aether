<a id="eos-资源节点"></a>

# 在 EOS 池中写入与读取有类型的样本

[English][doc:nodes.eos.pool:en] | [系统架构][doc:system.overview] > 在 EOS 池中写入与读取有类型的样本

EOS 池通过类型化资源将生产者和读取者连接起来。同一份保留样本可服务本地处理、Workbench 和 EI。读取缓存不会触发采集。

<a id="eos-资源导出层"></a>

## 从生产者到池

硬件或软件生产者发布类型化样本。可直接将资源绑定到符合条件的来源，也可经 Ingest Writer 转发。Writer 保留载荷和采样标记，EOS Core 负责存储、生命周期和租约。[写入][doc:node.eos-pool.ingest]、[池运行设计][doc:design.eos.pools]

<a id="doc-node-eos-pool-export"></a>

## 从池到消费者

导出节点读取匹配的资源，并将样本交给本地消费者或已准入的跨核心路线。选样、预算和读取消费速率由资源绑定负责。Stop 取消等待并封锁迟到发布。[池 SDK][doc:sdk.eos.pools]

<a id="doc-node-eos-pool-vision"></a><a id="poolvision"></a>

**[视觉][doc:node.eos-pool.vision-group]。** 将图像交给本地消费者，或经图像快照提供给 Workbench 和符合条件的 EI 观测链路。

<a id="doc-node-eos-pool-status"></a><a id="poolstatus"></a>

**[状态][doc:node.eos-pool.status-group]。** 本地导出保留具体机械臂或关节类型，状态快照则将多个具名资源组合后供 EI 使用。

<a id="doc-node-eos-pool-point-cloud"></a><a id="poolpoint_cloud"></a>

**[点云][doc:node.eos-pool.point-cloud-group]。** 向本地消费者交付保留的 XYZ 样本。

<!-- doc-links:start -->
[doc:design.eos.pools]: <../../core/eos/pools_cn.md>
[doc:node.eos-pool.ingest]: <pool/ingest_cn.md>
[doc:node.eos-pool.point-cloud-group]: <pool/point_cloud_cn.md>
[doc:node.eos-pool.status-group]: <pool/status_cn.md>
[doc:node.eos-pool.vision-group]: <pool/vision_cn.md>
[doc:nodes.eos.pool:en]: <../../../../docs/specs/node/eos/pool.md>
[doc:sdk.eos.pools]: <../../core/eos/pool-sdk_cn.md>
[doc:system.overview]: <../../../architecture_cn.md>
<!-- doc-links:end -->
