# Pool ingestion

[中文][doc:node.eos-pool.ingest:zh] | [Write and read typed samples in EOS pools][doc:nodes.eos.pool] | [writer](../../../../../crates/eos-builtin-nodes/pool/ingest/writer.rs)

The EOS Rust host runs `eos.pool.ingest.writer@v0.2` to publish admitted graph data into a pool. Use `eos/<instance>/pool/ingest/<id>` for its instance path.

<a id="poolingest"></a>

## Ports

Apply derives the complete descriptor from the source. Registered in-process image, observation, state and event outputs are supported.

**`data`**, input, requires one source in the same EOS instance, source-selected type\
Receives the upstream sample with its source timestamp and original host receive time.

**`data`**, output, selected by the destination pool, same type as the input\
Forwards the unchanged payload with the exact contract, data class and carrier.

## Types

The examples use illustrative protobuf text notation. Each registered datatype defines its JSON v1 encoding. The EOS camera type here illustrates a concrete binding. The exact source type determines the actual contract.

**Input `data`**, [`image_frame@v0.2`][doc:types.hardware.imageframev02].

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 7
  frame_id: "camera_optical"
}
width_px: 2
height_px: 2
encoding: "rgb8"
data: "AAAAAAAAAAAAAAAA"
```

**Output `data`**, [`image_frame@v0.2`][doc:types.hardware.imageframev02].

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 7
  frame_id: "camera_optical"
}
width_px: 2
height_px: 2
encoding: "rgb8"
data: "AAAAAAAAAAAAAAAA"
```

## Limits and safety

Stop seals publication and acquisition, cancels pending work and fences late results. Held immutable samples count against the budget until released.

**Input `data`**. Apply rejects ambiguous or missing inputs, cross-instance sources, cycles, incompatible descriptors and insufficient budgets. Command, opaque and unregistered payloads and direct owner injection are rejected. The upstream producer sets capture cadence.

**Output `data`**. Malformed, stale or unavailable data produces no fresh snapshot. Source failure invalidates downstream writer pools. Status pools accept observation and state types. Pool cursors identify the configured writer and the pool producer epoch.

The node has no settings or read resources. The pool selects its sole writer with `source_node` and `source_port: data`. Several pools may select the same output and each pays its reservation.

## Links and verification

For example, `agent_image_0` takes `frame` from `agentview-left` and `model_image` reads the cached sample from its destination pool. Verify budgets in the SDK and storage and copying in runtime design. [Pool SDK][doc:sdk.eos.pools], [pool runtime][doc:design.eos.pools]

<!-- doc-links:start -->
[doc:design.eos.pools]: <../../../core/eos/pools.md>
[doc:node.eos-pool.ingest:zh]: <../../../../../docs_cn/specs/node/eos/pool/ingest_cn.md>
[doc:nodes.eos.pool]: <../pool.md>
[doc:sdk.eos.pools]: <../../../core/eos/pool-sdk.md>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
