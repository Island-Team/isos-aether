# 状态池导出

[English][doc:node.eos-pool.status:en] | [只读池导出节点][doc:node.eos-pool.export] > 状态池导出

<a id="poolstatus"></a>

状态导出节点通过类型化只读输出提供保留的设备观测。[共享池导出契约][doc:node.eos-pool.export]定义各导出节点的资源绑定。

| 节点类型 | 资源与输出的载荷类型 |
| --- | --- |
| `eos.pool.status.export@v0.2` | `arm_monitor_state@v0.2` |
| `eos.pool.status.joint_export@v0.2` | `joint_state@v0.2` |

<!-- doc-links:start -->
[doc:node.eos-pool.export]: <export_cn.md>
[doc:node.eos-pool.status:en]: <../../../../../docs/specs/node/eos/pool/status.md>
<!-- doc-links:end -->
