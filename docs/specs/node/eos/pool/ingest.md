# Pool ingestion nodes

<a id="poolingest"></a>

`eos.pool.ingest.writer@v0.2` is a built-in software node executed by the EOS Rust host. Saved placement is `eos/<instance>/pool/ingest/<id>`.

| Interface | Contract |
| --- | --- |
| Input `data` | Exactly one graph source in the same EOS instance. Apply derives its complete registered descriptor. |
| Output `data` | The same exact type, contract, class and carrier as the input. |
| Accepted data | Registered in-process image, observation, state or event outputs. Commands, opaque and unregistered data reject. |
| `settings` | `{}`; hardware and source selection use the graph input connection. |
| Resources | None on the writer. The destination pool declaration selects this node's `data` output. |
| Frequency | Event driven; no polling thread or default capture frequency. The upstream node owns capture. |
| Availability | Internal EOS host implementation; no native library or ABI entry is required. |

The writer passes the complete domain payload unchanged. It performs no image conversion, aggregation or inference. A pool keeps its exact registered type. Status pools accept observation or state types. Typed readout uses an admitted matching export or resource consumer.

Connect a producer output to `data`, then select/create the destination pool on the writer card. This edits the EOS instance's ordinary `pools` declaration with `source_node` set to the writer and `source_port` set to `data`. The declaration remains the only publication binding. Multiple writers cannot concurrently own one pool. Separate pools may select the same output and each pay its reservation.

In the [demo graph](../../../../../config/graph-pool/demo-mujoco.nodes.json), the `agent_image_0` writer takes `frame` from the `agentview-left` camera. The pool selects the writer’s `data` output. The `model_image` egress node reads this pool, so the model receives a cached camera sample with its original timestamp.

Apply rejects ambiguous/missing inputs, incompatible descriptors, cycles, cross-instance sources and insufficient budgets. Direct owner input cannot inject data into the writer: publication must arrive on its admitted graph route. Source timestamps and original host receive age survive writer forwarding. Pool cursors identify the configured writer and the pool's producer epoch; they do not expose an additional original-hardware epoch field.

Malformed, stale or unavailable source data produces no fresh snapshot. Source failure invalidates downstream writer pools. Stop seals publication and acquisition, cancels pending work and fences late results; held immutable samples remain charged until released.

Resource sizes and budgets belong to the [SDK contract][doc:sdk.eos.pools]; storage and copying behavior belongs to [runtime design][doc:design.eos.pools].

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Write and read typed samples in EOS pools][doc:nodes.eos.pool]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/eos/pool</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Read-only pool exports](export.md)
  - [Point-cloud pool exports](point_cloud.md)
  - [Status pool exports](status.md)
  - [Vision pool exports](vision.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos.pools]: <../../../core/eos/pools.md>
[doc:nodes.eos.pool]: <../pool.md>
[doc:project]: <../../../../../README.md>
[doc:sdk.eos.pools]: <../../../core/eos/pool-sdk.md>
<!-- doc-links:end -->
