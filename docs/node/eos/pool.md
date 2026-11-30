# EOS resource nodes

<a id="eos-resource-export-layer"></a>

## EOS resource export layer

The pool layer exports admitted resource samples as typed read-only outputs. It does not capture sensors, transform coordinates, perform inference or grant command authority. Source nodes own domain payloads; EOS core owns storage, lifetime and leases.

The ingest writer publishes admitted graph data into a pool; vision, status and point-cloud exports provide typed read-only access.

Resource declarations, selection, budgets and custom extension contracts are in [SDK][doc:sdk.eos.pools]. Runtime mechanisms are in [pool design][doc:design.eos.pools].

<a id="poolingest"></a>

## pool/ingest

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

The writer passes the complete domain payload unchanged. It performs no image conversion, aggregation or inference. A pool keeps its exact registered type; status pools accept observation/state types, while the existing status export retains its arm-specific type. Generic typed readout uses an admitted matching export contribution or resource consumer.

Connect a producer output to `data`, then select/create the destination pool on the writer card. This edits the EOS instance's ordinary `pools` declaration with `source_node` set to the writer and `source_port` set to `data`. The declaration remains the only publication binding. Multiple writers cannot concurrently own one pool. Separate pools may select the same output and each pay its reservation.

Apply rejects ambiguous/missing inputs, incompatible descriptors, cycles, cross-instance sources and insufficient budgets. Direct owner input cannot inject data into the writer: publication must arrive on its admitted graph route. Source timestamps and original host receive age survive writer forwarding. Pool cursors identify the configured writer and the pool's producer epoch; they do not expose an additional original-hardware epoch field.

Malformed, stale or unavailable source data produces no fresh snapshot. Source failure invalidates downstream writer pools. Stop seals publication and acquisition, cancels pending work and fences late results; held immutable samples remain charged until released.

Resource sizes and budgets belong to the [SDK contract][doc:sdk.eos.pools]; storage and copying behavior belongs to [runtime design][doc:design.eos.pools].

<a id="poolvision"></a><a id="poolstatus"></a><a id="poolpoint_cloud"></a>

## Read-only exports

| Node type | Resource data and output data type |
| --- | --- |
| eos.pool.vision.export@v0.2 | image_frame@v0.2 |
| eos.pool.status.export@v0.2 | arm_monitor_state@v0.2 |
| eos.pool.point_cloud.export@v0.2 | point_cloud@v0.2 |

All three nodes have no graph inputs or editable settings and publish in-process read-only events. Their resource must be an admitted matching type in the same EOS instance. Fields and validation belong to [hardware payloads][doc:types.hardware]. The host envelope preserves run, source and producer epoch; borrowing and copying do not change payload meaning.

Selection supports latest, newer or admitted bounded history. Missing resources, wrong types and insufficient budgets reject Apply. Stale, invalid, cancelled, timed-out or source-changed reads produce no data. Reads never trigger capture and have no fixed frequency; selection and optional max_rate_hz govern delivery.

**Stop:** Cancels waits, seals publication and rejects late results. Cross-core delivery still requires a compatible admitted route; exports create no generic HTTP endpoint. EI routes require max_sample_bytes at most 32768 and latest/newer selection; intermediate values may be dropped.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [EOS built-in nodes][doc:nodes.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: node/eos</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [EOS built-in nodes](README.md)
  - [EOS Dispatcher nodes](dispatcher.md)
  - [EOS built-in hardware](hardware.md)
  - [EOS inference nodes](inference.md)
  - [EOS interface nodes](interface.md)
  - [EOS demo skill](skill.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos.pools]: <../../core/eos/pools.md>
[doc:nodes.eos]: <README.md>
[doc:project]: <../../../README.md>
[doc:sdk.eos.pools]: <../../api/sdk/eos/pools.md>
[doc:types.hardware]: <../../api/type/hardware.md>
<!-- doc-links:end -->
