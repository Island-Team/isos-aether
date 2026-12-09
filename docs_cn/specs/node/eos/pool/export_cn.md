# 只读池导出节点

这些节点均无图输入或可编辑设置，输出采用进程内只读事件。资源必须来自同一 EOS 实例中已准入的相应类型。字段与校验见[硬件载荷][doc:types.hardware]。主机封装保留运行、来源与生产者 epoch；借用和复制不改变载荷含义。

- [视觉池导出][doc:node.eos-pool.vision]
- [状态池导出][doc:node.eos-pool.status]
- [点云池导出][doc:node.eos-pool.point-cloud]

选择支持 latest、newer 或已准入的有界历史。资源缺失、类型不匹配或预算不足会拒绝 Apply。过期、无效、取消、超时或来源变化不产生数据。读取不会触发采集，也没有固定频率；选择策略及可选 max_rate_hz 决定输出节奏。

**Stop：** 取消等待、封锁发布并拒绝迟到结果。跨核心交付仍需兼容的准入路由；导出不创建通用 HTTP 端点。EI 路由要求 max_sample_bytes 不超过 32768，且仅支持 latest/newer；中间值可能丢弃。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [在 EOS 池中写入与读取有类型的样本][doc:nodes.eos.pool]

**深入阅读：**

- [视觉池导出][doc:node.eos-pool.vision]
- [状态池导出][doc:node.eos-pool.status]
- [点云池导出][doc:node.eos-pool.point-cloud]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/eos/pool</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [池写入节点](ingest_cn.md)
  - [点云池导出](point_cloud_cn.md)
  - [状态池导出](status_cn.md)
  - [视觉池导出](vision_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:node.eos-pool.point-cloud]: <point_cloud_cn.md>
[doc:node.eos-pool.status]: <status_cn.md>
[doc:node.eos-pool.vision]: <vision_cn.md>
[doc:nodes.eos.pool]: <../pool_cn.md>
[doc:project]: <../../../../../README_cn.md>
[doc:types.hardware]: <../../../../api/type/hardware_cn.md>
<!-- doc-links:end -->
