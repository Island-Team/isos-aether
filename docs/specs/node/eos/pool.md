<a id="eos-resource-nodes"></a>

# Write and read typed samples in EOS pools

The ingest writer publishes admitted graph data into a pool; vision, status and point-cloud exports provide typed read-only access.

<a id="eos-resource-export-layer"></a>

## EOS resource export layer

The pool layer exports admitted resource samples as typed read-only outputs. It does not capture sensors, transform coordinates, perform inference or grant command authority. Source nodes own domain payloads; EOS core owns storage, lifetime and leases.

Resource declarations, selection, budgets and custom extension contracts are in [SDK][doc:sdk.eos.pools]. Runtime mechanisms are in [pool design][doc:design.eos.pools].

## Detailed references

**[Pool ingestion nodes][doc:node.eos-pool.ingest].** Publish admitted graph data into a pool. **[Read-only pool exports][doc:node.eos-pool.export].** Read vision, status and point-cloud samples through typed outputs.



<!-- doc-links:start -->
[doc:design.eos.pools]: <../../core/eos/pools.md>
[doc:node.eos-pool.export]: <pool/export.md>
[doc:node.eos-pool.ingest]: <pool/ingest.md>
[doc:sdk.eos.pools]: <../../core/eos/pool-sdk.md>
<!-- doc-links:end -->
