<a id="eos-resource-nodes"></a>

# Write and read typed samples in EOS pools

[中文][doc:nodes.eos.pool:zh] | [System architecture][doc:system.overview] > Write and read typed samples in EOS pools

An EOS pool connects producers and readers through typed resources. The ingest writer publishes admitted graph data, and vision, status, and point-cloud exports provide read-only access to samples.

<a id="eos-resource-export-layer"></a>

## EOS resource export layer

The pool layer exports admitted resource samples as typed read-only outputs. It does not capture sensors, transform coordinates, perform inference or grant command authority. Source nodes own domain payloads; EOS core owns storage, lifetime and leases.

Resource declarations, selection, budgets and custom extension contracts are in [SDK][doc:sdk.eos.pools]. Runtime mechanisms are in [pool design][doc:design.eos.pools].

Use the [pool ingestion nodes][doc:node.eos-pool.ingest] to publish admitted graph data.

<a id="doc-node-eos-pool-export"></a>

## Read-only pool exports

A pool export publishes read-only in-process events from an admitted resource of the matching type in the same EOS instance. Each export declares one output named `data` and has no graph inputs or editable settings. The host envelope preserves the run, source, and producer epoch across borrowing and copying. [Hardware payloads][doc:types.hardware] define the fields and validation.

Selection supports latest, newer or admitted bounded history. Missing resources, wrong types and insufficient budgets reject Apply. Stale, invalid, cancelled, timed-out or source-changed reads produce no data. Reads never trigger capture and have no fixed frequency; selection and optional max_rate_hz govern delivery.

**Stop:** Cancels waits, seals publication and rejects late results. Cross-core delivery still requires a compatible admitted route; exports create no generic HTTP endpoint. EI routes require max_sample_bytes at most 32768 and latest/newer selection; intermediate values may be dropped.

<a id="doc-node-eos-pool-vision"></a><a id="poolvision"></a>

### Vision pool exports

| Node type | Resource and output datatype |
| --- | --- |
| [`eos.pool.vision.export@v0.2`](../../../../crates/eos-builtin-nodes/pool/vision/export.rs) | `image_frame@v0.2` |

<a id="doc-node-eos-pool-status"></a><a id="poolstatus"></a>

### Status pool exports

| Node type | Resource and output datatype |
| --- | --- |
| [`eos.pool.status.export@v0.2`](../../../../crates/eos-builtin-nodes/pool/status/export.rs) | `arm_monitor_state@v0.2` |
| [`eos.pool.status.joint_export@v0.2`](../../../../crates/eos-builtin-nodes/pool/status/joint_export.rs) | `joint_state@v0.2` |

<a id="doc-node-eos-pool-point-cloud"></a><a id="poolpoint_cloud"></a>

### Point-cloud pool exports

| Node type | Resource and output datatype |
| --- | --- |
| [`eos.pool.point_cloud.export@v0.2`](../../../../crates/eos-builtin-nodes/pool/point_cloud/export.rs) | `point_cloud@v0.2` |

<!-- doc-links:start -->
[doc:design.eos.pools]: <../../core/eos/pools.md>
[doc:node.eos-pool.ingest]: <pool/ingest.md>
[doc:nodes.eos.pool:zh]: <../../../../docs_cn/specs/node/eos/pool_cn.md>
[doc:sdk.eos.pools]: <../../core/eos/pool-sdk.md>
[doc:system.overview]: <../../../architecture.md>
[doc:types.hardware]: <../../../api/type/hardware.md>
<!-- doc-links:end -->
