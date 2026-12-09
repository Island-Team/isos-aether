# Read-only pool exports

These nodes have no graph inputs or editable settings and publish in-process read-only events. Their resource must be an admitted matching type in the same EOS instance. Fields and validation belong to [hardware payloads][doc:types.hardware]. The host envelope preserves run, source and producer epoch; borrowing and copying do not change payload meaning.

- [Vision pool exports][doc:node.eos-pool.vision]
- [Status pool exports][doc:node.eos-pool.status]
- [Point-cloud pool exports][doc:node.eos-pool.point-cloud]

Selection supports latest, newer or admitted bounded history. Missing resources, wrong types and insufficient budgets reject Apply. Stale, invalid, cancelled, timed-out or source-changed reads produce no data. Reads never trigger capture and have no fixed frequency; selection and optional max_rate_hz govern delivery.

**Stop:** Cancels waits, seals publication and rejects late results. Cross-core delivery still requires a compatible admitted route; exports create no generic HTTP endpoint. EI routes require max_sample_bytes at most 32768 and latest/newer selection; intermediate values may be dropped.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Write and read typed samples in EOS pools][doc:nodes.eos.pool]

**Read next:**

- [Vision pool exports][doc:node.eos-pool.vision]
- [Status pool exports][doc:node.eos-pool.status]
- [Point-cloud pool exports][doc:node.eos-pool.point-cloud]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/eos/pool</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Pool ingestion nodes](ingest.md)
  - [Point-cloud pool exports](point_cloud.md)
  - [Status pool exports](status.md)
  - [Vision pool exports](vision.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:node.eos-pool.point-cloud]: <point_cloud.md>
[doc:node.eos-pool.status]: <status.md>
[doc:node.eos-pool.vision]: <vision.md>
[doc:nodes.eos.pool]: <../pool.md>
[doc:project]: <../../../../../README.md>
[doc:types.hardware]: <../../../../api/type/hardware.md>
<!-- doc-links:end -->
