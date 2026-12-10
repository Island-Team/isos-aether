# Read-only pool exports

[中文][doc:node.eos-pool.export:zh] | [Write and read typed samples in EOS pools][doc:nodes.eos.pool] > Read-only pool exports

A pool export publishes read-only in-process events from an admitted resource of the matching type in the same EOS instance. The export has no graph inputs or editable settings. The host envelope preserves the run, source, and producer epoch across borrowing and copying. [Hardware payloads][doc:types.hardware] define the fields and validation.

- [Vision pool exports][doc:node.eos-pool.vision]
- [Status pool exports][doc:node.eos-pool.status]
- [Point-cloud pool exports][doc:node.eos-pool.point-cloud]

Selection supports latest, newer or admitted bounded history. Missing resources, wrong types and insufficient budgets reject Apply. Stale, invalid, cancelled, timed-out or source-changed reads produce no data. Reads never trigger capture and have no fixed frequency; selection and optional max_rate_hz govern delivery.

**Stop:** Cancels waits, seals publication and rejects late results. Cross-core delivery still requires a compatible admitted route; exports create no generic HTTP endpoint. EI routes require max_sample_bytes at most 32768 and latest/newer selection; intermediate values may be dropped.

<!-- doc-links:start -->
[doc:node.eos-pool.export:zh]: <../../../../../docs_cn/specs/node/eos/pool/export_cn.md>
[doc:node.eos-pool.point-cloud]: <point_cloud.md>
[doc:node.eos-pool.status]: <status.md>
[doc:node.eos-pool.vision]: <vision.md>
[doc:nodes.eos.pool]: <../pool.md>
[doc:types.hardware]: <../../../../api/type/hardware.md>
<!-- doc-links:end -->
