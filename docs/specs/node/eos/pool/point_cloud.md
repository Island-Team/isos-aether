# Point cloud

[中文][doc:node.eos-pool.point-cloud-group:zh] | [EOS pools][doc:nodes.eos.pool] | [`export`](../../../../../crates/eos-builtin-nodes/pool/point_cloud/export.rs)

`eos.pool.point_cloud.export@v0.2` runs in the built-in EOS pool host and exports XYZ point-cloud samples from matching pools for read-only use.

## Ports

Each exporter reads from an admitted resource in the same EOS instance. It delivers samples as `in_process` events. The source node controls capture cadence. The host envelope preserves run identity, source identity and producer epoch.

**`data`** on `export`, output, optional connection, `point_cloud@v0.2`\
Publishes an immutable pool sample of the declared type.

## Types

The registered EOS datatypes define JSON encoding. The examples illustrate fields in protobuf text notation, with JSON-style arrays and nulls.

**`data`** on `export`, EOS `point_cloud@v0.2`. [Point-cloud payload contract][doc:types.hardware.camera]

```textproto
frame_id: "camera_optical"
clock: "monotonic"
source_time_ns: 1000000000
sequence: 7
points: [[0, 0, 1]]
```

## Limits and safety

Confirmed Stop cancels waits, seals publication and rejects late results. Apply rejects missing resources, mismatched types and insufficient budgets.

**`data`**. Stale, invalid, cancelled, timed-out or source-changed reads produce no output. Cross-core delivery requires separate route admission.

The nodes have no editable settings. The pool read contract owns sample selection and any configured export rate cap.

## Links and verification

Compare the declared output type with the pool contract for admission, selection, budgets and cross-core delivery. [Pool SDK][doc:sdk.eos.pools]

<!-- doc-links:start -->
[doc:node.eos-pool.point-cloud-group:zh]: <../../../../../docs_cn/specs/node/eos/pool/point_cloud_cn.md>
[doc:nodes.eos.pool]: <../pool.md>
[doc:sdk.eos.pools]: <../../../core/eos/pool-sdk.md>
[doc:types.hardware.camera]: <../../../../api/type/hardware/camera.md>
<!-- doc-links:end -->
