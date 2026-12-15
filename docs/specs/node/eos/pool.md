<a id="eos-resource-nodes"></a>

# Write and read typed samples in EOS pools

[中文][doc:nodes.eos.pool:zh] | [System architecture][doc:system.overview] > Write and read typed samples in EOS pools

EOS pools connect producers and readers through typed resources. A retained sample can serve local processing, Workbench and EI. Reading the cache does not trigger capture.

<a id="eos-resource-export-layer"></a>

## From producer to pool

A hardware or software producer publishes a typed sample. Bind the resource directly to an eligible source or forward the sample through the Ingest writer. The writer preserves its payload and sample stamp. EOS Core owns storage, lifetime and leases. [Ingest][doc:node.eos-pool.ingest], [Pool design][doc:design.eos.pools]

<a id="doc-node-eos-pool-export"></a>

## From pool to consumers

An export reads a matching resource and passes samples to local consumers or an admitted cross-core route. Resource bindings govern selection, budgets and any reader rate cap. Stop cancels waits and fences late publications. [Pool SDK][doc:sdk.eos.pools]

<a id="doc-node-eos-pool-vision"></a><a id="poolvision"></a>

**[Vision][doc:node.eos-pool.vision-group].** Supply images locally or use the image snapshot export for Workbench and eligible EI observation routes.

<a id="doc-node-eos-pool-status"></a><a id="poolstatus"></a>

**[Status][doc:node.eos-pool.status-group].** Local exports preserve exact arm or joint types. The status snapshot combines multiple named resources for EI.

<a id="doc-node-eos-pool-point-cloud"></a><a id="poolpoint_cloud"></a>

**[Point cloud][doc:node.eos-pool.point-cloud-group].** Pass retained XYZ samples to local consumers.

<!-- doc-links:start -->
[doc:design.eos.pools]: <../../core/eos/pools.md>
[doc:node.eos-pool.ingest]: <pool/ingest.md>
[doc:node.eos-pool.point-cloud-group]: <pool/point_cloud.md>
[doc:node.eos-pool.status-group]: <pool/status.md>
[doc:node.eos-pool.vision-group]: <pool/vision.md>
[doc:nodes.eos.pool:zh]: <../../../../docs_cn/specs/node/eos/pool_cn.md>
[doc:sdk.eos.pools]: <../../core/eos/pool-sdk.md>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
