# Status pool exports

[中文][doc:node.eos-pool.status:zh] | [Read-only pool exports][doc:node.eos-pool.export] > Status pool exports

<a id="poolstatus"></a>

Status export nodes expose retained device observations through typed read-only outputs. The [shared pool export contract][doc:node.eos-pool.export] defines how each export binds its resource.

| Node type | Resource and output datatype |
| --- | --- |
| `eos.pool.status.export@v0.2` | `arm_monitor_state@v0.2` |
| `eos.pool.status.joint_export@v0.2` | `joint_state@v0.2` |

<!-- doc-links:start -->
[doc:node.eos-pool.export]: <export.md>
[doc:node.eos-pool.status:zh]: <../../../../../docs_cn/specs/node/eos/pool/status_cn.md>
<!-- doc-links:end -->
